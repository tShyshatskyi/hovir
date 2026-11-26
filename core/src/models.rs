//! The model files: where they come from, their sizes and SHA-256, and the download (first start).
//!
//! Speech: tinyasr's en-ru-uk pack and Silero VAD, from tinyasr's GitHub at a fixed commit (gzipped; the .gz and the
//! unpacked file are both checked). Translation: Opus-MT (Helsinki-NLP, CC BY 4.0) as int8 ONNX from Xenova's
//! Hugging Face repos at fixed revisions.

use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub struct Spec {
    /// Path under the models folder.
    pub rel: &'static str,
    pub url: &'static str,
    /// Download size and SHA-256 when the download is gzipped (it is unpacked to `rel`).
    pub gz: Option<(u64, &'static str)>,
    pub size: u64,
    pub sha256: &'static str,
}

macro_rules! tiny {
    ($f:literal) => {
        concat!("https://raw.githubusercontent.com/dkaraush/tinyasr/1e7192467cfecb66abdd5fd3a2928b06127c7e3f/models/", $f)
    };
}
macro_rules! hf {
    ($pair:literal, $rev:literal, $f:literal) => {
        concat!("https://huggingface.co/Xenova/opus-mt-", $pair, "/resolve/", $rev, "/", $f)
    };
}

pub const FILES: &[Spec] = &[
    Spec {
        rel: "asr/en-ru-uk.tzf",
        url: tiny!("en-ru-uk.tzf.gz"),
        gz: Some((33400924, "76218281aa7418863a3821e382d39fc2adb93207bd6bf1741872710109e4e90a")),
        size: 38257681,
        sha256: "29930b8d2c20bb8d1a85e7a94891665d73b1c2c22581b9170073ac6b35284783",
    },
    Spec {
        rel: "asr/silero_vad.onnx",
        url: tiny!("silero_vad.onnx.gz"),
        gz: Some((1945092, "cf8770c9376f65ffb8c6667bbca0edb993d9768902b3a0200b1041bcb16adaa4")),
        size: 2327524,
        sha256: "1a153a22f4509e292a94e67d6f9b85e8deb25b4988682b7e174c65279d8788e3",
    },
    // uk -> en
    Spec { rel: "mt/uk-en/encoder.onnx", url: hf!("uk-en", "b2ad6afa424aaeff8913ff350860b7a7b7c0a607", "onnx/encoder_model_quantized.onnx"), gz: None, size: 51151774, sha256: "5e8c4c7e88742efa0a8e013f3897f17e29357d54b8c86a13472669546d6ed561" },
    Spec { rel: "mt/uk-en/decoder.onnx", url: hf!("uk-en", "b2ad6afa424aaeff8913ff350860b7a7b7c0a607", "onnx/decoder_model_quantized.onnx"), gz: None, size: 58080478, sha256: "83b44c8e29a1667c010f9ce6a261c060f03d55f25b57715be7e148a090d8674e" },
    Spec { rel: "mt/uk-en/source.spm", url: hf!("uk-en", "b2ad6afa424aaeff8913ff350860b7a7b7c0a607", "source.spm"), gz: None, size: 1007605, sha256: "7abd810b2df512e6fe177f8732f6a0b3107614c84cc52aba20d805b4cb0d7b6b" },
    Spec { rel: "mt/uk-en/vocab.json", url: hf!("uk-en", "b2ad6afa424aaeff8913ff350860b7a7b7c0a607", "vocab.json"), gz: None, size: 2490886, sha256: "e8b45188b1db6a4e0f960813e1bd493948ab0bc4d57b069ea03e77a78b7567d4" },
    Spec { rel: "mt/uk-en/config.json", url: hf!("uk-en", "b2ad6afa424aaeff8913ff350860b7a7b7c0a607", "config.json"), gz: None, size: 1376, sha256: "40aceb41a0b2d5822100b08cf6b80f13a246e1104ec4bdf0904d62661b75063a" },
    // en -> uk
    Spec { rel: "mt/en-uk/encoder.onnx", url: hf!("en-uk", "e6ca587292984b343fd829b6430ed55858496525", "onnx/encoder_model_quantized.onnx"), gz: None, size: 51151774, sha256: "234c3738c258b3b7c913452a4ab6203b1a24f459355af8ef563dd4d94792d087" },
    Spec { rel: "mt/en-uk/decoder.onnx", url: hf!("en-uk", "e6ca587292984b343fd829b6430ed55858496525", "onnx/decoder_model_quantized.onnx"), gz: None, size: 58080478, sha256: "60881867e00ee1c5ef5fb79cde3a52e5d76437199731cd6896b1cd948bb3ea29" },
    Spec { rel: "mt/en-uk/source.spm", url: hf!("en-uk", "e6ca587292984b343fd829b6430ed55858496525", "source.spm"), gz: None, size: 808645, sha256: "4dc9157e60a15b157c2f3d5f892379b03aed111c9fe8ac7cecba5f2aa56379ef" },
    Spec { rel: "mt/en-uk/vocab.json", url: hf!("en-uk", "e6ca587292984b343fd829b6430ed55858496525", "vocab.json"), gz: None, size: 2490886, sha256: "e8b45188b1db6a4e0f960813e1bd493948ab0bc4d57b069ea03e77a78b7567d4" },
    Spec { rel: "mt/en-uk/config.json", url: hf!("en-uk", "e6ca587292984b343fd829b6430ed55858496525", "config.json"), gz: None, size: 1376, sha256: "ebc0566353109870e23f338060577d54803ca5d6eb97f1752d53f7402ab92dfb" },
    // ru -> uk
    Spec { rel: "mt/ru-uk/encoder.onnx", url: hf!("ru-uk", "6d8a744ed6eafd9003bcc2b052c4575de0485e1e", "onnx/encoder_model_quantized.onnx"), gz: None, size: 49201054, sha256: "5d1531b6d1bad2a7168f82d2c74acbf9a625e4f2913fe7ff476b61b6c7ec4d9a" },
    Spec { rel: "mt/ru-uk/decoder.onnx", url: hf!("ru-uk", "6d8a744ed6eafd9003bcc2b052c4575de0485e1e", "onnx/decoder_model_quantized.onnx"), gz: None, size: 56114518, sha256: "807d4dea2f973ac13a6cde2208f6465ac9d617676285c8b1aff24b3bce578073" },
    Spec { rel: "mt/ru-uk/source.spm", url: hf!("ru-uk", "6d8a744ed6eafd9003bcc2b052c4575de0485e1e", "source.spm"), gz: None, size: 1049819, sha256: "d989ee1653a22aa05280110ca2abaccb8a77b397a64f14576984f0a9f9a8d2ec" },
    Spec { rel: "mt/ru-uk/vocab.json", url: hf!("ru-uk", "6d8a744ed6eafd9003bcc2b052c4575de0485e1e", "vocab.json"), gz: None, size: 3474975, sha256: "e0350396e721f2863a8182e93cad07ba19166ca1cc5ed7d08acfde89003ffea1" },
    Spec { rel: "mt/ru-uk/config.json", url: hf!("ru-uk", "6d8a744ed6eafd9003bcc2b052c4575de0485e1e", "config.json"), gz: None, size: 1389, sha256: "e2a6635aae8482eed76253df45a596d4c0d233e8bf308bb53123662cf3a4ce16" },
];

/// The files this build needs (no translation models without the offline translator).
pub fn files() -> impl Iterator<Item = &'static Spec> {
    FILES.iter().filter(|f| crate::OFFLINE_MT || !f.rel.starts_with("mt/"))
}

