use crate::{contrato::EngineID, local::recursos, palabras::clave};
use fancy_regex::Regex;
use gorrion_motor::Voz;
use std::{
    borrow::Cow,
    collections::HashSet,
    sync::{LazyLock, Mutex},
};

static VAD: Mutex<Option<Voz>> = Mutex::new(None);
const COLA: &str = r"(?:gracias por ver (?:el|este) v[ií]deo|subt[ií]tulos (?:realizados )?por la comunidad de amara\.org|thanks? (?:you )?for watching|thank you for watching|subtitles by (?:the )?amara\.org community)";
static COLA_SUELTA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?i)(?:^|\s+)[¡!]*{COLA}[.!\s]*$")).unwrap());
static COLA_SOLA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?i)^\s*[¡!]*{COLA}[.!\s]*$")).unwrap());
static ABRE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[¿¡\s]+$").unwrap());
static ECO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(\p{L}{1,3})\1{5,}\b").unwrap());
static ECO_SUELTO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(\p{L}{1,3})\1{5,}").unwrap());
static NUMEROS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "cero uno una un dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince dieciseis diecisiete dieciocho diecinueve veinte treinta cuarenta cincuenta sesenta setenta ochenta noventa cien ciento doscientos trescientos cuatrocientos quinientos seiscientos setecientos ochocientos novecientos mil millon millones zero oh one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety hundred thousand million billion"
        .split(' ')
        .collect()
});

pub fn probabilidades(x: &[f32]) -> Vec<f32> {
    let mut vad = VAD.lock().unwrap_or_else(|e| e.into_inner());
    if vad.is_none() {
        gorrion_motor::iniciar(&recursos().motor);
        *vad = Voz::abrir(&recursos().silero);
    }
    vad.as_mut().map(|v| v.probabilidades(x)).unwrap_or_default()
}

pub fn vaciar() {
    if let Ok(mut vad) = VAD.lock() {
        *vad = None;
    }
}

pub struct Analisis {
    pub muestras: Vec<f32>,
    pub segundos: f64,
    pub revisar: bool,
}

fn pico(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

fn hay_voz(p: &[f32]) -> bool {
    p.iter().any(|v| *v > 0.6) || p.iter().filter(|v| **v > 0.18).take(3).count() == 3
}

pub fn analizar(x: &[f32], engine: Option<EngineID>) -> Analisis {
    if x.is_empty() {
        return Analisis { muestras: Vec::new(), segundos: 0.0, revisar: false };
    }
    let mut padded: Cow<'_, [f32]> = if x.len() < 24000 {
        let mut v = Vec::with_capacity(3200 + x.len() + 19200);
        v.resize(3200, 0.0);
        v.extend_from_slice(x);
        v.resize(v.len() + 19200, 0.0);
        Cow::Owned(v)
    } else {
        Cow::Borrowed(x)
    };
    let mut probs = probabilidades(&padded);
    if probs.is_empty() {
        return Analisis { muestras: x.to_vec(), segundos: 0.0, revisar: false };
    }
    let mut revisar = false;
    let initial: Vec<usize> =
        if hay_voz(&probs) { (0..probs.len()).filter(|i| probs[*i] > 0.12).collect() } else { Vec::new() };
    let mut start = 0;
    for next in initial.iter().copied().chain([probs.len()]) {
        let desde = std::mem::replace(&mut start, next + 1);
        if next.saturating_sub(desde) <= 93 && !initial.is_empty() {
            continue;
        }
        let (a, b) = (desde * 512, (next * 512).min(padded.len()));
        if a >= b {
            continue;
        }
        let mut levels: Vec<f32> = padded[a..b].chunks(320).map(pico).collect();
        let idx = levels.len() * 95 / 100;
        let peak = *levels.select_nth_unstable_by(idx, f32::total_cmp).1;
        if !(peak > 0.00002 && peak < 0.08) {
            continue;
        }
        let boosted: Vec<f32> = padded[a..b].iter().map(|v| (v * 0.35 / peak).clamp(-0.5, 0.5)).collect();
        let extra = probabilidades(&boosted);
        if peak > 0.0002
            && hay_voz(&extra)
            && (boosted.len() < 48000 || extra.iter().filter(|v| **v > 0.65).take(4).count() == 4)
        {
            padded.to_mut()[a..b].copy_from_slice(&boosted);
            for (k, v) in extra.iter().enumerate() {
                if desde + k < next {
                    probs[desde + k] = *v;
                }
            }
        } else if !revisar && b - a >= 48000 && extra.len() > 14 {
            let mut streak = 0;
            for p in &extra[7..extra.len() - 7] {
                streak = if *p > 0.32 { streak + 1 } else { 0 };
                if streak >= 5 {
                    revisar = true;
                    break;
                }
            }
        }
    }
    if !hay_voz(&probs) {
        return Analisis { muestras: Vec::new(), segundos: 0.0, revisar };
    }
    let strong: Vec<usize> = (0..probs.len()).filter(|i| probs[*i] > 0.12).collect();
    let largo = engine == Some(EngineID::ParakeetV3) && x.len() > 30 * 16000;
    let (preroll, tail) = if largo { (16000, 16000) } else { (3840, 4480) };
    let corto = x.len() < 32000;
    let mut result = Vec::with_capacity(padded.len());
    let mut start =
        if corto { 0 } else { (strong.first().copied().unwrap_or(0) * 512).saturating_sub(preroll) };
    let mut last = start;
    for frame in &strong {
        let i = frame * 512;
        if i.saturating_sub(last) > 48000 {
            result.extend_from_slice(&padded[start..(last + 12800).min(padded.len())]);
            start = i.saturating_sub(12800);
        }
        last = i;
    }
    let fin = if corto { padded.len() } else { (last + tail).min(padded.len()) };
    result.extend_from_slice(&padded[start.min(fin)..fin]);
    let peak = pico(&result);
    if peak > 0.0 && peak < 0.03 {
        result.iter_mut().for_each(|v| *v *= 0.35 / peak);
    }
    Analisis { muestras: result, segundos: strong.len() as f64 * 0.032, revisar }
}

