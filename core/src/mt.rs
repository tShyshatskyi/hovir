//! Offline translation with Opus-MT (Marian) models: int8 ONNX encoder + decoder run by onnxruntime, greedy
//! decoding (the decoder is re-run over the whole prefix each step: short caption sentences make that cheap).

use crate::spm::Spm;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// onnxruntime's process-wide environment, made once.
fn env() -> Result<&'static ort::environment::Environment, String> {
    static ENV: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();
    ENV.get_or_init(|| ort::init().with_name("hovir").with_telemetry(false).build().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| e.clone())
}

pub struct Pair {
    enc: Session,
    dec: Session,
    spm: Spm,
    vocab: HashMap<String, i64>,
    inv: Vec<String>,
    pad: i64,
    eos: i64,
    unk: i64,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Pair {
    /// Load the pair in `dir` (encoder.onnx, decoder.onnx, source.spm, vocab.json, config.json).
    pub fn load(dir: &Path, threads: usize) -> Result<Pair, String> {
        let open = |f: &str| -> Result<Session, String> {
            Session::builder(env()?)
                .map_err(err)?
                .with_optimization_level(GraphOptimizationLevel::Level3)
                .map_err(err)?
                .with_intra_threads(threads)
                .map_err(err)?
                .commit_from_file(dir.join(f))
                .map_err(err)
        };
        let cfg: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("config.json")).map_err(err)?).map_err(err)?;
        let pad = cfg["pad_token_id"].as_i64().ok_or("config: no pad_token_id")?;
        let eos = cfg["eos_token_id"].as_i64().unwrap_or(0);
        let vocab: HashMap<String, i64> =
            serde_json::from_slice(&std::fs::read(dir.join("vocab.json")).map_err(err)?).map_err(err)?;
        let mut inv = vec![String::new(); vocab.values().copied().max().unwrap_or(0) as usize + 1];
        for (k, &v) in &vocab {
            inv[v as usize] = k.clone();
        }
        let unk = vocab.get("<unk>").copied().unwrap_or(1);
        Ok(Pair {
            enc: open("encoder.onnx")?,
            dec: open("decoder.onnx")?,
            spm: Spm::from_bytes(&std::fs::read(dir.join("source.spm")).map_err(err)?)?,
            vocab,
            inv,
            pad,
            eos,
            unk,
        })
    }

    pub fn translate(&mut self, text: &str) -> Result<String, String> {
        let mut ids: Vec<i64> = self.spm.encode(text).iter().map(|p| *self.vocab.get(p).unwrap_or(&self.unk)).collect();
        if ids.is_empty() {
            return Ok(String::new());
        }
        ids.truncate(400);
        ids.push(self.eos);
        let n = ids.len();
        let mask = vec![1i64; n];

        let enc_out = self
            .enc
            .run(ort::inputs![
                "input_ids" => Tensor::from_array(([1usize, n], ids.clone())).map_err(err)?,
                "attention_mask" => Tensor::from_array(([1usize, n], mask.clone())).map_err(err)?,
            ])
            .map_err(err)?;
        let (shape, hidden) = enc_out["last_hidden_state"].try_extract_tensor::<f32>().map_err(err)?;
        let d = shape[2] as usize;
        let hidden = hidden.to_vec();
        drop(enc_out);

        let max_len = (n * 2 + 10).min(256);
        let mut out: Vec<i64> = vec![self.pad];
        for _ in 0..max_len {
            let len = out.len();
            let res = self
                .dec
                .run(ort::inputs![
                    "input_ids" => Tensor::from_array(([1usize, len], out.clone())).map_err(err)?,
                    "encoder_attention_mask" => Tensor::from_array(([1usize, n], mask.clone())).map_err(err)?,
                    "encoder_hidden_states" => Tensor::from_array(([1usize, n, d], hidden.clone())).map_err(err)?,
                ])
                .map_err(err)?;
            let (lshape, logits) = res["logits"].try_extract_tensor::<f32>().map_err(err)?;
            let v = lshape[2] as usize;
            let last = &logits[(len - 1) * v..len * v];
            let mut best = (f32::NEG_INFINITY, self.eos);
            for (i, &x) in last.iter().enumerate() {
                if i as i64 != self.pad && x > best.0 {
                    best = (x, i as i64);
                }
            }
            if best.1 == self.eos {
                break;
            }
            out.push(best.1);
        }
        Ok(self.detok(&out[1..]))
    }

    fn detok(&self, ids: &[i64]) -> String {
        let mut s = String::new();
        for &i in ids {
            if i == self.eos || i == self.pad || i == self.unk {
                continue;
            }
            if let Some(p) = self.inv.get(i as usize) {
                s.push_str(p);
            }
        }
        s.replace('▁', " ").trim().to_string()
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
    /// Load the pairs that exist under `dir/mt` (uk-en, en-uk, ru-uk); the errors of those that failed.
    pub fn load(dir: &Path, threads: usize) -> (Translator, Vec<String>) {
        let mut pairs = HashMap::new();
        let mut errors = vec![];
        for p in ["uk-en", "en-uk", "ru-uk"] {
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
