use crate::{
    audio,
    contrato::{APIKeyState, APIProvider, DictionaryTerm, EngineID},
    fallo::{Corte, Fallo, Res, informe},
    idioma::t,
    palabras,
    red::{FalloRed, Peticion, Red, Respuesta},
};
use base64::Engine as _;
use fancy_regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

struct Clip<'a> {
    datos: Vec<u8>,
    id: EngineID,
    language: Option<&'a str>,
    terms: &'a [DictionaryTerm],
}

impl Clip<'_> {
    fn palabras(&self) -> Vec<&str> {
        palabras::por_uso(self.terms)
            .into_iter()
            .map(|t| t.term.as_str())
            .filter(|w| !w.is_empty() && w.chars().count() <= 200 && !w.contains(['\n', '\r']))
            .collect()
    }
}

impl APIProvider {
    fn endpoint(self) -> &'static str {
        match self {
            Self::Groq => "https://api.groq.com/openai/v1/audio/transcriptions",
            Self::OpenAI => "https://api.openai.com/v1/audio/transcriptions",
            Self::ElevenLabs => "https://api.elevenlabs.io/v1/speech-to-text",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta/interactions",
            Self::Deepgram => "https://api.deepgram.com/v1/listen",
            Self::Mistral => "https://api.mistral.ai/v1/audio/transcriptions",
        }
    }

    fn validation(self) -> &'static str {
        match self {
            Self::Groq => "https://api.groq.com/openai/v1/models",
            Self::OpenAI => "https://api.openai.com/v1/models",
            Self::ElevenLabs => "https://api.elevenlabs.io/v1/user",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta/models",
            Self::Deepgram => "https://api.deepgram.com/v1/projects",
            Self::Mistral => "https://api.mistral.ai/v1/models",
        }
    }

    pub fn seconds(self) -> usize {
        match self {
            Self::Groq => 60,
            Self::Gemini => 360,
            _ => 480,
        }
    }

    fn autorizar(self, p: Peticion, key: &str) -> Peticion {
        match self {
            Self::ElevenLabs => p.con("xi-api-key", key),
            Self::Gemini => p.con("x-goog-api-key", key),
            Self::Deepgram => p.con("Authorization", format!("Token {key}")),
            _ => p.con("Authorization", format!("Bearer {key}")),
        }
    }

    pub fn calentar(self, red: &dyn Red) {
        let _ = red.enviar(&Peticion::nueva("HEAD", self.validation(), 4.0));
    }

    pub fn comprobar(self, red: &dyn Red, key: &str) -> APIKeyState {
        if key.is_empty() || key.len() >= 1024 || key.contains(char::is_whitespace) || !key.is_ascii() {
            return APIKeyState::Invalid;
        }
        match red.enviar(&self.autorizar(Peticion::nueva("GET", self.validation(), 6.0), key)) {
            Ok(r) if r.codigo == 200 => {
                if serde_json::from_slice::<Value>(&r.cuerpo).is_ok() {
                    APIKeyState::Valid
                } else {
                    APIKeyState::Unverified
                }
            }
            Ok(r) if r.codigo == 401 => {
                if String::from_utf8_lossy(&r.cuerpo).to_lowercase().contains("permission") {
                    APIKeyState::Unverified
                } else {
                    APIKeyState::Invalid
                }
            }
            _ => APIKeyState::Unverified,
        }
    }

    fn peticion(self, c: &Clip, plazo: f64) -> Peticion {
        let idioma = c.language.unwrap_or("").to_string();
        let texto = |s: &str| s.to_string();
        match self {
            Self::Groq => multipart(
                self.endpoint(),
                plazo,
                c,
                vec![
                    (
                        "model",
                        texto(if c.id == EngineID::GroqLarge {
                            "whisper-large-v3"
                        } else {
                            "whisper-large-v3-turbo"
                        }),
                    ),
                    ("temperature", texto("0")),
                    ("response_format", texto("verbose_json")),
                    ("language", idioma),
                    ("prompt", palabras::pista(c.terms)),
                ],
            ),
            Self::OpenAI => {
                let mut campos = vec![("model", texto("gpt-transcribe")), ("languages[]", idioma)];
                campos.extend(c.palabras().iter().take(100).map(|w| ("keywords[]", texto(w))));
                multipart(self.endpoint(), plazo, c, campos)
            }
            Self::Mistral => {
                let mut campos = vec![
                    ("model", texto("voxtral-mini-transcribe-3-1")),
                    ("language", idioma),
                    ("diarize", texto("false")),
                ];
                campos.extend(c.palabras().iter().take(100).map(|w| ("context_bias", texto(w))));
                multipart(self.endpoint(), plazo, c, campos)
            }
            Self::ElevenLabs => {
                let mut campos = vec![
                    ("model_id", texto("scribe_v3")),
                    ("language_code", idioma),
                    ("tag_audio_events", texto("false")),
                    ("diarize", texto("false")),
                    ("timestamps_granularity", texto("none")),
                ];
                campos.extend(
                    c.palabras()
                        .iter()
                        .filter(|w| {
                            w.chars().count() <= 50
                                && w.split_whitespace().count() <= 5
                                && !w.contains(['<', '>', '{', '}', '[', ']', '\\'])
                        })
                        .take(100)
                        .map(|w| ("keyterms", texto(w))),
                );
                multipart(self.endpoint(), plazo, c, campos)
            }
            Self::Gemini => {
                let idiomas: Vec<&str> = c.language.into_iter().collect();
                let cuerpo = json!({
                    "model": "gemini-transcribe-1",
                    "store": false,
                    "input": [{
                        "type": "audio",
                        "mime_type": "audio/flac",
                        "data": base64::engine::general_purpose::STANDARD.encode(&c.datos),
                    }],
                    "generation_config": {"transcription_config": {
                        "mode": {"type": "verbatim"},
                        "language_codes": idiomas,
                        "custom_vocabulary": c.palabras().into_iter().take(1000).collect::<Vec<_>>(),
                    }},
                });
                let mut p = Peticion::nueva("POST", self.endpoint(), plazo).con("Content-Type", "application/json");
                p.cuerpo = cuerpo.to_string().into_bytes();
                p
            }
            Self::Deepgram => {
                let mut url = format!(
                    "{}?model=nova-3&punctuate=true&redact_usage=true&language={}",
                    self.endpoint(),
                    escapar(c.language.unwrap_or("multi"))
                );
                let mut budget = 500;
                for w in c.palabras() {
                    if w.len() < budget {
                        budget -= w.len() + 1;
                        url += &format!("&keyterm={}", escapar(w));
                    }
                }
                let mut p = Peticion::nueva("POST", &url, plazo).con("Content-Type", "audio/flac");
                p.cuerpo = c.datos.clone();
                p
            }
        }
    }

    fn leer(self, datos: &[u8]) -> Option<String> {
        let v: Value = serde_json::from_slice(datos).ok()?;
        match self {
            Self::Gemini => {
                let partes: Vec<&str> = v["steps"]
                    .as_array()?
                    .iter()
                    .filter(|s| s["type"] == "model_output")
                    .filter_map(|s| s["content"].as_array())
                    .flatten()
                    .filter_map(|c| c["text"].as_str())
                    .collect();
                (v["status"] == "completed" && !partes.is_empty()).then(|| partes.join(" "))
            }
            Self::Deepgram => {
                Some(v["results"]["channels"][0]["alternatives"][0]["transcript"].as_str()?.into())
            }
            _ => Some(v["text"].as_str()?.into()),
        }
    }

    fn fallo(self, texto: &str) -> Fallo {
        Fallo::di(format!("{} · {texto}", self.name()))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn transcribir(
        self, red: &dyn Red, x: &[f32], id: EngineID, language: Option<&str>, terms: &[DictionaryTerm],
        key: &str, corte: &Corte,
    ) -> Res<String> {
        let clip = Clip { datos: audio::flac(x)?, id, language, terms };
        let plazo = 10.0 + x.len() as f64 / 160000.0;
        let peticion = self.autorizar(self.peticion(&clip, plazo), key);
        for attempt in 0..2 {
            corte.comprobar()?;
            match red.enviar(&peticion) {
                Ok(r) => {
                    if let Some(fin) = self.juzgar(&r, attempt, corte)? {
                        return Ok(fin);
                    }
                }
                Err(FalloRed::Plazo) => break,
                Err(FalloRed::Cortada) if attempt == 0 => {}
                Err(_) => return Err(self.fallo(t("Sin conexión", "No connection"))),
            }
            if attempt == 0 {
                corte.esperar(0.22)?;
            }
        }
        Err(self.fallo(t("No responde", "No response")))
    }

    fn juzgar(self, r: &Respuesta, attempt: usize, corte: &Corte) -> Res<Option<String>> {
        if r.codigo == 200 {
            let texto = self
                .leer(&r.cuerpo)
                .filter(|s| r.cuerpo.len() < 16_000_000 && !s.contains('\0'))
                .ok_or_else(|| self.fallo(t("Respuesta incorrecta", "Invalid response")))?;
            if self == Self::Groq {
                inspeccionar(&r.cuerpo, &texto)?;
            }
            return Ok(Some(texto));
        }
        if r.codigo == 429 && self == Self::Groq {
            return Err(Fallo::Limite(espera_groq(r)));
        }
        let reason = String::from_utf8_lossy(&r.cuerpo[..r.cuerpo.len().min(4096)]).to_lowercase();
        let sin_saldo = [
            "insufficient_quota",
            "quota_exceeded",
            "insufficient_balance",
            "insufficient credits",
            "out of credits",
        ];
        if r.codigo == 402 || sin_saldo.iter().any(|s| reason.contains(s)) {
            return Err(self.fallo(t("Sin saldo", "No credit left")));
        }
        if r.codigo == 429 {
            let wait = r.cabecera("Retry-After").and_then(|v| v.parse::<f64>().ok());
            if let Some(wait) = wait.filter(|w| attempt == 0 && (0.0..=3.0).contains(w)) {
                corte.esperar(wait)?;
                return Ok(None);
            }
            return Err(self.fallo(t("Límite alcanzado", "Rate limit reached")));
        }
        if r.codigo == 401 || r.codigo == 403 || reason.contains("api_key_invalid") {
            return Err(self.fallo(t("Clave rechazada", "Key rejected")));
        }
        if r.codigo < 500 && r.codigo != 408 {
            return Err(self.fallo(t("Audio rechazado", "Audio rejected")));
        }
        informe("api", &r.codigo);
        Ok(None)
    }
}

