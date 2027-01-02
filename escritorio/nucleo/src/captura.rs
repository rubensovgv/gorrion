use crate::{
    contrato::AppSettings,
    fallo::{Corte, Fallo, Res, informe},
    fondo::Fondo,
    idioma::t,
    plataforma::{Avisar, Microfonos, Toma},
};
use std::{
    fs::{File, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::Path,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use uuid::Uuid;

static ORIGEN: LazyLock<Instant> = LazyLock::new(Instant::now);

pub fn ahora() -> f64 {
    ORIGEN.elapsed().as_secs_f64() + 1.0
}

#[derive(Default)]
pub struct Reloj(AtomicU64);

impl Reloj {
    pub fn poner(&self, v: f64) {
        self.0.store(v.to_bits(), Ordering::Release);
    }

    pub fn ver(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Acquire))
    }
}

/// ARQUITECTURA: lectura sin bloqueo desde el bucle de dibujo.
pub struct Medidor {
    celdas: [AtomicU32; 256],
    indice: AtomicUsize,
    pub vivo: Reloj,
    pub senal: AtomicBool,
}

impl Default for Medidor {
    fn default() -> Self {
        Self {
            celdas: [const { AtomicU32::new(0) }; 256],
            indice: AtomicUsize::new(0),
            vivo: Reloj::default(),
            senal: AtomicBool::new(false),
        }
    }
}

impl Medidor {
    pub fn apuntar(&self, nivel: f32) {
        let i = self.indice.load(Ordering::Relaxed);
        self.celdas[i % 256].store((nivel * 6.0).sqrt().min(1.0).to_bits(), Ordering::Relaxed);
        if nivel > 0.0 {
            self.vivo.poner(ahora());
        }
        if nivel > 0.0001 {
            self.senal.store(true, Ordering::Relaxed);
        }
        self.indice.store(i + 1, Ordering::Release);
    }

    pub fn limpiar(&self) {
        self.vivo.poner(0.0);
        self.senal.store(false, Ordering::Relaxed);
        self.indice.store(0, Ordering::Release);
    }

    pub fn total(&self) -> usize {
        self.indice.load(Ordering::Acquire)
    }

    pub fn niveles(&self, cuantos: usize) -> Vec<f32> {
        let fin = self.total() as isize;
        (0..cuantos as isize)
            .map(|k| {
                let n = fin - cuantos as isize + k;
                if n < 0 || n < fin - 256 {
                    0.0
                } else {
                    f32::from_bits(self.celdas[n as usize % 256].load(Ordering::Relaxed))
                }
            })
            .collect()
    }
}

pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// CRÍTICO: lo que no se pudo escribir se queda en memoria y se reintenta en el mismo sitio del archivo.
pub struct Cinta<W: Write + Seek> {
    destino: W,
    pendiente: Vec<u8>,
    escrito: u64,
    fallos: u32,
}

impl<W: Write + Seek> Cinta<W> {
    pub fn nueva(destino: W) -> Self {
        Self { destino, pendiente: Vec::new(), escrito: 0, fallos: 0 }
    }

    pub fn anadir(&mut self, x: &[f32]) -> std::io::Result<()> {
        if self.pendiente.is_empty() && self.fallos == 0 {
            if x.is_empty() {
                return self.destino.flush();
            }
            let mut buf = [0u8; 4096];
            let mut escrito_ahora = 0usize;
            for trozo in x.chunks(1024) {
                let n = trozo.len() * 4;
                for (dst, v) in buf[..n].chunks_exact_mut(4).zip(trozo) {
                    dst.copy_from_slice(&v.to_le_bytes());
                }
                if let Err(e) = self.destino.write_all(&buf[..n]) {
                    self.pendiente.extend(x[escrito_ahora..].iter().flat_map(|v| v.to_le_bytes()));
                    self.fallos = 1;
                    informe("cinta", &e);
                    return Ok(());
                }
                escrito_ahora += trozo.len();
                self.escrito += n as u64;
            }
            return Ok(());
        }
        self.pendiente.extend(x.iter().flat_map(|v| v.to_le_bytes()));
        let hecho = self
            .destino
            .seek(SeekFrom::Start(self.escrito))
            .and_then(|_| self.destino.write_all(&self.pendiente))
            .and_then(|()| self.destino.flush());
        match hecho {
            Ok(()) => {
                self.escrito += self.pendiente.len() as u64;
                self.pendiente.clear();
                if self.pendiente.capacity() > 262_144 {
                    self.pendiente.shrink_to(16_384);
                }
                self.fallos = 0;
                Ok(())
            }
            Err(e) => {
                self.fallos += 1;
                if self.fallos == 1 {
                    informe("cinta", &e);
                }
                if self.fallos >= 60 || x.is_empty() { Err(e) } else { Ok(()) }
            }
        }
    }
}