/// Bytes to download for the files that are missing.
pub fn missing_bytes(dir: &Path) -> u64 {
    files().filter(|f| !present(dir, f)).map(|f| f.gz.map_or(f.size, |g| g.0)).sum()
}

/// The file is in place with its size (its SHA-256 was checked when it was downloaded).
pub fn present(dir: &Path, f: &Spec) -> bool {
    fs::metadata(dir.join(f.rel)).map(|m| m.len() == f.size).unwrap_or(false)
}

pub fn all_present(dir: &Path) -> bool {
    files().all(|f| present(dir, f))
}

/// Download every missing file into `dir`. `progress(done, total)` in bytes over all missing files.
pub fn download_all(dir: &Path, mut progress: impl FnMut(u64, u64)) -> Result<(), String> {
    let total = missing_bytes(dir);
    let mut done = 0u64;
    for f in files() {
        if present(dir, f) {
            continue;
        }
        let dest = dir.join(f.rel);
        fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
        let (dl_size, dl_sha) = f.gz.unwrap_or((f.size, f.sha256));
        let part = with_ext(&dest, "part");
        let base = done;
        fetch(f.url, &part, dl_size, dl_sha, |n| progress(base + n, total))?;
        done += dl_size;
        if f.gz.is_some() {
            let tmp = with_ext(&dest, "unpacked");
            unpack(&part, &tmp, f.size, f.sha256)?;
            let _ = fs::remove_file(&part);
            fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        } else {
            fs::rename(&part, &dest).map_err(|e| e.to_string())?;
        }
    }
    progress(total, total);
    Ok(())
}

fn with_ext(p: &Path, ext: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".");
    s.push(ext);
    PathBuf::from(s)
}

fn fetch(url: &str, dest: &Path, size: u64, sha: &str, mut progress: impl FnMut(u64)) -> Result<(), String> {
    let mut last_err = String::new();
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_secs(2 * attempt));
        }
        match fetch_once(url, dest, size, sha, &mut progress) {
            Ok(()) => return Ok(()),
            Err(e) => last_err = e,
        }
    }
    Err(format!("download failed: {url}: {last_err}"))
}

fn fetch_once(url: &str, dest: &Path, size: u64, sha: &str, progress: &mut impl FnMut(u64)) -> Result<(), String> {
    let resp = ureq::get(url).call().map_err(|e| e.to_string())?;
    let mut body = resp.into_body();
    let mut reader = body.with_config().limit(size + 1).reader();
    let mut out = fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut n = 0u64;
    let mut last = 0u64;
    loop {
        let k = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if k == 0 {
            break;
        }
        n += k as u64;
        if n > size {
            return Err("file is bigger than expected".into());
        }
        h.update(&buf[..k]);
        out.write_all(&buf[..k]).map_err(|e| e.to_string())?;
        if n - last > 256 * 1024 {
            last = n;
            progress(n);
        }
    }
    out.flush().map_err(|e| e.to_string())?;
    if n != size {
        return Err(format!("got {n} bytes, expected {size}"));
    }
    if hex(&h.finalize()) != sha {
        return Err("checksum mismatch".into());
    }
    progress(n);
    Ok(())
}

fn unpack(gz: &Path, dest: &Path, size: u64, sha: &str) -> Result<(), String> {
    let inp = fs::File::open(gz).map_err(|e| e.to_string())?;
    let mut dec = flate2::read::GzDecoder::new(inp).take(size + 1);
    let mut out = fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut n = 0u64;
    loop {
        let k = dec.read(&mut buf).map_err(|e| e.to_string())?;
        if k == 0 {
            break;
        }
        n += k as u64;
        h.update(&buf[..k]);
        out.write_all(&buf[..k]).map_err(|e| e.to_string())?;
    }
    if n != size || hex(&h.finalize()) != sha {
        return Err("unpacked file does not match".into());
    }
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
