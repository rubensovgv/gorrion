use crate::interfaz::aparato::{Momento, Sonidos};
use gorrion_nucleo::{audio, contrato::AppSettings, plataforma::Altavoz};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

macro_rules! timbres {
    ($($n:literal),*) => {
        fn timbre(nombre: &str, fin: bool) -> &'static [u8] {
            match (nombre, fin) {
                $(($n, false) => include_bytes!(concat!("../../../Sources/Gorrion/Resources/Sonidos/", $n, "-inicio.wav")),
                ($n, true) => include_bytes!(concat!("../../../Sources/Gorrion/Resources/Sonidos/", $n, "-fin.wav")),)*
                (_, fin) => timbre("gorrion", fin),
            }
        }
    };
}

timbres!("gorrion", "grave", "trino", "gota", "madera", "campana", "suave", "consola");

fn sintonia(nombre: &str) -> &'static [u8] {
    match nombre {
        "bienvenida" => include_bytes!("../sonidos/bienvenida.wav"),
        "entrada" => include_bytes!("../sonidos/entrada.wav"),
        _ => include_bytes!("../sonidos/piar.wav"),
    }
}

fn ganancia(volumen: f64) -> f32 {
    (volumen * volumen).clamp(0.0, 1.0) as f32
}

pub struct Parlante {
    altavoz: Arc<dyn Altavoz>,
    turnos: [Arc<AtomicU64>; 2],
}

impl Parlante {
    pub fn nuevo(altavoz: Arc<dyn Altavoz>) -> Self {
        Self { altavoz, turnos: Default::default() }
    }

    fn tocar(&self, via: usize, datos: &'static [u8], volumen: f32) {
        let turno = self.turnos[via].clone();
        let mio = turno.fetch_add(1, Ordering::Relaxed) + 1;
        if volumen <= 0.0 {
            return;
        }
        let altavoz = self.altavoz.clone();
        let _ = std::thread::Builder::new().name("sonido".into()).spawn(move || {
            let Some((x, canales, ritmo)) = audio::wav_original(datos) else { return };
            let mono: Vec<f32> = x.chunks(canales.max(1)).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
            let _ = altavoz.sonar(&mono, ritmo, volumen, &mut |_| turno.load(Ordering::Relaxed) == mio);
        });
    }
}

impl Sonidos for Parlante {
    fn sintonia(&self, nombre: &'static str, ajustes: &AppSettings) {
        self.tocar(0, sintonia(nombre), (2.0 * ganancia(ajustes.sound_volume)).min(1.0));
    }

    fn parar_sintonia(&self) {
        self.turnos[0].fetch_add(1, Ordering::Relaxed);
    }

    fn timbre(&self, momento: Momento, ajustes: &AppSettings, salida: f32) {
        if salida > 0.0 {
            let volumen = (ganancia(ajustes.sound_volume) / salida).min(1.0);
            self.tocar(1, timbre(&ajustes.sound_name, momento == Momento::Fin), volumen);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todos_los_sonidos_se_leen() {
        for n in ["gorrion", "grave", "trino", "gota", "madera", "campana", "suave", "consola", "no-existe"] {
            for fin in [false, true] {
                let (x, canales, ritmo) = audio::wav_original(timbre(n, fin)).unwrap();
                assert!(x.len() > 1000 && canales >= 1 && ritmo >= 8000, "{n}");
            }
        }
        for n in ["bienvenida", "entrada", "piar"] {
            assert!(audio::wav_original(sintonia(n)).unwrap().0.len() > 20_000, "{n}");
        }
    }
}