fn escapar(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn multipart(url: &str, plazo: f64, c: &Clip, campos: Vec<(&str, String)>) -> Peticion {
    let limite = uuid::Uuid::new_v4().to_string();
    let mut p = Peticion::nueva("POST", url, plazo)
        .con("Content-Type", format!("multipart/form-data; boundary={limite}"));
    let mut cuerpo = Vec::with_capacity(c.datos.len() + 2048);
    for (nombre, valor) in campos.iter().filter(|(_, v)| !v.is_empty()) {
        cuerpo.extend(
            format!("--{limite}\r\nContent-Disposition: form-data; name=\"{nombre}\"\r\n\r\n{valor}\r\n").bytes(),
        );
    }
    cuerpo.extend(
        format!(
            "--{limite}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.flac\"\r\nContent-Type: audio/flac\r\n\r\n"
        )
        .bytes(),
    );
    cuerpo.extend(&c.datos);
    cuerpo.extend(format!("\r\n--{limite}--\r\n").bytes());
    p.cuerpo = cuerpo;
    p
}

fn inspeccionar(datos: &[u8], texto: &str) -> Res<()> {
    let v: Value = serde_json::from_slice(datos)?;
    for s in v["segments"].as_array().into_iter().flatten() {
        let n = |k: &str| s[k].as_f64().unwrap_or(0.0);
        if (n("no_speech_prob") > 0.7 && n("avg_logprob") < -0.8) || n("compression_ratio") > 2.6 {
            return Err(Fallo::Roto(texto.into()));
        }
    }
    Ok(())
}

static PLAZOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([0-9]+(?:\.[0-9]+)?)(ms|s|m|h)").unwrap());

fn espera_groq(r: &Respuesta) -> f64 {
    let valor =
        r.cabecera("Retry-After").or_else(|| r.cabecera("x-ratelimit-reset-requests")).unwrap_or("");
    if let Ok(n) = valor.parse::<f64>() {
        return n.max(0.0);
    }
    let suma: f64 = PLAZOS
        .captures_iter(valor)
        .flatten()
        .filter_map(|c| {
            let n: f64 = c.get(1)?.as_str().parse().ok()?;
            Some(n * match c.get(2)?.as_str() {
                "ms" => 0.001,
                "m" => 60.0,
                "h" => 3600.0,
                _ => 1.0,
            })
        })
        .sum();
    if suma > 0.0 { suma } else { 60.0 }
}
