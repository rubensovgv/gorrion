use gorrion_nucleo::plataforma::Plataforma;
use std::sync::{Arc, atomic::AtomicBool};

pub mod teclas;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
pub use linux::{entorno, isla::Isla, sistema};
#[cfg(target_os = "macos")]
pub mod muestra;
#[cfg(target_os = "macos")]
pub use muestra::{Isla, entorno, sistema};
#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub use windows::{entorno, isla::Isla, sistema};

/// ARQUITECTURA: cierto mientras la ventana de Gorrión tiene el foco. Nunca se pega dentro de ella.
pub static PROPIA: AtomicBool = AtomicBool::new(false);

pub trait Propio: Send + Sync {
    fn con_bandeja(&self, _: bool) {}
}

pub struct Sistema {
    pub plataforma: Plataforma,
    pub propio: Arc<dyn Propio>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toque {
    Mover(i32, i32),
    Pulsar(i32, i32),
    Soltar(i32, i32),
    Salir,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pantalla {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub escala: f32,
}

pub type Tocar = Box<dyn Fn(Toque) + Send>;
