use crate::interfaz::isla::EstadoIsla;
use gorrion_nucleo::contrato::{DictationPhase, Estado, Notice};

/// ARQUITECTURA: qué enseña la isla y cuándo, sin ventanas ni relojes de verdad. `ahora` va en segundos.
pub struct Control {
    pub isla: EstadoIsla,
    pendientes: Vec<Notice>,
    visto: u64,
    mostrado: f64,
    cierre: Option<f64>,
    fase: DictationPhase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cambio {
    pub visible: bool,
    pub inicio: bool,
    pub fin: bool,
    pub quitar: bool,
}

fn importa(n: &Notice) -> bool {
    match n {
        Notice::Failed { .. } | Notice::NoSpeech => true,
        Notice::Delivered { pasted, fallback, incomplete, .. } => *incomplete || !pasted || fallback.is_some(),
        _ => false,
    }
}

fn espera(n: &Notice) -> bool {
    matches!(n, Notice::Cancelled(_)) || importa(n)
}

fn dura(n: &Notice, e: &Estado) -> f64 {
    match n {
        Notice::Delivered { incomplete: true, .. } => 4.0,
        Notice::Delivered { pasted: true, fallback: None, .. } => 1.1,
        Notice::Cancelled(id) if e.history.iter().any(|h| h.id == *id && h.duration > 60.0) => 12.0,
        Notice::Cancelled(_) => 4.0,
        Notice::Failed { .. } => 7.0,
        Notice::Delivered { .. } => 2.6,
        _ => 2.4,
    }
}

impl Control {
    pub fn nuevo(visto: u64) -> Self {
        Self {
            isla: EstadoIsla::default(),
            pendientes: Vec::new(),
            visto,
            mostrado: f64::NEG_INFINITY,
            cierre: None,
            fase: DictationPhase::Idle,
        }
    }

    fn reciente(&self, ahora: f64) -> Option<Notice> {
        self.isla.aviso.clone().filter(|n| importa(n) && ahora - self.mostrado < 2.0)
    }

    fn presentar(&mut self, n: Notice, atrasado: bool, e: &Estado, ahora: f64) {
        self.cierre = Some(ahora + dura(&n, e));
        self.mostrado = ahora;
        self.isla.aviso = Some(n.clone());
        self.isla.ultimo = Some(n);
        self.isla.atrasado = atrasado;
    }

    // CRÍTICO: un aviso que llega con otro dictado en marcha espera su turno; si se descarta, un fallo pasa sin que nadie lo vea.
    fn recibir(&mut self, n: Notice, escucha: bool, e: &Estado, ahora: f64) {
        if e.phase == DictationPhase::Idle {
            self.pendientes.retain(espera);
            if let Some(a) = self.reciente(ahora) {
                self.pendientes.insert(0, a);
            }
            self.presentar(n, false, e, ahora);
        } else if n == Notice::NoMicrophoneSignal && escucha {
            self.isla.sin_senal = true;
        } else if espera(&n) {
            self.pendientes.push(n);
        } else if !escucha {
            self.pendientes.retain(espera);
            self.pendientes.insert(0, n);
        }
    }

    pub fn paso(&mut self, e: &Estado, nivel: f32, ahora: f64) -> Cambio {
        let mut c = Cambio::default();
        let escucha = matches!(e.phase, DictationPhase::Starting | DictationPhase::Recording { .. });
        let grababa = matches!(self.fase, DictationPhase::Recording { .. });
        c.inicio = !grababa && matches!(e.phase, DictationPhase::Recording { .. });
        c.fin = grababa && matches!(e.phase, DictationPhase::Transcribing { .. });
        self.fase = e.phase;
        for (id, n) in &e.notices {
            if *id > self.visto {
                self.visto = *id;
                self.recibir(n.clone(), escucha, e, ahora);
            }
        }
        if self.isla.sin_senal && (!escucha || nivel > 0.04) {
            self.isla.sin_senal = false;
        }
        if e.phase != DictationPhase::Idle {
            self.cierre = None;
            if let Some(a) = self.reciente(ahora) {
                self.pendientes.insert(0, a);
            }
            self.isla.aviso = None;
            self.isla.ultimo = None;
            if escucha {
                self.pendientes.retain(espera);
            }
            c.visible = true;
            return c;
        }
        if self.isla.aviso.is_some() && self.cierre.is_some_and(|t| ahora >= t) && !self.isla.encima {
            self.isla.aviso = None;
            c.quitar = true;
        }
        if self.isla.aviso.is_none() && !self.pendientes.is_empty() {
            let n = self.pendientes.remove(0);
            self.presentar(n, true, e, ahora);
        }
        c.visible = self.isla.aviso.is_some();
        c
    }

    pub fn cerrar(&mut self) {
        self.isla.aviso = None;
    }

    pub fn oculta(&mut self) {
        self.isla.encima = false;
        self.isla.ultimo = None;
    }

