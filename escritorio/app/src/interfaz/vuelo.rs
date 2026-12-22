use super::tema::*;
use egui::{Painter, Rect, Shape, pos2};
use std::sync::OnceLock;

pub const DURACION: f64 = 2.4;
const ENTRADA: f64 = 0.45;
const DISOLVER: f64 = 1.35;

pub struct Cuadro {
    pub cols: usize,
    pub filas: usize,
    pub luz: Vec<u8>,
}

fn ciclo() -> &'static [Cuadro] {
    static CICLO: OnceLock<Vec<Cuadro>> = OnceLock::new();
    CICLO.get_or_init(|| {
        (1..=6)
            .filter_map(|i| original(&format!("vuelo-{i}")))
            .map(|i| Cuadro { cols: i.width() as usize, filas: i.height() as usize, luz: i.pixels().map(|p| p.0[0]).collect() })
            .collect()
    })
}

fn azar(a: i64, b: i64) -> f64 {
    let mut h = (a.wrapping_mul(73_856_093) ^ b.wrapping_mul(19_349_663)) as u64;
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((h ^ (h >> 31)) % 10_000) as f64 / 10_000.0
}

pub fn pintar(p: &Painter, r: Rect, s: f64) {
    let ciclo = ciclo();
    p.rect_filled(r, 0.0, con_opacidad(PANTALLA, (1.0 - suave((s - 1.85) / 0.5)) as f32));
    if ciclo.is_empty() {
        return;
    }
    let q = &ciclo[(s * 14.0) as usize % ciclo.len()];
    let paso = 6.0f32;
    let llegada = suave(s / 0.9);
    let ox = (f64::from(r.width() / paso) - q.cols as f64) / 2.0 - (1.0 - llegada) * 26.0;
    let oy = (f64::from(r.height() / paso) - q.filas as f64) / 2.0 + (1.0 - llegada) * 9.0 + (s * 5.0).sin() * 1.2;
    let (x0, y0) = (ox.round() as f32, oy.round() as f32);
    for f in 0..q.filas {
        for c in 0..q.cols {
            let v = f64::from(q.luz[f * q.cols + c]) / 255.0;
            if v <= 0.12 {
                continue;
            }
            let (cf, ff) = (c as i64, f as i64);
            let azaroso = azar(cf, ff);
            let nace = suave((s - azaroso * ENTRADA) / 0.16);
            let fuga = suave((s - DISOLVER - azaroso * 0.55 - (1.0 - c as f64 / q.cols as f64) * 0.2) / 0.32);
            let vida = nace * (1.0 - fuga);
            if vida <= 0.02 {
                continue;
            }
            let dx = -fuga * (4.0 + 10.0 * azar(ff, cf));
            let dy = fuga * (azar(cf + 91, ff) - 0.4) * 9.0;
            let x = (x0 + c as f32 + 0.5 + (dx / 2.0).round() as f32) * paso;
            let y = (y0 + f as f32 + 0.5 + (dy / 2.0).round() as f32) * paso;
            let d = paso * 0.74 * v.sqrt() as f32 * (0.55 + 0.45 * vida) as f32;
            let capa = ((vida * 5.0) as usize).min(4);
            let c = pos2(r.left() + x, r.top() + y);
            p.add(Shape::circle_filled(c, d / 2.0, con_opacidad(LUZ, (capa + 1) as f32 / 5.0)));
        }
    }
}
