//! Hovir: live translated captions for calls.
//!
//! The main window holds the on/off switch, the settings (language, microphone, sound output, caption look) and the
//! transcript. The captions window is text only: what people say, in the user's language (Ukrainian or English);
//! speech in the other language is translated offline (Opus-MT). Speech recognition: tinyasr, live, on two sources
//! ("them": the computer's sound, "me": the microphone).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use hovir_core::{asr, audio, detect_lang, live, models, mt, online};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

/// Languages people may speak (recognition) and the user may read.
const SPOKEN: [&str; 2] = ["uk", "en"];

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
struct Settings {
    /// The user's language: captions are shown in it ("en" or "uk"); None until chosen at first start.
    lang: Option<String>,
    /// Microphone and sound output (cpal device ids); None: the system default.
    mic: Option<String>,
    output: Option<String>,
    /// Caption the microphone / the computer's sound.
    me: bool,
    them: bool,
    /// Captions window: background opacity (0..100), text size (px), phrases shown, the original under a
    /// translation, on top of other windows.
    opacity: u32,
    size: u32,
    lines: u32,
    original: bool,
    on_top: bool,
    /// Translate online (Google, much better; only the text is sent); offline when off or unavailable.
    online: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            lang: None,
            mic: None,
            output: None,
            me: true,
            them: true,
            opacity: 35,
            size: 26,
            lines: 2,
            original: false,
            on_top: true,
            online: true,
        }
    }
}

#[derive(Serialize, Clone)]
struct Phrase {
    id: u64,
    /// "them" (computer sound) or "me" (microphone)
    who: &'static str,
    /// language spoken
    lang: &'static str,
    text: String,
    /// language it is translated into; None: already in the user's language
    to: Option<String>,
    translation: Option<String>,
    /// unix ms
    at: u64,
    /// this speaker's sentence number: the live text and translation of the sentence carry the same one
    seq: u64,
}

#[derive(Serialize, Clone, Default)]
struct Status {
    /// downloading | loading | ready | error
    state: String,
    /// 0..1 while downloading
    progress: f32,
    message: String,
}

struct Job {
    id: u64,
    text: String,
    from: &'static str,
    to: String,
}

struct Run {
    stop: Arc<AtomicBool>,
    caps: Vec<audio::Capture>,
    threads: Vec<JoinHandle<()>>,
}

struct Inner {
    dir: PathBuf,
    settings_path: PathBuf,
    settings: Mutex<Settings>,
    phrases: Mutex<Vec<Phrase>>,
    next_id: AtomicU64,
    status: Mutex<Status>,
    run: Mutex<Option<Run>>,
    mt: Mutex<Option<Sender<Job>>>,
}

type Shared = Arc<Inner>;

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn set_status(app: &AppHandle, s: &Shared, state: &str, progress: f32, message: impl Into<String>) {
    let st = Status { state: state.into(), progress, message: message.into() };
    *s.status.lock().unwrap() = st.clone();
    let _ = app.emit("status", st);
}

/// Download the models if needed, then load them; ends in "ready" or "error".
fn prepare(app: AppHandle, s: Shared) {
    std::thread::spawn(move || {
        if !models::all_present(&s.dir) {
            let total_mb = models::missing_bytes(&s.dir) >> 20;
            set_status(&app, &s, "downloading", 0.0, format!("0 / {total_mb} MB"));
            let mut last = Instant::now();
            let res = models::download_all(&s.dir, |done, total| {
                if last.elapsed().as_millis() > 250 || done == total {
                    last = Instant::now();
                    let p = if total == 0 { 1.0 } else { done as f32 / total as f32 };
                    set_status(&app, &s, "downloading", p, format!("{} / {} MB", done >> 20, total >> 20));
                }
            });
            if let Err(e) = res {
                set_status(&app, &s, "error", 0.0, e);
                return;
            }
        }
        set_status(&app, &s, "loading", 1.0, "");
        if let Err(e) = asr::models(&s.dir) {
            set_status(&app, &s, "error", 0.0, format!("speech model: {e}"));
            return;
        }
        start_translator(&app, &s);
        set_status(&app, &s, "ready", 1.0, "");
        // developer test: turn captions on by itself
        if std::env::var_os("HOVIR_TEST_WAV").is_some() && start_capture(&app, &s).is_ok() {
            let _ = captions_window(&app, &s, true);
            let _ = app.emit("on", true);
        }
    });
}

