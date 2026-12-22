use crate::{
    anticipo::Anticipo,
    audio,
    catalogo::Catalogo,
    contrato::{APIProvider, AppSettings, DictionaryTerm, EngineID, ModelState, RescueReason},
    fallo::{Corte, Fallo, Res},
    idioma::t,
    local::Local,
    palabras::{clave, corregir, pista},
    red::Red,
    voz,
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct Transcript {
    pub text: String,
    pub engine: EngineID,
    pub review: bool,
    pub used: HashSet<Uuid>,
    pub attempted_api: Option<EngineID>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parte {
    pub text: String,
    pub id: EngineID,
    pub review: bool,
    pub failure: Option<String>,
    pub discarded: bool,
}

impl Parte {
    fn nueva(text: impl Into<String>, id: EngineID, review: bool) -> Self {
        Self { text: text.into(), id, review, failure: None, discarded: false }
    }
}

pub type LeerClave = Arc<dyn Fn(APIProvider) -> Option<String> + Send + Sync>;
pub type Simulado = Arc<dyn Fn(&[f32], EngineID) -> Option<Res<String>> + Send + Sync>;
pub type Rescate = Arc<dyn Fn(EngineID, RescueReason) + Send + Sync>;

#[derive(Default)]
struct Dentro {
    attempted: Option<EngineID>,
    failure: Option<String>,
    claves: HashMap<APIProvider, Option<String>>,
    local: bool,
    plazo: Option<Instant>,
}

#[derive(Default)]
pub struct Limites(Mutex<Dentro>);

impl Limites {
    fn con<T>(&self, f: impl FnOnce(&mut Dentro) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn clave(&self, provider: APIProvider, m: &Motor) -> Option<String> {
        self.con(|d| d.claves.entry(provider).or_insert_with(|| m.clave(provider)).clone())
    }

    fn api(&self, id: EngineID) {
        self.con(|d| {
            d.attempted.get_or_insert(id);
        });
    }

    fn fallo(&self, id: EngineID, motivo: String) {
        self.con(|d| {
            if d.attempted == Some(id) {
                d.failure.get_or_insert(motivo);
            }
        });
    }

    fn esperar(&self, segundos: f64, corte: &Corte) -> Res<bool> {
        let plazo = self.con(|d| *d.plazo.get_or_insert_with(|| Instant::now() + Duration::from_secs(15)));
        if segundos > plazo.saturating_duration_since(Instant::now()).as_secs_f64() {
            return Ok(false);
        }
        corte.esperar(segundos)?;
        Ok(true)
    }
}

#[derive(Clone)]
pub struct Motor {
    pub catalogo: Catalogo,
    pub local: Local,
    pub red: Arc<dyn Red>,
    pub leer_clave: LeerClave,
    pub simulado: Option<Simulado>,
    pub rescate: Option<Rescate>,
    pub anticipo: Option<Arc<Anticipo>>,
    pub limite: Option<f64>,
    cuota: Arc<Mutex<HashMap<EngineID, Instant>>>,
}

const VOZ_ESCASA: f64 = 0.35;
const ESPERADAS: &str = "si no vale ok okay gracias deacuerdo claro bien perfecto correcto listo hola adios porfavor denada yes yeah nope thanks thankyou sure fine great please hello bye";

fn acaba_callado(x: &[f32]) -> bool {
    x.len() > 8000 && x[x.len() - 8000..].iter().all(|v| v.abs() < 0.002)
}

fn lleva_termino(text: &str, terms: &[DictionaryTerm]) -> bool {
    let palabras = |s: &str| {
        let v: Vec<String> = s.split_whitespace().map(clave).filter(|p| !p.is_empty()).collect();
        format!(" {} ", v.join(" "))
    };
    let dicho = palabras(&corregir(text, terms, false).0);
    terms.iter().map(|t| palabras(&t.term)).any(|t| !t.trim().is_empty() && dicho.contains(&t))
}

impl Motor {
    pub fn nuevo(catalogo: Catalogo, red: Arc<dyn Red>, leer_clave: LeerClave) -> Self {
        Self {
            catalogo,
            local: Local::default(),
            red,
            leer_clave,
            simulado: None,
            rescate: None,
            anticipo: None,
            limite: None,
            cuota: Arc::default(),
        }
    }

    fn clave(&self, provider: APIProvider) -> Option<String> {
        let (tx, rx) = mpsc::channel();
        let leer = self.leer_clave.clone();
        thread::spawn(move || tx.send(leer(provider)));
        rx.recv_timeout(Duration::from_secs(2)).ok().flatten()
    }

    fn avisar(&self, id: EngineID, motivo: RescueReason) {
        if let Some(f) = &self.rescate {
            f(id, motivo);
        }
    }

    fn cuota_de(&self, id: EngineID) -> f64 {
        self.cuota
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .map(|h| h.saturating_duration_since(Instant::now()).as_secs_f64())
            .unwrap_or(0.0)
    }

    fn anotar_cuota(&self, id: EngineID, segundos: f64) {
        let hasta = Instant::now() + Duration::from_secs_f64(segundos.min(86400.0));
        let mut cuota = self.cuota.lock().unwrap_or_else(|e| e.into_inner());
        let v = cuota.entry(id).or_insert(hasta);
        *v = (*v).max(hasta);
    }

    pub fn archivo(
        &self, ruta: &Path, settings: &AppSettings, terms: &[DictionaryTerm], corte: &Corte,
    ) -> Res<Transcript> {
        self.transcribir(&audio::leer(ruta)?, settings.engine, settings, terms, corte)
    }

    fn pedir(
        &self, x: &[f32], id: EngineID, options: &AppSettings, terms: &[DictionaryTerm], limites: &Limites,
        corte: &Corte,
    ) -> Res<String> {
        corte.comprobar()?;
        if self.simulado.is_none() && !id.is_cloud() {
            return self.local.transcribir(
                x,
                id,
                &self.catalogo.ruta(id),
                options.language.as_deref(),
                &pista(terms),
                corte,
            );
        }
        let clave = match id.provider() {
            Some(p) if self.simulado.is_none() => Some(limites.clave(p, self).ok_or_else(|| {
                Fallo::di(format!("{}{}", p.name(), t(" sin clave", " key missing")))
            })?),
            _ => None,
        };
        let (tx, rx) = mpsc::channel();
        let propio = corte.hijo();
        let (yo, x2, terms, language) =
            (self.clone(), x.to_vec(), terms.to_vec(), options.language.clone());
        let corte2 = propio.clone();
        thread::spawn(move || {
            let r = match (yo.simulado.as_ref().and_then(|f| f(&x2, id)), id.provider(), clave) {
                (Some(r), _, _) => r,
                (None, Some(p), Some(k)) => {
                    p.transcribir(&*yo.red, &x2, id, language.as_deref(), &terms, &k, &corte2)
                }
                _ => Err(Fallo::general()),
            };
            let _ = tx.send(r);
        });
        let fin = Instant::now()
            + Duration::from_secs_f64(self.limite.unwrap_or((x.len() as f64 / 10000.0).max(45.0)));
        loop {
            if corte.cortado() {
                propio.cortar();
                return Err(Fallo::Cortado);
            }
            match rx.recv_timeout(Duration::from_millis(25)) {
                Ok(r) => return r,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Fallo::general()),
                Err(_) if Instant::now() > fin => {
                    propio.cortar();
                    return Err(Fallo::di(t("Se agotó el tiempo", "Transcription timed out")));
                }
                Err(_) => {}
            }
        }
    }

    fn candidatos(&self, id: EngineID, options: &AppSettings) -> Vec<EngineID> {
        let mut engines = vec![id];
        if options.fallback_enabled {
            let instalados: Vec<EngineID> = self
                .catalogo
                .modelos()
                .into_iter()
                .filter(|m| m.state == ModelState::Installed)
                .map(|m| m.id)
                .collect();
            for c in options.fallback_engine.into_iter().chain(EngineID::LOCAL) {
                if instalados.contains(&c) && !engines.contains(&c) {
                    engines.push(c);
                }
            }
        }
        if if id.is_cloud() { options.fallback_enabled } else { options.rescue_with_api } {
            for c in [options.last_api_engine].into_iter().chain(EngineID::ALL) {
                if c.is_cloud()
                    && c.provider() != id.provider()
                    && !engines.iter().any(|e| e.provider() == c.provider())
                {
                    engines.push(c);
                }
            }
        }
        engines
    }

    #[allow(clippy::too_many_arguments)]
    pub fn resolver(
        &self, x: &[f32], voice: f64, id: EngineID, options: &AppSettings, terms: &[DictionaryTerm],
        split: bool, limites: &Limites, corte: &Corte,
    ) -> Res<Parte> {
        let mut best = Parte::nueva("", id, true);
        let mut reason = RescueReason::Failed;
        let mut best_loops = true;
        let mut only_fillers = false;
        let mut failure: Option<String> = None;
        let seconds = x.len() as f64 / 16000.0;
        let engines = self.candidatos(id, options);
        let has_local = engines.iter().any(|e| !e.is_cloud());
        for engine in engines {
            corte.comprobar()?;
            if engine != id
                && engine.is_cloud()
                && (only_fillers
                    || !best.text.is_empty()
                    || reason == RescueReason::Limit
                    || (!id.is_cloud() && failure.is_none() && voice < 0.5))
            {
                break;
            }
            if engine != id {
                if engine.provider().is_some_and(|p| limites.clave(p, self).is_none()) {
                    continue;
                }
                self.avisar(engine, reason);
            }
            for attempt in 0..2 {
                if attempt == 1 {
                    self.avisar(engine, reason);
                }
                if engine.provider() == Some(APIProvider::Groq) {
                    let delay = self.cuota_de(engine);
                    if limites.con(|d| d.local) || delay > 0.0 {
                        reason = RescueReason::Limit;
                        failure = Some(t("Límite alcanzado", "Rate limit reached").into());
                        if has_local {
                            limites.con(|d| d.local = true);
                            break;
                        }
                        self.avisar(engine, reason);
                        if !limites.esperar(delay, corte)? {
                            break;
                        }
                    }
                }
                if engine != id && engine.is_cloud() {
                    limites.api(engine);
                }
                let pedido =
                    self.pedir(x, engine, options, if attempt == 0 { terms } else { &[] }, limites, corte);
                let (raw, uncertain) = match pedido {
                    Ok(raw) => (raw, false),
                    Err(Fallo::Dudoso(raw)) => (raw, true),
                    Err(Fallo::Cortado) => return Err(Fallo::Cortado),
                    Err(e @ Fallo::Limite(segundos)) => {
                        failure = Some(t("Límite alcanzado", "Rate limit reached").into());
                        limites.fallo(engine, e.mensaje());
                        self.anotar_cuota(engine, segundos);
                        reason = RescueReason::Limit;
                        if has_local {
                            limites.con(|d| d.local = true);
                            break;
                        }
                        self.avisar(engine, reason);
                        continue;
                    }
                    Err(Fallo::Roto(texto)) => {
                        if best.text.is_empty() {
                            best_loops = voz::en_bucle(&texto, seconds);
                            best = Parte::nueva(texto, engine, true);
                        }
                        if split && x.len() > 64000 {
                            self.avisar(engine, reason);
                            if let Some(p) = self.partir(x, voice, id, engine, options, limites, corte)? {
                                return Ok(p);
                            }
                        }
                        break;
                    }
                    Err(e) => {
                        corte.comprobar()?;
                        if engine.is_cloud() {
                            limites.fallo(engine, e.mensaje());
                        }
                        failure.get_or_insert_with(|| e.mensaje());
                        if engine.is_cloud() || !best.text.is_empty() {
                            break;
                        }
                        continue;
                    }
                };
                let text = voz::limpiar(&raw, acaba_callado(x));
                let latino = ["es", "en", "pt", "fr", "de", "it"]
                    .contains(&options.language.as_deref().unwrap_or(""));
                if !engine.is_cloud()
                    && latino
                    && text.chars().any(char::is_alphabetic)
                    && !text.chars().any(|c| c.is_ascii_alphabetic() || ('À'..='ž').contains(&c))
                {
                    continue;
                }
                if options.remove_fillers
                    && voice > 0.0
                    && !text.is_empty()
                    && corregir(&text, &[], true).0.is_empty()
                {
                    only_fillers = true;
                    break;
                }
                if attempt == 0
                    && engine != EngineID::ParakeetV3
                    && voice > 0.0
                    && voice < VOZ_ESCASA
                    && lleva_termino(&text, terms)
                    && self.eco(x, engine, options, terms, &text, limites, corte)?
                {
                    return Ok(Parte::nueva("", id, false));
                }
                let loops = voz::en_bucle(&text, seconds);
                if !uncertain && !voz::dudoso(&text, voice) && !loops {
                    let k = clave(&text);
                    let inesperado = only_fillers && !ESPERADAS.split(' ').any(|e| e == k);
                    return Ok(Parte::nueva(text, engine, inesperado));
                }
                if !text.is_empty()
                    && (best.text.is_empty()
                        || (best_loops && !loops)
                        || (best_loops == loops && text.chars().count() > best.text.chars().count()))
                {
                    best = Parte::nueva(text, engine, true);
                    best_loops = loops;
                }
            }
        }
        corte.comprobar()?;
        if only_fillers && best.text.is_empty() {
            return Ok(Parte::nueva("", id, false));
        }
        Ok(Parte { failure, ..Parte::nueva(voz::colapsar(&best.text), best.id, true) })
    }

    /// ARQUITECTURA: con un clic o un soplido, Whisper repite el diccionario que recibe como pista.
    /// Si sin esa pista dice otra cosa, no había voz. El audio se queda en Historial.
    #[allow(clippy::too_many_arguments)]
    fn eco(
        &self, x: &[f32], engine: EngineID, options: &AppSettings, terms: &[DictionaryTerm], text: &str,
        limites: &Limites, corte: &Corte,
    ) -> Res<bool> {
        let otra = match self.pedir(x, engine, options, &[], limites, corte) {
            Ok(s) | Err(Fallo::Dudoso(s)) => s,
            Err(Fallo::Cortado) => return Err(Fallo::Cortado),
            Err(_) => return Ok(false),
        };
        let igual = |s: &str| clave(&corregir(&voz::limpiar(s, acaba_callado(x)), terms, options.remove_fillers).0);
        Ok(igual(&otra) != igual(text))
    }

    #[allow(clippy::too_many_arguments)]
    fn partir(
        &self, x: &[f32], voice: f64, id: EngineID, engine: EngineID, options: &AppSettings,
        limites: &Limites, corte: &Corte,
    ) -> Res<Option<Parte>> {
        let middle = x.len() / 2;
        let energia = |a: usize| x[a..a + 320].iter().map(|v| v.abs()).sum::<f32>();
        let cut = (middle - 12000..middle + 12000)
            .step_by(320)
            .min_by(|a, b| energia(*a).total_cmp(&energia(*b)))
            .unwrap_or(middle);
        let mut partes = Vec::new();
        for lado in [&x[..cut], &x[cut..]] {
            match self.resolver(lado, voice / 2.0, engine, options, &[], false, limites, corte) {
                Ok(p) if !p.review => partes.push(p),
                Err(Fallo::Cortado) => return Err(Fallo::Cortado),
                _ => return Ok(None),
            }
        }
        let motor = if partes[0].id == id { partes[1].id } else { partes[0].id };
        Ok(Some(Parte::nueva(format!("{} {}", partes[0].text, partes[1].text), motor, false)))
    }

    fn pieza(
        &self, x: &[f32], id: EngineID, settings: &AppSettings, terms: &[DictionaryTerm], limites: &Limites,
        corte: &Corte,
    ) -> Res<Parte> {
        corte.comprobar()?;
        if let Some(p) = self.anticipo.as_ref().and_then(|a| a.buscar(x)) {
            return Ok(p);
        }
        let a = voz::analizar(x, Some(id));
        if a.muestras.is_empty() {
            return Ok(Parte { discarded: a.revisar, ..Parte::nueva("", id, false) });
        }
        let mut p = self.resolver(&a.muestras, a.segundos, id, settings, terms, true, limites, corte)?;
        p.review |= a.revisar;
        Ok(p)
    }

    pub fn transcribir(
        &self, x: &[f32], id: EngineID, settings: &AppSettings, terms: &[DictionaryTerm], corte: &Corte,
    ) -> Res<Transcript> {
        corte.comprobar()?;
        let groq = id.provider() == Some(APIProvider::Groq);
        let seconds = if groq {
            x.len().div_ceil(128000).max(60)
        } else {
            id.provider().map_or(90, APIProvider::seconds)
        };
        let pieces = audio::trozos(x, seconds, groq);
        let limites = Limites::default();
        let siguiente = AtomicUsize::new(0);
        let hechas: Mutex<Vec<Option<Res<Parte>>>> = Mutex::new(vec![None; pieces.len()]);
        let grupo = corte.hijo();
        let trabajar = || {
            loop {
                let i = siguiente.fetch_add(1, Ordering::Relaxed);
                let Some(piece) = pieces.get(i) else { return };
                let r = self.pieza(piece, id, settings, terms, &limites, &grupo);
                if r.is_err() {
                    grupo.cortar();
                }
                hechas.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(r);
            }
        };
        thread::scope(|s| {
            for _ in 1..if groq { pieces.len().clamp(1, 3) } else { 1 } {
                s.spawn(trabajar);
            }
            trabajar();
        });
        corte.comprobar()?;
        let hechas = hechas.into_inner().unwrap_or_else(|e| e.into_inner());
        if let Some(e) = hechas.iter().flatten().filter_map(|r| r.as_ref().err()).find(|e| **e != Fallo::Cortado) {
            return Err(e.clone());
        }
        let ordered: Vec<Parte> = hechas.into_iter().flatten().collect::<Res<_>>()?;
        let unido =
            ordered.iter().map(|p| p.text.as_str()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        let (text, used) = corregir(&unido, terms, settings.remove_fillers);
        let (attempted, fallo_api) = limites.con(|d| (d.attempted, d.failure.clone()));
        if text.is_empty() {
            if let Some((api, provider)) = attempted.and_then(|a| Some((a, a.provider()?))) {
                let reason = fallo_api.unwrap_or_else(|| t("Sin texto", "Empty transcript").into());
                let prefix = format!("{} · ", provider.name());
                let texto = if reason.starts_with(&prefix) { reason } else { prefix + &reason };
                return Err(Fallo::Mensaje { texto, api: Some(api) });
            }
            if ordered.iter().any(|p| p.review) {
                return Err(Fallo::di(
                    ordered
                        .iter()
                        .find_map(|p| p.failure.clone())
                        .unwrap_or_else(|| t("Sin texto", "Empty transcript").into()),
                ));
            }
        }
        let rescued: Vec<EngineID> =
            ordered.iter().filter(|p| p.id != id && !p.text.is_empty()).map(|p| p.id).collect();
        Ok(Transcript {
            text,
            engine: rescued.iter().copied().find(|e| e.is_cloud()).or(rescued.first().copied()).unwrap_or(id),
            review: ordered.iter().any(|p| p.review || p.discarded),
            used,
            attempted_api: attempted,
        })
    }
}
