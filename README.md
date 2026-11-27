<p align="center"><img src="src-tauri/icons/128x128.png" width="96" alt=""></p>

# Hovir – live translated captions for calls

Hovir shows what people say in a Zoom call (or any call, video or stream) as captions in **your
language**. Ukrainian speech is translated into English, English speech into Ukrainian. The text floats
over the call in a see-through window you can move and resize. The whole conversation also collects in
a transcript, so if you drift off you can catch up, copy it or save it.

**[⬇ Download for Windows and Mac](../../releases/latest)** · [Українською ↓](#українською)

- **Your language:** you choose English or Ukrainian. Speech in your language is shown as it was said,
  and speech in the other language is translated into yours.
- **Hears both sides:** what others say (the computer's sound) and what you say (your microphone).
- **Works with any call app:** Zoom, Google Meet, Teams, Telegram, a YouTube video, as long as the sound
  plays on your computer.
- **Free:** no account, no subscription.
- **Speech recognition runs on your computer.** Audio never leaves it.

## Install

### Windows 10 / 11

1. Download `Hovir_…_x64-setup.exe` from the [latest release](../../releases/latest).
2. Open it. Windows may say **"Windows protected your PC"**: click **More info → Run anyway**.
   The app isn't signed with a paid certificate, which is the only reason for this warning.
3. On first start, Hovir downloads its speech and translation models (about 350 MB, once).

### Mac (macOS 14.2 or newer; 14.6 or newer recommended)

1. Check your Mac: Apple menu → **About This Mac** → "Chip".
   - **Apple M1/M2/M3/M4** → `Hovir_…_aarch64.dmg`
   - **Intel** → `Hovir_…_x64.dmg` (translates online only: with no internet it shows the original words)
2. Open the `.dmg` and drag **Hovir** into **Applications**.
3. Open Hovir. The first time, macOS says it can't verify the app. Click **Done**.
4. Go to **System Settings → Privacy & Security**, scroll down, click **Open Anyway** next to "Hovir"
   and enter your password. You only do this once. (The app isn't signed with a paid Apple certificate.)
5. When Hovir asks for the **Microphone** and for recording **System Audio**, click **Allow**. Without
   these it can't hear the call.
6. If others' words never appear on macOS 14.2–14.5, update macOS (Apple menu → **System Settings →
   General → Software Update**): hearing the computer's sound is most reliable on 14.6 or newer.

## Use

1. Choose your language on first start.
2. Join the call and turn on **Captions** with the switch at the top. The captions window appears at the
   bottom of the screen.
3. Drag the captions to move them, and drag an edge to resize. Transparency, text size, how many phrases to
   show and whether to show the original are all under **Settings**.
4. The **Transcript** tab has everything said so far: original, translation or both. **Copy all**
   pastes anywhere. **Save as file…** writes `.txt` or `.md` (good for Notion, Obsidian, Docs).

**Sound settings.** "Call sound comes out of" is the speakers or headphones the call plays on. "Your
microphone" is the mic you talk into. "System default" follows whatever Windows or macOS uses.

**Tips**

- **Turn the volume down, don't mute.** A muted computer gives Hovir silence.
- **Headphones work best.** With speakers, others' voices also reach your microphone. Hovir then ignores
  your mic while others talk, so your words may be missed if you talk over them.
- If your own words never appear, check that your microphone works in the system's sound settings. Many
  laptops have a mic-off key.

## Translation and privacy

- **Speech recognition** always runs on your computer
  ([tinyasr](https://github.com/dkaraush/tinyasr), from [Dictator](https://github.com/kcharukovskyi/dictator)).
- **Translation** is online by default: the **text** of each caption, never audio, goes to Google
  Translate's free web service. That's much better than offline on names and long sentences, and takes
  about 0.5–1.5 s per sentence.
- **Offline mode:** untick "Online translation" in Settings and nothing leaves the computer. The built-in
  translator ([OPUS-MT](https://github.com/Helsinki-NLP/Opus-MT)) is fast but weaker on long sentences.
  Hovir also falls back to it by itself when there's no internet.
- The internet is otherwise used only once, to download the models (from GitHub and Hugging Face).
- Transcripts stay in memory until you close the app, unless you save them.

**Limits:** Ukrainian and English only. Each sentence is translated on its own, so a pronoun that refers
to an earlier sentence can come out with the wrong gender. Speakers are labelled only as "Me" or
"Others".

---

## Українською

Hovir показує, що кажуть люди в дзвінку Zoom (або будь-якому іншому), як субтитри **вашою мовою**:
українське мовлення перекладається англійською, англійське – українською. Текст висить поверх дзвінка в
прозорому вікні, яке можна пересувати й змінювати. Усе сказане збирається в стенограму, щоб наздогнати,
скопіювати чи зберегти.

**[⬇ Завантажити для Windows і Mac](../../releases/latest)**

### Встановлення – Windows 10 / 11

1. Завантажте `Hovir_…_x64-setup.exe` з [останнього релізу](../../releases/latest).
2. Відкрийте. Якщо Windows пише **«Windows захистила ваш ПК»** – **Докладніше → Усе одно запустити**.
3. Під час першого запуску Hovir один раз завантажує моделі (~350 МБ).

### Встановлення – Mac (macOS 14.2 або новіша, краще 14.6+)

1. Меню Apple → **Про цей Mac** → «Чип»: **Apple M…** → `Hovir_…_aarch64.dmg`, **Intel** → `Hovir_…_x64.dmg`.
2. Відкрийте `.dmg` і перетягніть **Hovir** у **Програми**.
3. Відкрийте Hovir. macOS скаже, що не може перевірити програму – натисніть **Готово**.
4. **Системні параметри → Приватність і безпека**, прокрутіть униз, **Усе одно відкрити** біля «Hovir»,
   введіть пароль. Це лише один раз.
5. Коли Hovir попросить доступ до **Мікрофона** і **Запису системного аудіо** – **Дозволити**.
6. Якщо на macOS 14.2–14.5 не з’являються слова інших – оновіть macOS (**Системні параметри → Загальні →
   Оновлення ПЗ**).

### Як користуватися

1. Під час першого запуску оберіть мову.
2. Увійдіть у дзвінок і ввімкніть **Субтитри** перемикачем угорі. Вікно субтитрів з’явиться внизу екрана.
3. Субтитри можна перетягувати, а за край – змінювати розмір. Прозорість, розмір тексту, кількість фраз
   і показ оригіналу – у **Налаштуваннях**.
4. **Стенограма** – усе сказане. **Копіювати все** – вставити куди завгодно. **Зберегти у файл…** –
   `.txt` або `.md`.

**Поради:** не вимикайте звук комп’ютера повністю, просто зробіть тихіше. Найкраще в навушниках.

**Приватність:** розпізнавання мовлення завжди працює на вашому комп’ютері, і звук нікуди не
надсилається. Переклад за замовчуванням онлайн: до Google Перекладача йде лише текст субтитрів. Якщо
вимкнути «Онлайн-переклад», нічого не виходить за межі комп’ютера, але переклад слабший.

---

## For developers

| Path | What |
|---|---|
| `engine/tinyasr` | Speech recognition: tinyasr by Danil Karaush, with [Dictator](https://github.com/kcharukovskyi/dictator)'s speed-ups, unchanged. Pure Rust, no dependencies. |
| `core` | Model download (SHA-256 checked), live recognition, audio capture (cpal: WASAPI loopback on Windows, Core Audio process tap, macOS 14.2+), translation (Google web endpoint, or OPUS-MT int8 ONNX via onnxruntime with an own SentencePiece encoder). |
| `src-tauri`, `ui` | The app: Tauri 2, plain HTML/JS. |

```sh
npm ci
npx tauri build                       # installer for this computer
cargo run --release -p hovir-core --example check -- mt <models-dir>   # and: download, wav, live, devices
```

- Pushing a tag `v*` builds the Windows and Mac installers in GitHub Actions and publishes a release.
- `HOVIR_TEST_WAV=file.wav` plays a WAV file as the call's sound and turns captions on, for testing
  without a call.
- Language detection per phrase is done from the text (`detect_lang`): the recognizer's own language label
  lags behind. Offline en→uk sometimes answers in Russian, so such output gets one more pass through ru→uk
  (`looks_russian`).

## License and credits

Hovir is **GPL-3.0-or-later**, because it contains tinyasr. Models, downloaded at first start:

- tinyasr `en-ru-uk` language pack (GPL-3.0-or-later; trained mostly on YODAS, CC BY 3.0)
- [Silero VAD](https://github.com/snakers4/silero-vad) (MIT)
- [OPUS-MT](https://github.com/Helsinki-NLP/Opus-MT) uk-en, en-uk, ru-uk by the University of Helsinki
  (CC BY 4.0), ONNX conversion by [Xenova](https://huggingface.co/Xenova)

Hovir is not affiliated with Zoom, Google, or the authors of tinyasr and Dictator.
