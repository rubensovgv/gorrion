use crate::{contrato::EngineID, idioma::t};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Fallo {
    Mensaje { texto: String, api: Option<EngineID> },
    Cortado,
    Dudoso(String),
    Roto(String),
    Limite(f64),
}

pub type Res<T> = Result<T, Fallo>;

impl Fallo {
    pub fn di(texto: impl Into<String>) -> Self {
        Self::Mensaje { texto: texto.into(), api: None }
    }

    pub fn general() -> Self {
        Self::di(t("No se pudo completar la operación", "Operation failed"))
    }

    pub fn guardar() -> Self {
        Self::di(t("No se pudo guardar el historial", "Could not save history"))
    }

    pub fn mensaje(&self) -> String {
        match self {
            Self::Mensaje { texto, .. } => texto.clone(),
            Self::Limite(_) => format!("Groq · {}", t("Límite alcanzado", "Rate limit reached")),
            _ => t("No se pudo completar la operación", "Operation failed").into(),
        }
    }

    pub fn api(&self) -> Option<EngineID> {
        match self {
            Self::Mensaje { api, .. } => *api,
            _ => None,
        }
    }
}

impl From<std::io::Error> for Fallo {
    fn from(e: std::io::Error) -> Self {
        informe("archivo", &e);
        Self::general()
    }
}

impl From<rusqlite::Error> for Fallo {
    fn from(e: rusqlite::Error) -> Self {
        informe("base", &e);
        Self::guardar()
    }
}

impl From<serde_json::Error> for Fallo {
    fn from(e: serde_json::Error) -> Self {
        informe("datos", &format!("{:?}", e.classify()));
        Self::guardar()
    }
}

pub fn informe(operacion: &str, detalle: &dyn std::fmt::Display) {
    if std::env::var_os("GORRION_REGISTRO").is_some() {
        eprintln!("gorrion · {operacion} · {detalle}");
    }
}

#[derive(Clone, Default)]
pub struct Corte {
    propio: Arc<AtomicBool>,
    padres: Vec<Arc<AtomicBool>>,
}

impl Corte {
    pub fn cortar(&self) {
        self.propio.store(true, Ordering::Relaxed);
    }

    pub fn cortado(&self) -> bool {
        self.propio.load(Ordering::Relaxed) || self.padres.iter().any(|p| p.load(Ordering::Relaxed))
    }

    pub fn hijo(&self) -> Self {
        let mut padres = self.padres.clone();
        padres.push(self.propio.clone());
        Self { propio: Arc::default(), padres }
    }

    pub fn comprobar(&self) -> Res<()> {
        if self.cortado() { Err(Fallo::Cortado) } else { Ok(()) }
    }

    pub fn esperar(&self, segundos: f64) -> Res<()> {
        let fin = std::time::Instant::now() + std::time::Duration::from_secs_f64(segundos.max(0.0));
        loop {
            self.comprobar()?;
            let queda = fin.saturating_duration_since(std::time::Instant::now());
            if queda.is_zero() {
                return Ok(());
            }
            std::thread::sleep(queda.min(std::time::Duration::from_millis(50)));
        }
    }
}
