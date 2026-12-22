use serde::{Deserialize, Serialize};
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InterfaceLanguage {
    #[default]
    System,
    Es,
    En,
}

static INGLES: AtomicBool = AtomicBool::new(false);
static SISTEMA: OnceLock<bool> = OnceLock::new();

pub fn sistema(codigo: Option<&str>) {
    let ingles = !codigo.unwrap_or("es").to_lowercase().starts_with("es");
    if SISTEMA.set(ingles).is_ok() {
        INGLES.store(ingles, Ordering::Relaxed);
    }
}

pub fn usar(idioma: InterfaceLanguage) {
    let valor = match idioma {
        InterfaceLanguage::System => SISTEMA.get().copied().unwrap_or(false),
        InterfaceLanguage::Es => false,
        InterfaceLanguage::En => true,
    };
    INGLES.store(valor, Ordering::Relaxed);
}

pub fn es_ingles() -> bool {
    INGLES.load(Ordering::Relaxed)
}

pub fn t(es: &'static str, en: &'static str) -> &'static str {
    if es_ingles() { en } else { es }
}
