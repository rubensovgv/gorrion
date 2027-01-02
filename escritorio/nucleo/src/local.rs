use crate::{
    contrato::EngineID,
    fallo::{Corte, Fallo, Res},
    idioma::t,
    voz,
};
use gorrion_motor::{Parakeet, Whisper};
use std::{
    borrow::Cow,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub(crate) fn soltar_memoria() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::{
            Memory::{GetProcessHeap, HEAP_FLAGS, HeapCompact},
            Threading::{GetCurrentProcess, SetProcessWorkingSetSize},
        };
        if let Ok(h) = GetProcessHeap() {
            let _ = HeapCompact(h, HEAP_FLAGS(0));
        }
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub struct Recursos {
    pub motor: PathBuf,
    pub silero: PathBuf,
}

static RECURSOS: OnceLock<Recursos> = OnceLock::new();

pub fn recursos() -> &'static Recursos {
    RECURSOS.get_or_init(|| {
        let ejecutable = std::env::current_exe().and_then(|p| p.canonicalize()).unwrap_or_default();
        let carpeta = ejecutable.parent().unwrap_or(Path::new(".")).to_path_buf();
        let mut lugares = vec![carpeta.clone(), carpeta.join("../lib/gorrion")];
        if let Some(raiz) = std::env::var_os("GORRION_MOTOR").map(PathBuf::from) {
            lugares.insert(0, raiz.join("lib"));
        }
        for lugar in lugares {
            for silero in [lugar.join("silero.bin"), lugar.join("../silero.bin")] {
                if silero.exists() {
                    return Recursos { motor: lugar, silero };
                }
            }
        }
        Recursos { silero: carpeta.join("silero.bin"), motor: carpeta }
    })
}

pub fn hilos() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| {
        let logicos = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        if logicos <= 4 { logicos } else { (logicos / 2).clamp(4, 8) }
    })
}

enum Cargado {
    Whisper(Whisper),
    Parakeet(Parakeet),
}

#[derive(Default)]
struct Dentro {
    modelo: Option<(PathBuf, Cargado)>,
}

#[derive(Clone, Default)]
pub struct Local {
    dentro: Arc<Mutex<Dentro>>,
    soltar: Arc<AtomicBool>,
}

impl Local {
    pub fn cargado(&self) -> bool {
        self.dentro.lock().map(|d| d.modelo.is_some()).unwrap_or(false)
    }

    pub fn vaciar(&self) {
        self.soltar.store(true, Ordering::Relaxed);
        let solto = if let Ok(mut d) = self.dentro.try_lock() {
            let habia = d.modelo.take().is_some();
            self.soltar.store(false, Ordering::Relaxed);
            habia
        } else {
            false
        };
        if solto {
            soltar_memoria();
        }
    }

    pub fn preparar(&self, id: EngineID, ruta: &Path) -> Res<()> {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        self.soltar.store(false, Ordering::Relaxed);
        Self::abrir(&mut d, id, ruta)
    }

    fn abrir(d: &mut Dentro, id: EngineID, ruta: &Path) -> Res<()> {
        if d.modelo.as_ref().is_some_and(|(r, _)| r == ruta) {
            return Ok(());
        }
        if d.modelo.take().is_some() {
            soltar_memoria();
        }
        gorrion_motor::iniciar(&recursos().motor);
        let modelo = if id == EngineID::ParakeetV3 {
            Parakeet::abrir(ruta).map(Cargado::Parakeet)
        } else {
            Whisper::abrir(ruta).map(Cargado::Whisper)
        };
        let modelo =
            modelo.ok_or_else(|| Fallo::di(t("No se pudo abrir el modelo", "Could not open the model")))?;
        d.modelo = Some((ruta.to_path_buf(), modelo));
        Ok(())
    }

    pub fn transcribir(
        &self, x: &[f32], id: EngineID, ruta: &Path, language: Option<&str>, prompt: &str, corte: &Corte,
    ) -> Res<String> {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        corte.comprobar()?;
        Self::abrir(&mut d, id, ruta)?;
        let limite = Instant::now() + Duration::from_secs_f64(plazo(x.len()));
        let parar = || corte.cortado() || Instant::now() > limite;
        let texto = match &mut d.modelo.as_mut().ok_or_else(Fallo::general)?.1 {
            Cargado::Parakeet(p) => parakeet(p, x, &parar),
            Cargado::Whisper(w) => whisper(w, x, language, prompt, &parar, false, true, None),
        };
        if self.soltar.swap(false, Ordering::Relaxed) && d.modelo.take().is_some() {
            drop(d);
            soltar_memoria();
        }
        corte.comprobar()?;
        texto
    }
}

/// ARQUITECTURA: sin gráfica, un equipo modesto puede tardar varias veces lo que dura el audio.
/// El plazo solo corta un motor atascado; no uno lento.
pub fn plazo(muestras: usize) -> f64 {
    (muestras as f64 / 16000.0 * 10.0).max(180.0)
}