/// The translation thread: loads the models, then translates finished phrases in order.
fn start_translator(app: &AppHandle, s: &Shared) {
    if s.mt.lock().unwrap().is_some() {
        return;
    }
    let (tx, rx) = channel::<Job>();
    *s.mt.lock().unwrap() = Some(tx);
    let (app, s) = (app.clone(), s.clone());
    std::thread::Builder::new()
        .name("translate".into())
        .spawn(move || {
            let threads = std::thread::available_parallelism().map(|n| (n.get() / 4).clamp(1, 4)).unwrap_or(2);
            let (mut tr, errors) = mt::Translator::load(&s.dir, threads);
            for e in errors {
                let _ = app.emit("notice", format!("Translation model failed to load: {e}"));
            }
            let mut told_offline: Option<Instant> = None;
            for job in rx {
                let online = s.settings.lock().unwrap().online;
                let out = match tr.translate_any(job.from, &job.to, &job.text, online) {
                    Ok((t, via)) => {
                        // online wanted but not working: say so now and then
                        if online && via == mt::Via::Offline && told_offline.is_none_or(|t| t.elapsed().as_secs() > 300) {
                            told_offline = Some(Instant::now());
                            let _ = app.emit("notice-key", "offlineFallback");
                        }
                        t
                    }
                    // no translation possible (offline-only build, or both ways failed): show the words as said
                    Err(_) => {
                        if told_offline.is_none_or(|t| t.elapsed().as_secs() > 300) {
                            told_offline = Some(Instant::now());
                            let _ = app.emit("notice-key", "noTranslation");
                        }
                        job.text.clone()
                    }
                };
                if let Some(p) = s.phrases.lock().unwrap().iter_mut().rev().find(|p| p.id == job.id) {
                    p.translation = Some(out.clone());
                }
                let _ = app.emit("translation", serde_json::json!({ "id": job.id, "translation": out }));
            }
        })
        .expect("thread");
}

fn save_settings(s: &Shared) {
    let json = serde_json::to_string_pretty(&*s.settings.lock().unwrap()).unwrap_or_default();
    if let Some(dir) = s.settings_path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&s.settings_path, json);
}

/// Recognition only knows uk and en here; the text check may still say ru: treat it as uk.
fn spoken(lang: &str) -> &'static str {
    if lang == "en" { "en" } else { "uk" }
}