pub fn limpiar(raw: &str, trailing_silence: bool) -> String {
    if !raw.chars().any(char::is_alphanumeric) {
        return String::new();
    }
    let cola = if trailing_silence { &COLA_SUELTA } else { &COLA_SOLA };
    let texto = cola.replace_all(raw, "");
    ABRE.replace_all(&texto, "").trim().to_string()
}

fn claves(text: &str) -> Vec<String> {
    text.split_whitespace().map(clave).collect()
}

pub fn final_confirmado(text: &str, second: &str) -> bool {
    let (a, b) = (claves(text), claves(second));
    a.len() >= 5 && b.len() >= 5 && a[a.len() - 5..] == b[b.len() - 5..]
}

pub fn en_bucle(text: &str, seconds: f64) -> bool {
    text.chars().count() as f64 > 40.0 + seconds * 30.0 || colapsar(text) != text
}

fn numerica(key: &str) -> bool {
    key.chars().any(char::is_numeric)
        || NUMEROS.contains(key)
        || key.starts_with("veinti")
        || ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"]
            .iter()
            .any(|p| key.strip_prefix(p).is_some_and(|r| NUMEROS.contains(r)))
}

fn frase_numerica(phrase: &[String]) -> bool {
    phrase.iter().any(|k| numerica(k))
        && phrase
            .iter()
            .all(|k| numerica(k) || ["y", "and", "punto", "coma", "point", "dot"].contains(&k.as_str()))
}

pub fn colapsar(text: &str) -> String {
    let fixed = ECO.replace_all(text, "$1").into_owned();
    let words: Vec<&str> = fixed.split_whitespace().collect();
    if words.len() < 8 {
        return fixed;
    }
    let keys = claves(&fixed);
    let mut output: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let mut end = i + 1;
        for n in 1..=96.min((words.len() - i) / 4) {
            if keys[i] != keys[i + n] {
                continue;
            }
            let phrase = &keys[i..i + n];
            if frase_numerica(phrase) {
                continue;
            }
            let mut cursor = i + n;
            while cursor + n <= words.len() && keys[cursor..cursor + n] == *phrase {
                cursor += n;
            }
            if cursor - i >= if n == 1 { 8 } else { 4 * n } {
                output.extend(&words[i..i + n]);
                end = cursor;
                break;
            }
        }
        if end == i + 1 {
            output.push(words[i]);
        }
        i = end;
    }
    if output.len() == words.len() { fixed } else { output.join(" ") }
}

pub fn dudoso(text: &str, voice: f64) -> bool {
    let keys = claves(text);
    if keys.len() >= 6 {
        for i in 0..keys.len() {
            if !numerica(&keys[i]) {
                continue;
            }
            for n in 1..=(keys.len() - i) / 12 {
                let phrase = &keys[i..i + n];
                if keys[i] == keys[i + n]
                    && frase_numerica(phrase)
                    && (1..12).all(|o| keys[i + o * n..i + o * n + n] == *phrase)
                {
                    return true;
                }
            }
        }
        let suffix = &keys[keys.len().saturating_sub(128)..];
        for count in 3..=64.min(suffix.len() / 2) {
            let phrase = &suffix[suffix.len() - count..];
            if *phrase == suffix[suffix.len() - 2 * count..suffix.len() - count] && !frase_numerica(phrase) {
                return true;
            }
        }
    }
    text.is_empty()
        || colapsar(text) != text
        || (voice >= 4.0 && (keys.len() as f64) < voice * 0.8)
        || ECO_SUELTO.is_match(text).unwrap_or(false)
}