    pub fn despertar(&self, ahora: f64) -> Option<f64> {
        if self.isla.sin_senal {
            return Some(ahora + 0.2);
        }
        let t = self.cierre.filter(|_| self.isla.aviso.is_some())?;
        Some(if t > ahora { t } else { ahora + 0.3 })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use gorrion_nucleo::contrato::{EngineID, RecordingMode};
    use std::time::Instant;
    use uuid::Uuid;

    fn llega(e: &mut Estado, n: Notice) {
        e.notice_id += 1;
        e.notices.push((e.notice_id, n));
    }

    fn graba() -> DictationPhase {
        DictationPhase::Recording { since: Instant::now(), mode: RecordingMode::Toggle }
    }

    fn trabaja() -> DictationPhase {
        DictationPhase::Transcribing { since: Instant::now(), engine: EngineID::ParakeetV3 }
    }

    fn fallo() -> Notice {
        Notice::Failed { entry: None, message: "x".into(), api: None }
    }

    fn pegado() -> Notice {
        Notice::Delivered { words: 3, pasted: true, reason: None, fallback: None, incomplete: false }
    }

    #[test]
    fn un_dictado_normal_suena_y_se_va() {
        let (mut c, mut e) = (Control::nuevo(0), Estado::default());
        assert!(!c.paso(&e, 0.0, 0.0).visible);
        e.phase = DictationPhase::Starting;
        assert_eq!(c.paso(&e, 0.0, 0.1), Cambio { visible: true, ..Default::default() });
        e.phase = graba();
        assert!(c.paso(&e, 0.0, 0.2).inicio);
        assert!(!c.paso(&e, 0.0, 0.3).inicio);
        e.phase = trabaja();
        assert!(c.paso(&e, 0.0, 2.0).fin);
        e.phase = DictationPhase::Idle;
        llega(&mut e, pegado());
        assert!(c.paso(&e, 0.0, 2.5).visible);
        assert!(c.paso(&e, 0.0, 3.5).visible);
        assert_eq!(c.paso(&e, 0.0, 3.7), Cambio { quitar: true, ..Default::default() });
        assert!(c.isla.ultimo.is_some());
    }

    #[test]
    fn un_fallo_durante_otro_dictado_espera_su_turno() {
        let (mut c, mut e) = (Control::nuevo(0), Estado::default());
        e.phase = graba();
        llega(&mut e, fallo());
        c.paso(&e, 0.0, 1.0);
        assert!(c.isla.aviso.is_none());
        e.phase = trabaja();
        c.paso(&e, 0.0, 2.0);
        e.phase = DictationPhase::Idle;
        llega(&mut e, pegado());
        c.paso(&e, 0.0, 3.0);
        assert_eq!(c.isla.aviso, Some(pegado()));
        let r = c.paso(&e, 0.0, 4.2);
        assert!(r.visible && c.isla.atrasado);
        assert_eq!(c.isla.aviso, Some(fallo()));
    }

    #[test]
    fn un_fallo_recien_salido_vuelve_si_se_dicta_encima() {
        let (mut c, mut e) = (Control::nuevo(0), Estado::default());
        llega(&mut e, fallo());
        c.paso(&e, 0.0, 1.0);
        e.phase = graba();
        c.paso(&e, 0.0, 2.0);
        assert!(c.isla.aviso.is_none());
        e.phase = DictationPhase::Idle;
        assert!(c.paso(&e, 0.0, 9.0).visible);
        assert_eq!(c.isla.aviso, Some(fallo()));
    }

    #[test]
    fn dos_avisos_seguidos_se_ven_los_dos() {
        let (mut c, mut e) = (Control::nuevo(0), Estado::default());
        llega(&mut e, fallo());
        llega(&mut e, pegado());
        c.paso(&e, 0.0, 1.0);
        assert_eq!(c.isla.aviso, Some(pegado()));
        c.paso(&e, 0.0, 2.2);
        assert_eq!(c.isla.aviso, Some(fallo()));
    }

    #[test]
    fn no_se_cierra_con_el_raton_encima() {
        let (mut c, mut e) = (Control::nuevo(0), Estado::default());
        llega(&mut e, fallo());
        c.paso(&e, 0.0, 0.0);
        c.isla.encima = true;
        assert!(c.paso(&e, 0.0, 20.0).visible);
        assert_eq!(c.despertar(20.0), Some(20.3));
        c.isla.encima = false;
        assert!(!c.paso(&e, 0.0, 20.3).visible);
    }

    #[test]
    fn micro_sin_senal_hasta_que_se_oye_algo() {
        let (mut c, mut e) = (Control::nuevo(0), Estado::default());
        e.phase = graba();
        llega(&mut e, Notice::NoMicrophoneSignal);
        c.paso(&e, 0.0, 1.0);
        assert!(c.isla.sin_senal);
        c.paso(&e, 0.2, 1.2);
        assert!(!c.isla.sin_senal);
    }

    #[test]
    fn un_cancelado_largo_da_mas_tiempo() {
        let mut e = Estado::default();
        let id = Uuid::from_u128(1);
        assert_eq!(dura(&Notice::Cancelled(id), &e), 4.0);
        e.history = crate::orden::Modelo::estado(&crate::demo::Demo::nueva(gorrion_nucleo::idioma::InterfaceLanguage::Es)).history.clone();
        e.history[0].duration = 90.0;
        assert_eq!(dura(&Notice::Cancelled(e.history[0].id), &e), 12.0);
    }
}
