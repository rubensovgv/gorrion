pub mod audio;
pub mod entorno;
pub mod entrega;
pub mod isla;
pub mod sesion;
pub mod teclado;

use crate::plataforma::{Propio, Sistema};
use gorrion_nucleo::plataforma::Plataforma;
use std::{path::Path, sync::Arc};

struct Nada;
impl Propio for Nada {}

pub fn sistema(_: &Path) -> Sistema {
    let audio = Arc::new(audio::Audio);
    Sistema {
        plataforma: Plataforma {
            microfonos: audio.clone(),
            altavoz: audio,
            teclado: Arc::new(teclado::Teclas::abrir()),
            entrega: Arc::new(entrega::Papel::abrir()),
            llavero: Arc::new(sesion::Credenciales),
            sesion: Arc::new(sesion::Equipo::default()),
        },
        propio: Arc::new(Nada),
    }
}
