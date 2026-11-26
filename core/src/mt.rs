//! Translation: online (Google web endpoint) first when allowed, the offline Opus-MT pairs otherwise.

#[cfg(feature = "offline-mt")]
pub use crate::marian::Pair;
use std::collections::HashMap;
use std::path::Path;

/// Stand-in when the build has no offline translator: never loads.
#[cfg(not(feature = "offline-mt"))]
pub struct Pair;

#[cfg(not(feature = "offline-mt"))]
impl Pair {
    pub fn load(_dir: &Path, _threads: usize) -> Result<Pair, String> {
        Err("offline translation is not part of this build".into())
    }
    pub fn translate(&mut self, _text: &str) -> Result<String, String> {
        Err("offline translation is not part of this build".into())
    }
}

/// Translation: online first when allowed (much better), the offline pairs when offline or the online service
/// fails; and one rule for offline: an en→uk result that came out in Russian (the small en→uk model slips now and
/// then) goes once more through ru→uk.
pub struct Translator {
    pairs: HashMap<String, Pair>,
    /// online failures in a row, and until when online is not tried after 3 of them
    fails: u32,
    pause_until: Option<std::time::Instant>,
}

/// Which way a phrase was translated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    Online,
    Offline,
}

impl Translator {
    /// Load the pairs that exist under `dir/mt` (uk-en, en-uk, ru-uk); the errors of those that failed. A build
    /// without the offline translator (Intel Macs: onnxruntime has no library for them) loads none.
    pub fn load(dir: &Path, threads: usize) -> (Translator, Vec<String>) {
        let mut pairs = HashMap::new();
        let mut errors = vec![];
        let names: &[&str] = if crate::OFFLINE_MT { &["uk-en", "en-uk", "ru-uk"] } else { &[] };
        for &p in names {
            match Pair::load(&dir.join("mt").join(p), threads) {
                Ok(pair) => {
                    pairs.insert(p.to_string(), pair);
                }
                Err(e) => errors.push(format!("{p}: {e}")),
            }
        }
        (Translator { pairs, fails: 0, pause_until: None }, errors)
    }

    /// Translate, online first if `online` (and it has not just failed 3 times in a row: then offline for 5 minutes).
    pub fn translate_any(&mut self, from: &str, to: &str, text: &str, online: bool) -> Result<(String, Via), String> {
        let paused = self.pause_until.is_some_and(|t| std::time::Instant::now() < t);
        if online && !paused {
            match crate::online::translate(from, to, text) {
                Ok(t) => {
                    self.fails = 0;
                    self.pause_until = None;
                    return Ok((t, Via::Online));
                }
                Err(_) => {
                    self.fails += 1;
                    if self.fails >= 3 {
                        self.fails = 0;
                        self.pause_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(300));
                    }
                }
            }
        }
        self.translate(from, to, text).map(|t| (t, Via::Offline))
    }

    /// Offline translation.
    pub fn translate(&mut self, from: &str, to: &str, text: &str) -> Result<String, String> {
        let key = format!("{from}-{to}");
        let pair = self.pairs.get_mut(&key).ok_or_else(|| format!("no {key} model"))?;
        let out = pair.translate(text)?;
        if to == "uk" && from != "ru" && crate::looks_russian(&out) {
            if let Some(ru_uk) = self.pairs.get_mut("ru-uk") {
                return ru_uk.translate(&out);
            }
        }
        Ok(out)
    }
}
