use crate::{
    almacen::{Almacen, etiqueta},
    anticipo::Anticipo,
    audio,
    captura::{Captura, Cierre, Medidor, ahora, hay_sitio, rms},
    catalogo::Catalogo,
    contrato::*,
    fallo::{Corte, Fallo, Res, informe},
    fondo::Fondo,
    idioma::{self, t},
    palabras::{self, clave},
    plataforma::{Plataforma, Toma},
    red::Red,
    totales::Totales,
    transcripcion::{Motor, Transcript},
    voz,
};
use chrono::{DateTime, Local as Zona, Utc};
use std::{
    cmp::Ordering as Orden,
    collections::{BTreeMap, BinaryHeap, HashMap, HashSet, VecDeque},
    path::Path,
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicU32, AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

type Paso = Box<dyn FnOnce(&mut Modelo) + Send>;

struct Cita {
    cuando: Instant,
    turno: u64,
    paso: Paso,
}

impl PartialEq for Cita {
    fn eq(&self, o: &Self) -> bool {
        self.turno == o.turno
    }
}
impl Eq for Cita {}
impl PartialOrd for Cita {
    fn partial_cmp(&self, o: &Self) -> Option<Orden> {
        Some(self.cmp(o))
    }
}
impl Ord for Cita {
    fn cmp(&self, o: &Self) -> Orden {
        (o.cuando, o.turno).cmp(&(self.cuando, self.turno))
    }
}

enum Mensaje {
    Ya(Paso),
    Luego(Instant, Paso),
    Publicado(Sender<()>),
    Fin(Sender<()>),
}

#[derive(Clone)]
struct Buzon(Sender<Mensaje>);

impl Buzon {
    fn ya(&self, f: impl FnOnce(&mut Modelo) + Send + 'static) {
        let _ = self.0.send(Mensaje::Ya(Box::new(f)));
    }

    fn en(&self, segundos: f64, f: impl FnOnce(&mut Modelo) + Send + 'static) {
        let _ = self.0.send(Mensaje::Luego(Instant::now() + Duration::from_secs_f64(segundos), Box::new(f)));
    }
}

#[derive(Clone)]
struct Encargo {
    token: Uuid,
    id: Uuid,
    settings: AppSettings,
    entregar: bool,
    anticipo: Option<Arc<Anticipo>>,
    cierre: Option<Arc<Mutex<Option<Receiver<()>>>>>,
    rescate: Option<EngineID>,
}

struct Pendiente {
    encargo: Encargo,
    texto: String,
    resultado: Transcript,
    limite: Instant,
    tope: Instant,
}

struct Prueba {
    token: Uuid,
    toma: Option<Box<dyn Toma>>,
    muestras: Arc<Mutex<Vec<f32>>>,
    corte: Corte,
    repitiendo: bool,
}

pub struct Modelo {
    e: Estado,
    buzon: Buzon,
    almacen: Almacen,
    p: Plataforma,
    motor: Motor,
    fondo: Option<Fondo>,
    medidor: Arc<Medidor>,
    totales: Totales,
    handy: Vec<String>,
    en_marcha: bool,
    capturando_atajo: bool,
    descargas: HashMap<EngineID, Corte>,
    activa: Option<HistoryEntry>,
    captura: Option<Captura>,
    ultimo_cierre: Option<Arc<Mutex<Option<Receiver<()>>>>>,
    anticipo: Option<Arc<Anticipo>>,
    adelanto: Corte,
    generacion: Uuid,
    pulsado: Option<Instant>,
    pulsado_empezo: bool,
    terminar_al_empezar: bool,
    vigila: Vigila,
    tardias: Vec<HistoryEntry>,
    cola: VecDeque<Encargo>,
    actual: Option<(Encargo, Corte)>,
    entregas: VecDeque<Pendiente>,
    pausa_entrega: Option<Instant>,
    prueba: Option<Prueba>,
    reproduce: Option<Corte>,
    progreso: Arc<AtomicU32>,
    salto: Arc<AtomicU64>,
    reposo: u64,
    dia: chrono::NaiveDate,
}

#[derive(Default)]
struct Vigila {
    inicio: f64,
    primero: Option<f64>,
    avisado: bool,
    reintentos: u32,
    disco: f64,
}

/// ARQUITECTURA: todo el estado vive en un hilo. La interfaz lee copias y manda órdenes; nunca espera.
#[derive(Clone)]
pub struct Gorrion {
    buzon: Buzon,
    estado: Arc<RwLock<Arc<Estado>>>,
    medidor: Arc<Medidor>,
    fondo: Option<Fondo>,
    raiz: std::path::PathBuf,
}

pub struct Opciones {
    pub raiz: std::path::PathBuf,
    pub plataforma: Plataforma,
    pub red: Arc<dyn Red>,
    pub fondo: bool,
    pub avisar: Arc<dyn Fn() + Send + Sync>,
    pub ajustar_motor: Option<Box<dyn FnOnce(&mut Motor) + Send>>,
}

pub fn atajos_iniciales() -> Shortcuts {
    let m = |ctrl, alt, shift| Modifiers { ctrl, alt, shift, meta: false };
    let a = |code: &str, modifiers| Shortcut { code: code.into(), modifiers };
    BTreeMap::from([
        (ShortcutAction::Toggle, a("Space", m(true, false, false))),
        (ShortcutAction::Hold, a("Space", m(true, false, false))),
        (ShortcutAction::AddToDictionary, a("Space", m(true, false, true))),
        (ShortcutAction::PasteLast, a("KeyV", m(true, true, false))),
        (ShortcutAction::Cancel, a("Escape", m(false, false, true))),
    ])
}

impl Gorrion {
    pub fn abrir(o: Opciones) -> Res<Self> {
        let almacen = Almacen::abrir(&o.raiz)?;
        let settings = almacen.ajustes()?;
        idioma::usar(settings.interface_language);
        let terms: Vec<DictionaryTerm> = almacen.leer("terms", Vec::new())?;
        let shortcuts = almacen.leer("shortcuts", atajos_iniciales()).unwrap_or_else(|_| atajos_iniciales());
        let totales: Totales = almacen.leer("totals", Totales::default())?;
        let history = almacen.historial()?;
        let llavero = o.plataforma.llavero.clone();
        let mut motor = Motor::nuevo(Catalogo::nuevo(&o.raiz), o.red, Arc::new(move |p| llavero.leer(p)));
        if let Some(f) = o.ajustar_motor {
            f(&mut motor);
        }
        let fondo = o.fondo.then(|| Fondo::nuevo(&o.raiz, o.plataforma.altavoz.clone()));
        let (tx, rx) = channel();
        let buzon = Buzon(tx);
        let medidor = Arc::new(Medidor::default());
        let mut m = Modelo {
            e: Estado {
                stats: totales.resumen(),
                models: motor.catalogo.modelos(),
                api_keys: APIProvider::ALL.into_iter().map(|p| (p, APIKeyState::Missing)).collect(),
                capabilities: o.plataforma.sesion.capacidades(),
                history,
                terms,
                settings,
                shortcuts,
                ..Estado::default()
            },
            buzon: buzon.clone(),
            almacen,
            p: o.plataforma,
            motor,
            fondo: fondo.clone(),
            medidor: medidor.clone(),
            totales,
            handy: palabras::handy(),
            en_marcha: false,
            capturando_atajo: false,
            descargas: HashMap::new(),
            activa: None,
            captura: None,
            ultimo_cierre: None,
            anticipo: None,
            adelanto: Corte::default(),
            generacion: Uuid::new_v4(),
            pulsado: None,
            pulsado_empezo: false,
            terminar_al_empezar: false,
            vigila: Vigila::default(),
            tardias: Vec::new(),
            cola: VecDeque::new(),
            actual: None,
            entregas: VecDeque::new(),
            pausa_entrega: None,
            prueba: None,
            reproduce: None,
            progreso: Arc::default(),
            salto: Arc::new(AtomicU64::new(u64::MAX)),
            reposo: 0,
            dia: Zona::now().date_naive(),
        };
        m.contar_handy();
        let estado = Arc::new(RwLock::new(Arc::new(m.e.clone())));
        let publico = estado.clone();
        thread::Builder::new().name("modelo".into()).spawn(move || m.vivir(rx, publico, o.avisar))?;
        Ok(Self { buzon, estado, medidor, fondo, raiz: o.raiz })
    }

    pub fn estado(&self) -> Arc<Estado> {
        self.estado.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn medidor(&self) -> &Medidor {
        &self.medidor
    }

    pub fn factor_salida(&self) -> f32 {
        self.fondo.as_ref().map_or(1.0, Fondo::factor)
    }

    pub fn esperar_salida(&self) {
        if let Some(f) = &self.fondo {
            f.esperar_vuelta();
        }
    }

    pub fn arrancar(&self) {
        self.buzon.ya(Modelo::arrancar);
    }

    pub fn al_dia(&self) {
        let (tx, rx) = channel();
        let _ = self.buzon.0.send(Mensaje::Publicado(tx));
        let _ = rx.recv_timeout(Duration::from_secs(10));
    }

    pub fn cerrar(&self) {
        let (tx, rx) = channel();
        if self.buzon.0.send(Mensaje::Fin(tx)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_secs(6));
        }
    }

    pub fn empezar_o_parar(&self) {
        self.buzon.ya(Modelo::empezar_o_parar);
    }

    pub fn tecla(&self, accion: ShortcutAction, abajo: bool, cuando: Instant) {
        self.buzon.ya(move |m| m.tecla(accion, abajo, cuando));
    }

    pub fn terminar(&self) {
        self.buzon.ya(Modelo::terminar);
    }

    pub fn cancelar(&self) {
        self.buzon.ya(Modelo::cancelar);
    }

    pub fn quitar_aviso(&self) {
        self.buzon.ya(|m| m.e.notice = None);
    }

    pub fn ajustar(&self, f: impl FnOnce(&mut AppSettings) + Send + 'static) {
        self.buzon.ya(move |m| {
            let mut s = m.e.settings.clone();
            f(&mut s);
            m.ajustar(s);
        });
    }

    pub fn copiar(&self, id: Uuid) {
        self.buzon.ya(move |m| {
            if let Some(e) = m.e.history.iter().find(|e| e.id == id && !e.text.is_empty()) {
                m.p.entrega.copiar(&e.text);
            }
        });
    }

    pub fn copiar_ultimo(&self) {
        self.buzon.ya(|m| {
            if let Some(texto) = m.ultimo() {
                m.p.entrega.copiar(&texto);
            }
        });
    }

    pub fn pegar_ultimo(&self) {
        self.buzon.ya(Modelo::pegar_ultimo);
    }

    pub fn retranscribir(&self, id: Uuid, motor: Option<EngineID>) {
        self.buzon.ya(move |m| m.retranscribir(id, motor));
    }

    pub fn reproducir(&self, id: Uuid) {
        self.buzon.ya(move |m| m.reproducir(id));
    }

    pub fn saltar(&self, fraccion: f64) {
        self.buzon.ya(move |m| m.saltar(fraccion));
    }

    pub fn borrar(&self, id: Uuid) {
        self.buzon.ya(move |m| m.borrar(id));
    }

    pub fn onda(&self, id: Uuid, cubos: usize, lista: impl FnOnce(Vec<f32>) + Send + 'static) {
        let archivo = self.raiz.join(format!("{id}.pcm"));
        thread::spawn(move || {
            if cubos == 0 {
                return lista(Vec::new());
            }
            let Ok(mut f) = std::fs::File::open(&archivo) else { return lista(Vec::new()) };
            let total = f.metadata().map(|m| (m.len() / 4) as usize).unwrap_or(0);
            if total == 0 {
                return lista(Vec::new());
            }
            let mut picos = vec![0f32; cubos];
            let mut buf = [0u8; 65536];
            let mut sobra = 0usize;
            let mut idx = 0usize;
            loop {
                let Ok(n) = std::io::Read::read(&mut f, &mut buf[sobra..]) else { break };
                if n == 0 {
                    break;
                }
                let lleno = sobra + n;
                let usado = lleno & !3;
                for b in buf[..usado].chunks_exact(4) {
                    if idx >= total {
                        break;
                    }
                    let v = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                    if v.is_finite() {
                        let cubo = ((idx as u128 * cubos as u128) / total as u128) as usize;
                        if cubo < cubos {
                            let a = v.abs();
                            if a > picos[cubo] {
                                picos[cubo] = a;
                            }
                        }
                    }
                    idx += 1;
                }
                sobra = lleno - usado;
                if sobra > 0 {
                    buf.copy_within(usado..lleno, 0);
                }
            }
            lista(picos);
        });
    }

    pub fn anadir_termino(&self, texto: &str) {
        let texto = texto.to_string();
        self.buzon.ya(move |m| {
            m.anadir_termino(&texto);
        });
    }

    pub fn poner_termino(&self, termino: DictionaryTerm) {
        self.buzon.ya(move |m| {
            let nuevo = termino.term.trim().to_lowercase();
            let repetido = m.e.terms.iter().any(|t| t.id != termino.id && t.term.to_lowercase() == nuevo);
            if nuevo.is_empty() || repetido {
                return;
            }
            match m.e.terms.iter_mut().find(|t| t.id == termino.id) {
                Some(t) => *t = termino,
                None => m.e.terms.insert(0, termino),
            }
            m.guardar_terminos();
        });
    }

    pub fn borrar_termino(&self, id: Uuid) {
        self.buzon.ya(move |m| {
            m.e.terms.retain(|t| t.id != id);
            m.guardar_terminos();
        });
    }

    pub fn importar_handy(&self) {
        self.buzon.ya(|m| {
            for palabra in m.handy.clone() {
                if !m.conocido(&palabra) {
                    m.e.terms.push(DictionaryTerm::new(&palabra));
                }
            }
            m.guardar_terminos();
        });
    }

    pub fn instalar(&self, id: EngineID) {
        self.buzon.ya(move |m| m.instalar(id));
    }

    pub fn cancelar_descarga(&self, id: EngineID) {
        self.buzon.ya(move |m| {
            if let Some(c) = m.descargas.get(&id) {
                c.cortar();
            }
        });
    }

    pub fn desinstalar(&self, id: EngineID) {
        self.buzon.ya(move |m| m.desinstalar(id));
    }

    pub fn poner_atajo(&self, atajo: Option<Shortcut>, accion: ShortcutAction) {
        self.buzon.ya(move |m| {
            match atajo {
                Some(a) => m.e.shortcuts.insert(accion, a),
                None => m.e.shortcuts.remove(&accion),
            };
            let r = m.almacen.guardar("shortcuts", &m.e.shortcuts);
            m.anotar(r);
            m.registrar();
        });
    }

    pub fn capturar_atajo(&self, activo: bool) {
        self.buzon.ya(move |m| {
            m.capturando_atajo = activo;
            m.pulsado = None;
            m.pulsado_empezo = false;
            if activo {
                m.p.teclado.parar();
            } else {
                m.registrar();
            }
        });
    }

    pub fn atajos_del_escritorio(&self) {
        self.buzon.ya(|m| m.p.teclado.abrir_ajustes());
    }

    pub fn cargar_claves(&self) {
        self.buzon.ya(Modelo::cargar_claves);
    }

    pub fn poner_clave(&self, provider: APIProvider, clave: String) {
        self.buzon.ya(move |m| m.poner_clave(provider, clave));
    }

    pub fn quitar_clave(&self, provider: APIProvider) {
        self.buzon.ya(move |m| match m.p.llavero.guardar(provider, None) {
            Ok(()) => {
                m.e.api_keys.insert(provider, APIKeyState::Missing);
            }
            Err(e) => m.anotar(Err(e)),
        });
    }

    pub fn probar_microfono(&self) {
        self.buzon.ya(Modelo::probar_microfono);
    }

    pub fn pedir_microfono(&self) {
        self.buzon.ya(|m| {
            m.p.microfonos.pedir_permiso();
            m.refrescar();
        });
    }

    pub fn pedir_pegado(&self) {
        self.buzon.ya(|m| {
            let (entrega, buzon) = (m.p.entrega.clone(), m.buzon.clone());
            thread::spawn(move || {
                entrega.pedir_permiso();
                buzon.ya(Modelo::refrescar);
            });
        });
    }

    pub fn refrescar(&self) {
        self.buzon.ya(Modelo::refrescar);
    }
}

fn contar(texto: &str) -> usize {
    let words: Vec<String> = texto.split_whitespace().map(clave).filter(|w| !w.is_empty()).collect();
    let (mut i, mut total) = (0, 0);
    while i < words.len() {
        let length = (1..=96.min((words.len() - i) / 2))
            .find(|n| words[i..i + n] == words[i + n..i + 2 * n])
            .unwrap_or(1);
        let phrase = &words[i..i + length];
        total += length;
        i += length;
        while i + length <= words.len() && words[i..i + length] == *phrase {
            i += length;
        }
    }
    total
}

impl Modelo {
    fn vivir(
        mut self, rx: Receiver<Mensaje>, publico: Arc<RwLock<Arc<Estado>>>, avisar: Arc<dyn Fn() + Send + Sync>,
    ) {
        let mut citas: BinaryHeap<Cita> = BinaryHeap::new();
        let mut turno = 0;
        loop {
            let mut esperan = Vec::new();
            let espera = citas
                .peek()
                .map_or(Duration::from_secs(3600), |c| c.cuando.saturating_duration_since(Instant::now()));
            let mut paso = match rx.recv_timeout(espera) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return self.cerrar(),
            };
            while let Some(m) = paso {
                match m {
                    Mensaje::Ya(f) => f(&mut self),
                    Mensaje::Luego(cuando, paso) => {
                        turno += 1;
                        citas.push(Cita { cuando, turno, paso });
                    }
                    Mensaje::Publicado(tx) => esperan.push(tx),
                    Mensaje::Fin(tx) => {
                        self.cerrar();
                        let _ = tx.send(());
                        return;
                    }
                }
                paso = rx.try_recv().ok();
            }
            while citas.peek().is_some_and(|c| c.cuando <= Instant::now()) {
                if let Some(c) = citas.pop() {
                    (c.paso)(&mut self);
                }
            }
            let cambia = **publico.read().unwrap_or_else(|e| e.into_inner()) != self.e;
            if cambia {
                *publico.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(self.e.clone());
                avisar();
            }
            for tx in esperan {
                let _ = tx.send(());
            }
        }
    }

    fn avisa(&mut self, n: Notice) {
        self.e.notice_id += 1;
        self.e.notices.push((self.e.notice_id, n.clone()));
        let sobran = self.e.notices.len().saturating_sub(16);
        self.e.notices.drain(..sobran);
        self.e.notice = Some(n);
    }

    fn avisa_fallo(&mut self, entry: Option<Uuid>, e: &Fallo) {
        self.avisa(Notice::Failed { entry, message: e.mensaje(), api: e.api() });
    }

    fn anotar(&mut self, r: Res<()>) {
        if let Err(e) = r {
            self.avisa_fallo(None, &e);
        }
    }

    fn arrancar(&mut self) {
        if self.en_marcha {
            return;
        }
        self.en_marcha = true;
        self.refrescar();
        if self.e.settings.engine == EngineID::ParakeetV3 {
            self.precargar();
        }
        self.recuperar();
        let buzon = self.buzon.clone();
        self.p.teclado.al_rotular(Arc::new(move || buzon.ya(Modelo::rotular)));
        self.registrar();
        self.ver_claves();
        self.latir_dia();
    }

    fn latir_dia(&mut self) {
        let ahora = Zona::now();
        let hoy = ahora.date_naive();
        if hoy != self.dia {
            self.dia = hoy;
            self.guardar_historial(None);
        }
        self.e.capabilities = self.p.sesion.capacidades();
        let espera = hoy
            .succ_opt()
            .and_then(|d| d.and_hms_opt(0, 0, 1))
            .and_then(|n| n.and_local_timezone(Zona).earliest())
            .map(|m| (m.timestamp() - ahora.timestamp()).clamp(1, 86400) as f64)
            .unwrap_or(3600.0);
        self.buzon.en(espera, Self::latir_dia);
    }

    fn cerrar(&mut self) {
        self.parar_prueba();
        self.parar_reproduccion();
        self.adelanto.cortar();
        self.en_marcha = false;
        self.p.teclado.parar();
        for c in self.descargas.values() {
            c.cortar();
        }
        if let Some((_, c)) = self.actual.take() {
            c.cortar();
        }
        let cierre = self.captura.take().map(Captura::parar);
        if let Some(f) = &self.fondo {
            f.cerrar();
        }
        if let Some(c) = cierre {
            c.esperar();
        }
        if let Some(mut e) = self.activa.take() {
            let archivo = self.almacen.audio(e.id);
            e.duration = audio::duracion(&archivo);
            if e.duration > 0.0 {
                e.status = EntryStatus::Pending;
                self.e.history.insert(0, e);
                self.guardar_historial(None);
            } else {
                let _ = std::fs::remove_file(archivo);
            }
        }
        self.motor.local.vaciar();
        voz::vaciar();
        palabras::vaciar();
        self.p.sesion.despierto(false);
    }

    fn refrescar(&mut self) {
        self.e.microphone_permission = self.p.microfonos.permiso();
        self.e.paste_permission = self.p.entrega.permiso();
        self.e.microphones = self.p.microfonos.lista();
        self.e.capabilities = self.p.sesion.capacidades();
        self.rotular();
    }

    fn rotular(&mut self) {
        let mut r = self.p.teclado.rotulos();
        let de = |a| self.e.shortcuts.get(&a);
        if de(ShortcutAction::Hold).is_some() && de(ShortcutAction::Hold) == de(ShortcutAction::Toggle) {
            if let Some(x) = r.get(&ShortcutAction::Toggle).cloned() {
                r.insert(ShortcutAction::Hold, x);
            }
        }
        self.e.shortcut_labels = r;
    }

    /// SEGURIDAD: al arrancar solo se mira si hay clave. No se lee, no se comprueba y no sale nada del equipo.
    fn ver_claves(&self) {
        let (llavero, buzon) = (self.p.llavero.clone(), self.buzon.clone());
        thread::spawn(move || {
            for p in APIProvider::ALL.into_iter().filter(|p| llavero.hay(*p)) {
                buzon.ya(move |m| {
                    if m.e.api_keys.get(&p) == Some(&APIKeyState::Missing) {
                        m.e.api_keys.insert(p, APIKeyState::Unverified);
                    }
                });
            }
        });
    }

    fn precargar(&mut self) {
        let id = self.e.settings.engine;
        if self.motor.simulado.is_some()
            || !self.e.models.iter().any(|m| m.id == id && m.state == ModelState::Installed)
        {
            return;
        }
        let (local, ruta, buzon) = (self.motor.local.clone(), self.motor.catalogo.ruta(id), self.buzon.clone());
        thread::spawn(move || {
            if let Err(e) = local.preparar(id, &ruta) {
                informe("precarga", &e.mensaje());
            }
            buzon.ya(Modelo::programar_reposo);
        });
    }

    fn ocupado(&self) -> bool {
        self.activa.is_some()
            || self.actual.is_some()
            || !self.cola.is_empty()
            || self.e.phase == DictationPhase::Starting
    }

    fn programar_reposo(&mut self) {
        self.reposo += 1;
        if self.ocupado() {
            return;
        }
        let turno = self.reposo;
        let espera = if self.p.sesion.memoria() > 9 << 30 { 1200.0 } else { 300.0 };
        self.buzon.en(espera, move |m| {
            if m.reposo == turno && !m.ocupado() {
                m.motor.local.vaciar();
                voz::vaciar();
                palabras::vaciar();
                crate::local::soltar_memoria();
            }
        });
    }

    fn actividad(&mut self) {
        self.programar_reposo();
        self.p.sesion.despierto(self.activa.is_some() || self.actual.is_some() || !self.cola.is_empty());
    }

    fn ajustar(&mut self, nuevo: AppSettings) {
        let viejo = std::mem::replace(&mut self.e.settings, nuevo.clone());
        if viejo == nuevo {
            return;
        }
        idioma::usar(nuevo.interface_language);
        let r = self.almacen.guardar("settings", &nuevo);
        self.anotar(r);
        if viejo.launch_at_login != nuevo.launch_at_login {
            if let Err(e) = self.p.sesion.arrancar_solo(nuevo.launch_at_login) {
                self.e.settings.launch_at_login = viejo.launch_at_login;
                let r = self.almacen.guardar("settings", &self.e.settings);
                self.anotar(r);
                self.avisa_fallo(None, &e);
            }
        }
        if viejo.engine != nuevo.engine || viejo.language != nuevo.language {
            self.adelanto.cortar();
            self.anticipo = None;
        }
        if viejo.engine != nuevo.engine && !self.ocupado() {
            self.motor.local.vaciar();
        }
        if viejo.interface_language != nuevo.interface_language {
            self.recargar_modelos();
            for e in &mut self.e.history {
                e.error = e.error.as_deref().map(etiqueta);
            }
        }
        if viejo.history_limit != nuevo.history_limit {
            self.guardar_historial(None);
        }
        if viejo.microphone_id != nuevo.microphone_id {
            if self.prueba.is_some() {
                self.conectar_prueba();
            }
            if let Some(c) = &self.captura {
                c.cambiar(nuevo.microphone_id);
            }
        }
    }

    fn recuperar(&mut self) {
        let raiz = self.almacen.raiz.clone();
        self.e.history.retain(|e| {
            let vacia = e.text.is_empty()
                && e.duration == 0.0
                && std::fs::metadata(raiz.join(format!("{}.pcm", e.id))).is_ok_and(|m| m.len() == 0);
            if vacia {
                let _ = std::fs::remove_file(raiz.join(format!("{}.pcm", e.id)));
            }
            !vacia
        });
        let borrando: HashSet<Uuid> = self.almacen.leer("deleting", HashSet::new()).unwrap_or_default();
        for archivo in std::fs::read_dir(&raiz).into_iter().flatten().flatten().map(|a| a.path()) {
            if archivo.extension().is_none_or(|e| e != "pcm") {
                continue;
            }
            let Some(id) = archivo.file_stem().and_then(|s| Uuid::parse_str(s.to_str()?).ok()) else { continue };
            if borrando.contains(&id) || self.e.history.iter().any(|e| e.id == id) {
                continue;
            }
            if audio::peso(&archivo) == 0 {
                let _ = std::fs::remove_file(&archivo);
                continue;
            }
            let creado = std::fs::metadata(&archivo)
                .and_then(|m| m.created().or_else(|_| m.modified()))
                .map(DateTime::<Utc>::from)
                .unwrap_or_else(|_| Utc::now());
            self.e.history.push(HistoryEntry {
                id,
                created: creado,
                resolved: None,
                duration: audio::duracion(&archivo),
                text: String::new(),
                engine: None,
                status: EntryStatus::Pending,
                error: None,
                app: None,
                processing: None,
                has_audio: true,
            });
        }
        let mut repetir = Vec::new();
        for i in 0..self.e.history.len() {
            let id = self.e.history[i].id;
            if self.e.history[i].status == EntryStatus::Pending && !self.ocupa(id) {
                self.e.history[i].status = EntryStatus::Failed;
                if self.en_marcha && self.e.history[i].has_audio && self.e.history[i].duration > 0.0 {
                    repetir.push((id, self.e.history[i].engine));
                }
            }
        }
        self.e.history.sort_by_key(|e| std::cmp::Reverse(e.created));
        self.guardar_historial(None);
        for (id, motor) in repetir {
            self.retranscribir(id, motor);
        }
    }

    fn guardar_historial(&mut self, quitar: Option<Uuid>) {
        let mut orden: Vec<HistoryEntry> = self.e.history.clone();
        orden.sort_by_key(|e| std::cmp::Reverse(e.resolved.unwrap_or(e.created)));
        let limite = self.e.settings.history_limit.max(1);
        let mut cuenta = 0;
        let mut caducan = HashSet::new();
        orden.retain(|e| {
            if Some(e.id) == quitar {
                caducan.insert(e.id);
                return false;
            }
            let sin_voz = e.error.as_deref().is_some_and(|x| crate::almacen::codigo(x) == "noVoice");
            if e.status == EntryStatus::Pending
                || (e.status == EntryStatus::Failed && e.text.is_empty() && !sin_voz)
            {
                return true;
            }
            cuenta += 1;
            if cuenta <= limite
                || self.ocupa(e.id)
                || self.activa.as_ref().is_some_and(|a| a.id == e.id)
                || self.e.retranscribing.contains(&e.id)
                || self.e.playing == Some(e.id)
            {
                return true;
            }
            caducan.insert(e.id);
            false
        });
        orden.sort_by_key(|e| std::cmp::Reverse(e.created));
        let r = self.guardar_y_borrar(orden, caducan);
        self.anotar(r);
        self.e.stats = self.totales.resumen();
    }

    fn guardar_y_borrar(&mut self, quedan: Vec<HistoryEntry>, caducan: HashSet<Uuid>) -> Res<()> {
        let mut pendientes: HashSet<Uuid> = self.almacen.leer("deleting", HashSet::new())?;
        pendientes.extend(&caducan);
        self.almacen.guardar_historial(
            &quedan,
            &self.totales,
            if caducan.is_empty() { None } else { Some(&pendientes) },
        )?;
        self.e.history = quedan;
        if pendientes.is_empty() {
            return Ok(());
        }
        let siguen: HashSet<Uuid> = pendientes
            .iter()
            .copied()
            .filter(|id| match std::fs::remove_file(self.almacen.audio(*id)) {
                Ok(()) => false,
                Err(e) => e.kind() != std::io::ErrorKind::NotFound,
            })
            .collect();
        if siguen != pendientes {
            self.almacen.guardar("deleting", &siguen)?;
        }
        if siguen.is_empty() {
            Ok(())
        } else {
            Err(Fallo::di(t("No se pudo borrar el audio", "Could not delete audio")))
        }
    }

    fn ocupa(&self, id: Uuid) -> bool {
        self.actual.as_ref().is_some_and(|(j, _)| j.id == id) || self.cola.iter().any(|j| j.id == id)
    }

    fn borrar(&mut self, id: Uuid) {
        if self.ocupa(id) || !self.e.history.iter().any(|e| e.id == id) {
            return;
        }
        if self.e.playing == Some(id) {
            self.parar_reproduccion();
        }
        self.guardar_historial(Some(id));
    }

    fn ultimo(&self) -> Option<String> {
        self.e.history.iter().find(|e| !e.text.is_empty()).map(|e| e.text.clone())
    }

    fn empezar_o_parar(&mut self) {
        if self.activa.is_some() || self.e.phase == DictationPhase::Starting {
            self.soltado();
        } else {
            self.empezar(RecordingMode::Toggle);
        }
    }

    fn empezar(&mut self, modo: RecordingMode) {
        if self.activa.is_some() || self.e.phase == DictationPhase::Starting {
            return;
        }
        self.parar_prueba();
        self.reposo += 1;
        self.precargar();
        self.parar_reproduccion();
        self.terminar_al_empezar = false;
        self.medidor.limpiar();
        self.e.phase = DictationPhase::Starting;
        self.e.notice = None;
        self.generacion = Uuid::new_v4();
        self.e.microphone_permission = self.p.microfonos.permiso();
        if self.e.microphone_permission == PermissionState::Denied {
            self.p.microfonos.pedir_permiso();
            self.fallo_grabando(Fallo::di(t("Permite el acceso al micrófono", "Allow microphone access")));
            return;
        }
        let entrada = HistoryEntry {
            id: Uuid::new_v4(),
            created: Utc::now(),
            resolved: None,
            duration: 0.0,
            text: String::new(),
            engine: Some(self.e.settings.engine),
            status: EntryStatus::Pending,
            error: None,
            app: self.p.entrega.app_activa(),
            processing: None,
            has_audio: true,
        };
        let id = entrada.id;
        let archivo = self.almacen.audio(id);
        self.activa = Some(entrada);
        self.actividad();
        let buzon = self.buzon.clone();
        self.captura = Some(Captura::empezar(
            &archivo,
            &self.e.settings,
            self.p.microfonos.clone(),
            self.medidor.clone(),
            self.fondo.clone(),
            Arc::new(move |e| {
                buzon.ya(move |m| {
                    if m.activa.as_ref().is_some_and(|a| a.id == id) {
                        m.fallo_grabando(e);
                    } else {
                        m.fallo_al_cerrar(id, &e);
                    }
                })
            }),
        ));
        self.revisar_cancelar();
        if let Some(p) = self.e.settings.engine.provider() {
            let red = self.motor.red.clone();
            thread::spawn(move || p.calentar(&*red));
        } else {
            let anticipo = Arc::new(Anticipo::default());
            self.anticipo = Some(anticipo.clone());
            self.adelanto = Corte::default();
            let (motor, s, terms, corte) =
                (self.motor.clone(), self.e.settings.clone(), self.e.terms.clone(), self.adelanto.clone());
            thread::spawn(move || anticipo.seguir(&archivo, &motor, &s, &terms, &corte));
        }
        self.vigila = Vigila { inicio: ahora(), disco: ahora(), ..Vigila::default() };
        let token = self.generacion;
        self.buzon.en(12.0, move |m| {
            if m.generacion == token && m.e.phase == DictationPhase::Starting {
                m.fallo_grabando(Fallo::di(t("No se pudo iniciar la grabación", "Recording could not start")));
            }
        });
        self.vigilar(id, modo);
    }

    fn vigilar(&mut self, id: Uuid, modo: RecordingMode) {
        if self.activa.as_ref().is_none_or(|a| a.id != id) {
            return;
        }
        let Some(pulso) = self.captura.as_ref().map(|c| c.pulso.clone()) else { return };
        let now = ahora();
        let (beat, opened, signal) = (pulso.latido.ver(), pulso.abierto.ver(), self.medidor.vivo.ver());
        let empezando = self.e.phase == DictationPhase::Starting;
        if beat > 0.0 && self.vigila.primero.is_none() {
            self.vigila.primero = Some(beat);
        }
        if let Some(primero) = self.vigila.primero {
            if empezando && (signal > 0.0 || now - primero >= 1.5) {
                self.e.phase = DictationPhase::Recording { since: Instant::now(), mode: modo };
            }
        }
        if self.terminar_al_empezar && beat > 0.0 {
            self.terminar();
        }
        if signal > opened && now - signal < 1.0 {
            self.vigila.reintentos = 0;
            if self.e.notice == Some(Notice::NoMicrophoneSignal) {
                self.e.notice = None;
            }
        }
        if !self.vigila.avisado
            && now - self.vigila.inicio > 2.0
            && (beat == 0.0 || !self.medidor.senal.load(Ordering::Relaxed))
        {
            self.avisa(Notice::NoMicrophoneSignal);
            self.vigila.avisado = true;
        }
        if now - self.vigila.disco > 5.0 {
            self.vigila.disco = now;
            if let Err(e) = hay_sitio(&self.almacen.raiz.clone()) {
                return self.fallo_grabando(e);
            }
        }
        let callado =
            signal > 0.0 && beat > opened && now - signal.max(opened).max(self.vigila.primero.unwrap_or(now)) >= 3.0;
        let parado = now - beat.max(opened).max(self.vigila.inicio) >= 5.0;
        if callado || parado {
            if self.e.notice != Some(Notice::NoMicrophoneSignal) {
                self.avisa(Notice::NoMicrophoneSignal);
            }
            if parado && opened > 0.0 {
                let uid =
                    if self.vigila.reintentos % 2 == 0 { self.e.settings.microphone_id.clone() } else { None };
                self.vigila.reintentos += 1;
                self.vigila.inicio = now;
                if let Some(c) = &self.captura {
                    c.cambiar(uid);
                }
            }
        }
        let pausa = if self.e.phase == DictationPhase::Starting { 0.04 } else { 0.25 };
        self.buzon.en(pausa, move |m| m.vigilar(id, modo));
    }

    fn fallo_grabando(&mut self, e: Fallo) {
        informe("captura", &e.mensaje());
        let id = self.activa.as_ref().map(|a| a.id);
        let hay = id.is_some_and(|id| audio::peso(&self.almacen.audio(id)) > 0);
        self.acabar(if hay { EntryStatus::Pending } else { EntryStatus::Failed }, Some(e.mensaje()));
        let entry = id.filter(|id| self.e.history.iter().any(|h| h.id == *id && h.has_audio));
        self.avisa_fallo(entry, &e);
    }

    fn latido(&self) -> f64 {
        self.captura.as_ref().map_or(0.0, |c| c.pulso.latido.ver())
    }

    fn soltado(&mut self) {
        if self.e.phase == DictationPhase::Starting && self.latido() == 0.0 {
            if self.terminar_al_empezar {
                return;
            }
            self.terminar_al_empezar = true;
            let token = self.generacion;
            self.buzon.en(5.0, move |m| {
                if m.generacion != token || !m.terminar_al_empezar {
                    return;
                }
                if m.latido() > 0.0 {
                    return m.terminar();
                }
                m.acabar(EntryStatus::Cancelled, None);
                m.avisa(Notice::NoMicrophoneSignal);
            });
        } else {
            self.terminar();
        }
    }

    fn terminar(&mut self) {
        let Some(id) = self.activa.as_ref().map(|a| a.id) else { return };
        if self.latido() == 0.0 {
            return;
        }
        self.terminar_al_empezar = false;
        let lento = self.captura.as_ref().is_some_and(|c| c.pulso.inalambrico.load(Ordering::Relaxed));
        self.buzon.en(if lento { 0.25 } else { 0.11 }, move |m| {
            if m.activa.as_ref().is_some_and(|a| a.id == id) {
                m.acabar(EntryStatus::Pending, None);
            }
        });
    }

    fn cancelar(&mut self) {
        if self.activa.is_some() || self.e.phase == DictationPhase::Starting {
            return self.acabar(EntryStatus::Cancelled, None);
        }
        let encargo = if let Some(i) = self.cola.iter().rposition(|j| j.entregar) {
            self.cola.remove(i)
        } else if self.actual.as_ref().is_some_and(|(j, _)| j.entregar || self.e.rescue.is_some()) {
            self.actual.take().map(|(j, corte)| {
                corte.cortar();
                self.e.retranscribing.remove(&j.id);
                self.e.rescue = None;
                j
            })
        } else {
            None
        };
        let Some(j) = encargo else { return };
        self.revisar_cancelar();
        if let Some(e) = self.e.history.iter_mut().find(|e| e.id == j.id && e.text.is_empty()) {
            if e.status != EntryStatus::Failed {
                e.status = EntryStatus::Cancelled;
            }
            self.guardar_historial(None);
            self.avisa(Notice::Cancelled(j.id));
        }
        self.reponer_fase();
        self.siguiente();
    }

    fn acabar(&mut self, estado: EntryStatus, error: Option<String>) {
        self.generacion = Uuid::new_v4();
        self.terminar_al_empezar = false;
        let Some(mut e) = self.activa.take() else {
            if self.e.phase == DictationPhase::Starting {
                self.reponer_fase();
            }
            return self.programar_reposo();
        };
        self.adelanto.cortar();
        let anticipo = self.anticipo.take();
        let archivo = self.almacen.audio(e.id);
        let (tx, rx) = channel::<()>();
        let cierre = Arc::new(Mutex::new(Some(rx)));
        self.ultimo_cierre = Some(cierre.clone());
        let id = e.id;
        if let Some(c) = self.captura.take() {
            let cierre: Cierre = c.parar();
            let buzon = self.buzon.clone();
            thread::spawn(move || {
                cierre.esperar();
                drop(tx);
                buzon.ya(move |m| m.cerrado(id));
            });
        }
        e.has_audio = archivo.exists();
        e.duration = audio::duracion(&archivo);
        e.status = estado;
        e.error = error;
        if e.duration == 0.0 {
            self.tardias.push(e);
            self.revisar_cancelar();
            self.reponer_fase();
            return self.siguiente();
        }
        self.e.history.insert(0, e);
        if estado == EntryStatus::Pending {
            self.encargar(id, anticipo, Some(cierre));
        }
        self.revisar_cancelar();
        if estado == EntryStatus::Cancelled {
            self.avisa(Notice::Cancelled(id));
        }
        self.guardar_historial(None);
        self.reponer_fase();
        self.siguiente();
    }

    fn encargar(
        &mut self, id: Uuid, anticipo: Option<Arc<Anticipo>>, cierre: Option<Arc<Mutex<Option<Receiver<()>>>>>,
    ) {
        let i = self.cola.iter().position(|j| !j.entregar).unwrap_or(self.cola.len());
        self.cola.insert(
            i,
            Encargo {
                token: Uuid::new_v4(),
                id,
                settings: self.e.settings.clone(),
                entregar: true,
                anticipo,
                cierre,
                rescate: None,
            },
        );
    }

    /// CRÍTICO: el último trozo se escribe con la grabación ya parada. Si no cabe, hay que decirlo igual.
    fn fallo_al_cerrar(&mut self, id: Uuid, e: &Fallo) {
        informe("captura", &e.mensaje());
        let entrada = self.e.history.iter_mut().find(|h| h.id == id);
        if let Some(h) = entrada {
            h.error = Some(e.mensaje());
            self.guardar_historial(None);
            self.avisa_fallo(Some(id), e);
        } else {
            self.avisa_fallo(None, e);
        }
    }

    /// CRÍTICO: el audio puede llegar al disco al cerrar, cuando al parar aún no había nada.
    fn cerrado(&mut self, id: Uuid) {
        let archivo = self.almacen.audio(id);
        let duracion = audio::duracion(&archivo);
        if let Some(i) = self.tardias.iter().position(|e| e.id == id) {
            let e = self.tardias.swap_remove(i);
            if duracion > 0.0 {
                let estado = e.status;
                self.e.history.insert(0, HistoryEntry { has_audio: true, ..e });
                if estado == EntryStatus::Pending {
                    self.encargar(id, None, None);
                } else if estado == EntryStatus::Cancelled {
                    self.avisa(Notice::Cancelled(id));
                }
                self.reponer_fase();
                self.siguiente();
            }
        }
        if let Some(e) = self.e.history.iter_mut().find(|e| e.id == id) {
            e.duration = duracion;
            self.guardar_historial(None);
        } else if duracion == 0.0 {
            let _ = std::fs::remove_file(archivo);
        }
    }

    fn reponer_fase(&mut self) {
        let primero = self.actual.as_ref().map(|(j, _)| j).or(self.cola.front());
        self.e.phase = match primero {
            Some(j) if j.entregar || self.e.rescue.is_some() || self.cola.iter().any(|j| j.entregar) => {
                DictationPhase::Transcribing {
                    since: Instant::now(),
                    engine: j.rescate.unwrap_or(j.settings.engine),
                }
            }
            _ => DictationPhase::Idle,
        };
    }

    fn retranscribir(&mut self, id: Uuid, motor: Option<EngineID>) {
        if self.ocupa(id) || !self.e.history.iter().any(|e| e.id == id && e.has_audio) {
            return;
        }
        let mut settings = self.e.settings.clone();
        settings.engine = motor.unwrap_or(settings.engine);
        self.e.retranscribing.insert(id);
        self.cola.push_back(Encargo {
            token: Uuid::new_v4(),
            id,
            settings,
            entregar: false,
            anticipo: None,
            cierre: None,
            rescate: None,
        });
        self.siguiente();
    }

    fn siguiente(&mut self) {
        self.actividad();
        if self.actual.is_some() {
            return;
        }
        let Some(j) = self.cola.pop_front() else { return };
        let corte = Corte::default();
        self.actual = Some((j.clone(), corte.clone()));
        self.actividad();
        self.revisar_cancelar();
        if self.activa.is_none() && self.e.phase != DictationPhase::Starting {
            self.reponer_fase();
        }
        let (archivo, terms, buzon) = (self.almacen.audio(j.id), self.e.terms.clone(), self.buzon.clone());
        let mut motor = self.motor.clone();
        motor.anticipo = j.anticipo.clone();
        let (token, avisos) = (j.token, self.buzon.clone());
        motor.rescate = Some(Arc::new(move |engine, motivo| {
            avisos.ya(move |m| m.mostrar_rescate(token, engine, motivo));
        }));
        thread::Builder::new()
            .name("transcribir".into())
            .spawn(move || {
                let inicio = Instant::now();
                if let Some(rx) = j.cierre.as_ref().and_then(|c| c.lock().ok()?.take()) {
                    let _ = rx.recv_timeout(Duration::from_secs(4));
                }
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    motor.archivo(&archivo, &j.settings, &terms, &corte)
                }))
                .unwrap_or_else(|_| Err(Fallo::general()));
                buzon.ya(move |m| m.completar(j, inicio.elapsed().as_secs_f64(), r));
            })
            .ok();
    }

    fn mostrar_rescate(&mut self, token: Uuid, engine: EngineID, motivo: RescueReason) {
        let Some((j, _)) = self.actual.as_mut().filter(|(j, _)| j.token == token) else { return };
        j.rescate = Some(engine);
        if self.activa.is_some() || self.e.phase == DictationPhase::Starting {
            return;
        }
        self.e.rescue = Some(motivo);
        self.revisar_cancelar();
        self.e.phase = DictationPhase::Transcribing { since: Instant::now(), engine };
    }

    fn aceptar(nuevo: &Transcript, viejo: &HistoryEntry) -> bool {
        if nuevo.text.trim().is_empty() || voz::en_bucle(&nuevo.text, viejo.duration) {
            return false;
        }
        !nuevo.review
            || (viejo.status == EntryStatus::NeedsReview && contar(&nuevo.text) >= contar(&viejo.text))
    }

    fn completar(&mut self, j: Encargo, tardo: f64, r: Res<Transcript>) {
        if self.actual.as_ref().is_none_or(|(a, _)| a.token != j.token) {
            return;
        }
        self.resolver(&j, tardo, r);
        self.actual = None;
        self.e.rescue = None;
        self.revisar_cancelar();
        self.e.retranscribing.remove(&j.id);
        if self.e.history.len() > self.e.settings.history_limit {
            self.guardar_historial(None);
        }
        if self.activa.is_none() && self.e.phase != DictationPhase::Starting {
            self.reponer_fase();
        }
        self.siguiente();
    }

    fn resolver(&mut self, j: &Encargo, tardo: f64, r: Res<Transcript>) {
        let Some(i) = self.e.history.iter().position(|e| e.id == j.id) else { return };
        if let Ok(nuevo) = &r {
            let viejo = &self.e.history[i];
            if !viejo.text.trim().is_empty() && !Self::aceptar(nuevo, viejo) {
                return self.avisa(Notice::Failed {
                    entry: None,
                    message: t("Se conserva el texto anterior.", "Previous text kept.").into(),
                    api: nuevo.attempted_api,
                });
            }
        }
        let e = &mut self.e.history[i];
        e.processing = Some(tardo);
        match r {
            Err(fallo) => {
                if e.text.is_empty() {
                    e.status = EntryStatus::Failed;
                }
                e.error = Some(fallo.mensaje());
                self.guardar_historial(None);
                self.avisa_fallo(Some(j.id), &fallo);
            }
            Ok(r) => {
                if e.status != EntryStatus::Pending {
                    e.resolved = Some(Utc::now());
                }
                if r.text.is_empty() {
                    if e.text.is_empty() {
                        e.status = EntryStatus::Failed;
                        e.error = Some(t("No se detectó voz", "No speech detected").into());
                    }
                    self.guardar_historial(None);
                    return self.avisa(Notice::NoSpeech);
                }
                let nueva = e.text.is_empty();
                e.text = format!("{}{}", r.text, if j.settings.trailing_space { " " } else { "" });
                e.engine = Some(r.engine);
                e.status = if r.review { EntryStatus::NeedsReview } else { EntryStatus::Done };
                e.error = None;
                let e = e.clone();
                if nueva {
                    self.totales.sumar(&e);
                    for t in self.e.terms.iter_mut().filter(|t| r.used.contains(&t.id)) {
                        t.uses += 1;
                    }
                    self.guardar_terminos();
                }
                self.guardar_historial(None);
                if nueva {
                    self.entregar(j.clone(), e.text, r);
                }
            }
        }
    }

    fn mantiene(&self) -> bool {
        self.pulsado.is_some()
            && (self.activa.is_some() || self.e.phase == DictationPhase::Starting)
            && (!self.pulsado_empezo
                || self.e.shortcuts.get(&ShortcutAction::Toggle) == self.e.shortcuts.get(&ShortcutAction::Hold))
    }

    fn entregar(&mut self, encargo: Encargo, texto: String, resultado: Transcript) {
        let ya = Instant::now();
        self.entregas.push_back(Pendiente {
            encargo,
            texto,
            resultado,
            limite: ya + Duration::from_secs(3),
            tope: ya + Duration::from_secs(180),
        });
        if self.entregas.len() == 1 {
            self.repartir();
        }
    }

    fn repartir(&mut self) {
        if let Some(hasta) = self.pausa_entrega {
            let queda = hasta.saturating_duration_since(Instant::now());
            if !queda.is_zero() {
                return self.buzon.en(queda.as_secs_f64(), Self::repartir);
            }
        }
        let mantiene = self.mantiene();
        let Some(p) = self.entregas.front_mut() else { return };
        let ya = Instant::now();
        let pega = p.encargo.entregar && p.encargo.settings.auto_paste;
        if pega && (mantiene || self.p.teclado.teclas_pulsadas()) && ya < p.tope {
            if mantiene {
                p.limite = ya + Duration::from_secs(3);
            }
            if ya < p.limite {
                return self.buzon.en(if mantiene { 0.05 } else { 0.015 }, Self::repartir);
            }
        }
        let Some(p) = self.entregas.pop_front() else { return };
        if !self.p.entrega.copiar(&p.texto) {
            self.avisa(Notice::Failed {
                entry: Some(p.encargo.id),
                message: t("No se pudo copiar", "Could not copy").into(),
                api: None,
            });
        } else {
            let r = if !pega {
                Err(Unpasted::Setting)
            } else if self.p.teclado.teclas_pulsadas() {
                Err(Unpasted::Other)
            } else {
                self.p.entrega.pegar()
            };
            if r.is_ok() {
                self.pausa_entrega = Some(Instant::now() + Duration::from_millis(500));
            }
            let motor = p.encargo.settings.engine;
            self.avisa(Notice::Delivered {
                words: p.texto.split_whitespace().count(),
                pasted: r.is_ok(),
                reason: r.err(),
                fallback: p
                    .resultado
                    .attempted_api
                    .or((p.resultado.engine != motor).then_some(p.resultado.engine)),
                incomplete: p.resultado.review,
            });
        }
        if !self.entregas.is_empty() {
            self.repartir();
        }
    }

    fn pegar_ultimo(&mut self) {
        let Some(texto) = self.ultimo() else { return };
        if !self.p.entrega.copiar(&texto) {
            return;
        }
        self.pegar_al_soltar(Instant::now() + Duration::from_secs(3));
    }

    fn pegar_al_soltar(&mut self, limite: Instant) {
        if self.p.teclado.teclas_pulsadas() && Instant::now() < limite {
            return self.buzon.en(0.015, move |m| m.pegar_al_soltar(limite));
        }
        if self.p.entrega.pegar().is_err() {
            self.avisa(Notice::Failed {
                entry: None,
                message: t("Texto copiado. Pega con Ctrl+V", "Text copied. Paste with Ctrl+V").into(),
                api: None,
            });
        }
    }

    fn parar_reproduccion(&mut self) {
        if let Some(c) = self.reproduce.take() {
            c.cortar();
        }
        self.e.playing = None;
        self.e.playback = 0.0;
    }

    fn reproducir(&mut self, id: Uuid) {
        if self.activa.is_some() || self.prueba.is_some() || self.e.phase == DictationPhase::Starting {
            return;
        }
        let sonaba = self.e.playing == Some(id);
        self.parar_reproduccion();
        if sonaba {
            return;
        }
        let corte = Corte::default();
        self.reproduce = Some(corte.clone());
        self.e.playing = Some(id);
        self.progreso.store(0, Ordering::Relaxed);
        self.salto.store(u64::MAX, Ordering::Relaxed);
        let (archivo, altavoz, buzon) = (self.almacen.audio(id), self.p.altavoz.clone(), self.buzon.clone());
        let (progreso, salto, c) = (self.progreso.clone(), self.salto.clone(), corte.clone());
        thread::spawn(move || {
            let r = audio::leer(&archivo).and_then(|x| tocar(&x, &*altavoz, &c, &progreso, &salto));
            buzon.ya(move |m| {
                if c.cortado() || m.e.playing != Some(id) {
                    return;
                }
                m.parar_reproduccion();
                if let Err(e) = r {
                    m.avisa_fallo(Some(id), &e);
                }
            });
        });
        self.seguir_reproduccion(corte);
    }

    fn seguir_reproduccion(&mut self, corte: Corte) {
        if corte.cortado() || self.e.playing.is_none() {
            return;
        }
        if self.salto.load(Ordering::Relaxed) == u64::MAX {
            self.e.playback = f32::from_bits(self.progreso.load(Ordering::Relaxed)) as f64;
        }
        self.buzon.en(0.08, move |m| m.seguir_reproduccion(corte));
    }

    fn saltar(&mut self, fraccion: f64) {
        if self.e.playing.is_some() && fraccion.is_finite() {
            self.e.playback = fraccion.clamp(0.0, 1.0);
            self.salto.store(self.e.playback.to_bits(), Ordering::Relaxed);
        }
    }

    fn recargar_modelos(&mut self) {
        let viejos = std::mem::take(&mut self.e.models);
        self.e.models = self.motor.catalogo.modelos();
        for m in &mut self.e.models {
            if self.descargas.contains_key(&m.id) {
                if let Some(v) = viejos.iter().find(|v| v.id == m.id) {
                    m.state = v.state.clone();
                }
            }
        }
    }

    fn estado_modelo(&mut self, id: EngineID, estado: ModelState) {
        if let Some(m) = self.e.models.iter_mut().find(|m| m.id == id) {
            m.state = estado;
        }
    }

    fn instalar(&mut self, id: EngineID) {
        if id.is_cloud() || self.descargas.contains_key(&id) {
            return;
        }
        let corte = Corte::default();
        self.descargas.insert(id, corte.clone());
        let total = self.e.models.iter().find(|m| m.id == id).map_or(1, |m| m.size.max(1));
        self.estado_modelo(
            id,
            ModelState::Downloading(self.motor.catalogo.descargado(id) as f64 / total as f64),
        );
        let (catalogo, red, buzon) = (self.motor.catalogo.clone(), self.motor.red.clone(), self.buzon.clone());
        thread::spawn(move || {
            let r = catalogo.instalar(id, &*red, &corte, &|s| buzon.ya(move |m| m.estado_modelo(id, s)));
            buzon.ya(move |m| {
                m.descargas.remove(&id);
                match r {
                    Err(e) if !corte.cortado() => m.estado_modelo(id, ModelState::Failed(e.mensaje())),
                    _ => m.recargar_modelos(),
                }
            });
        });
    }

    fn desinstalar(&mut self, id: EngineID) {
        if id.is_cloud() || self.descargas.contains_key(&id) {
            return;
        }
        self.motor.local.vaciar();
        let r = std::fs::remove_dir_all(self.motor.catalogo.carpeta(id)).map_err(Fallo::from);
        if r.is_err() {
            return self.anotar(r);
        }
        self.recargar_modelos();
        let mut s = self.e.settings.clone();
        if s.engine == id {
            let instalado =
                |c: &EngineID| self.e.models.iter().any(|m| m.id == *c && m.state == ModelState::Installed);
            let con_clave = |c: &EngineID| {
                c.provider().and_then(|p| self.e.api_keys.get(&p)).is_some_and(|k| {
                    matches!(k, APIKeyState::Valid | APIKeyState::Unverified)
                })
            };
            if let Some(local) = EngineID::LOCAL.into_iter().find(instalado) {
                s.engine = local;
                s.last_local_engine = Some(local);
            } else if let Some(api) = [s.last_api_engine].into_iter().chain(EngineID::ALL).find(con_clave) {
                s.engine = api;
            }
        }
        s.fallback_engine = s.fallback_engine.filter(|e| *e != id);
        s.last_local_engine = s.last_local_engine.filter(|e| *e != id);
        self.ajustar(s);
    }

    fn contar_handy(&mut self) {
        self.e.importable_handy_terms = self.handy.iter().filter(|p| !self.conocido(p)).count();
    }

    fn conocido(&self, palabra: &str) -> bool {
        let p = palabra.to_lowercase();
        self.e.terms.iter().any(|t| t.term.to_lowercase() == p)
    }

    fn guardar_terminos(&mut self) {
        let r = self.almacen.guardar("terms", &self.e.terms);
        self.anotar(r);
        self.contar_handy();
    }

    fn anadir_termino(&mut self, texto: &str) -> bool {
        let v = texto.trim();
        if v.is_empty() || v.chars().count() > 200 || self.conocido(v) {
            return false;
        }
        self.e.terms.insert(0, DictionaryTerm::new(v));
        self.guardar_terminos();
        true
    }

    fn cargar_claves(&mut self) {
        for p in APIProvider::ALL {
            let pendiente = |e: Option<&APIKeyState>| matches!(e, Some(APIKeyState::Missing | APIKeyState::Unverified));
            if !pendiente(self.e.api_keys.get(&p)) {
                continue;
            }
            let (llavero, red, buzon) = (self.p.llavero.clone(), self.motor.red.clone(), self.buzon.clone());
            thread::spawn(move || {
                let Some(k) = llavero.leer(p) else { return };
                buzon.ya(move |m| {
                    if pendiente(m.e.api_keys.get(&p)) {
                        m.e.api_keys.insert(p, APIKeyState::Checking);
                    }
                });
                let estado = p.comprobar(&*red, &k);
                buzon.ya(move |m| {
                    if m.e.api_keys.get(&p) == Some(&APIKeyState::Checking) {
                        m.e.api_keys.insert(p, estado);
                    }
                });
            });
        }
    }

    fn poner_clave(&mut self, p: APIProvider, clave: String) {
        self.e.api_keys.insert(p, APIKeyState::Checking);
        let (llavero, red, buzon) = (self.p.llavero.clone(), self.motor.red.clone(), self.buzon.clone());
        thread::spawn(move || {
            let v = clave.trim();
            let mut estado = p.comprobar(&*red, v);
            let mut fallo = None;
            if matches!(estado, APIKeyState::Valid | APIKeyState::Unverified) {
                if let Err(e) = llavero.guardar(p, Some(v)) {
                    estado = APIKeyState::Missing;
                    fallo = Some(e);
                }
            }
            buzon.ya(move |m| {
                m.e.api_keys.insert(p, estado);
                if let Some(e) = fallo {
                    m.avisa_fallo(None, &e);
                }
            });
        });
    }

    fn hace_falta_cancelar(&self) -> bool {
        self.activa.is_some()
            || self.e.rescue.is_some()
            || self.actual.as_ref().is_some_and(|(j, _)| j.entregar)
            || self.cola.iter().any(|j| j.entregar)
    }

    fn revisar_cancelar(&mut self) {
        if !self.en_marcha || self.capturando_atajo {
            return;
        }
        if !self.hace_falta_cancelar() {
            self.p.teclado.cancelar(None);
            return;
        }
        let atajo = self.e.shortcuts.get(&ShortcutAction::Cancel);
        match self.e.shortcut_problems.get(&ShortcutAction::Cancel) {
            Some(ShortcutProblem::UsedByOtherApp) | None => {}
            Some(_) => return,
        }
        if self.p.teclado.cancelar(atajo) {
            self.e.shortcut_problems.remove(&ShortcutAction::Cancel);
        } else {
            self.e.shortcut_problems.insert(ShortcutAction::Cancel, ShortcutProblem::UsedByOtherApp);
        }
    }

    fn registrar(&mut self) {
        self.pulsado = None;
        self.pulsado_empezo = false;
        if !self.en_marcha || self.capturando_atajo {
            return;
        }
        let mut unicos: Shortcuts = BTreeMap::new();
        let mut problemas = BTreeMap::new();
        let mut compartido = false;
        for (accion, atajo) in &self.e.shortcuts {
            match unicos.iter().find(|(_, a)| *a == atajo).map(|(a, _)| *a) {
                Some(ShortcutAction::Toggle) if *accion == ShortcutAction::Hold => compartido = true,
                Some(otra) => {
                    problemas.insert(*accion, ShortcutProblem::Duplicated(otra));
                }
                None => {
                    unicos.insert(*accion, atajo.clone());
                }
            }
        }
        self.p.teclado.preparar_cancelar(unicos.remove(&ShortcutAction::Cancel).as_ref());
        let buzon = self.buzon.clone();
        problemas.extend(self.p.teclado.configurar(
            &unicos,
            Arc::new(move |accion, abajo, cuando| buzon.ya(move |m| m.tecla(accion, abajo, cuando))),
        ));
        if compartido {
            if let Some(p) = problemas.get(&ShortcutAction::Toggle).copied() {
                problemas.insert(ShortcutAction::Hold, p);
            }
        }
        self.e.shortcut_problems = problemas;
        self.revisar_cancelar();
    }

    fn tecla(&mut self, accion: ShortcutAction, abajo: bool, cuando: Instant) {
        match accion {
            ShortcutAction::Toggle if abajo => {
                if self.pulsado.is_some() {
                    return;
                }
                self.pulsado = Some(cuando);
                self.pulsado_empezo = self.activa.is_none() && self.e.phase != DictationPhase::Starting;
                self.empezar_o_parar();
            }
            ShortcutAction::Toggle => {
                let a = &self.e.shortcuts;
                let compartido = a.get(&ShortcutAction::Toggle) == a.get(&ShortcutAction::Hold);
                if let Some(p) = self.pulsado.take() {
                    if self.pulsado_empezo
                        && compartido
                        && cuando.saturating_duration_since(p) > Duration::from_millis(350)
                    {
                        self.soltado();
                    }
                }
            }
            ShortcutAction::Hold if abajo => {
                if self.pulsado.is_some() {
                    return;
                }
                self.pulsado_empezo = false;
                self.pulsado = Some(cuando);
                self.empezar(RecordingMode::Hold);
            }
            ShortcutAction::Hold => {
                if self.pulsado.take().is_some() {
                    self.soltado();
                }
            }
            ShortcutAction::Cancel if abajo => self.cancelar(),
            ShortcutAction::PasteLast if abajo => self.pegar_ultimo(),
            ShortcutAction::AddToDictionary if abajo => {
                let (entrega, buzon) = (self.p.entrega.clone(), self.buzon.clone());
                thread::spawn(move || {
                    let texto = entrega.seleccion();
                    buzon.ya(move |m| m.anadir_seleccion(texto));
                });
            }
            _ => {}
        }
    }

    fn anadir_seleccion(&mut self, texto: Option<String>) {
        let texto = texto.unwrap_or_default();
        let v = texto.trim();
        if v.is_empty() || v.chars().count() > 200 || v.split_whitespace().count() > 6 {
            return self.avisa(Notice::NothingSelected);
        }
        let nuevo = self.anadir_termino(v);
        self.avisa(if nuevo {
            Notice::AddedToDictionary(v.into())
        } else {
            Notice::AlreadyInDictionary(v.into())
        });
    }

    fn probar_microfono(&mut self) {
        if self.prueba.is_some() {
            return self.repetir_prueba();
        }
        if self.activa.is_some() || self.e.phase == DictationPhase::Starting {
            return;
        }
        self.parar_reproduccion();
        self.refrescar();
        if self.e.microphone_permission == PermissionState::Denied {
            return self.p.microfonos.pedir_permiso();
        }
        self.medidor.limpiar();
        let token = Uuid::new_v4();
        self.prueba = Some(Prueba {
            token,
            toma: None,
            muestras: Arc::default(),
            corte: Corte::default(),
            repitiendo: false,
        });
        self.e.testing_microphone = true;
        self.conectar_prueba();
        self.buzon.en(2.0, move |m| {
            if m.probando(token) && !m.medidor.senal.load(Ordering::Relaxed) {
                m.avisa(Notice::NoMicrophoneSignal);
            }
        });
        self.buzon.en(20.0, move |m| {
            if m.probando(token) && m.prueba.as_ref().is_some_and(|p| !p.repitiendo) {
                m.repetir_prueba();
            }
        });
    }

    fn probando(&self, token: Uuid) -> bool {
        self.prueba.as_ref().is_some_and(|p| p.token == token)
    }

    fn conectar_prueba(&mut self) {
        let Some(p) = self.prueba.as_mut().filter(|p| !p.repitiendo) else { return };
        p.toma = None;
        let (muestras, medidor, token, buzon) =
            (p.muestras.clone(), self.medidor.clone(), p.token, self.buzon.clone());
        let r = self.p.microfonos.abrir(
            self.e.settings.microphone_id.as_deref(),
            Box::new(move |x| {
                medidor.apuntar(rms(x));
                let mut m = muestras.lock().unwrap_or_else(|e| e.into_inner());
                let sitio = 320_000usize.saturating_sub(m.len());
                m.extend(x.iter().take(sitio));
            }),
            Arc::new(move || {
                buzon.ya(move |m| {
                    if m.probando(token) {
                        m.parar_prueba();
                    }
                })
            }),
        );
        match r {
            Ok(toma) => p.toma = Some(toma),
            Err(e) => {
                self.parar_prueba();
                self.avisa_fallo(None, &e);
            }
        }
    }

    fn repetir_prueba(&mut self) {
        let Some(p) = self.prueba.as_mut() else { return };
        let x = std::mem::take(&mut *p.muestras.lock().unwrap_or_else(|e| e.into_inner()));
        if p.repitiendo || x.is_empty() || !self.medidor.senal.load(Ordering::Relaxed) {
            return self.parar_prueba();
        }
        p.toma = None;
        p.repitiendo = true;
        let (altavoz, medidor, corte, token, buzon) = (
            self.p.altavoz.clone(),
            self.medidor.clone(),
            p.corte.clone(),
            p.token,
            self.buzon.clone(),
        );
        thread::spawn(move || {
            let mut visto = 0;
            let r = altavoz.sonar(&x, audio::RITMO, 1.0, &mut |i| {
                while visto + 512 <= i.min(x.len()) {
                    medidor.apuntar(rms(&x[visto..visto + 512]));
                    visto += 512;
                }
                !corte.cortado()
            });
            if let Err(e) = r {
                informe("prueba", &e.mensaje());
            }
            buzon.ya(move |m| {
                if m.probando(token) {
                    m.parar_prueba();
                }
            });
        });
    }

    fn parar_prueba(&mut self) {
        if let Some(p) = self.prueba.take() {
            p.corte.cortar();
            self.e.testing_microphone = false;
        }
    }
}

fn tocar(
    x: &[f32], altavoz: &dyn crate::plataforma::Altavoz, corte: &Corte, progreso: &AtomicU32, salto: &AtomicU64,
) -> Res<()> {
    let mut desde = 0;
    loop {
        let v = salto.swap(u64::MAX, Ordering::Relaxed);
        if v != u64::MAX {
            desde = ((f64::from_bits(v) * x.len() as f64) as usize).min(x.len());
        }
        altavoz.sonar(&x[desde..], audio::RITMO, 1.0, &mut |i| {
            progreso.store(((desde + i) as f32 / x.len().max(1) as f32).to_bits(), Ordering::Relaxed);
            !corte.cortado() && salto.load(Ordering::Relaxed) == u64::MAX
        })?;
        if corte.cortado() || salto.load(Ordering::Relaxed) == u64::MAX {
            return Ok(());
        }
    }
}

pub fn raiz_habitual() -> std::path::PathBuf {
    dirs::data_local_dir().unwrap_or_else(|| Path::new(".").into()).join(if cfg!(windows) {
        "Gorrion"
    } else {
        "gorrion"
    })
}
