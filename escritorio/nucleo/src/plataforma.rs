use crate::{
    contrato::{APIProvider, AudioDevice, Capabilities, PermissionState, Shortcut, ShortcutAction, ShortcutProblem, Shortcuts, Unpasted},
    fallo::Res,
};
use std::{collections::BTreeMap, sync::Arc, time::Instant};

pub type Recibir = Box<dyn FnMut(&[f32]) + Send>;
pub type Avisar = Arc<dyn Fn() + Send + Sync>;
pub type Pulsar = Arc<dyn Fn(ShortcutAction, bool, Instant) + Send + Sync>;
pub type Pegado = Box<dyn FnOnce(Result<(), Unpasted>) + Send>;

/// ARQUITECTURA: al soltarla, la captura para y no vuelve a llamar a `Recibir`.
pub trait Toma: Send {
    fn inalambrica(&self) -> bool {
        false
    }
}

pub trait Microfonos: Send + Sync {
    fn lista(&self) -> Vec<AudioDevice>;
    fn abrir(&self, id: Option<&str>, recibir: Recibir, cambio: Avisar) -> Res<Box<dyn Toma>>;
    fn permiso(&self) -> PermissionState {
        PermissionState::Granted
    }
    fn pedir_permiso(&self) {}
}

#[derive(Clone, Debug, PartialEq)]
pub struct Salida {
    pub uid: String,
    pub volumen: f32,
    pub silencio: bool,
    pub suena: bool,
    pub auriculares: bool,
}

pub trait Altavoz: Send + Sync {
    fn leer(&self, uid: Option<&str>) -> Option<Salida>;
    fn volumen(&self, uid: &str, valor: f32) -> bool;
    fn silencio(&self, uid: &str, valor: bool) -> bool;
    /// ARQUITECTURA: bloquea hasta terminar o hasta que `seguir` devuelva falso. `seguir` recibe la muestra que suena.
    fn sonar(&self, x: &[f32], ritmo: usize, volumen: f32, seguir: &mut dyn FnMut(usize) -> bool) -> Res<()>;
}

pub trait Teclado: Send + Sync {
    fn configurar(&self, atajos: &Shortcuts, pulsar: Pulsar) -> BTreeMap<ShortcutAction, ShortcutProblem>;
    /// ARQUITECTURA: en los escritorios que registran todo de una vez, el de cancelar se da antes de `configurar`.
    fn preparar_cancelar(&self, _: Option<&Shortcut>) {}
    fn cancelar(&self, atajo: Option<&Shortcut>) -> bool;
    fn parar(&self);
    fn teclas_pulsadas(&self) -> bool;
    fn rotulos(&self) -> BTreeMap<ShortcutAction, String> {
        BTreeMap::new()
    }
    /// ARQUITECTURA: el escritorio puede cambiar los atajos por su cuenta y tarda en contestar.
    fn al_rotular(&self, _: Avisar) {}
    fn abrir_ajustes(&self) {}
}

pub trait Entrega: Send + Sync {
    fn copiar(&self, texto: &str) -> bool;
    fn pegar(&self) -> Result<(), Unpasted>;
    fn seleccion(&self) -> Option<String>;
    fn app_activa(&self) -> Option<String>;
    fn permiso(&self) -> PermissionState {
        PermissionState::Granted
    }
    fn pedir_permiso(&self) {}
}

pub trait Llavero: Send + Sync {
    fn leer(&self, provider: APIProvider) -> Option<String>;
    /// ARQUITECTURA: dice si hay clave sin leerla ni pedir que se abra el almacén.
    fn hay(&self, provider: APIProvider) -> bool;
    fn guardar(&self, provider: APIProvider, clave: Option<&str>) -> Res<()>;
}

pub trait Sesion: Send + Sync {
    fn arrancar_solo(&self, activo: bool) -> Res<()>;
    fn despierto(&self, activo: bool);
    fn memoria(&self) -> u64;
    fn capacidades(&self) -> Capabilities;
}

#[derive(Clone)]
pub struct Plataforma {
    pub microfonos: Arc<dyn Microfonos>,
    pub altavoz: Arc<dyn Altavoz>,
    pub teclado: Arc<dyn Teclado>,
    pub entrega: Arc<dyn Entrega>,
    pub llavero: Arc<dyn Llavero>,
    pub sesion: Arc<dyn Sesion>,
}
