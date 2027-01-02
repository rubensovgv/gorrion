use crate::{
    interfaz::{aparato::Pagina, formato, tema},
    orden::{Modelo, Orden, elegir, sirve},
};
use gorrion_nucleo::{
    contrato::{DictationPhase, EngineID, Estado, ShortcutAction},
    idioma::t,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};
use uuid::Uuid;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Bandeja;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::Bandeja;

#[cfg(target_os = "macos")]
pub struct Bandeja;
#[cfg(target_os = "macos")]
impl Bandeja {
    pub fn abrir(_: Arc<dyn Modelo>, _: Avisar) -> Option<Self> {
        None
    }
    pub fn pintar(&self, _: Icono) {}
    pub fn cerrar(&self) {}
}

pub static FICHA: Mutex<Option<String>> = Mutex::new(None);

pub type Avisar = Arc<dyn Fn(Peticion) + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peticion {
    Abrir(Option<Pagina>),
    Salir,
    Fin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accion {
    Grabar,
    Cancelar,
    CopiarUltima,
    PegarUltima,
    Copiar(Uuid),
    Motor(EngineID),
    Pide(Peticion),
    Nada,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Linea {
    Boton { texto: String, atajo: String, activo: bool, marcado: Option<bool>, accion: Accion },
    Raya,
    Sub(String, Vec<Linea>),
}

fn boton(texto: impl Into<String>, accion: Accion) -> Linea {
    Linea::Boton { texto: texto.into(), atajo: String::new(), activo: true, marcado: None, accion }
}

fn grabando(e: &Estado) -> bool {
    matches!(e.phase, DictationPhase::Recording { .. })
}

pub fn menu(e: &Estado) -> Vec<Linea> {
    let atajo = |a| {
        if e.capabilities.shortcuts_by_desktop {
            return e.shortcut_labels.get(&a).cloned().unwrap_or_default();
        }
        e.shortcuts.get(&a).map(|s| formato::teclas(s).join("+")).unwrap_or_default()
    };
    let con_atajo = |texto: &str, a, activo, accion| Linea::Boton {
        texto: texto.into(),
        atajo: atajo(a),
        activo,
        marcado: None,
        accion,
    };
    let graba = grabando(e);
    let mut v = vec![con_atajo(
        if graba { t("Terminar", "Finish") } else { t("Grabar", "Record") },
        ShortcutAction::Toggle,
        true,
        Accion::Grabar,
    )];
    if graba {
        v.push(boton(t("Cancelar", "Cancel"), Accion::Cancelar));
    }
    v.push(Linea::Raya);
    let textos: Vec<_> = e.history.iter().filter(|h| !h.text.is_empty()).collect();
    let apagado = |texto: String, accion, activo| Linea::Boton { texto, atajo: String::new(), activo, marcado: None, accion };
    if let Some(u) = textos.first() {
        v.push(apagado(formato::recorte(&u.text, 46), Accion::Nada, false));
    }
    v.push(apagado(t("Copiar la última", "Copy last").into(), Accion::CopiarUltima, !textos.is_empty()));
    v.push(con_atajo(t("Pegar la última", "Paste last"), ShortcutAction::PasteLast, !textos.is_empty(), Accion::PegarUltima));
    if textos.len() > 1 {
        let otras = textos.iter().skip(1).take(8);
        let otras = otras.map(|h| {
            boton(format!("{}  {}", formato::hora(h.created), formato::recorte(&h.text, 44)), Accion::Copiar(h.id))
        });
        v.push(Linea::Sub(t("Copiar otra", "Copy another").into(), otras.collect()));
    }
    v.push(Linea::Raya);
    let motores = EngineID::ALL.into_iter().filter(|m| sirve(e, *m)).map(|m| Linea::Boton {
        texto: formato::motor(m).into(),
        atajo: String::new(),
        activo: true,
        marcado: Some(e.settings.engine == m),
        accion: Accion::Motor(m),
    });
    v.push(Linea::Sub(t("Transcribir con", "Transcribe with").into(), motores.collect()));
    v.push(Linea::Raya);
    v.push(boton(t("Abrir Gorrión", "Open Gorrión"), Accion::Pide(Peticion::Abrir(None))));
    v.push(boton(t("Historial", "History"), Accion::Pide(Peticion::Abrir(Some(Pagina::Historial)))));
    v.push(boton(t("Ajustes", "Settings"), Accion::Pide(Peticion::Abrir(Some(Pagina::Ajustes)))));
    v.push(Linea::Raya);
    v.push(boton(t("Salir", "Quit"), Accion::Pide(Peticion::Salir)));
    v
}

pub fn huella(e: &Estado) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    grabando(e).hash(&mut h);
    (e.settings.interface_language as u8).hash(&mut h);
    e.capabilities.shortcuts_by_desktop.hash(&mut h);
    for a in [ShortcutAction::Toggle, ShortcutAction::PasteLast] {
        if e.capabilities.shortcuts_by_desktop {
            e.shortcut_labels.get(&a).hash(&mut h);
        } else if let Some(s) = e.shortcuts.get(&a) {
            (
                &s.code,
                s.modifiers.ctrl,
                s.modifiers.alt,
                s.modifiers.shift,
                s.modifiers.meta,
            )
                .hash(&mut h);
        }
    }
    e.settings.engine.raw().hash(&mut h);
    for m in EngineID::ALL {
        sirve(e, m).hash(&mut h);
    }
    for item in e.history.iter().filter(|x| !x.text.is_empty()).take(9) {
        (item.id, item.created.timestamp(), item.text.len()).hash(&mut h);
        for c in item.text.chars().take(48) {
            c.hash(&mut h);
        }
    }
    h.finish()
}

pub fn hacer(m: &dyn Modelo, avisar: &Avisar, a: Accion) {
    match a {
        Accion::Grabar => m.ordenar(Orden::EmpezarOParar),
        Accion::Cancelar => m.ordenar(Orden::Cancelar),
        Accion::CopiarUltima => m.ordenar(Orden::CopiarUltimo),
        Accion::PegarUltima => m.ordenar(Orden::PegarUltimo),
        Accion::Copiar(id) => m.ordenar(Orden::Copiar(id)),
        Accion::Motor(id) => elegir(m, id),
        Accion::Pide(p) => avisar(p),
        Accion::Nada => {}
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Icono {
    pub graba: bool,
    pub color: [u8; 3],
}

impl Icono {
    pub fn de(e: &Estado) -> Self {
        let c = tema::Acento::de(&e.settings.accent).color();
        Self { graba: grabando(e), color: [c.r(), c.g(), c.b()] }
    }

    pub fn rotulo(self) -> &'static str {
        if self.graba { t("Gorrión grabando", "Gorrión recording") } else { "Gorrión" }
    }

    pub fn puntos(self, lado: u32, reposo: [u8; 3]) -> Vec<[u8; 4]> {
        static ALFA: OnceLock<Mutex<HashMap<u32, Vec<u8>>>> = OnceLock::new();
        let c = if self.graba { self.color } else { reposo };
        let tabla = ALFA.get_or_init(Default::default);
        let mascara = {
            let mut g = tabla.lock().unwrap_or_else(|e| e.into_inner());
            g.entry(lado)
                .or_insert_with(|| {
                    let Some(i) = tema::original("tinta") else { return vec![0; (lado * lado) as usize] };
                    let k = lado as f32 / i.width().max(i.height()) as f32;
                    let (w, h) = ((i.width() as f32 * k) as u32, (i.height() as f32 * k) as u32);
                    let i = tema::reescalar(i, w, h);
                    let (dx, dy) = ((lado - i.width().min(lado)) / 2, (lado - i.height().min(lado)) / 2);
                    (0..lado * lado)
                        .map(|n| {
                            let (x, y) = ((n % lado).wrapping_sub(dx), (n / lado).wrapping_sub(dy));
                            if x < i.width() && y < i.height() { i.get_pixel(x, y).0[3] } else { 0 }
                        })
                        .collect()
                })
                .clone()
        };
        mascara.into_iter().map(|a| [c[0], c[1], c[2], a]).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::demo::Demo;
    use gorrion_nucleo::idioma::InterfaceLanguage;

    #[test]
    fn el_menu_trae_lo_mismo_que_en_mac() {
        let d = Demo::nueva(InterfaceLanguage::Es);
        let v = menu(&d.estado());
        let nombres: Vec<String> = v
            .iter()
            .map(|l| match l {
                Linea::Boton { texto, .. } | Linea::Sub(texto, _) => texto.clone(),
                Linea::Raya => "-".into(),
            })
            .collect();
        assert_eq!(nombres[0], "Grabar");
        assert_eq!(nombres[3..6], ["Copiar la última", "Pegar la última", "Copiar otra"]);
        assert_eq!(nombres[nombres.len() - 5..], ["Abrir Gorrión", "Historial", "Ajustes", "-", "Salir"]);
        assert!(v.iter().any(|l| matches!(l, Linea::Sub(n, m) if n == "Transcribir con" && !m.is_empty())));
    }

    #[test]
    fn el_icono_se_tine_al_grabar() {
        let p = Icono { graba: true, color: [255, 90, 23] }.puntos(22, [0; 3]);
        assert_eq!(p.len(), 22 * 22);
        assert!(p.iter().filter(|c| c[3] > 200).count() > 40);
        assert!(p.iter().all(|c| c[..3] == [255, 90, 23]));
    }
}
