use crate::{
    audio,
    contrato::{AppSettings, DictionaryTerm},
    fallo::{Corte, Fallo, Res, informe},
    transcripcion::{Limites, Motor, Parte},
    voz,
};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::Mutex,
};

#[derive(Default)]
pub struct Anticipo(Mutex<HashMap<[u8; 32], Parte>>);

fn huella(x: &[f32]) -> [u8; 32] {
    let mut suma = Sha256::new();
    let mut buf = [0u8; 4096];
    for trozo in x.chunks(1024) {
        for (dst, v) in buf.chunks_exact_mut(4).zip(trozo) {
            dst.copy_from_slice(&v.to_le_bytes());
        }
        suma.update(&buf[..trozo.len() * 4]);
    }
    suma.finalize().into()
}

impl Anticipo {
    pub fn buscar(&self, x: &[f32]) -> Option<Parte> {
        let dentro = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if dentro.is_empty() { None } else { dentro.get(&huella(x)).cloned() }
    }

    pub fn seguir(
        &self, archivo: &Path, motor: &Motor, options: &AppSettings, terms: &[DictionaryTerm], corte: &Corte,
    ) {
        match self.recorrer(archivo, motor, options, terms, corte) {
            Ok(()) | Err(Fallo::Cortado) => {}
            Err(e) => informe("anticipo", &e.mensaje()),
        }
    }

    fn recorrer(
        &self, archivo: &Path, motor: &Motor, options: &AppSettings, terms: &[DictionaryTerm], corte: &Corte,
    ) -> Res<()> {
        let mut local = options.clone();
        local.fallback_enabled = false;
        local.rescue_with_api = false;
        let mut offset = 0u64;
        loop {
            corte.esperar(1.0)?;
            if audio::peso(archivo) <= offset + 90 * audio::BYTES {
                continue;
            }
            let mut f = std::fs::File::open(archivo)?;
            f.seek(SeekFrom::Start(offset))?;
            let mut datos = Vec::new();
            f.take(91 * audio::BYTES).read_to_end(&mut datos)?;
            let x = audio::muestras(&datos);
            let Some(rango) = audio::rangos(&x, 90, false).into_iter().next() else { return Ok(()) };
            let pieza = &x[rango];
            if pieza.len() >= x.len() {
                return Ok(());
            }
            let a = voz::analizar(pieza, Some(options.engine));
            if a.revisar {
                return Ok(());
            }
            if !a.muestras.is_empty() {
                let r = motor.resolver(
                    &a.muestras,
                    a.segundos,
                    options.engine,
                    &local,
                    terms,
                    true,
                    &Limites::default(),
                    corte,
                )?;
                corte.comprobar()?;
                if r.text.is_empty() || r.review {
                    return Ok(());
                }
                self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(huella(pieza), r);
            }
            offset += pieza.len() as u64 * 4;
        }
    }
}