/// ARQUITECTURA: con un corte a media palabra, Parakeet contesta vacío o una palabra suelta.
/// Aquí solo llega audio con voz, así que se insiste con silencio alrededor y, al final, por mitades.
fn parakeet(p: &mut Parakeet, x: &[f32], parar: &(dyn Fn() -> bool + Sync)) -> Res<String> {
    let fallo = || Fallo::di(t("El modelo no terminó", "The model did not finish"));
    let corto = x.len() < 48000;
    let pico = x.iter().fold(0f32, |m, v| m.max(v.abs()));
    let entrada: Cow<'_, [f32]> = if corto && pico > 0.0 {
        Cow::Owned(x.iter().map(|v| v * 0.6 / pico).collect())
    } else {
        Cow::Borrowed(x)
    };
    let texto = p.escuchar(&entrada, hilos(), parar).ok_or_else(fallo)?;
    let palabras = |s: &str| voz::limpiar(s, false).split_whitespace().count();
    let bastan = if corto { 1 } else { 2 };
    let mut mejor = texto;
    let margenes: &[(usize, usize)] = if corto { &[(3200, 8000)] } else { &[(16000, 32000), (3200, 8000)] };
    for (antes, despues) in margenes {
        if palabras(&mejor) >= bastan {
            return Ok(mejor);
        }
        let Some(otro) = p.escuchar(&con_margen(&entrada, *antes, *despues), hilos(), parar) else {
            return Ok(mejor);
        };
        if palabras(&otro) > palabras(&mejor) {
            mejor = otro;
        }
    }
    if corto || palabras(&mejor) >= bastan {
        return Ok(mejor);
    }
    let (a, b) = entrada.split_at(pausa(&entrada));
    let mitades: Vec<String> = [a, b]
        .iter()
        .filter_map(|m| p.escuchar(&con_margen(m, 3200, 8000), hilos(), parar))
        .map(|s| s.trim().to_string())
        .filter(|s| palabras(s) > 0)
        .collect();
    let otro = mitades.join(" ");
    Ok(if palabras(&otro) > palabras(&mejor) { otro } else { mejor })
}

fn con_margen(x: &[f32], antes: usize, despues: usize) -> Vec<f32> {
    let mut v = vec![0.0; antes];
    v.extend_from_slice(x);
    v.resize(v.len() + despues, 0.0);
    v
}

fn pausa(x: &[f32]) -> usize {
    let energia = |i: usize| x[i..(i + 1600).min(x.len())].iter().map(|v| v * v).sum::<f32>();
    (x.len() / 4..x.len() * 3 / 4)
        .step_by(320)
        .min_by(|a, b| energia(*a).total_cmp(&energia(*b)))
        .map_or(x.len() / 2, |i| (i + 800).min(x.len()))
}

#[allow(clippy::too_many_arguments)]
fn whisper(
    w: &mut Whisper, x: &[f32], language: Option<&str>, prompt: &str, parar: &(dyn Fn() -> bool + Sync),
    full: bool, check_end: bool, previas: Option<&[f32]>,
) -> Res<String> {
    let tramos = w
        .escuchar(x, language.unwrap_or("auto"), prompt, if full { 0.4 } else { 0.0 }, hilos(), parar)
        .ok_or_else(|| Fallo::di(t("Whisper no terminó", "Whisper did not finish")))?;
    let propias;
    let frames = match previas {
        Some(f) => f,
        None => {
            propias = voz::probabilidades(x);
            &propias
        }
    };
    let (mut uncertain, mut verify) = (false, false);
    let mut text = String::new();
    let ultimo = tramos.len().saturating_sub(1);
    for (i, s) in tramos.iter().enumerate() {
        let start = ((s.desde.max(0) * 160 / 512) as usize).min(frames.len());
        let end = ((s.hasta.max(0) * 160 / 512) as usize + 1).clamp(start, frames.len().max(start));
        let voiced = frames[start..end].iter().filter(|v| **v > 0.12).count();
        if !frames.is_empty() && voiced == 0 && end > start + 6 {
            let nearby = &frames[start.saturating_sub(15)..(end + 15).min(frames.len())];
            if s.silencio > 0.65 && s.media < -0.8 && nearby.iter().all(|v| *v < 0.05) {
                continue;
            }
            uncertain = true;
        }
        if i == ultimo && s.media < -0.35 {
            verify = true;
        }
        if (s.media < -1.0 || s.silencio > 0.8) && voiced < 8 {
            uncertain = true;
        }
        text += &s.texto;
    }
    if verify && check_end && x.len() > 16 * 16000 {
        let mut tail = Vec::with_capacity(12 * 16000 + 8000);
        tail.extend_from_slice(&x[x.len() - 12 * 16000..]);
        tail.resize(tail.len() + 8000, 0.0);
        let other = match whisper(w, &tail, language, "", parar, false, false, None) {
            Ok(s) | Err(Fallo::Dudoso(s)) => s,
            _ => String::new(),
        };
        if !voz::final_confirmado(&text, &other) {
            uncertain = true;
        }
    }
    if uncertain && !text.is_empty() {
        return Err(Fallo::Dudoso(text));
    }
    if !full && voz::en_bucle(&text, x.len() as f64 / 16000.0) {
        return whisper(w, x, language, prompt, parar, true, check_end, Some(frames));
    }
    Ok(text)
}
