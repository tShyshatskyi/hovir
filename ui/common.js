// Shared by both windows: Tauri bridge, interface strings (in the user's language), helpers.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const STRINGS = {
  en: {
    chooseHint: 'Captions will be in this language. Speech in the other language is translated into it.',
    captions: 'Captions', on: 'On', off: 'Off',
    downloading: 'First start: downloading speech and translation models', loading: 'Loading…',
    error: 'Could not download the models. Check the internet connection and try again.', retry: 'Try again',
    notReady: 'Wait until the models are ready.',
    tabSettings: 'Settings', tabTranscript: 'Transcript',
    language: 'Your language', languageHint: 'Captions are shown in this language. Speech in the other language is translated into it.',
    sound: 'Sound', mic: 'Your microphone', captionMe: 'Caption what I say',
    output: 'Call sound comes out of', captionThem: 'Caption what others say', systemDefault: 'System default',
    soundTip: 'Don’t mute the computer – turn the volume down instead. Headphones work best.',
    captionsWindow: 'Captions window', background: 'Background', seeThrough: 'see-through', solid: 'solid',
    size: 'Text size', lines: 'Phrases shown', original: 'Also show the original under translations',
    onTop: 'Keep above other windows', captionsTip: 'Drag the captions to move them. Drag an edge to resize.',
    both: 'Both', originalView: 'Original', translationView: 'Translation',
    copy: 'Copy all', copied: 'Copied – paste it anywhere.', save: 'Save as file…', saved: 'Saved: ',
    clear: 'Clear', confirmClear: 'Clear the whole transcript?',
    empty: 'Nothing yet. Everything said during the call collects here, so you can catch up.',
    latest: 'Jump to latest ↓', them: 'Others', me: 'Me', translating: 'translating…',
    fileName: 'Call transcript', textFile: 'Text', mdFile: 'Markdown',
    online: 'Online translation (much better)',
    onlineHint: 'Only the text of the captions is sent to Google Translate, never your audio. Off: everything stays on this computer, but translation is weaker.',
    offlineFallback: 'Online translation is unavailable right now – using the offline translator.',
    noTranslation: 'Translation is unavailable right now (no internet?) – showing the original words.',
  },
  uk: {
    chooseHint: 'Субтитри будуть цією мовою. Мовлення іншою мовою перекладається на неї.',
    captions: 'Субтитри', on: 'Увімкнено', off: 'Вимкнено',
    downloading: 'Перший запуск: завантажую моделі мовлення і перекладу', loading: 'Завантаження…',
    error: 'Не вдалося завантажити моделі. Перевірте інтернет і спробуйте ще раз.', retry: 'Спробувати ще',
    notReady: 'Зачекайте, поки моделі будуть готові.',
    tabSettings: 'Налаштування', tabTranscript: 'Стенограма',
    language: 'Ваша мова', languageHint: 'Субтитри показуються цією мовою. Мовлення іншою мовою перекладається на неї.',
    sound: 'Звук', mic: 'Ваш мікрофон', captionMe: 'Показувати, що кажу я',
    output: 'Звук дзвінка виходить через', captionThem: 'Показувати, що кажуть інші', systemDefault: 'Як у системі',
    soundTip: 'Не вимикайте звук комп’ютера повністю – просто зробіть тихіше. Найкраще в навушниках.',
    captionsWindow: 'Вікно субтитрів', background: 'Фон', seeThrough: 'прозорий', solid: 'щільний',
    size: 'Розмір тексту', lines: 'Скільки фраз показувати', original: 'Показувати оригінал під перекладом',
    onTop: 'Поверх інших вікон', captionsTip: 'Перетягніть субтитри, щоб пересунути. Тягніть за край, щоб змінити розмір.',
    both: 'Обидва', originalView: 'Оригінал', translationView: 'Переклад',
    copy: 'Копіювати все', copied: 'Скопійовано – вставте куди завгодно.', save: 'Зберегти у файл…', saved: 'Збережено: ',
    clear: 'Очистити', confirmClear: 'Очистити всю стенограму?',
    empty: 'Поки порожньо. Тут збирається все сказане під час дзвінка, щоб можна було наздогнати.',
    latest: 'До останнього ↓', them: 'Інші', me: 'Я', translating: 'перекладаю…',
    fileName: 'Стенограма дзвінка', textFile: 'Текст', mdFile: 'Markdown',
    online: 'Онлайн-переклад (набагато краще)',
    onlineHint: 'До Google Перекладача надсилається лише текст субтитрів, ніколи не звук. Вимкнено: все залишається на цьому комп’ютері, але переклад слабший.',
    offlineFallback: 'Онлайн-переклад зараз недоступний – перекладаю офлайн.',
    noTranslation: 'Переклад зараз недоступний (немає інтернету?) – показую оригінал.',
  },
};

let LANG = 'en';
let T = STRINGS.en;

function setUiLang(lang) {
  LANG = lang === 'uk' ? 'uk' : 'en';
  T = STRINGS[LANG];
  document.documentElement.lang = LANG;
  document.querySelectorAll('[data-t]').forEach((e) => { e.textContent = T[e.dataset.t]; });
}

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

function timeOf(ms) {
  return new Date(ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}
