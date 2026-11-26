//! Live speech recognition of one audio source with tinyasr's streaming `Session`: partial text while someone
//! speaks, a final phrase (with its language) at each sentence end.

use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tinyasr::{Event, Lang, Models, Options, Session, Word};

static MODELS: OnceLock<Models> = OnceLock::new();

/// Load the speech models once (later calls return the same ones).
pub fn models(dir: &Path) -> Result<&'static Models, String> {
    if let Some(m) = MODELS.get() {
        return Ok(m);
    }
    let asr = std::fs::read(dir.join("asr/en-ru-uk.tzf")).map_err(|e| e.to_string())?;
    let vad = std::fs::read(dir.join("asr/silero_vad.onnx")).map_err(|e| e.to_string())?;
    let m = Models::load(tinyasr::Files { asr: &asr, vad: &vad })?;
    Ok(MODELS.get_or_init(|| m))
}

#[derive(Clone, Debug)]
pub enum Out {
    /// The words not final yet (replace the previous partial of this source).
    Partial(String),
    /// A finished phrase and its language code.
    Phrase { text: String, lang: &'static str },
}

pub fn join(words: &[Word]) -> String {
    let mut s = String::new();
    for w in words {
        if !s.is_empty() && !w.join {
            s.push(' ');
        }
        s.push_str(&w.text);
    }
    s
}

/// Pieces of committed text that come before the sentence is over are collected until a sentence end (., ?, !) or a
/// pause, so a phrase on screen is a whole sentence where possible.
struct Pending {
    text: String,
    since: Option<Instant>,
}

/// Run recognition over the chunks from `rx` until the channel closes or `keep_going` says no. `allowed`: language
/// codes the speaker may use (uk, en, ru); `start`: the one to assume first.
pub fn run(
    models: &'static Models,
    rx: Receiver<Vec<f32>>,
    allowed: &[&str],
    start: &str,
    beam: usize,
    keep_going: impl Fn() -> bool,
    mut emit: impl FnMut(Out),
) {
    let langs: Vec<Lang> = allowed.iter().filter_map(|c| Lang::from_code(c)).collect();
    let t0 = Instant::now();
    let opt = Options {
        start_lang: Lang::from_code(start).unwrap_or(Lang::Uk),
        clock: Some(Box::new(move || t0.elapsed().as_secs_f64())),
        beam,
        ..Default::default()
    };
    let mut s = Session::new(models, &langs, opt);
    let mut pending = Pending { text: String::new(), since: None };
    let mut last_partial = String::new();

    let handle = |evs: Vec<Event>, s: &Session, pending: &mut Pending, last_partial: &mut String, emit: &mut dyn FnMut(Out)| {
        for e in evs {
            match e {
                Event::Commit(words) => {
                    let t = join(&words);
                    if t.trim().is_empty() {
                        continue;
                    }
                    if !pending.text.is_empty() {
                        pending.text.push(' ');
                    }
                    pending.text.push_str(t.trim());
                    pending.since.get_or_insert_with(Instant::now);
                    if ends_sentence(&pending.text) {
                        flush(pending, s.lang(), emit);
                    }
                }
                Event::Partial { open, tail } => {
                    let mut p = pending.text.clone();
                    for part in [join(&open), join(&tail)] {
                        if !part.trim().is_empty() {
                            if !p.is_empty() {
                                p.push(' ');
                            }
                            p.push_str(part.trim());
                        }
                    }
                    if p != *last_partial {
                        *last_partial = p.clone();
                        emit(Out::Partial(p));
                    }
                }
                Event::Language(l) => {
                    if std::env::var_os("HOVIR_DEBUG").is_some() {
                        eprintln!("[asr] language -> {}", l.code());
                    }
                }
                _ => {}
            }
        }
    };

    loop {
        if !keep_going() {
            break;
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(chunk) => {
                // take everything queued, so a slow moment does not build up delay
                let mut all = chunk;
                while let Ok(more) = rx.try_recv() {
                    all.extend(more);
                }
                let evs = s.push(&all);
                handle(evs, &s, &mut pending, &mut last_partial, &mut emit);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        // a committed piece with no sentence end: show it as a phrase after a while anyway
        if pending.since.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) {
            flush(&mut pending, s.lang(), &mut emit);
        }
    }
    let evs = s.finish();
    handle(evs, &s, &mut pending, &mut last_partial, &mut emit);
    if !pending.text.is_empty() {
        flush(&mut pending, s.lang(), &mut emit);
    }
    emit(Out::Partial(String::new()));
}

fn ends_sentence(t: &str) -> bool {
    t.trim_end().ends_with(['.', '?', '!', '…'])
}

fn flush(p: &mut Pending, lang: Lang, emit: &mut dyn FnMut(Out)) {
    let text = std::mem::take(&mut p.text);
    p.since = None;
    if !text.trim().is_empty() {
        let lang = crate::detect_lang(&text, lang.code());
        emit(Out::Phrase { text, lang });
        emit(Out::Partial(String::new()));
    }
}
