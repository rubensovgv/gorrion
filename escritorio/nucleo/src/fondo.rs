use crate::{
    contrato::BackgroundAudio,
    fallo::informe,
    plataforma::{Altavoz, Salida},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

pub const BAJADO: f32 = 0.35;
/// CRÍTICO: algunos auriculares solo tienen 16 escalones; una lectura redondeada no es un cambio del usuario.
const ESCALON: f32 = 0.035;
const ASIENTO: Duration = Duration::from_millis(80);

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Nivel {
    original: f32,
    esperado: f32,
    suelo: f32,
    silencio: bool,
}

enum Orden {
    Empezar(Uuid, BackgroundAudio, Sender<()>),
    Terminar(Uuid),
    Avisar(Sender<()>),
    Cerrar(Sender<()>),
}

/// ARQUITECTURA: un solo hilo toca el volumen. El original se guarda en disco antes de bajarlo, para
/// devolverlo aunque la app muera.
#[derive(Clone)]
pub struct Fondo {
    ordenes: Sender<Orden>,
    factor: Arc<AtomicU32>,
}

struct Obra {
    altavoz: Arc<dyn Altavoz>,
    archivo: PathBuf,
    factor: Arc<AtomicU32>,
    guardado: BTreeMap<String, Nivel>,
    sesion: Option<Uuid>,
    modo: BackgroundAudio,
    actual: Option<String>,
    ignorado: bool,
    esperan: Vec<Sender<()>>,
    listo: Option<Sender<()>>,
    pausa_recuperar: u64,
}

impl Fondo {
    pub fn nuevo(raiz: &Path, altavoz: Arc<dyn Altavoz>) -> Self {
        let (tx, rx) = channel();
        let factor = Arc::new(AtomicU32::new(1f32.to_bits()));
        let mut obra = Obra {
            altavoz,
            archivo: raiz.join("output.json"),
            factor: factor.clone(),
            guardado: BTreeMap::new(),
            sesion: None,
            modo: BackgroundAudio::Keep,
            actual: None,
            ignorado: false,
            esperan: Vec::new(),
            listo: None,
            pausa_recuperar: 3,
        };
        thread::Builder::new().name("fondo".into()).spawn(move || obra.vivir(rx)).ok();
        Self { ordenes: tx, factor }
    }

    pub fn factor(&self) -> f32 {
        f32::from_bits(self.factor.load(Ordering::Relaxed))
    }

    pub fn empezar(&self, sesion: Uuid, modo: BackgroundAudio) -> Option<Receiver<()>> {
        if modo == BackgroundAudio::Keep {
            return None;
        }
        let (tx, rx) = channel();
        self.ordenes.send(Orden::Empezar(sesion, modo, tx)).ok()?;
        Some(rx)
    }

    pub fn terminar(&self, sesion: Uuid) {
        let _ = self.ordenes.send(Orden::Terminar(sesion));
    }

    pub fn esperar_vuelta(&self) {
        let (tx, rx) = channel();
        if self.ordenes.send(Orden::Avisar(tx)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_millis(2500));
        }
    }

    pub fn cerrar(&self) {
        let (tx, rx) = channel();
        if self.ordenes.send(Orden::Cerrar(tx)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_millis(1500));
        }
    }
}

impl Obra {
    fn vivir(&mut self, ordenes: Receiver<Orden>) {
        if let Ok(datos) = std::fs::read(&self.archivo) {
            match serde_json::from_slice(&datos) {
                Ok(v) => self.guardado = v,
                Err(e) => informe("volumen guardado", &e),
            }
            self.recuperar();
        }
        loop {
            let espera = if self.sesion.is_some() {
                Duration::from_millis(250)
            } else if !self.guardado.is_empty() {
                Duration::from_secs(self.pausa_recuperar)
            } else {
                Duration::from_secs(86400)
            };
            match ordenes.recv_timeout(espera) {
                Ok(Orden::Empezar(id, modo, listo)) => {
                    self.pausa_recuperar = 3;
                    self.sesion = Some(id);
                    self.modo = modo;
                    self.listo = Some(listo);
                    self.actual = None;
                    self.vigilar();
                    self.listo = None;
                }
                Ok(Orden::Terminar(id)) if self.sesion == Some(id) => self.terminar(),
                Ok(Orden::Terminar(_)) => {}
                Ok(Orden::Avisar(tx)) => {
                    if self.sesion.is_some() {
                        self.esperan.push(tx);
                    }
                }
                Ok(Orden::Cerrar(tx)) => {
                    self.terminar();
                    let _ = tx.send(());
                    return;
                }
                Err(RecvTimeoutError::Timeout) if self.sesion.is_some() => self.vigilar(),
                Err(RecvTimeoutError::Timeout) => {
                    self.recuperar();
                    self.pausa_recuperar = if self.guardado.is_empty() {
                        3
                    } else {
                        match self.pausa_recuperar {
                            0..=3 => 10,
                            4..=10 => 30,
                            11..=30 => 120,
                            _ => 300,
                        }
                    };
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.terminar();
                    return;
                }
            }
        }
    }

    fn poner_factor(&self, v: f32) {
        self.factor.store(v.to_bits(), Ordering::Relaxed);
    }

    fn persistir(&self) -> bool {
        let hecho = if self.guardado.is_empty() {
            match std::fs::remove_file(&self.archivo) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            let temporal = self.archivo.with_extension("tmp");
            serde_json::to_vec(&self.guardado)
                .map_err(std::io::Error::other)
                .and_then(|d| std::fs::write(&temporal, d))
                .and_then(|()| std::fs::rename(&temporal, &self.archivo))
        };
        hecho.map_err(|e| informe("volumen", &e)).is_ok()
    }

