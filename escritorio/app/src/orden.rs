use gorrion_nucleo::{
    contrato::{APIKeyState, APIProvider, AppSettings, DictionaryTerm, EngineID, Estado, ModelState, Shortcut, ShortcutAction},
    modelo::Gorrion,
};
use std::sync::Arc;
use uuid::Uuid;

pub type Ajuste = Box<dyn FnOnce(&mut AppSettings) + Send>;
pub type Lista = Box<dyn FnOnce(Vec<f32>) + Send>;

pub enum Orden {
    EmpezarOParar,
    Terminar,
    Cancelar,
    QuitarAviso,
    Ajustar(Ajuste),
    Copiar(Uuid),
    CopiarUltimo,
    PegarUltimo,
    Retranscribir(Uuid, Option<EngineID>),
    Reproducir(Uuid),
    Saltar(f64),
    Borrar(Uuid),
    PonerTermino(DictionaryTerm),
    BorrarTermino(Uuid),
    ImportarHandy,
    Instalar(EngineID),
    CancelarDescarga(EngineID),
    Desinstalar(EngineID),
    PonerAtajo(ShortcutAction, Option<Shortcut>),
    CapturarAtajo(bool),
    AtajosDelEscritorio,
    CargarClaves,
    PonerClave(APIProvider, String),
    QuitarClave(APIProvider),
    ProbarMicrofono,
    PedirMicrofono,
    PedirPegado,
    Refrescar,
}

/// ARQUITECTURA: todo lo que la interfaz sabe del programa. Lo cumplen el de verdad y el de muestra.
pub trait Modelo: Send + Sync {
    fn estado(&self) -> Arc<Estado>;
    fn niveles(&self, cuantos: usize) -> Vec<f32>;
    fn ordenar(&self, orden: Orden);
    fn onda(&self, id: Uuid, cubos: usize, lista: Lista);
    fn factor_salida(&self) -> f32 {
        1.0
    }
    fn esperar_salida(&self) {}
    fn nivel(&self) -> f32 {
        self.niveles(1)[0]
    }
}

impl Modelo for Gorrion {
    fn estado(&self) -> Arc<Estado> {
        Gorrion::estado(self)
    }

    fn niveles(&self, cuantos: usize) -> Vec<f32> {
        self.medidor().niveles(cuantos)
    }

    fn onda(&self, id: Uuid, cubos: usize, lista: Lista) {
        Gorrion::onda(self, id, cubos, lista);
    }

    fn factor_salida(&self) -> f32 {
        Gorrion::factor_salida(self)
    }

    fn esperar_salida(&self) {
        Gorrion::esperar_salida(self);
    }

    fn ordenar(&self, orden: Orden) {
        match orden {
            Orden::EmpezarOParar => self.empezar_o_parar(),
            Orden::Terminar => self.terminar(),
            Orden::Cancelar => self.cancelar(),
            Orden::QuitarAviso => self.quitar_aviso(),
            Orden::Ajustar(f) => self.ajustar(f),
            Orden::Copiar(id) => self.copiar(id),
            Orden::CopiarUltimo => self.copiar_ultimo(),
            Orden::PegarUltimo => self.pegar_ultimo(),
            Orden::Retranscribir(id, motor) => self.retranscribir(id, motor),
            Orden::Reproducir(id) => self.reproducir(id),
            Orden::Saltar(f) => self.saltar(f),
            Orden::Borrar(id) => self.borrar(id),
            Orden::PonerTermino(t) => self.poner_termino(t),
            Orden::BorrarTermino(id) => self.borrar_termino(id),
            Orden::ImportarHandy => self.importar_handy(),
            Orden::Instalar(id) => self.instalar(id),
            Orden::CancelarDescarga(id) => self.cancelar_descarga(id),
            Orden::Desinstalar(id) => self.desinstalar(id),
            Orden::PonerAtajo(accion, atajo) => self.poner_atajo(atajo, accion),
            Orden::CapturarAtajo(si) => self.capturar_atajo(si),
            Orden::AtajosDelEscritorio => self.atajos_del_escritorio(),
            Orden::CargarClaves => self.cargar_claves(),
            Orden::PonerClave(p, clave) => self.poner_clave(p, clave),
            Orden::QuitarClave(p) => self.quitar_clave(p),
            Orden::ProbarMicrofono => self.probar_microfono(),
            Orden::PedirMicrofono => self.pedir_microfono(),
            Orden::PedirPegado => self.pedir_pegado(),
            Orden::Refrescar => self.refrescar(),
        }
    }
}

pub fn clave_sirve(estado: APIKeyState) -> bool {
    !matches!(estado, APIKeyState::Missing | APIKeyState::Invalid)
}

pub fn sirve(e: &Estado, motor: EngineID) -> bool {
    match motor.provider() {
        Some(p) => clave_sirve(e.api_keys.get(&p).copied().unwrap_or_default()),
        None => e.models.iter().any(|m| m.id == motor && m.state == ModelState::Installed),
    }
}

pub fn elegir(modelo: &dyn Modelo, motor: EngineID) {
    modelo.ordenar(Orden::Ajustar(Box::new(move |a| {
        a.engine = motor;
        if motor.is_cloud() { a.last_api_engine = motor } else { a.last_local_engine = Some(motor) }
    })));
}