enum Aviso {
    Cambio(Option<String>),
    Parar,
}

#[derive(Default)]
pub struct Pulso {
    pub abierto: Reloj,
    pub latido: Reloj,
    pub inalambrico: AtomicBool,
    pub parado: AtomicBool,
}

pub struct Captura {
    pub pulso: Arc<Pulso>,
    avisos: Sender<Aviso>,
    hilo: Option<JoinHandle<()>>,
}

pub type AlFallar = Arc<dyn Fn(Fallo) + Send + Sync>;

pub fn hay_sitio(carpeta: &Path) -> Res<()> {
    match espacio(carpeta) {
        Some(libre) if libre < 16 << 20 => Err(Fallo::di(t("Queda poco espacio", "Low disk space"))),
        _ => Ok(()),
    }
}

#[cfg(unix)]
fn espacio(carpeta: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let ruta = std::ffi::CString::new(carpeta.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(ruta.as_ptr(), &mut s) } == 0)
        .then(|| s.f_bavail as u64 * s.f_frsize as u64)
}

#[cfg(windows)]
fn espacio(carpeta: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let ruta: Vec<u16> = carpeta.as_os_str().encode_wide().chain([0]).collect();
    let mut libre = 0u64;
    unsafe {
        windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            windows::core::PCWSTR(ruta.as_ptr()),
            Some(&mut libre),
            None,
            None,
        )
    }
    .ok()?;
    Some(libre)
}

impl Captura {
    pub fn empezar(
        archivo: &Path, settings: &AppSettings, microfonos: Arc<dyn Microfonos>, medidor: Arc<Medidor>,
        fondo: Option<Fondo>, al_fallar: AlFallar,
    ) -> Self {
        let pulso = Arc::new(Pulso::default());
        let (tx, rx) = channel();
        let (p, ruta, s, avisos) = (pulso.clone(), archivo.to_path_buf(), settings.clone(), tx.clone());
        let hilo = thread::Builder::new()
            .name("captura".into())
            .spawn(move || {
                let sesion = Uuid::new_v4();
                let listo = fondo.as_ref().and_then(|f| f.empezar(sesion, s.background_audio));
                let r = grabar(&ruta, s.microphone_id, &*microfonos, medidor, &p, avisos, rx, listo, &al_fallar, || {
                    if let Some(f) = &fondo {
                        f.terminar(sesion);
                    }
                });
                if let Err(e) = r {
                    al_fallar(e);
                }
            })
            .ok();
        Self { pulso, avisos: tx, hilo }
    }

    pub fn cambiar(&self, dispositivo: Option<String>) {
        let _ = self.avisos.send(Aviso::Cambio(dispositivo));
    }

    pub fn parar(mut self) -> Cierre {
        self.pulso.parado.store(true, Ordering::Relaxed);
        let _ = self.avisos.send(Aviso::Parar);
        Cierre(self.hilo.take())
    }
}

pub struct Cierre(Option<JoinHandle<()>>);

impl Cierre {
    pub fn esperar(self) {
        if let Some(h) = self.0 {
            let _ = h.join();
        }
    }
}

