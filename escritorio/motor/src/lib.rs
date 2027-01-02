use std::{
    ffi::{CStr, CString, c_char, c_float, c_int, c_longlong, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    slice,
    sync::OnceLock,
};

type Corte = extern "C" fn(*mut c_void) -> bool;

unsafe extern "C" {
    fn gorrion_iniciar(carpeta: *const c_char) -> c_int;
    fn gorrion_procesador() -> *const c_char;
    fn gorrion_whisper_abrir(ruta: *const c_char) -> *mut c_void;
    fn gorrion_whisper_soltar(ctx: *mut c_void);
    fn gorrion_whisper_cerrar(ctx: *mut c_void);
    fn gorrion_whisper(
        ctx: *mut c_void, x: *const c_float, n: c_int, idioma: *const c_char, pista: *const c_char,
        temperatura: c_float, hilos: c_int, corte: Corte, datos: *mut c_void,
    ) -> c_int;
    fn gorrion_whisper_tramos(ctx: *mut c_void) -> c_int;
    fn gorrion_whisper_texto(ctx: *mut c_void, i: c_int) -> *const c_char;
    fn gorrion_whisper_tramo(
        ctx: *mut c_void, i: c_int, t0: *mut c_longlong, t1: *mut c_longlong, media: *mut c_float,
        silencio: *mut c_float,
    );
    fn gorrion_parakeet_abrir(ruta: *const c_char) -> *mut c_void;
    fn gorrion_parakeet_cerrar(ctx: *mut c_void);
    fn gorrion_parakeet(
        ctx: *mut c_void, x: *const c_float, n: c_int, hilos: c_int, corte: Corte, datos: *mut c_void,
    ) -> c_int;
    fn gorrion_parakeet_tramos(ctx: *mut c_void) -> c_int;
    fn gorrion_parakeet_texto(ctx: *mut c_void, i: c_int) -> *const c_char;
    fn gorrion_voz_abrir(ruta: *const c_char) -> *mut c_void;
    fn gorrion_voz_cerrar(ctx: *mut c_void);
    fn gorrion_voz(ctx: *mut c_void, x: *const c_float, n: c_int) -> c_int;
    fn gorrion_voz_valores(ctx: *mut c_void) -> *const c_float;
}

static LISTO: OnceLock<bool> = OnceLock::new();

pub fn iniciar(carpeta: &Path) -> bool {
    *LISTO.get_or_init(|| match ruta(carpeta) {
        Some(c) => unsafe { gorrion_iniciar(c.as_ptr()) > 0 },
        None => false,
    })
}

pub fn procesador() -> String {
    texto(unsafe { gorrion_procesador() })
}

fn ruta(r: &Path) -> Option<CString> {
    CString::new(r.to_str()?).ok()
}

fn texto(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

struct Aviso<'a>(&'a (dyn Fn() -> bool + Sync));

extern "C" fn cortar(datos: *mut c_void) -> bool {
    let aviso = unsafe { &*(datos as *const Aviso) };
    catch_unwind(AssertUnwindSafe(|| (aviso.0)())).unwrap_or(true)
}

pub struct Tramo {
    pub texto: String,
    pub desde: i64,
    pub hasta: i64,
    pub media: f32,
    pub silencio: f32,
}

pub struct Whisper(*mut c_void);
unsafe impl Send for Whisper {}

impl Whisper {
    pub fn abrir(archivo: &Path) -> Option<Self> {
        let ctx = unsafe { gorrion_whisper_abrir(ruta(archivo)?.as_ptr()) };
        (!ctx.is_null()).then_some(Self(ctx))
    }

    pub fn escuchar(
        &mut self, x: &[f32], idioma: &str, pista: &str, temperatura: f32, hilos: usize,
        corte: &(dyn Fn() -> bool + Sync),
    ) -> Option<Vec<Tramo>> {
        let idioma = CString::new(idioma).ok()?;
        let guia = CString::new(pista.replace('\0', "")).ok()?;
        let aviso = Aviso(corte);
        let estado = unsafe {
            gorrion_whisper(
                self.0,
                x.as_ptr(),
                x.len().try_into().ok()?,
                idioma.as_ptr(),
                if pista.is_empty() { std::ptr::null() } else { guia.as_ptr() },
                temperatura,
                hilos as c_int,
                cortar,
                &aviso as *const Aviso as *mut c_void,
            )
        };
        if estado != 0 {
            return None;
        }
        let tramos = unsafe { gorrion_whisper_tramos(self.0) };
        let res = (0..tramos).map(|i| self.tramo(i)).collect();
        unsafe { gorrion_whisper_soltar(self.0) };
        Some(res)
    }

    fn tramo(&self, i: c_int) -> Tramo {
        let (mut desde, mut hasta, mut media, mut silencio) = (0, 0, 0.0, 0.0);
        unsafe { gorrion_whisper_tramo(self.0, i, &mut desde, &mut hasta, &mut media, &mut silencio) };
        Tramo { texto: texto(unsafe { gorrion_whisper_texto(self.0, i) }), desde, hasta, media, silencio }
    }
}

impl Drop for Whisper {
    fn drop(&mut self) {
        unsafe { gorrion_whisper_cerrar(self.0) }
    }
}

pub struct Parakeet(*mut c_void);
unsafe impl Send for Parakeet {}

impl Parakeet {
    pub fn abrir(archivo: &Path) -> Option<Self> {
        let ctx = unsafe { gorrion_parakeet_abrir(ruta(archivo)?.as_ptr()) };
        (!ctx.is_null()).then_some(Self(ctx))
    }

    pub fn escuchar(&mut self, x: &[f32], hilos: usize, corte: &(dyn Fn() -> bool + Sync)) -> Option<String> {
        let aviso = Aviso(corte);
        let datos = &aviso as *const Aviso as *mut c_void;
        let estado =
            unsafe { gorrion_parakeet(self.0, x.as_ptr(), x.len().try_into().ok()?, hilos as c_int, cortar, datos) };
        if estado != 0 {
            return None;
        }
        let tramos = unsafe { gorrion_parakeet_tramos(self.0) };
        Some((0..tramos).map(|i| texto(unsafe { gorrion_parakeet_texto(self.0, i) })).collect())
    }
}

impl Drop for Parakeet {
    fn drop(&mut self) {
        unsafe { gorrion_parakeet_cerrar(self.0) }
    }
}

pub struct Voz(*mut c_void);
unsafe impl Send for Voz {}

impl Voz {
    pub fn abrir(archivo: &Path) -> Option<Self> {
        let ctx = unsafe { gorrion_voz_abrir(ruta(archivo)?.as_ptr()) };
        (!ctx.is_null()).then_some(Self(ctx))
    }

    pub fn probabilidades(&mut self, x: &[f32]) -> Vec<f32> {
        let Some(largo) = c_int::try_from(x.len()).ok().filter(|n| *n > 0) else { return Vec::new() };
        let n = unsafe { gorrion_voz(self.0, x.as_ptr(), largo) };
        let p = unsafe { gorrion_voz_valores(self.0) };
        if n <= 0 || p.is_null() {
            return Vec::new();
        }
        unsafe { slice::from_raw_parts(p, n as usize) }.to_vec()
    }
}

impl Drop for Voz {
    fn drop(&mut self) {
        unsafe { gorrion_voz_cerrar(self.0) }
    }
}