/// Start listening with the current settings.
fn start_capture(app: &AppHandle, s: &Shared) -> Result<(), String> {
    let mut run = s.run.lock().unwrap();
    if run.is_some() {
        return Ok(());
    }
    if s.status.lock().unwrap().state != "ready" {
        return Err("not ready".into());
    }
    let cfg = s.settings.lock().unwrap().clone();
    let target = cfg.lang.clone().unwrap_or_else(|| "en".into());
    // developer test: HOVIR_TEST_WAV replaces the computer's sound by a file, without the microphone
    let test_wav = std::env::var_os("HOVIR_TEST_WAV");
    let me = cfg.me && test_wav.is_none();
    let them = cfg.them || test_wav.is_some();
    let m = asr::models(&s.dir)?;
    let stop = Arc::new(AtomicBool::new(false));
    let t0 = Instant::now();
    // ms (since t0) of the last moment the computer's sound was loud: the mic is muted around it, so others' voices
    // coming out of the speakers into the mic are not captioned twice
    let loud = Arc::new(AtomicU64::new(0));
    let guard = me && them;
    let mut caps = vec![];
    let mut threads = vec![];
    for (who, src, on, device) in [
        ("them", audio::Source::System, them, cfg.output.clone()),
        ("me", audio::Source::Mic, me, cfg.mic.clone()),
    ] {
        if !on {
            continue;
        }
        let (raw_tx, raw_rx) = channel::<Vec<f32>>();
        let (tx, rx) = channel::<Vec<f32>>();
        match test_wav.clone().filter(|_| src == audio::Source::System) {
            Some(wav) => {
                let pcm = hovir_core::read_wav(std::path::Path::new(&wav));
                let stop_w = stop.clone();
                std::thread::spawn(move || {
                    for c in pcm.chunks(1600) {
                        if stop_w.load(Ordering::SeqCst) || raw_tx.send(c.to_vec()).is_err() {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                });
            }
            None => {
                let app_e = app.clone();
                caps.push(audio::Capture::start(src, device, raw_tx, move |e| {
                    let _ = app_e.emit("notice", e);
                }));
            }
        }
        // forwarder: echo guard + level meter
        let (loud, app_l) = (loud.clone(), app.clone());
        threads.push(std::thread::spawn(move || {
            let mut last_level = Instant::now();
            let mut peak = 0f32;
            for mut c in raw_rx {
                let rms = (c.iter().map(|x| x * x).sum::<f32>() / c.len().max(1) as f32).sqrt();
                let now = t0.elapsed().as_millis() as u64;
                if src == audio::Source::System && rms > 0.008 {
                    loud.store(now, Ordering::Relaxed);
                }
                if src == audio::Source::Mic && guard && now.saturating_sub(loud.load(Ordering::Relaxed)) < 600 {
                    c.iter_mut().for_each(|x| *x = 0.0);
                }
                peak = peak.max(rms);
                if last_level.elapsed().as_millis() > 150 {
                    let _ = app_l.emit("level", serde_json::json!({ "who": who, "level": (peak * 8.0).min(1.0) }));
                    peak = 0.0;
                    last_level = Instant::now();
                }
                if tx.send(c).is_err() {
                    break;
                }
            }
            let _ = app_l.emit("level", serde_json::json!({ "who": who, "level": 0.0 }));
        }));
        let (app_r, s_r, stop_r, target) = (app.clone(), s.clone(), stop.clone(), target.clone());
        threads.push(
            std::thread::Builder::new()
                .name(format!("asr-{who}"))
                .spawn(move || {
                    // the sentence being spoken, translated again as it grows (grey in the captions)
                    let mut seq = 0u64;
                    let mut gate = live::Gate::new();
                    let app_l = app_r.clone();
                    let live = live::Live::start(online::translate, move |seq, translation| {
                        let _ = app_l.emit("live", serde_json::json!({ "who": who, "seq": seq, "translation": translation }));
                    });
                    asr::run(m, rx, &SPOKEN, &target, 4, || !stop_r.load(Ordering::SeqCst), |o| match o {
                        asr::Out::Partial(text) => {
                            let lang = spoken(detect_lang(&text, &target));
                            let _ = app_r
                                .emit("partial", serde_json::json!({ "who": who, "text": text, "lang": lang, "seq": seq }));
                            let online = s_r.settings.lock().unwrap().online;
                            if online && lang != target && gate.due(&text, Instant::now()) {
                                live.submit(seq, lang, &target, text);
                            }
                        }
                        asr::Out::Phrase { text, lang } => {
                            live.finish(seq);
                            gate.reset();
                            let lang = spoken(lang);
                            let id = s_r.next_id.fetch_add(1, Ordering::SeqCst);
                            let to = (lang != target).then(|| target.clone());
                            let at = now_ms();
                            let p = Phrase { id, who, lang, text: text.clone(), to: to.clone(), translation: None, at, seq };
                            seq += 1;
                            s_r.phrases.lock().unwrap().push(p.clone());
                            let _ = app_r.emit("phrase", p);
                            if let (Some(to), Some(tx)) = (to, s_r.mt.lock().unwrap().as_ref()) {
                                let _ = tx.send(Job { id, text, from: lang, to });
                            }
                        }
                    });
                })
                .expect("thread"),
        );
    }
    *run = Some(Run { stop, caps, threads });
    Ok(())
}

fn stop_capture(s: &Shared) {
    let Some(run) = s.run.lock().unwrap().take() else { return };
    run.stop.store(true, Ordering::SeqCst);
    for c in run.caps {
        c.stop();
    }
    // the recognizers finish their last words on their own
    std::thread::spawn(move || {
        for t in run.threads {
            let _ = t.join();
        }
    });
}

/// The text-only captions window: made on first use, then shown / hidden.
fn captions_window(app: &AppHandle, s: &Shared, show: bool) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("captions") {
        return if show { w.show().map_err(|e| e.to_string()) } else { w.hide().map_err(|e| e.to_string()) };
    }
    if !show {
        return Ok(());
    }
    let on_top = s.settings.lock().unwrap().on_top;
    let (w, h) = (760.0, 170.0);
    let mut b = WebviewWindowBuilder::new(app, "captions", WebviewUrl::App("captions.html".into()))
        .title("Hovir captions")
        .inner_size(w, h)
        .min_inner_size(240.0, 60.0)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(on_top)
        // on every desktop, also over a full-screen Zoom: on macOS a full-screen app is a separate desktop, and a
        // window that belongs to the normal one vanishes from over it once moved
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .resizable(true);
    // bottom middle of the main screen, like subtitles
    if let Ok(Some(mon)) = app.primary_monitor() {
        let sc = mon.scale_factor();
        let size = mon.size().to_logical::<f64>(sc);
        let pos = mon.position().to_logical::<f64>(sc);
        b = b.position(pos.x + (size.width - w) / 2.0, pos.y + size.height - h - 90.0);
    }
    b.build().map(|_| ()).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct AppState {
    status: Status,
    on: bool,
    settings: Settings,
    phrases: Vec<Phrase>,
}

#[tauri::command]
fn get_state(s: State<Shared>) -> AppState {
    AppState {
        status: s.status.lock().unwrap().clone(),
        on: s.run.lock().unwrap().is_some(),
        settings: s.settings.lock().unwrap().clone(),
        phrases: s.phrases.lock().unwrap().clone(),
    }
}

#[tauri::command]
fn retry_download(app: AppHandle, s: State<Shared>) {
    if s.status.lock().unwrap().state == "error" {
        prepare(app, s.inner().clone());
    }
}

/// Captions on or off: listening and the captions window together. Async: a window made from a synchronous
/// command deadlocks on Windows.
#[tauri::command]
async fn set_on(app: AppHandle, s: State<'_, Shared>, on: bool) -> Result<bool, String> {
    let s: Shared = s.inner().clone();
    if on {
        start_capture(&app, &s)?;
        captions_window(&app, &s, true)?;
    } else {
        stop_capture(&s);
        captions_window(&app, &s, false)?;
    }
    let _ = app.emit("on", on);
    Ok(on)
}

#[tauri::command]
async fn set_settings(app: AppHandle, s: State<'_, Shared>, settings: Settings) -> Result<(), String> {
    let s: Shared = s.inner().clone();
    let old = std::mem::replace(&mut *s.settings.lock().unwrap(), settings.clone());
    save_settings(&s);
    let _ = app.emit("settings", settings.clone());
    if let Some(w) = app.get_webview_window("captions") {
        let _ = w.set_always_on_top(settings.on_top);
    }
    // what is heard or the language changed while on: listen again with the new settings
    let listen_changed = (&old.lang, &old.mic, &old.output, old.me, old.them)
        != (&settings.lang, &settings.mic, &settings.output, settings.me, settings.them);
    if listen_changed && s.run.lock().unwrap().is_some() {
        stop_capture(&s);
        start_capture(&app, &s)?;
    }
    Ok(())
}

#[derive(Serialize)]
struct Device {
    id: String,
    name: String,
}

#[tauri::command]
async fn devices() -> serde_json::Value {
    let list = |src| audio::devices(src).into_iter().map(|(id, name)| Device { id, name }).collect::<Vec<_>>();
    serde_json::json!({ "inputs": list(audio::Source::Mic), "outputs": list(audio::Source::System) })
}

#[tauri::command]
fn clear(app: AppHandle, s: State<Shared>) {
    s.phrases.lock().unwrap().clear();
    let _ = app.emit("cleared", ());
}

/// Write the transcript (made by the page) to the file the user picked, and show it in the file manager.
#[tauri::command]
fn write_file(path: String, text: String) -> Result<(), String> {
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    let _ = tauri_plugin_opener::reveal_item_in_dir(&path);
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?.join("models");
            let settings_path = app.path().app_config_dir()?.join("settings.json");
            let settings: Settings = std::fs::read(&settings_path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            let s: Shared = Arc::new(Inner {
                dir,
                settings_path,
                settings: Mutex::new(settings),
                phrases: Mutex::new(vec![]),
                next_id: AtomicU64::new(1),
                status: Mutex::new(Status { state: "loading".into(), progress: 0.0, message: String::new() }),
                run: Mutex::new(None),
                mt: Mutex::new(None),
            });
            app.manage(s.clone());
            prepare(app.handle().clone(), s);
            Ok(())
        })
        // closing the main window quits the app (the captions window goes with it)
        .on_window_event(|w, e| {
            if w.label() == "main" && matches!(e, tauri::WindowEvent::CloseRequested { .. }) {
                w.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state, retry_download, set_on, set_settings, devices, clear, write_file
        ])
        .run(tauri::generate_context!())
        .expect("error while running Hovir");
}
