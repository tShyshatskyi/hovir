//! Hovir core: model files, live speech recognition (tinyasr), audio capture (mic + system sound) and offline
//! translation (Opus-MT through onnxruntime). The desktop app (src-tauri) and the `check` example use it.

pub mod asr;
pub mod audio;
pub mod models;
#[cfg(feature = "offline-mt")]
mod marian;
pub mod live;
pub mod mt;
pub mod online;
pub mod resample;
pub mod spm;

/// Whether this build has the offline translator (not on Intel Macs: onnxruntime has no library for them).
pub const OFFLINE_MT: bool = cfg!(feature = "offline-mt");

/// The languages we recognize, as tinyasr codes.
pub const LANGS: [&str; 3] = ["uk", "en", "ru"];

/// The language of a recognized phrase, from its text. The recognizer writes the right words but its own language
/// label lags behind (it flips a sentence late), so: Latin letters → en; Cyrillic → uk or ru by the letters only one
/// of them has (і ї є ґ / ы э ъ ё) and common short words; if nothing tells them apart, the recognizer's guess (if
/// it is uk or ru), else uk.
pub fn detect_lang(text: &str, engine: &str) -> &'static str {
    let (mut latin, mut cyr) = (0usize, 0usize);
    let (mut uk, mut ru) = (0i32, 0i32);
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphabetic() {
            latin += 1;
        } else if ('\u{400}'..='\u{4ff}').contains(&c) {
            cyr += 1;
            match c {
                'і' | 'ї' | 'є' | 'ґ' => uk += 2,
                'ы' | 'э' | 'ъ' | 'ё' => ru += 2,
                _ => {}
            }
        }
    }
    if latin > cyr {
        return "en";
    }
    if cyr == 0 {
        return match engine {
            "en" => "en",
            "ru" => "ru",
            _ => "uk",
        };
    }
    const UK: &[&str] = &["що", "це", "та", "як", "й", "він", "вона", "вони", "ми", "ви", "так", "але", "дуже", "треба", "тому", "щоб", "буде", "можна", "дякую", "добре", "зараз", "коли", "де", "чи", "ще", "або", "тут", "теж", "мене", "тебе", "нам", "вам"];
    const RU: &[&str] = &["что", "это", "как", "он", "она", "они", "мы", "вы", "так", "но", "очень", "надо", "потому", "чтобы", "будет", "можно", "спасибо", "хорошо", "сейчас", "когда", "где", "ли", "еще", "или", "тут", "тоже", "меня", "тебя", "нам", "вам", "и", "его", "нет", "да"];
    for w in text.split(|c: char| !c.is_alphabetic() && c != '\'' && c != '’').map(str::to_lowercase) {
        let in_uk = UK.contains(&w.as_str());
        let in_ru = RU.contains(&w.as_str());
        if in_uk && !in_ru {
            uk += 1;
        }
        if in_ru && !in_uk {
            ru += 1;
        }
        if w.contains('\'') || w.contains('’') {
            uk += 1; // apostrophe inside a word: п'ять, м'ясо
        }
    }
    match uk.cmp(&ru) {
        std::cmp::Ordering::Greater => "uk",
        std::cmp::Ordering::Less => "ru",
        std::cmp::Ordering::Equal => {
            if engine == "ru" {
                "ru"
            } else {
                "uk"
            }
        }
    }
}

