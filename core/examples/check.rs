//! Command-line checks of the core, without the app:
//!   check download <models-dir>
//!   check mt <models-dir>                      translate sample sentences, with timings
//!   check wav <models-dir> <16k-mono-pcm16.wav> recognize a file as if it were live, with timings
//!   check live <models-dir> mic|system <secs>  recognize live audio and print phrases

use hovir_core::{asr, audio, models, mt, target_of};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = PathBuf::from(a.get(2).expect("models dir"));
    match a[1].as_str() {
        "download" => {
            let t = Instant::now();
            let mut last = 0;
            models::download_all(&dir, |d, tot| {
                let pct = if tot == 0 { 100 } else { d * 100 / tot };
                if pct >= last + 10 || d == tot {
                    last = pct;
                    println!("{pct}%  {} / {} MB", d >> 20, tot >> 20);
                }
            })
            .unwrap();
            println!("done in {:.0} s; all present: {}", t.elapsed().as_secs_f32(), models::all_present(&dir));
        }
        "mt" => {
            for (pair, text) in [
                ("uk-en", "Доброго дня всім, дякую що прийшли на сьогоднішню зустріч."),
                ("uk-en", "Нам потрібно обговорити бюджет на наступний квартал і хто відповідає за звіт."),
                ("en-uk", "Thanks everyone for joining, let's start with the project update."),
                ("en-uk", "Could you share your screen so we can see the numbers?"),
                ("ru-uk", "Я не уверен, что мы успеем закончить это до пятницы."),
                ("ru-uk", "Давайте созвонимся завтра утром и всё обсудим."),
            ] {
                let t = Instant::now();
                let mut p = mt::Pair::load(&dir.join("mt").join(pair), 2).unwrap();
                let load = t.elapsed();
                let t = Instant::now();
                let out = p.translate(text).unwrap();
                println!("[{pair}] load {:?}, translate {:?}\n  {text}\n  → {out}", load, t.elapsed());
            }
        }
        "mtfile" => {
            // check mtfile <dir> <pair> <file>: every line, flagged when the output is in the wrong language
            let (mut tr, errs) = mt::Translator::load(&dir, 2);
            assert!(errs.is_empty(), "{errs:?}");
            let (from, want) = a[3].split_once('-').map(|(f, t)| (f.to_string(), t.to_string())).unwrap();
            let (mut bad, mut n) = (0, 0);
            for line in std::fs::read_to_string(&a[4]).unwrap().lines().filter(|l| !l.trim().is_empty()) {
                let online = std::env::var_os("ONLINE").is_some();
                let t = Instant::now();
                let (out, via) = tr.translate_any(&from, &want, line, online).unwrap();
                let ms = t.elapsed().as_millis();
                let out = format!("{out}   [{via:?} {ms} ms]");
                let got = hovir_core::detect_lang(&out, &want);
                n += 1;
                if got != want {
                    bad += 1;
                }
                println!("{} {line}
   → {out}", if got == want { "  " } else { "!!" });
            }
            println!("wrong language: {bad} of {n}");
        }
        "wav" => {
            let m = asr::models(&dir).unwrap();
            let pcm = hovir_core::read_wav(Path::new(&a[3]));
            let (tx, rx) = std::sync::mpsc::channel();
            let realtime = std::env::var_os("REALTIME").is_some();
            let feed = pcm.clone();
            std::thread::spawn(move || {
                for c in feed.chunks(1600) {
                    tx.send(c.to_vec()).unwrap();
                    if realtime {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
            });
            let t = Instant::now();
            asr::run(m, rx, &["uk", "en", "ru"], "uk", 4, || true, |o| {
                if let asr::Out::Phrase { text, lang } = o {
                    println!("[{:5.1}s] {lang}: {text}", t.elapsed().as_secs_f32());
                }
            });
            let secs = pcm.len() as f32 / 16000.0;
            println!("audio {secs:.1} s, processed in {:.1} s", t.elapsed().as_secs_f32());
        }
        "live" => {
            let m = asr::models(&dir).unwrap();
            let src = if a[3] == "mic" { audio::Source::Mic } else { audio::Source::System };
            let secs: u64 = a[4].parse().unwrap();
            let (tx0, rx0) = std::sync::mpsc::channel::<Vec<f32>>();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let (mut n, mut peak) = (0usize, 0f32);
                for c in rx0 {
                    n += c.len();
                    peak = c.iter().fold(peak, |p, x| p.max(x.abs()));
                    if n >= 16000 {
                        eprintln!("[level] 1 s of audio, peak {peak:.3}");
                        n = 0;
                        peak = 0.0;
                    }
                    if tx.send(c).is_err() {
                        break;
                    }
                }
            });
            let cap = audio::Capture::start(src, None, tx0, |e| eprintln!("capture: {e}"));
            let t = Instant::now();
            let mut pairs = std::collections::HashMap::new();
            asr::run(m, rx, &["uk", "en", "ru"], "uk", 4, || t.elapsed().as_secs() < secs, |o| match o {
                asr::Out::Phrase { text, lang } => {
                    let tr = target_of(lang).map(|tg| {
                        let key = format!("{lang}-{tg}");
                        let p = pairs.entry(key.clone()).or_insert_with(|| mt::Pair::load(&dir.join("mt").join(&key), 2).unwrap());
                        p.translate(&text).unwrap()
                    });
                    println!("[{:5.1}s] {lang}: {text}\n         → {}", t.elapsed().as_secs_f32(), tr.unwrap_or_default());
                }
                asr::Out::Partial(p) if !p.is_empty() => eprint!("\r… {}", p.chars().rev().take(70).collect::<Vec<_>>().into_iter().rev().collect::<String>()),
                _ => {}
            });
            cap.stop();
        }
        "devices" => {
            use cpal::traits::{DeviceTrait, HostTrait};
            let h = cpal::default_host();
            let show = |d: &cpal::Device| d.description().map(|x| format!("{x:?}")).unwrap_or_default();
            println!("default out: {:?}", h.default_output_device().map(|d| show(&d)));
            println!("default in:  {:?}", h.default_input_device().map(|d| show(&d)));
            for d in h.output_devices().unwrap() {
                println!("out: {} {:?}", show(&d), d.default_output_config().map(|c| (c.sample_rate(), c.channels(), c.sample_format())));
            }
        }
        _ => eprintln!("unknown command"),
    }
}
