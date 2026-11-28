# Live translation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** While a sentence is being spoken in the other language, show its translation so far in grey (it may change); when the sentence ends, show the final translation in white.

**Architecture:** The recognizer already emits the sentence so far as `Out::Partial`. A small "gate" in core decides when that text has grown enough to translate again; a per-speaker "live" worker in core keeps only the newest request, sends it to Google, and drops answers for sentences that already ended. The app forwards the answer to the captions window as a `live` event; the window draws it grey under the finished lines.

**Tech Stack:** Rust (core crate, Tauri 2 app), plain JS/CSS (`ui/`).

**Spec:** `docs/superpowers/specs/2026-11-28-live-translation-design.md`

## Global Constraints

- Send the sentence so far when it has grown by 3 words or 1.5 s have passed since the last send (or since the sentence started), whichever first, and only if the text changed.
- At most one request in flight per speaker; a newer text replaces a waiting one.
- Live translation only when Settings "Online translation" is on; offline: whole sentences as today.
- A live answer must never appear after its sentence has finished (no grey text from an old sentence).
- Finished-sentence translation (the existing `Job` path) is unchanged and is never delayed by live requests (separate thread).
- Grey text keeps the same black outline as white text.
- Transcript, recognition, settings: unchanged.

## Review Focus

- Google fails or is blocked mid-call: live worker backs off 30 s and the captions simply show white sentences as before (Task 1 test `backs_off_after_error`).
- A slow Google answer arrives after the sentence ended: dropped (Task 1 test `answer_after_finish_is_dropped`; Task 3 UI check by `seq`).
- Speaker switches language mid-sentence (partial lang becomes the user's language): grey original shown, no live request (Task 2 condition `lang != target`).
- Online setting turned off during a sentence: no further live requests (Task 2 reads settings on each partial).
- Very long sentence with large text: newest words stay visible at the bottom (Task 3 visual check at size 56).

---

### Task 1: Live gate and worker in core

**Files:**
- Create: `core/src/live.rs`
- Modify: `core/src/lib.rs` (add `pub mod live;`)

**Interfaces:**
- Produces:
  - `pub struct Gate` with `Gate::new() -> Gate`, `fn due(&mut self, text: &str, now: Instant) -> bool` (true means "send now" and records the send), `fn reset(&mut self)` (sentence ended).
  - `pub struct Live` with
    `Live::start(translate: impl Fn(&str, &str, &str) -> Result<String, String> + Send + 'static, on_result: impl Fn(u64, String) + Send + 'static) -> Live` (args of `translate`: from, to, text; `on_result(seq, translation)`),
    `fn submit(&self, seq: u64, from: &'static str, to: &str, text: String)`,
    `fn finish(&self, seq: u64)` (sentence `seq` is over: drop its waiting job and any answer still coming),
    and `Drop` that stops the thread.

- [ ] **Step 1: Write the failing tests** in `core/src/live.rs` `mod tests`:
  - `gate_waits_for_three_words`: `due("a b", t0)` false; `due("a b c", t0+100ms)` true; `due("a b c", t0+2s)` false (unchanged); `due("a b c d", t0+300ms)` false; `due("a b c d e f", t0+400ms)` true.
  - `gate_sends_after_1500ms`: `due("a", t0)` false; `due("a b", t0+1500ms)` true.
  - `gate_reset_starts_over`: after a send, `reset()`, then `due("x y", t)` false and `due("x y z", t)` true.
  - `newest_text_wins`: translate fn sleeps 200 ms and records its inputs; submit seq 0 texts "one", "one two", "one two three" back to back; after 1 s the recorded inputs are `["one", "one two three"]` and the last `on_result` is `(0, "T:one two three")`.
  - `answer_after_finish_is_dropped`: translate sleeps 200 ms; `submit(0, …"hello")`, then `finish(0)` at once; after 500 ms no `on_result` was called.
  - `backs_off_after_error`: translate returns `Err` and counts calls; submit, wait 100 ms, submit again with new text, wait 100 ms: calls == 1.
- [ ] **Step 2: Run** `cargo test -p hovir-core --lib live` → FAIL (module missing).
- [ ] **Step 3: Implement.** Gate: remembers word count at last send, time of last send (or of first non-empty text). Live: one thread, a `Mutex<State>` + `Condvar`; `State { job: Option<(seq, from, to, text)>, done_below: u64 /* seqs < this are finished */, pause_until: Option<Instant>, stop: bool }`. Worker takes the job, calls `translate` outside the lock, then emits only if `seq >= done_below`. On `Err`: set `pause_until = now + 30 s`; `submit` ignores jobs while paused. `finish(seq)`: `done_below = seq + 1`, clear a waiting job of that seq.
- [ ] **Step 4: Run** `cargo test -p hovir-core --lib` → all pass (old tests too); `cargo test -p hovir-core --lib --no-default-features` → pass.
- [ ] **Step 5: Commit** `core: live translation gate and worker`.

### Task 2: Wire live translation into the app

**Files:**
- Modify: `src-tauri/src/main.rs` (`Phrase` struct, the `asr-{who}` thread in `start_capture`, ~lines 63–76 and 295–320)

**Interfaces:**
- Consumes: `hovir_core::live::{Gate, Live}` from Task 1; `hovir_core::online::translate(from, to, text) -> Result<String, String>` (make it `pub` if it isn't).
- Produces (events to the UI):
  - `partial` payload gains `seq: u64`: `{who, text, lang, seq}`.
  - new `live` event: `{who, seq, translation}`.
  - `Phrase` gains `seq: u64` (this speaker's sentence number; the partials/live of that sentence carry the same seq). Serialized, so it also reaches `get_state`.

- [ ] **Step 1: Implement.** In the asr thread: `let mut seq = 0u64; let mut gate = Gate::new(); let live = Live::start(online::translate, move |seq, tr| emit "live" {who, seq, translation: tr});`.
  - On `Out::Partial(text)`: emit `partial` with `seq`. If `!text.is_empty() && lang != target && settings.online && gate.due(&text, Instant::now())` → `live.submit(seq, lang, &target, text)`.
  - On `Out::Phrase`: `live.finish(seq); gate.reset();` build `Phrase { seq, .. }` as now; then `seq += 1`.
  - Note: `asr::run` emits `Partial("")` right after a phrase; with the order above it carries the new seq, which is fine.
- [ ] **Step 2: Build** `cargo build -p hovir` (and `--no-default-features`) → no errors or warnings.
- [ ] **Step 3: Commit** `app: send the unfinished sentence for live translation`.

### Task 3: Captions window shows grey live text

**Files:**
- Modify: `ui/captions.js`, `ui/style.css` (captions section, ~lines 146–173)

**Interfaces:**
- Consumes: events from Task 2 (`partial.seq`, `live {who, seq, translation}`, `phrase.seq`).

- [ ] **Step 1: Implement.**
  - State: `live = { them: null, me: null }` (`{seq, translation}`); `finished = { them: -1, me: -1 }` (highest finished seq).
  - `live` event: keep it only if `seq > finished[who]`.
  - `phrase` event: `finished[who] = p.seq`; if `p.to` and `live[who]?.seq === p.seq`, set `p.preview = live[who].translation`; clear `live[who]` and `partial[who]`.
  - Render, finished lines: translation → white; no translation yet → `p.preview` grey, else "…" as now.
  - Render, unfinished (per speaker, after the finished lines): partial in the user's language → grey original; otherwise `live[who]` whose `seq === partial[who].seq` → grey translation; nothing otherwise.
  - CSS: one class `.cap-text.live` for grey: `color: #b4bac2; font-weight: 500;` (keeps the text-shadow); replace the old `.cap.live` rule. `.caption-lines { flex-shrink: 0; }` so overflow leaves at the top.
- [ ] **Step 2: Verify in the app** (Task 4 covers the run).
- [ ] **Step 3: Commit** `captions: grey live translation`.

### Task 4: End-to-end check, and the drag bug

**Files:**
- Possibly modify: `ui/captions.js`, `src-tauri/src/main.rs` (`captions_window`), depending on the drag-bug cause.

- [ ] **Step 1: Test audio.** Make a ~25 s English WAV of one long run-on sentence (no full stops) with Windows speech synthesis (`System.Speech`, 16 kHz mono) in the scratchpad.
- [ ] **Step 2: Run** the dev app with `HOVIR_TEST_WAV=<wav>` and app language set to Ukrainian; take screenshots every ~2 s. Expected: grey Ukrainian text appears within ~3 s of speech start and grows; after the sentence ends it turns white; no stale grey text afterwards. Then a screenshot with text size 56: the newest words are visible at the bottom.
- [ ] **Step 3: Drag bug** — use superpowers:systematic-debugging. Ask Taras on which computer it happens and whether the captions come back after letting go; reproduce on Windows by dragging the captions window (SendInput mouse drag from PowerShell) and screenshot during/after. Fix the root cause; re-run the drag check.
- [ ] **Step 4: Commit** fixes; push `main`; tag `v0.1.3` after Taras tries the build (README needs no change unless behaviour text mentions waiting for the sentence end — check `README.md` "Use" section).