/// Whether a translation that should be Ukrainian came out in Russian (the small en→uk model sometimes slips).
/// Strict, because the fix (a pass through ru→uk) damages real Ukrainian: no і ї є ґ or apostrophe at all, and a
/// Russian-only letter, a Russian-only word, or 40+ letters (Ukrainian that long almost always has an і).
pub fn looks_russian(text: &str) -> bool {
    let lower = text.to_lowercase();
    if lower.chars().any(|c| matches!(c, 'і' | 'ї' | 'є' | 'ґ' | '\'' | '’')) {
        return false;
    }
    let letters = lower.chars().filter(|c| ('\u{430}'..='\u{44f}').contains(c) || *c == 'ё').count();
    if letters == 0 {
        return false;
    }
    if lower.chars().any(|c| matches!(c, 'ы' | 'э' | 'ъ' | 'ё')) || letters >= 40 {
        return true;
    }
    const RU_ONLY: &[&str] = &[
        "что", "это", "спасибо", "сегодня", "всем", "нужно", "надо", "очень", "теперь", "сейчас", "здесь", "когда",
        "где", "тоже", "только", "может", "было", "были", "будет", "неделе", "вчера", "хорошо", "конечно", "меня",
        "тебя", "его", "ее", "еще", "или", "если", "потому", "почему", "хочу", "могу", "нет",
        "какой", "какая", "какие", "который", "которые", "сказать", "сделать", "мне", "они", "он",
    ];
    const RU_STEMS: &[&str] = &["следующ", "встреч", "сегодн", "говор", "спасиб"];
    lower.split(|c: char| !c.is_alphabetic()).any(|w| {
        RU_ONLY.contains(&w) || RU_STEMS.iter().any(|s| w.starts_with(s))
    })
}

#[cfg(test)]
mod tests {
    use super::{detect_lang, looks_russian};

    #[test]
    fn russian_slips_are_caught_and_ukrainian_is_left_alone() {
        assert!(looks_russian("Спасибо всем, что присоединились к нам сегодня."));
        assert!(looks_russian("Давай складаем следующую встречу на следующей неделе."));
        for uk in [
            "Можна перейти до наступного?",
            "Звучить добре.",
            "Нам потрібно більше часу для тестування.",
            "Давайте почнемо з оновлення проекту.",
            "Ми знову втратили енергію минулої ночі.",
            "Будь ласка, надішліть мені документи електронною поштою.",
            "Я запізнюся на десять хвилин.",
            "Хто відповідальний за бюджет?",
            "Гарних вихідних усім.",
        ] {
            assert!(!looks_russian(uk), "{uk}");
        }
    }

    #[test]
    fn languages_from_text() {
        assert_eq!(detect_lang("Thanks everyone for joining today.", "uk"), "en");
        assert_eq!(detect_lang("Доброго дня всім, дякую що прийшли.", "ru"), "uk");
        assert_eq!(detect_lang("Я не уверен, что мы успеем закончить это до пятницы.", "uk"), "ru");
        assert_eq!(detect_lang("Давайте созвонимся завтра утром и всё обсудим.", "uk"), "ru");
        assert_eq!(detect_lang("Давайте зустрінемося завтра.", "ru"), "uk");
        assert_eq!(detect_lang("Добре, давай.", "en"), "uk");
        assert_eq!(detect_lang("Хорошо, давай.", "uk"), "ru");
        assert_eq!(detect_lang("Да.", "ru"), "ru");
        assert_eq!(detect_lang("OK, Zoom мітинг.", "uk"), "uk");
    }
}

/// Which language a phrase in `lang` is translated into (uk → en, en → uk, ru → uk).
pub fn target_of(lang: &str) -> Option<&'static str> {
    match lang {
        "uk" => Some("en"),
        "en" => Some("uk"),
        "ru" => Some("uk"),
        _ => None,
    }
}

/// For tests: a 16-bit PCM WAV, any rate / channels, to 16 kHz mono.
pub fn read_wav(p: &std::path::Path) -> Vec<f32> {
    let b = std::fs::read(p).unwrap();
    let mut i = 12;
    let (mut ch, mut rate) = (1u16, 16000u32);
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
        if id == b"fmt " {
            ch = u16::from_le_bytes(b[i + 10..i + 12].try_into().unwrap());
            rate = u32::from_le_bytes(b[i + 12..i + 16].try_into().unwrap());
        } else if id == b"data" {
            let s: Vec<f32> = b[i + 8..(i + 8 + len).min(b.len())]
                .chunks_exact(2)
                .map(|x| i16::from_le_bytes([x[0], x[1]]) as f32 / 32768.0)
                .collect();
            return crate::resample::Resampler::new(rate, ch).push(&s);
        }
        i += 8 + len + (len & 1);
    }
    panic!("no data chunk");
}
