//! Audio capture with cpal: the microphone ("me") and the computer's sound output ("them": WASAPI loopback on
//! Windows, a Core Audio process tap on macOS 14.6+; cpal does both when an output device is opened for input).
//!
//! Each capture runs on its own thread (a cpal stream is not `Send` everywhere), follows the system's default
//! device when it changes (headphones plugged in), and sends 16 kHz mono chunks.

use crate::resample::Resampler;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Mic,
    System,
}

pub struct Capture {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Capture {
    /// Start capturing `src` from the device with id `device` (as [`devices`] lists them; None or not found: the
    /// system default, followed when it changes); chunks of 16 kHz mono go to `tx`; problems (no device,
    /// permission) to `on_error`.
    pub fn start(
        src: Source,
        device: Option<String>,
        tx: Sender<Vec<f32>>,
        on_error: impl Fn(String) + Send + 'static,
    ) -> Capture {
        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        let thread = std::thread::Builder::new()
            .name(format!("capture-{src:?}"))
            .spawn(move || run(src, device, tx, s, on_error))
            .expect("thread");
        Capture { stop, thread: Some(thread) }
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn default_device(host: &cpal::Host, src: Source) -> Option<cpal::Device> {
    match src {
        Source::Mic => host.default_input_device(),
        Source::System => host.default_output_device(),
    }
}

fn device_key(d: &cpal::Device) -> String {
    d.id().map(|i| i.to_string()).unwrap_or_default()
}

/// The devices `src` can record from (microphones; for the computer's sound, the outputs): (id, name).
pub fn devices(src: Source) -> Vec<(String, String)> {
    let host = cpal::default_host();
    let list = match src {
        Source::Mic => host.input_devices(),
        Source::System => host.output_devices(),
    };
    let Ok(list) = list else { return vec![] };
    list.filter_map(|d| {
        let id = d.id().ok()?.to_string();
        let name = d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| id.clone());
        Some((id, name))
    })
    .collect()
}

/// The chosen device if it is there, else the default (and whether it is the default).
fn pick(host: &cpal::Host, src: Source, want: &Option<String>) -> Option<(cpal::Device, bool)> {
    if let Some(w) = want {
        if let Ok(id) = w.parse::<cpal::DeviceId>() {
            if let Some(d) = host.device_by_id(&id) {
                return Some((d, false));
            }
        }
    }
    default_device(host, src).map(|d| (d, true))
}

fn run(src: Source, want: Option<String>, tx: Sender<Vec<f32>>, stop: Arc<AtomicBool>, on_error: impl Fn(String)) {
    let host = cpal::default_host();
    let mut reported = String::new();
    let report = |msg: String, reported: &mut String| {
        if *reported != msg {
            on_error(msg.clone());
            *reported = msg;
        }
    };
    while !stop.load(Ordering::SeqCst) {
        let Some((dev, is_default)) = pick(&host, src, &want) else {
            report(format!("{}: no device found", label(src)), &mut reported);
            sleep_unless(&stop, 2000);
            continue;
        };
        let key = device_key(&dev);
        let failed = Arc::new(AtomicBool::new(false));
        let stream = match open(&dev, src, tx.clone(), failed.clone()) {
            Ok(s) => s,
            Err(e) => {
                report(format!("{}: {e}", label(src)), &mut reported);
                sleep_unless(&stop, 3000);
                continue;
            }
        };
        if let Err(e) = stream.play() {
            report(format!("{}: {e}", label(src)), &mut reported);
            sleep_unless(&stop, 3000);
            continue;
        }
        reported.clear();
        // keep it running until stopped, the stream fails, or the default device changes
        loop {
            sleep_unless(&stop, 1000);
            if stop.load(Ordering::SeqCst) || failed.load(Ordering::SeqCst) {
                break;
            }
            if is_default && default_device(&host, src).map(|d| device_key(&d)) != Some(key.clone()) {
                break;
            }
        }
        drop(stream);
    }
}

fn label(src: Source) -> &'static str {
    match src {
        Source::Mic => "Microphone",
        Source::System => "Computer sound",
    }
}

fn sleep_unless(stop: &AtomicBool, ms: u64) {
    for _ in 0..ms / 50 {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn open(dev: &cpal::Device, src: Source, tx: Sender<Vec<f32>>, failed: Arc<AtomicBool>) -> Result<cpal::Stream, String> {
    let sup = match src {
        Source::Mic => dev.default_input_config(),
        Source::System => dev.default_output_config(),
    }
    .map_err(|e| e.to_string())?;
    let fmt = sup.sample_format();
    if std::env::var_os("HOVIR_DEBUG").is_some() {
        eprintln!("[audio] {src:?}: {fmt:?} {:?}", sup);
    }
    let cfg: cpal::StreamConfig = sup.config();
    let rs = Arc::new(Mutex::new(Resampler::new(cfg.sample_rate, cfg.channels)));
    let err_cb = move |e: cpal::Error| {
        // glitches are harmless (loopback reports them around silence); anything else (device gone, default device
        // changed: maybe another sample rate) rebuilds the stream
        if matches!(e.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) {
            return;
        }
        eprintln!("audio stream error: {e}");
        failed.store(true, Ordering::SeqCst);
    };
    macro_rules! build {
        ($t:ty, $conv:expr) => {{
            let rs = rs.clone();
            let tx = tx.clone();
            dev.build_input_stream(
                cfg.clone(),
                move |data: &[$t], _: &cpal::InputCallbackInfo| {
                    let f: Vec<f32> = data.iter().map($conv).collect();
                    if std::env::var_os("HOVIR_DEBUG").is_some() {
                        let pk = f.iter().fold(0f32, |p, x| p.max(x.abs()));
                        eprintln!("[raw] {} samples, peak {pk:.4}", f.len());
                    }
                    let out = rs.lock().unwrap().push(&f);
                    if !out.is_empty() {
                        let _ = tx.send(out);
                    }
                },
                err_cb,
                None,
            )
        }};
    }
    let stream = match fmt {
        cpal::SampleFormat::F32 => build!(f32, |&x| x),
        cpal::SampleFormat::I16 => build!(i16, |&x| x as f32 / 32768.0),
        cpal::SampleFormat::I32 => build!(i32, |&x| x as f32 / 2147483648.0),
        cpal::SampleFormat::U16 => build!(u16, |&x| (x as f32 - 32768.0) / 32768.0),
        cpal::SampleFormat::F64 => build!(f64, |&x| x as f32),
        other => return Err(format!("unsupported sample format {other:?}")),
    };
    stream.map_err(|e| e.to_string())
}