    fn vigilar(&mut self) {
        let Some(s) = self.altavoz.leer(None) else { return };
        if self.actual.as_deref() != Some(&s.uid) {
            if let Some(viejo) = self.actual.take() {
                self.devolver(&viejo, false);
            }
            self.bajar(s);
        } else if !self.ignorado {
            if let Some(s) = self.mano_ajena(s) {
                self.abandonar(&s);
            }
        }
    }

    /// CRÍTICO: PipeWire y PulseAudio tardan unos milisegundos en contar un cambio propio. Sin releer,
    /// ese retraso parece un cambio del usuario y el volumen no vuelve.
    fn mano_ajena(&self, s: Salida) -> Option<Salida> {
        if !self.tocado(&s) {
            return None;
        }
        thread::sleep(ASIENTO);
        self.altavoz.leer(Some(&s.uid)).filter(|s| self.tocado(s))
    }

    fn tocado(&self, s: &Salida) -> bool {
        self.guardado
            .get(&s.uid)
            .is_some_and(|n| (n.esperado - s.volumen).abs() >= ESCALON || n.silencio != s.silencio)
    }

    fn abandonar(&mut self, s: &Salida) {
        self.ignorado = true;
        self.poner_factor(1.0);
        if let Some(n) = self.guardado.remove(&s.uid) {
            if n.silencio && s.silencio {
                self.altavoz.silencio(&s.uid, false);
            }
            if (n.esperado - s.volumen).abs() < ESCALON {
                self.altavoz.volumen(&s.uid, n.original);
            }
        }
        self.persistir();
    }

    fn bajar(&mut self, s: Salida) {
        self.actual = Some(s.uid.clone());
        self.ignorado = s.silencio || s.volumen <= 0.0;
        if self.ignorado {
            return;
        }
        let original = self.guardado.get(&s.uid).map_or(s.volumen, |n| n.original);
        let meta = if self.modo == BackgroundAudio::Mute { 0.0 } else { original * BAJADO };
        self.guardado
            .insert(s.uid.clone(), Nivel { original, esperado: s.volumen, suelo: meta, silencio: false });
        if !self.persistir() {
            self.guardado.remove(&s.uid);
            self.ignorado = true;
            return;
        }
        self.poner_factor(if self.modo == BackgroundAudio::Mute { 0.0 } else { BAJADO });
        self.rampa(&s, meta, if s.suena { 12 } else { 1 });
        if self.modo == BackgroundAudio::Mute && !self.ignorado && self.altavoz.silencio(&s.uid, true) {
            if let Some(n) = self.guardado.get_mut(&s.uid) {
                n.silencio = true;
            }
            self.persistir();
        }
    }

    fn rampa(&mut self, s: &Salida, meta: f32, pasos: u32) {
        let desde = s.volumen;
        let inicio = Instant::now();
        for paso in 1..=pasos {
            let t = paso as f32 / pasos as f32;
            let valor = if paso == pasos { meta } else { desde + (meta - desde) * t * t * (3.0 - 2.0 * t) };
            let Some(n) = self.guardado.get_mut(&s.uid) else { return };
            let previo = std::mem::replace(&mut n.esperado, valor);
            if !self.altavoz.volumen(&s.uid, valor) {
                n.esperado = previo;
                return;
            }
            if paso < pasos {
                thread::sleep(
                    (inicio + Duration::from_millis(15 * paso as u64)).saturating_duration_since(Instant::now()),
                );
                if let Some(ahora) = self.altavoz.leer(Some(&s.uid)) {
                    if let Some(ahora) = self.mano_ajena(ahora) {
                        self.abandonar(&ahora);
                        return;
                    }
                }
            }
        }
    }

    fn terminar(&mut self) {
        self.sesion = None;
        if let Some(uid) = self.actual.take() {
            if !self.ignorado {
                self.subir(&uid);
            }
        }
        self.poner_factor(1.0);
        self.recuperar();
        for tx in self.esperan.drain(..) {
            let _ = tx.send(());
        }
    }

    fn subir(&mut self, uid: &str) {
        let (Some(n), Some(s)) = (self.guardado.get(uid).copied(), self.altavoz.leer(Some(uid))) else {
            return;
        };
        if let Some(s) = self.mano_ajena(s.clone()) {
            return self.abandonar(&s);
        }
        if n.silencio && self.altavoz.silencio(uid, false) {
            if let Some(n) = self.guardado.get_mut(uid) {
                n.silencio = false;
            }
        }
        self.rampa(&s, n.original, if s.suena { 20 } else { 1 });
        if !self.ignorado {
            self.guardado.remove(uid);
            self.persistir();
        }
    }

    fn devolver(&mut self, uid: &str, recuperando: bool) {
        let (Some(n), Some(s)) = (self.guardado.get(uid).copied(), self.altavoz.leer(Some(uid))) else {
            return;
        };
        if n.silencio && s.silencio && !self.altavoz.silencio(uid, false) {
            return;
        }
        let nuestro = (n.esperado - s.volumen).abs() < ESCALON
            || (recuperando && s.volumen > n.suelo - ESCALON && s.volumen < n.original + ESCALON);
        if nuestro && !self.altavoz.volumen(uid, n.original) {
            return;
        }
        self.guardado.remove(uid);
        self.persistir();
    }

    fn recuperar(&mut self) {
        for uid in self.guardado.keys().cloned().collect::<Vec<_>>() {
            self.devolver(&uid, true);
        }
    }
}
