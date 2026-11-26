//! A SentencePiece Unigram encoder: enough of it for Marian (Opus-MT) source text.
//!
//! Reads the pieces and scores from the model's `source.spm` (a protobuf `ModelProto`), segments text with the
//! Viterbi best path, and maps the pieces to ids with the model's `vocab.json` (Marian's shared vocabulary).

use std::collections::HashMap;

pub struct Spm {
    /// piece -> score (normal and user-defined pieces only)
    pieces: HashMap<String, f32>,
    max_chars: usize,
    unk_score: f32,
}

impl Spm {
    pub fn from_bytes(b: &[u8]) -> Result<Spm, String> {
        let mut pieces = HashMap::new();
        let mut min = 0f32;
        let mut r = Pb(b, 0);
        while !r.done() {
            let (field, wt) = r.key()?;
            if field == 1 && wt == 2 {
                let sub = r.bytes()?;
                let mut p = Pb(sub, 0);
                let (mut piece, mut score, mut kind) = (String::new(), 0f32, 1u64);
                while !p.done() {
                    match p.key()? {
                        (1, 2) => piece = String::from_utf8_lossy(p.bytes()?).into_owned(),
                        (2, 5) => score = f32::from_le_bytes(p.fixed32()?),
                        (3, 0) => kind = p.varint()?,
                        (_, w) => p.skip(w)?,
                    }
                }
                // 1 normal, 4 user-defined; 2 unknown, 3 control, 5 unused, 6 byte
                if kind == 1 || kind == 4 {
                    min = min.min(score);
                    pieces.insert(piece, score);
                }
            } else {
                r.skip(wt)?;
            }
        }
        if pieces.is_empty() {
            return Err("no pieces in the SentencePiece model".into());
        }
        let max_chars = pieces.keys().map(|k| k.chars().count()).max().unwrap_or(1);
        Ok(Spm { pieces, max_chars, unk_score: min - 10.0 })
    }

    /// The pieces of `text` (with SentencePiece's "▁" for spaces and a leading "▁"). An unknown character becomes
    /// its own piece (the caller maps it to <unk>).
    pub fn encode(&self, text: &str) -> Vec<String> {
        let norm: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if norm.is_empty() {
            return vec![];
        }
        let s: Vec<char> = format!("▁{}", norm.replace(' ', "▁")).chars().collect();
        let n = s.len();
        // best[i]: (score of the best segmentation of s[..i], start of its last piece)
        let mut best: Vec<(f32, usize)> = vec![(f32::NEG_INFINITY, 0); n + 1];
        best[0] = (0.0, 0);
        let mut buf = String::new();
        for end in 1..=n {
            for len in 1..=self.max_chars.min(end) {
                let start = end - len;
                if best[start].0 == f32::NEG_INFINITY {
                    continue;
                }
                buf.clear();
                buf.extend(&s[start..end]);
                let sc = match self.pieces.get(&buf) {
                    Some(&sc) => sc,
                    None if len == 1 => self.unk_score,
                    None => continue,
                };
                let total = best[start].0 + sc;
                if total > best[end].0 {
                    best[end] = (total, start);
                }
            }
        }
        let mut out = vec![];
        let mut end = n;
        while end > 0 {
            let start = best[end].1;
            out.push(s[start..end].iter().collect());
            end = start;
        }
        out.reverse();
        out
    }
}

/// Minimal protobuf reader.
struct Pb<'a>(&'a [u8], usize);

impl<'a> Pb<'a> {
    fn done(&self) -> bool {
        self.1 >= self.0.len()
    }
    fn varint(&mut self) -> Result<u64, String> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = *self.0.get(self.1).ok_or("truncated varint")?;
            self.1 += 1;
            v |= ((b & 0x7f) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err("bad varint".into())
    }
    fn key(&mut self) -> Result<(u64, u64), String> {
        let k = self.varint()?;
        Ok((k >> 3, k & 7))
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.1.checked_add(n).filter(|&e| e <= self.0.len()).ok_or("truncated field")?;
        let s = &self.0[self.1..end];
        self.1 = end;
        Ok(s)
    }
    fn bytes(&mut self) -> Result<&'a [u8], String> {
        let n = self.varint()? as usize;
        self.take(n)
    }
    fn fixed32(&mut self) -> Result<[u8; 4], String> {
        Ok(self.take(4)?.try_into().unwrap())
    }
    fn skip(&mut self, wt: u64) -> Result<(), String> {
        match wt {
            0 => self.varint().map(|_| ()),
            1 => self.take(8).map(|_| ()),
            2 => self.bytes().map(|_| ()),
            5 => self.take(4).map(|_| ()),
            _ => Err(format!("unsupported wire type {wt}")),
        }
    }
}