type CintaCompartida = Arc<Mutex<Option<Cinta<File>>>>;

#[allow(clippy::too_many_arguments)]
fn grabar(
    ruta: &Path, elegido: Option<String>, microfonos: &dyn Microfonos, medidor: Arc<Medidor>, pulso: &Arc<Pulso>,
    avisos: Sender<Aviso>, ordenes: Receiver<Aviso>, listo: Option<Receiver<()>>, al_fallar: &AlFallar,
    terminar_fondo: impl Fn(),
) -> Res<()> {
    let preparar = || -> Res<CintaCompartida> {
        hay_sitio(ruta.parent().unwrap_or(Path::new(".")))?;
        let archivo = OpenOptions::new().write(true).create_new(true).open(ruta)?;
        Ok(Arc::new(Mutex::new(Some(Cinta::nueva(archivo)))))
    };
    let cinta = match preparar() {
        Ok(c) => c,
        Err(e) => {
            terminar_fondo();
            return Err(e);
        }
    };
    if let Some(rx) = listo {
        let _ = rx.recv_timeout(Duration::from_millis(200));
    }
    let mut dispositivo = elegido;
    let mut intento = 0;
    let mut toma: Option<Box<dyn Toma>> = None;
    loop {
        if pulso.parado.load(Ordering::Relaxed) {
            break;
        }
        if toma.is_none() {
            let pedido = if intento < 2 { dispositivo.as_deref() } else { None };
            match conectar(pedido, microfonos, &medidor, pulso, &avisos, &cinta, al_fallar) {
                Ok(n) => {
                    pulso.inalambrico.store(n.inalambrica(), Ordering::Relaxed);
                    toma = Some(n);
                    intento = 0;
                    pulso.abierto.poner(ahora());
                }
                Err(e) => {
                    informe("micrófono", &e.mensaje());
                    intento = (intento + 1) % 4;
                }
            }
        }
        let espera = if toma.is_some() { Duration::from_secs(3600) } else { Duration::from_millis(500) };
        match ordenes.recv_timeout(espera) {
            Ok(Aviso::Cambio(d)) => {
                dispositivo = d;
                drop(toma.take());
            }
            Ok(Aviso::Parar) => break,
            Err(_) => {}
        }
    }
    terminar_fondo();
    drop(toma);
    if let Some(mut c) = cinta.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let fin = ahora() + 2.0;
        while let Err(e) = c.anadir(&[]).and_then(|()| c.destino.sync_all()) {
            if ahora() > fin {
                return Err(e.into());
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(())
}

fn conectar(
    pedido: Option<&str>, microfonos: &dyn Microfonos, medidor: &Arc<Medidor>, pulso: &Arc<Pulso>,
    avisos: &Sender<Aviso>, cinta: &CintaCompartida, al_fallar: &AlFallar,
) -> Res<Box<dyn Toma>> {
    let (medidor, pulso, cinta, al_fallar) = (medidor.clone(), pulso.clone(), cinta.clone(), al_fallar.clone());
    let valida = Corte::default();
    let cerrada = valida.clone();
    let recibir = Box::new(move |x: &[f32]| {
        if x.is_empty() || pulso.parado.load(Ordering::Relaxed) || cerrada.cortado() {
            return;
        }
        let mut dentro = cinta.lock().unwrap_or_else(|e| e.into_inner());
        let Some(c) = dentro.as_mut() else { return };
        if let Err(e) = c.anadir(x) {
            cerrada.cortar();
            al_fallar(e.into());
            return;
        }
        pulso.latido.poner(ahora());
        medidor.apuntar(rms(x));
    });
    let (avisos, propio) = (avisos.clone(), pedido.map(String::from));
    let una = AtomicBool::new(false);
    let cambio: Avisar = Arc::new(move || {
        if !una.swap(true, Ordering::Relaxed) {
            let _ = avisos.send(Aviso::Cambio(propio.clone()));
        }
    });
    microfonos.abrir(pedido, recibir, cambio)
}
