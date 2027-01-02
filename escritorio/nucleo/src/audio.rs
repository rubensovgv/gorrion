use crate::fallo::{Fallo, Res};
use flacenc::{component::BitRepr, error::Verify};
use std::path::Path;

pub const RITMO: usize = 16000;
pub const BYTES: u64 = 64000;

pub fn peso(archivo: &Path) -> u64 {
    std::fs::metadata(archivo).map(|m| m.len()).unwrap_or(0)
}

pub fn duracion(archivo: &Path) -> f64 {
    peso(archivo) as f64 / BYTES as f64
}

pub fn muestras(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .map(|v| if v.is_finite() { v } else { 0.0 })
        .collect()
}

pub fn bytes(x: &[f32]) -> Vec<u8> {
    x.iter().flat_map(|v| v.to_le_bytes()).collect()
}

pub fn leer(archivo: &Path) -> Res<Vec<f32>> {
    if archivo.extension().is_some_and(|e| e == "wav") {
        let datos = std::fs::read(archivo)?;
        return wav(&datos).ok_or_else(Fallo::general);
    }
    let mut f = std::fs::File::open(archivo)?;
    let largo = f.metadata().map(|m| m.len() as usize).unwrap_or(0);
    let mut salida = Vec::with_capacity(largo / 4);
    let mut buf = [0u8; 65536];
    let mut sobra = 0usize;
    loop {
        let n = std::io::Read::read(&mut f, &mut buf[sobra..])?;
        if n == 0 {
            break;
        }
        let total = sobra + n;
        let usado = total & !3;
        for b in buf[..usado].chunks_exact(4) {
            let v = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            salida.push(if v.is_finite() { v } else { 0.0 });
        }
        sobra = total - usado;
        if sobra > 0 {
            buf.copy_within(usado..total, 0);
        }
    }
    Ok(salida)
}

pub fn wav(datos: &[u8]) -> Option<Vec<f32>> {
    let (x, canales, ritmo) = wav_original(datos)?;
    let mono: Vec<f32> =
        x.chunks(canales).map(|c| c.iter().sum::<f32>() / canales as f32).collect();
    if ritmo == RITMO {
        return Some(mono);
    }
    let paso = ritmo as f64 / RITMO as f64;
    let n = (mono.len() as f64 / paso) as usize;
    let ancho = paso.max(1.0);
    Some(
        (0..n)
            .map(|i| {
                let a = (i as f64 * paso) as usize;
                let b = ((i as f64 * paso + ancho).ceil() as usize).clamp(a + 1, mono.len());
                mono[a..b].iter().sum::<f32>() / (b - a) as f32
            })
            .collect(),
    )
}

pub fn wav_original(datos: &[u8]) -> Option<(Vec<f32>, usize, usize)> {
    if datos.get(..4)? != b"RIFF" {
        return None;
    }
    let (mut canales, mut ritmo, mut bits, mut coma) = (1usize, 0usize, 16usize, false);
    let mut i = 12;
    while i + 8 <= datos.len() {
        let n = u32::from_le_bytes(datos[i + 4..i + 8].try_into().ok()?) as usize;
        let cuerpo = &datos[i + 8..(i + 8).saturating_add(n).min(datos.len())];
        match &datos[i..i + 4] {
            b"fmt " if cuerpo.len() >= 16 => {
                let tipo = u16::from_le_bytes([cuerpo[0], cuerpo[1]]);
                canales = u16::from_le_bytes([cuerpo[2], cuerpo[3]]).max(1) as usize;
                ritmo = u32::from_le_bytes(cuerpo[4..8].try_into().ok()?) as usize;
                bits = u16::from_le_bytes([cuerpo[14], cuerpo[15]]) as usize;
                coma = tipo == 3 || (tipo == 0xFFFE && cuerpo.get(24) == Some(&3));
            }
            b"data" if ritmo > 0 => {
                let x = match (bits, coma) {
                    (16, _) => cuerpo
                        .chunks_exact(2)
                        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
                        .collect(),
                    (24, _) => cuerpo
                        .chunks_exact(3)
                        .map(|b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8388608.0)
                        .collect(),
                    (32, true) => muestras(cuerpo),
                    _ => return None,
                };
                return Some((x, canales, ritmo));
            }
            _ => {}
        }
        i = i.checked_add(8 + n + (n & 1))?;
    }
    None
}

pub fn flac(x: &[f32]) -> Res<Vec<u8>> {
    let error = || Fallo::di(crate::idioma::t("Audio vacío", "Empty audio"));
    if x.is_empty() {
        return Err(error());
    }
    let enteros: Vec<i32> = x.iter().map(|v| (v.clamp(-1.0, 1.0) * 32767.0).round() as i32).collect();
    let config = flacenc::config::Encoder::default().into_verified().map_err(|_| error())?;
    let fuente = flacenc::source::MemSource::from_samples(&enteros, 1, 16, RITMO);
    let flujo = flacenc::encode_with_fixed_block_size(&config, fuente, config.block_size).map_err(|_| error())?;
    let mut salida = flacenc::bitsink::ByteSink::new();
    flujo.write(&mut salida).map_err(|_| error())?;
    Ok(salida.as_slice().to_vec())
}

pub fn rangos(x: &[f32], seconds: usize, balanced: bool) -> Vec<std::ops::Range<usize>> {
    let energies: Vec<f32> = x.chunks(320).map(|c| c.iter().map(|v| v * v).sum::<f32>() / 320.0).collect();
    let mut nonzero: Vec<f32> = energies.iter().copied().filter(|v| *v > 0.0).collect();
    if nonzero.is_empty() {
        return Vec::new();
    }
    let idx = nonzero.len() / 10;
    let nth = *nonzero.select_nth_unstable_by(idx, f32::total_cmp).1;
    let gate = (nth * 2.0).min(0.000002).max(0.00000001);
    if !energies.iter().any(|v| *v > gate) {
        return Vec::new();
    }
    let end = energies.len();
    let mut result = Vec::new();
    let mut i = 0;
    while i < end {
        let base = if balanced { result.len() * seconds * 50 } else { i };
        let mut j = end.min(base + seconds * 50);
        if j < end {
            j = ((i + 1).max(j.saturating_sub(400))..j)
                .min_by(|a, b| energies[*a].total_cmp(&energies[*b]))
                .unwrap_or(j);
        }
        let j = j.max(i + 1);
        result.push(i * 320..(j * 320).min(x.len()));
        i = j;
    }
    result
}

pub fn trozos(x: &[f32], seconds: usize, balanced: bool) -> Vec<Vec<f32>> {
    rangos(x, seconds, balanced).into_iter().map(|r| x[r].to_vec()).collect()
}
