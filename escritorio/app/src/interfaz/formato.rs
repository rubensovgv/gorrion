use crate::plataforma::teclas;
use chrono::{DateTime, Datelike, Local, NaiveDate, Timelike, Utc};
use gorrion_nucleo::{
    contrato::{EngineID, Shortcut},
    idioma::{es_ingles, t},
};

pub const CREDITOS: &str = concat!("SOV VENTURES © 2026 v", env!("CARGO_PKG_VERSION"));

pub fn numero(n: u64) -> String {
    let s = n.to_string();
    if n < 1000 || (!es_ingles() && n < 10_000) {
        return s;
    }
    let punto = if es_ingles() { ',' } else { '.' };
    let mut r = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            r.push(punto);
        }
        r.push(c);
    }
    r
}

pub fn decimal(v: f64) -> String {
    let s = format!("{v:.1}");
    if es_ingles() { s } else { s.replace('.', ",") }
}

pub fn reloj(s: f64) -> String {
    let t = s.max(0.0) as u64;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{}:{:02}", t / 60, t % 60)
    }
}

pub fn tiempo(s: f64) -> String {
    let m = (s / 60.0).round().max(0.0) as u64;
    match m {
        0..60 => format!("{m} min"),
        600.. => format!("{} h", numero((m as f64 / 60.0).round() as u64)),
        _ if m % 60 == 0 => format!("{} h", m / 60),
        _ => format!("{} h {} min", m / 60, m % 60),
    }
}

pub fn tamano(b: u64) -> String {
    let mb = b as f64 / 1e6;
    if mb >= 1000.0 { format!("{} GB", decimal(mb / 1000.0)) } else { format!("{} MB", mb.round()) }
}

pub fn palabras(n: u64) -> String {
    if n == 1 { t("1 palabra", "1 word").into() } else { format!("{} {}", numero(n), t("palabras", "words")) }
}

const MESES: [(&str, &str); 12] = [
    ("enero", "January"),
    ("febrero", "February"),
    ("marzo", "March"),
    ("abril", "April"),
    ("mayo", "May"),
    ("junio", "June"),
    ("julio", "July"),
    ("agosto", "August"),
    ("septiembre", "September"),
    ("octubre", "October"),
    ("noviembre", "November"),
    ("diciembre", "December"),
];
const DIAS: [(&str, &str); 7] = [
    ("Lunes", "Monday"),
    ("Martes", "Tuesday"),
    ("Miércoles", "Wednesday"),
    ("Jueves", "Thursday"),
    ("Viernes", "Friday"),
    ("Sábado", "Saturday"),
    ("Domingo", "Sunday"),
];

fn mes(m: u32) -> &'static str {
    let (es, en) = MESES[m as usize - 1];
    t(es, en)
}

pub fn mes_corto(m: u32) -> &'static str {
    match (es_ingles(), m) {
        (_, 9) => t("sept", "Sept"),
        _ => &mes(m)[..3],
    }
}

pub fn dia_y_mes(d: NaiveDate) -> String {
    format!("{} {}{}", d.day(), t("de ", ""), mes(d.month()))
}

pub fn dia(d: DateTime<Utc>) -> String {
    let d = d.with_timezone(&Local).date_naive();
    let hoy = Local::now().date_naive();
    match (hoy - d).num_days() {
        0 => t("Hoy", "Today").into(),
        1 => t("Ayer", "Yesterday").into(),
        _ => {
            let (es, en) = DIAS[d.weekday().num_days_from_monday() as usize];
            format!("{}{} {}", t(es, en), t(",", ""), dia_y_mes(d))
        }
    }
}

pub fn hora(d: DateTime<Utc>) -> String {
    let d = d.with_timezone(&Local);
    format!("{:02}:{:02}", d.hour(), d.minute())
}

pub fn motor(e: EngineID) -> &'static str {
    match e {
        EngineID::GroqTurbo => "Groq Turbo",
        EngineID::GroqLarge => "Groq Large",
        EngineID::OpenAI => "OpenAI Transcribe",
        EngineID::ElevenLabs => "ElevenLabs Scribe",
        EngineID::Gemini => "Gemini Transcribe",
        EngineID::Deepgram => "Deepgram Nova",
        EngineID::Mistral => "Mistral Voxtral",
        EngineID::ParakeetV3 => "Parakeet V3",
        EngineID::WhisperTurbo => "Whisper Large V3 Turbo",
        EngineID::WhisperLarge => "Whisper Large V3",
        EngineID::WhisperSmall => "Whisper Small",
        EngineID::WhisperBase => "Whisper Base",
    }
}

pub fn modificadores(m: gorrion_nucleo::contrato::Modifiers) -> Vec<String> {
    let meta = if cfg!(windows) { "Win" } else { "Super" };
    [(m.ctrl, "Ctrl"), (m.alt, "Alt"), (m.shift, t("Mayús", "Shift")), (m.meta, meta)]
        .into_iter()
        .filter(|(si, _)| *si)
        .map(|(_, n)| n.to_string())
        .collect()
}

pub fn teclas(s: &Shortcut) -> Vec<String> {
    let mut r = modificadores(s.modifiers);
    r.push(match s.code.as_str() {
        "Space" => t("Espacio", "Space").into(),
        "Home" => t("Inicio", "Home").into(),
        "End" => t("Fin", "End").into(),
        "PageUp" => t("Re Pág", "Page Up").into(),
        "PageDown" => t("Av Pág", "Page Down").into(),
        "Pause" => t("Pausa", "Pause").into(),
        "ScrollLock" => t("Bloq Despl", "Scroll Lock").into(),
        "Delete" => t("Supr", "Del").into(),
        c => teclas::rotulo(c).unwrap_or_else(|| c.to_string()),
    });
    r
}

pub fn recorte(texto: &str, n: usize) -> String {
    let u = texto.replace('\n', " ");
    if u.chars().count() <= n {
        return u;
    }
    let corto: String = u.chars().take(n).collect();
    format!("{}…", corto.trim())
}
