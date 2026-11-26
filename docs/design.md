# Hovir – live translated captions for Zoom (design)

Date: 2026-11-26. Working name "Hovir" (Говір), easy to rename.

## Why

People on Zoom calls who speak Ukrainian, English and Russian need to follow each other.
Users are non-technical, on Windows and Mac, using the Zoom app or Zoom in a browser.
Everyone both listens and speaks.

## What it does

- A small always-on-top window that floats over Zoom and shows the last few phrases:
  the original (small) and its translation (large), labelled "Them" or "Me".
- A "Transcript" window with the full original, the full translation, or both
  interleaved (one column), so a person who drifted off can catch up. Save to a text file.
- Translation directions: Ukrainian → English, English → Ukrainian, Russian → Ukrainian.

## Approaches considered

1. Web page (Chrome) – no install, but on Mac Chrome can't hear the Zoom app. Rejected:
   Mac + Zoom app is a must.
2. **Desktop app for Windows and Mac – chosen.** Hears system sound natively, works with
   any Zoom (app or browser), floats over Zoom.
3. Web page first, app later – builds twice. Rejected.

## How it works

- Shell: Tauri 2 (Rust + the system's web view). Small installers (~10 MB).
- Speech: tinyasr engine from Dictator (`engine/tinyasr`, GPL-3.0), pack `en-ru-uk`
  (33 MB), its live `Session` API (partial text while speaking, final text per sentence,
  picks the language among en/ru/uk itself).
- Audio: `cpal`. Two sources:
  - "Them": system sound (WASAPI loopback on Windows; Core Audio process tap on Mac,
    macOS 14.6+).
  - "Me": the default microphone. When the system sound is loud (others speaking through
    speakers), the mic is muted for a moment so their words aren't captioned twice.
- Translation: offline Opus-MT models (Helsinki-NLP, CC BY 4.0), ONNX int8 files from
  Xenova on Hugging Face, run with onnxruntime (`ort` crate), greedy decoding, own Unigram
  tokenizer. Free, unlimited, private, no keys. ~320 MB for the three pairs.
- Models download on first start (≈360 MB in total) with a progress bar; every file is
  checked against its SHA-256.

## Not doing (now)

- Apple signing ($99/yr) – app is ad-hoc signed; Mac users click "Open Anyway" once.
- Online translators (DeepL/Google). Possible later as a quality option.
- Sending captions to other people / into Zoom itself. Each person runs their own copy.
- Speaker names (only Me / Them).

## Risks

- Mac can't be tested on this Windows PC; the Mac build is made by GitHub Actions.
- Opus-MT quality is decent, not DeepL-level.
- CPU: two live recognizers + translation. Tested on this PC; slower laptops may lag.
