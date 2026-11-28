//! Live translation of the sentence being spoken: the gate says when the text has grown enough to translate it
//! again, and the worker translates only the newest text of a speaker, one request at a time, dropping answers for
//! sentences that already ended.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Translate again once the sentence has grown by this many words…
const MIN_WORDS: usize = 3;
/// …or this long after the last send (or the sentence start), whichever first.
const MAX_WAIT: Duration = Duration::from_millis(1500);
/// After a failed request (no internet, Google refusing): no live translation for this long.
const PAUSE: Duration = Duration::from_secs(30);

/// When to send the sentence so far for translation.
pub struct Gate {
    sent_words: usize,
    since: Option<Instant>,
}

impl Gate {
    pub fn new() -> Gate {
        Gate { sent_words: 0, since: None }
    }

    /// Whether to translate `text` now; a yes counts as sent.
    pub fn due(&mut self, text: &str, now: Instant) -> bool {
        let words = text.split_whitespace().count();
        if words == 0 || words == self.sent_words {
            return false;
        }
        let since = *self.since.get_or_insert(now);
        if words >= self.sent_words + MIN_WORDS || now.saturating_duration_since(since) >= MAX_WAIT {
            self.sent_words = words;
            self.since = Some(now);
            return true;
        }
        false
    }

    /// The sentence ended: start over.
    pub fn reset(&mut self) {
        *self = Gate::new();
    }
}

impl Default for Gate {
    fn default() -> Self {
        Gate::new()
    }
}

struct Job {
    seq: u64,
    from: &'static str,
    to: String,
    text: String,
}

#[derive(Default)]
struct State {
    /// the newest request not taken yet
    job: Option<Job>,
    /// sentences below this number are over
    done_below: u64,
    pause_until: Option<Instant>,
    stop: bool,
}

/// One speaker's live translator: a thread that translates the newest submitted text.
pub struct Live {
    shared: Arc<(Mutex<State>, Condvar)>,
}

impl Live {
    /// `translate(from, to, text)`; `on_result(seq, translation)`.
    pub fn start(
        translate: impl Fn(&str, &str, &str) -> Result<String, String> + Send + 'static,
        on_result: impl Fn(u64, String) + Send + 'static,
    ) -> Live {
        let shared = Arc::new((Mutex::new(State::default()), Condvar::new()));
        let sh = shared.clone();
        std::thread::Builder::new()
            .name("live-translate".into())
            .spawn(move || {
                let (lock, cv) = &*sh;
                loop {
                    let job = {
                        let mut st = lock.lock().unwrap();
                        while st.job.is_none() && !st.stop {
                            st = cv.wait(st).unwrap();
                        }
                        if st.stop {
                            return;
                        }
                        st.job.take().unwrap()
                    };
                    let res = translate(job.from, &job.to, &job.text);
                    let mut st = lock.lock().unwrap();
                    match res {
                        // under the lock, so a finish() that came first always wins
                        Ok(t) if job.seq >= st.done_below && !st.stop => on_result(job.seq, t),
                        Ok(_) => {}
                        Err(_) => st.pause_until = Some(Instant::now() + PAUSE),
                    }
                }
            })
            .expect("thread");
        Live { shared }
    }

    /// Translate `text` (sentence `seq` so far), replacing a request of this speaker still waiting.
    pub fn submit(&self, seq: u64, from: &'static str, to: &str, text: String) {
        let (lock, cv) = &*self.shared;
        let mut st = lock.lock().unwrap();
        if seq < st.done_below || st.pause_until.is_some_and(|t| Instant::now() < t) {
            return;
        }
        st.job = Some(Job { seq, from, to: to.to_string(), text });
        cv.notify_one();
    }

    /// Sentence `seq` is over: drop its waiting request and any answer still coming.
    pub fn finish(&self, seq: u64) {
        let mut st = self.shared.0.lock().unwrap();
        st.done_below = st.done_below.max(seq + 1);
        if st.job.as_ref().is_some_and(|j| j.seq <= seq) {
            st.job = None;
        }
    }
}

impl Drop for Live {
    /// Stops the thread (a request in flight still finishes, its answer is dropped).
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap().stop = true;
        cv.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn gate_waits_for_three_words() {
        let t0 = Instant::now();
        let mut g = Gate::new();
        assert!(!g.due("a b", t0));
        assert!(g.due("a b c", t0 + ms(100)));
        assert!(!g.due("a b c", t0 + ms(2000)));
        assert!(!g.due("a b c d", t0 + ms(300)));
        assert!(g.due("a b c d e f", t0 + ms(400)));
    }

    #[test]
    fn gate_sends_after_1500ms() {
        let t0 = Instant::now();
        let mut g = Gate::new();
        assert!(!g.due("a", t0));
        assert!(g.due("a b", t0 + ms(1500)));
    }

    #[test]
    fn gate_reset_starts_over() {
        let t = Instant::now();
        let mut g = Gate::new();
        assert!(g.due("a b c", t));
        g.reset();
        assert!(!g.due("x y", t));
        assert!(g.due("x y z", t));
    }

    #[test]
    fn newest_text_wins() {
        let seen = Arc::new(Mutex::new(vec![]));
        let (tx, rx) = channel();
        let s = seen.clone();
        let live = Live::start(
            move |_, _, t| {
                s.lock().unwrap().push(t.to_string());
                std::thread::sleep(ms(200));
                Ok(format!("T:{t}"))
            },
            move |seq, t| tx.send((seq, t)).unwrap(),
        );
        live.submit(0, "uk", "en", "one".into());
        std::thread::sleep(ms(50));
        live.submit(0, "uk", "en", "one two".into());
        live.submit(0, "uk", "en", "one two three".into());
        std::thread::sleep(ms(1000));
        assert_eq!(*seen.lock().unwrap(), vec!["one", "one two three"]);
        assert_eq!(rx.try_iter().last(), Some((0, "T:one two three".to_string())));
    }

    #[test]
    fn answer_after_finish_is_dropped() {
        let (tx, rx) = channel();
        let live = Live::start(
            |_, _, t| {
                std::thread::sleep(ms(200));
                Ok(t.to_string())
            },
            move |seq, t| tx.send((seq, t)).unwrap(),
        );
        live.submit(0, "uk", "en", "hello".into());
        std::thread::sleep(ms(20));
        live.finish(0);
        std::thread::sleep(ms(500));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn backs_off_after_error() {
        let calls = Arc::new(Mutex::new(0));
        let c = calls.clone();
        let live = Live::start(
            move |_, _, _| {
                *c.lock().unwrap() += 1;
                Err("offline".into())
            },
            |_, _| {},
        );
        live.submit(0, "uk", "en", "a b c".into());
        std::thread::sleep(ms(100));
        live.submit(0, "uk", "en", "a b c d e f".into());
        std::thread::sleep(ms(100));
        assert_eq!(*calls.lock().unwrap(), 1);
    }
}
