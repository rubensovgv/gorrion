use super::{Pantalla, Propio, Sistema, Tocar};
use gorrion_nucleo::{
    contrato::*,
    fallo::{Fallo, Res},
    plataforma::*,
};
use std::{collections::BTreeMap, path::Path, sync::Arc};

/// ARQUITECTURA: en Mac la app es la de Swift. Esto solo deja compilar aquí la interfaz y sacar las capturas.
struct Muestra;

impl Microfonos for Muestra {
    fn lista(&self) -> Vec<AudioDevice> {
        Vec::new()
    }
    fn abrir(&self, _: Option<&str>, _: Recibir, _: Avisar) -> Res<Box<dyn Toma>> {
        Err(Fallo::general())
    }
}

impl Altavoz for Muestra {
    fn leer(&self, _: Option<&str>) -> Option<Salida> {
        None
    }
    fn volumen(&self, _: &str, _: f32) -> bool {
        false
    }
    fn silencio(&self, _: &str, _: bool) -> bool {
        false
    }
    fn sonar(&self, _: &[f32], _: usize, _: f32, _: &mut dyn FnMut(usize) -> bool) -> Res<()> {
        Ok(())
    }
}

impl Teclado for Muestra {
    fn configurar(&self, _: &Shortcuts, _: Pulsar) -> BTreeMap<ShortcutAction, ShortcutProblem> {
        BTreeMap::new()
    }
    fn cancelar(&self, _: Option<&Shortcut>) -> bool {
        true
    }
    fn parar(&self) {}
    fn teclas_pulsadas(&self) -> bool {
        false
    }
}

impl Entrega for Muestra {
    fn copiar(&self, _: &str) -> bool {
        false
    }
    fn pegar(&self) -> Result<(), Unpasted> {
        Err(Unpasted::Other)
    }
    fn seleccion(&self) -> Option<String> {
        None
    }
    fn app_activa(&self) -> Option<String> {
        None
    }
}

impl Llavero for Muestra {
    fn hay(&self, _: APIProvider) -> bool {
        false
    }
    fn leer(&self, _: APIProvider) -> Option<String> {
        None
    }
    fn guardar(&self, _: APIProvider, _: Option<&str>) -> Res<()> {
        Err(Fallo::general())
    }
}

impl Sesion for Muestra {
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

impl Propio for Muestra {}

pub fn sistema(_: &Path) -> Sistema {
    let m = Arc::new(Muestra);
    let plataforma = Plataforma {
        microfonos: m.clone(),
        altavoz: m.clone(),
        teclado: m.clone(),
        entrega: m.clone(),
        llavero: m.clone(),
        sesion: m.clone(),
    };
    Sistema { plataforma, propio: m }
}

pub struct Isla;

impl Isla {
    pub fn abrir(_: Tocar) -> Option<Self> {
        None
    }
    pub fn pantalla(&self, _: bool) -> Option<Pantalla> {
        None
    }
    pub fn pintar(&mut self, _: i32, _: i32, _: u32, _: u32, _: &[u32]) {}
    pub fn ocultar(&mut self) {}
}

pub mod entorno {
    pub fn idioma() -> Option<String> {
        std::env::var("LANG").ok()
    }
    pub fn movimiento_reducido() -> bool {
        false
    }
    pub fn aviso_grave(texto: &str) {
        eprintln!("{texto}");
    }
    pub fn consola() {}
    pub fn soltar_memoria() {}
    pub fn presentarse() {}
    pub fn al_terminar(_: impl FnOnce() + Send + 'static) {}
}
