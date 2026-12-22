pub mod audio;
pub mod entorno;
pub mod equis;
pub mod isla;
pub mod portal;
pub mod sesion;
pub mod virtual_;

use crate::plataforma::{PROPIA, Sistema};
use equis::Equis;
use gorrion_nucleo::{
    contrato::*,
    fallo::Res,
    plataforma::{Avisar, Entrega, Plataforma, Pulsar, Sesion, Teclado},
};
use portal::Portal;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex, atomic::Ordering},
};

pub struct Linux {
    equis: Option<Arc<Equis>>,
    portal: Option<Arc<Portal>>,
    virtual_: Option<virtual_::Virtual>,
    datos: bool,
    wayland: bool,
    escritorio: String,
    cancelar: Mutex<Option<Shortcut>>,
    vela: sesion::Vela,
    pub bandeja: std::sync::atomic::AtomicBool,
}

impl Linux {
    pub fn abrir(datos: &Path) -> Arc<Self> {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        let portal = wayland.then(|| Portal::abrir(datos)).flatten();
        if let Some(p) = portal.as_ref().filter(|p| p.atajos > 0) {
            p.escuchar();
        }
        let escritorio = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        Arc::new(Self {
            equis: Equis::abrir(),
            portal,
            virtual_: wayland.then(virtual_::Virtual::abrir).flatten(),
            datos: wayland && wl_clipboard_rs::utils::is_primary_selection_supported().is_ok(),
            wayland,
            escritorio: escritorio.rsplit(':').next().unwrap_or("").to_string(),
            cancelar: Mutex::default(),
            vela: sesion::Vela::default(),
            bandeja: false.into(),
        })
    }

    fn portal_atajos(&self) -> Option<&Arc<Portal>> {
        self.portal.as_ref().filter(|p| p.atajos > 0)
    }

    fn portal_pegar(&self) -> Option<&Arc<Portal>> {
        self.portal.as_ref().filter(|p| p.remoto > 0 && self.virtual_.is_none())
    }
}

impl crate::plataforma::Propio for Linux {
    fn con_bandeja(&self, si: bool) {
        self.bandeja.store(si, Ordering::Relaxed);
    }
}

impl Teclado for Linux {
    fn configurar(&self, atajos: &Shortcuts, pulsar: Pulsar) -> BTreeMap<ShortcutAction, ShortcutProblem> {
        if self.wayland {
            if let Some(p) = self.portal_atajos() {
                let c = self.cancelar.lock().unwrap_or_else(|e| e.into_inner()).clone();
                p.configurar(atajos, c, pulsar);
            }
            return BTreeMap::new();
        }
        self.equis.as_ref().map(|e| e.configurar(atajos, pulsar)).unwrap_or_default()
    }

    fn preparar_cancelar(&self, atajo: Option<&Shortcut>) {
        *self.cancelar.lock().unwrap_or_else(|e| e.into_inner()) = atajo.cloned();
    }

    fn cancelar(&self, atajo: Option<&Shortcut>) -> bool {
        self.wayland || self.equis.as_ref().is_none_or(|e| e.cancelar(atajo))
    }

    fn parar(&self) {
        if let Some(p) = &self.portal {
            p.parar();
        }
        if let Some(e) = self.equis.as_ref().filter(|_| !self.wayland) {
            e.parar();
        }
    }

    fn teclas_pulsadas(&self) -> bool {
        if self.wayland {
            return self.portal_atajos().is_some_and(|p| p.teclas_pulsadas());
        }
        self.equis.as_ref().is_some_and(|e| e.teclas_pulsadas())
    }

    fn rotulos(&self) -> BTreeMap<ShortcutAction, String> {
        self.portal_atajos().map(|p| p.rotulos()).unwrap_or_default()
    }

    fn al_rotular(&self, f: Avisar) {
        if let Some(p) = self.portal_atajos() {
            p.al_rotular(f);
        }
    }

    fn abrir_ajustes(&self) {
        if let Some(p) = self.portal_atajos() {
            p.abrir_ajustes();
        }
    }
}

impl Entrega for Linux {
    fn copiar(&self, texto: &str) -> bool {
        if self.datos {
            use wl_clipboard_rs::copy::{ClipboardType, MimeType, Options, Source};
            let mut o = Options::new();
            o.clipboard(ClipboardType::Both);
            return o.copy(Source::Bytes(texto.as_bytes().into()), MimeType::Text).is_ok();
        }
        self.equis.as_ref().is_some_and(|e| e.copiar(texto))
    }

    fn pegar(&self) -> Result<(), Unpasted> {
        if PROPIA.load(Ordering::Relaxed) {
            return Err(Unpasted::Own);
        }
        if !self.wayland {
            return self.equis.as_ref().ok_or(Unpasted::Other)?.pegar();
        }
        if let Some(v) = &self.virtual_ {
            return v.pegar();
        }
        self.portal_pegar().ok_or(Unpasted::Other)?.pegar()
    }

    fn seleccion(&self) -> Option<String> {
        if self.datos {
            use std::io::Read;
            use wl_clipboard_rs::paste::{ClipboardType, MimeType, Seat, get_contents};
            let (tubo, _) = get_contents(ClipboardType::Primary, Seat::Unspecified, MimeType::Text).ok()?;
            let mut s = String::new();
            tubo.take(1 << 16).read_to_string(&mut s).ok()?;
            return Some(s);
        }
        self.equis.as_ref()?.seleccion()
    }

    fn app_activa(&self) -> Option<String> {
        self.equis.as_ref().filter(|_| !self.wayland)?.app_activa()
    }

    fn permiso(&self) -> PermissionState {
        self.portal_pegar().map_or(PermissionState::Granted, |p| p.permiso())
    }

    fn pedir_permiso(&self) {
        if let Some(p) = self.portal_pegar() {
            p.pedir_permiso();
        }
    }
}

impl Sesion for Linux {
    fn arrancar_solo(&self, activo: bool) -> Res<()> {
        sesion::arrancar_solo(activo)
    }

    fn despierto(&self, activo: bool) {
        self.vela.poner(activo);
    }

    fn memoria(&self) -> u64 {
        sesion::memoria()
    }

    fn capacidades(&self) -> Capabilities {
        let atajos = if self.wayland { self.portal_atajos().is_some() } else { self.equis.is_some() };
        let sesion = if self.wayland { "Wayland" } else { "X11" };
        Capabilities {
            desktop: format!("{} {sesion}", self.escritorio).trim().into(),
            shortcuts: atajos,
            hold: atajos,
            cancel_key: atajos,
            paste: if self.wayland {
                self.virtual_.is_some() || self.portal_pegar().is_some()
            } else {
                self.equis.as_ref().is_some_and(|e| e.con_extension("XTEST"))
            },
            selection: self.datos || self.equis.is_some(),
            tray: self.bandeja.load(Ordering::Relaxed),
            shortcuts_by_desktop: self.wayland && atajos,
        }
    }
}

pub fn sistema(datos: &Path) -> Sistema {
    let l = Linux::abrir(datos);
    let audio = Arc::new(audio::Audio::default());
    Sistema {
        plataforma: Plataforma {
            microfonos: audio.clone(),
            altavoz: audio,
            teclado: l.clone(),
            entrega: l.clone(),
            llavero: Arc::new(sesion::Secretos),
            sesion: l.clone(),
        },
        propio: l,
    }
}
