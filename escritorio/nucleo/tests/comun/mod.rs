#![allow(dead_code)]
use gorrion_nucleo::{
    contrato::*,
    fallo::{Fallo, Res},
    modelo::{Gorrion, Opciones},
    plataforma::*,
    red::{FalloRed, Flujo, Peticion, Red, Respuesta},
    transcripcion::Motor,
};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub fn cierto(segundos: f64, f: impl Fn() -> bool) -> bool {
    let fin = Instant::now() + Duration::from_secs_f64(segundos);
    while Instant::now() < fin {
        if f() {
            return true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    f()
}

pub fn pausa(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

pub fn voz() -> Vec<f32> {
    let raiz = std::env::var("GORRION_MOTOR").expect("GORRION_MOTOR");
    gorrion_nucleo::audio::wav(&std::fs::read(Path::new(&raiz).join("voz.wav")).unwrap()).unwrap()
}

pub fn voz_de(segundos: usize) -> Vec<f32> {
    voz().iter().copied().cycle().take(segundos * 16000).collect()
}

pub struct SinRed;
impl Red for SinRed {
    fn enviar(&self, _: &Peticion) -> Result<Respuesta, FalloRed> {
        Err(FalloRed::SinConexion)
    }
    fn abrir(&self, _: &str, _: u64) -> Result<Flujo, FalloRed> {
        Err(FalloRed::SinConexion)
    }
}

pub struct Falsa {
    pub audio: Mutex<Vec<f32>>,
    pub retraso: Mutex<Duration>,
    pub mudo: AtomicBool,
    pub sin_micro: AtomicBool,
    pub al_soltar: Mutex<Option<Al>>,
    pub aperturas: Mutex<Vec<String>>,
    pub copias: Mutex<Vec<String>>,
    pub pegados: Mutex<Vec<(String, Instant)>>,
    pub hechos: Mutex<Vec<&'static str>>,
    pub respuesta: Mutex<Result<(), Unpasted>>,
    pub pulsadas: AtomicBool,
    pub cancelable: AtomicBool,
    pub seleccion: Mutex<Option<String>>,
    pub claves: Mutex<BTreeMap<APIProvider, String>>,
    pub lecturas: AtomicUsize,
    pub registro: Mutex<Shortcuts>,
}

impl Default for Falsa {
    fn default() -> Self {
        Self {
            audio: Mutex::new(vec![0.1; 16000]),
            retraso: Mutex::default(),
            mudo: AtomicBool::new(false),
            sin_micro: AtomicBool::new(false),
            al_soltar: Mutex::default(),
            aperturas: Mutex::default(),
            copias: Mutex::default(),
            pegados: Mutex::default(),
            hechos: Mutex::default(),
            respuesta: Mutex::new(Ok(())),
            pulsadas: AtomicBool::new(false),
            cancelable: AtomicBool::new(false),
            seleccion: Mutex::default(),
            claves: Mutex::default(),
            lecturas: AtomicUsize::new(0),
            registro: Mutex::default(),
        }
    }
}

pub type Al = Box<dyn FnOnce() + Send>;
struct TomaFalsa(Arc<AtomicBool>, Option<Al>);
impl Toma for TomaFalsa {}
impl Drop for TomaFalsa {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
        if let Some(f) = self.1.take() {
            f();
        }
    }
}

impl Microfonos for Falsa {
    fn lista(&self) -> Vec<AudioDevice> {
        vec![AudioDevice { id: "elegido".into(), name: "Micro".into() }]
    }
    fn abrir(&self, id: Option<&str>, mut recibir: Recibir, _: Avisar) -> Res<Box<dyn Toma>> {
        self.aperturas.lock().unwrap().push(id.unwrap_or("default").into());
        if self.sin_micro.load(Ordering::Relaxed) {
            return Err(Fallo::general());
        }
        let fin = Arc::new(AtomicBool::new(false));
        if let Some(f) = self.al_soltar.lock().unwrap().take() {
            return Ok(Box::new(TomaFalsa(fin, Some(f))));
        }
        let (parar, x, retraso, mudo) = (
            fin.clone(),
            self.audio.lock().unwrap().clone(),
            *self.retraso.lock().unwrap(),
            self.mudo.load(Ordering::Relaxed),
        );
        thread::spawn(move || {
            thread::sleep(retraso);
            if !parar.load(Ordering::Relaxed) && !mudo {
                recibir(&x);
            }
            while !parar.load(Ordering::Relaxed) && !mudo {
                thread::sleep(Duration::from_millis(20));
                recibir(&[0.0; 320]);
            }
        });
        Ok(Box::new(TomaFalsa(fin, None)))
    }
}

impl Altavoz for Falsa {
    fn leer(&self, _: Option<&str>) -> Option<Salida> {
        None
    }
    fn volumen(&self, _: &str, _: f32) -> bool {
        false
    }
    fn silencio(&self, _: &str, _: bool) -> bool {
        false
    }
    fn sonar(&self, x: &[f32], _: usize, _: f32, seguir: &mut dyn FnMut(usize) -> bool) -> Res<()> {
        for i in (0..x.len()).step_by(1600) {
            if !seguir(i) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

impl Teclado for Falsa {
    fn configurar(&self, atajos: &Shortcuts, _: Pulsar) -> BTreeMap<ShortcutAction, ShortcutProblem> {
        *self.registro.lock().unwrap() = atajos.clone();
        BTreeMap::new()
    }
    fn cancelar(&self, atajo: Option<&Shortcut>) -> bool {
        self.cancelable.store(atajo.is_some(), Ordering::Relaxed);
        true
    }
    fn parar(&self) {}
    fn teclas_pulsadas(&self) -> bool {
        self.pulsadas.load(Ordering::Relaxed)
    }
}

impl Entrega for Falsa {
    fn copiar(&self, texto: &str) -> bool {
        self.hechos.lock().unwrap().push("copia");
        self.copias.lock().unwrap().push(texto.into());
        true
    }
    fn pegar(&self) -> Result<(), Unpasted> {
        let r = *self.respuesta.lock().unwrap();
        if r.is_ok() {
            self.hechos.lock().unwrap().push("pega");
            let ultimo = self.copias.lock().unwrap().last().cloned().unwrap_or_default();
            self.pegados.lock().unwrap().push((ultimo, Instant::now()));
        }
        r
    }
    fn seleccion(&self) -> Option<String> {
        self.seleccion.lock().unwrap().clone()
    }
    fn app_activa(&self) -> Option<String> {
        Some("Editor".into())
    }
}

impl Llavero for Falsa {
    fn leer(&self, p: APIProvider) -> Option<String> {
        self.lecturas.fetch_add(1, Ordering::Relaxed);
        self.claves.lock().unwrap().get(&p).cloned()
    }
    fn hay(&self, p: APIProvider) -> bool {
        self.claves.lock().unwrap().contains_key(&p)
    }
    fn guardar(&self, p: APIProvider, clave: Option<&str>) -> Res<()> {
        let mut c = self.claves.lock().unwrap();
        match clave {
            Some(k) => c.insert(p, k.into()),
            None => c.remove(&p),
        };
        Ok(())
    }
}

impl Sesion for Falsa {
    fn arrancar_solo(&self, _: bool) -> Res<()> {
        Ok(())
    }
    fn despierto(&self, _: bool) {}
    fn memoria(&self) -> u64 {
        8 << 30
    }
    fn capacidades(&self) -> Capabilities {
        Capabilities::default()
    }
}

pub fn plataforma(f: &Arc<Falsa>) -> Plataforma {
    Plataforma {
        microfonos: f.clone(),
        altavoz: f.clone(),
        teclado: f.clone(),
        entrega: f.clone(),
        llavero: f.clone(),
        sesion: f.clone(),
    }
}

pub fn abrir(raiz: &Path, f: &Arc<Falsa>, motor: impl FnOnce(&mut Motor) + Send + 'static) -> Gorrion {
    Gorrion::abrir(Opciones {
        raiz: raiz.into(),
        plataforma: plataforma(f),
        red: Arc::new(SinRed),
        fondo: false,
        avisar: Arc::new(|| {}),
        ajustar_motor: Some(Box::new(motor)),
    })
    .unwrap()
}

pub fn dice(texto: &'static str) -> impl FnOnce(&mut Motor) + Send + 'static {
    move |m| m.simulado = Some(Arc::new(move |_, _| Some(Ok(texto.into()))))
}
