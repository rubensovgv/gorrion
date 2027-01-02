use egui::{
    ClippedPrimitive, Color32, ImageData, Mesh, TextureId, TextureOptions,
    epaint::{Primitive, Vertex, textures::TexturesDelta},
};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
};

const LADO: i32 = 64;
const FIJO: f32 = 16.0;

/// ARQUITECTURA: se pinta con la CPU para no depender de una tarjeta gráfica ni cargar sus controladores. Cada baldosa guarda la huella de lo que la toca y solo se repinta si cambia.
#[derive(Default)]
pub struct Raster {
    pub ancho: i32,
    pub alto: i32,
    pub puntos: Vec<u32>,
    texturas: HashMap<TextureId, Textura>,
    huellas: Vec<u64>,
    nuevas: Vec<u64>,
    trazos: Vec<Trazo>,
}

struct Textura {
    w: i32,
    h: i32,
    puntos: Vec<Color32>,
    repite: bool,
    version: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caja {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Caja {
    fn cruce(self, o: Self) -> Self {
        Self { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) }
    }

    fn vacia(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
}

enum Forma {
    Lisa(Color32),
    Copia { tex: TextureId, u: i32, v: i32, tinte: Color32 },
    Triangulo { v: [Vertex; 3], tex: Option<TextureId> },
}

struct Trazo {
    caja: Caja,
    forma: Forma,
}

impl Raster {
    pub fn pintar(
        &mut self, piezas: &[ClippedPrimitive], cambios: &TexturesDelta, escala: f32, (w, h): (i32, i32), fondo: Color32,
    ) -> Vec<Caja> {
        self.texturas(cambios);
        if (w, h) != (self.ancho, self.alto) {
            self.ancho = w;
            self.alto = h;
            self.puntos = vec![0; (w * h) as usize];
            self.huellas = Vec::new();
        }
        let mut trazos = std::mem::take(&mut self.trazos);
        trazos.clear();
        self.llenar_trazos(piezas, escala, &mut trazos);
        let sucias = self.comparar(&trazos, fondo);
        for c in &sucias {
            for y in c.y0..c.y1 {
                self.fila(y, c.x0, c.x1).fill(argb(fondo));
            }
            for t in &trazos {
                let corte = t.caja.cruce(*c);
                if !corte.vacia() {
                    self.trazar(t, corte);
                }
            }
        }
        self.trazos = trazos;
        for id in &cambios.free {
            self.texturas.remove(id);
        }
        sucias
    }

    fn texturas(&mut self, cambios: &TexturesDelta) {
        for (id, lista) in &cambios.set {
            for d in lista {
                let ImageData::Color(img) = &d.image;
                let [w, h] = img.resolution();
                match (d.pos, self.texturas.get_mut(id)) {
                    (Some([x, y]), Some(t)) => {
                        for f in 0..h {
                            let a = (y + f) * t.w as usize + x;
                            t.puntos[a..a + w].copy_from_slice(&img.pixels()[f * w..(f + 1) * w]);
                        }
                        t.version += 1;
                    }
                    _ => {
                        let version = self.texturas.get(id).map_or(0, |t| t.version + 1);
                        let repite = d.options.wrap_mode != TextureOptions::LINEAR.wrap_mode;
                        self.texturas.insert(*id, Textura { w: w as i32, h: h as i32, puntos: img.pixels().to_vec(), repite, version });
                    }
                }
            }
        }
    }

    fn llenar_trazos(&self, piezas: &[ClippedPrimitive], escala: f32, r: &mut Vec<Trazo>) {
        let toda = Caja { x0: 0, y0: 0, x1: self.ancho, y1: self.alto };
        for p in piezas {
            let Primitive::Mesh(m) = &p.primitive else { continue };
            let borde = |v: f32| (v * escala).round() as i32;
            let c = p.clip_rect;
            let marco = Caja { x0: borde(c.min.x), y0: borde(c.min.y), x1: borde(c.max.x), y1: borde(c.max.y) }.cruce(toda);
            if !marco.vacia() {
                self.malla(m, escala, marco, r);
            }
        }
    }

    fn malla(&self, m: &Mesh, escala: f32, marco: Caja, r: &mut Vec<Trazo>) {
        let punto = |i: u32| {
            let mut v = m.vertices[i as usize];
            v.pos.x = (v.pos.x * escala * FIJO).round() / FIJO;
            v.pos.y = (v.pos.y * escala * FIJO).round() / FIJO;
            v
        };
        let ind = &m.indices;
        let mut i = 0;
        while i + 2 < ind.len() {
            let (a, b, c) = (punto(ind[i]), punto(ind[i + 1]), punto(ind[i + 2]));
            if i + 5 < ind.len() && ind[i + 3] == ind[i + 2] && ind[i + 4] == ind[i + 1] {
                let d = punto(ind[i + 5]);
                if let Some(t) = self.rectangulo(m.texture_id, a, b, c, d, marco) {
                    if !t.caja.vacia() {
                        r.push(t);
                    }
                    i += 6;
                    continue;
                }
            }
            i += 3;
            if [a, b, c].iter().all(|v| v.color.a() == 0 && v.color == Color32::TRANSPARENT) {
                continue;
            }
            let (x0, x1) = extremos([a.pos.x, b.pos.x, c.pos.x]);
            let (y0, y1) = extremos([a.pos.y, b.pos.y, c.pos.y]);
            let caja = Caja { x0: x0.floor() as i32, y0: y0.floor() as i32, x1: x1.ceil() as i32, y1: y1.ceil() as i32 }.cruce(marco);
            if !caja.vacia() {
                let lisa = [a, b, c].iter().all(|v| v.uv == egui::epaint::WHITE_UV);
                r.push(Trazo { caja, forma: Forma::Triangulo { v: [a, b, c], tex: (!lisa).then_some(m.texture_id) } });
            }
        }
    }

    fn rectangulo(&self, tex: TextureId, a: Vertex, b: Vertex, c: Vertex, d: Vertex, marco: Caja) -> Option<Trazo> {
        let recto = a.pos.y == b.pos.y && c.pos.y == d.pos.y && a.pos.x == c.pos.x && b.pos.x == d.pos.x;
        if !recto || a.pos.x > b.pos.x || a.pos.y > c.pos.y || [b, c, d].iter().any(|v| v.color != a.color) {
            return None;
        }
        let centro = |v: f32| (v - 0.5).ceil() as i32;
        let caja = Caja { x0: centro(a.pos.x), y0: centro(a.pos.y), x1: centro(d.pos.x), y1: centro(d.pos.y) };
        if [a, b, c, d].iter().all(|v| v.uv == egui::epaint::WHITE_UV) {
            return Some(Trazo { caja: caja.cruce(marco), forma: Forma::Lisa(a.color) });
        }
        let t = self.texturas.get(&tex)?;
        let (u0, v0) = (a.uv.x * t.w as f32, a.uv.y * t.h as f32);
        let (u1, v1) = (d.uv.x * t.w as f32, d.uv.y * t.h as f32);
        let igual = ((u1 - u0) - (d.pos.x - a.pos.x)).abs() < 0.02 && ((v1 - v0) - (d.pos.y - a.pos.y)).abs() < 0.02;
        let entero = |v: f32| (v - v.round()).abs() < 0.02;
        if !igual || !entero(u0) || !entero(v0) || !entero(a.pos.x) || !entero(a.pos.y) {
            return None;
        }
        let forma = Forma::Copia { tex, u: u0.round() as i32 - caja.x0, v: v0.round() as i32 - caja.y0, tinte: a.color };
        Some(Trazo { caja: caja.cruce(marco), forma })
    }

    fn comparar(&mut self, trazos: &[Trazo], fondo: Color32) -> Vec<Caja> {
        let cols = (self.ancho + LADO - 1) / LADO;
        let filas = (self.alto + LADO - 1) / LADO;
        let base = u64::from(argb(fondo)) | 1 << 40;
        let mut nuevas = std::mem::take(&mut self.nuevas);
        nuevas.clear();
        nuevas.resize((cols * filas) as usize, base);
        for t in trazos {
            let h = self.huella(t);
            let c = t.caja;
            for y in c.y0 / LADO..=(c.y1 - 1) / LADO {
                for x in c.x0 / LADO..=(c.x1 - 1) / LADO {
                    let n = &mut nuevas[(y * cols + x) as usize];
                    *n = (n.rotate_left(5) ^ h).wrapping_mul(0x517c_c1b7_2722_0a95);
                }
            }
        }
        let todas = self.huellas.len() != nuevas.len();
        let cambia = |i: usize| todas || self.huellas[i] != nuevas[i];
        let mut r: Vec<Caja> = Vec::new();
        for y in 0..filas {
            let mut x = 0;
            while x < cols {
                if !cambia((y * cols + x) as usize) {
                    x += 1;
                    continue;
                }
                let desde = x;
                while x < cols && cambia((y * cols + x) as usize) {
                    x += 1;
                }
                let c = Caja { x0: desde * LADO, y0: y * LADO, x1: (x * LADO).min(self.ancho), y1: ((y + 1) * LADO).min(self.alto) };
                match r.iter_mut().find(|p| p.y1 == c.y0 && p.x0 == c.x0 && p.x1 == c.x1) {
                    Some(p) => p.y1 = c.y1,
                    None => r.push(c),
                }
            }
        }
        self.nuevas = std::mem::replace(&mut self.huellas, nuevas);
        r
    }

    fn huella(&self, t: &Trazo) -> u64 {
        let mut h = Mezcla(0x9e37_79b9);
        let c = t.caja;
        (c.x0, c.y0, c.x1, c.y1).hash(&mut h);
        let version = |id: &TextureId| self.texturas.get(id).map_or(0, |t| t.version);
        match &t.forma {
            Forma::Lisa(c) => c.to_array().hash(&mut h),
            Forma::Copia { tex, u, v, tinte } => (tex, version(tex), u, v, tinte.to_array()).hash(&mut h),
            Forma::Triangulo { v, tex } => {
                for v in v {
                    (v.pos.x.to_bits(), v.pos.y.to_bits(), v.uv.x.to_bits(), v.uv.y.to_bits(), v.color.to_array()).hash(&mut h);
                }
                if let Some(id) = tex {
                    (id, version(id)).hash(&mut h);
                }
            }
        }
        h.0
    }

    fn fila(&mut self, y: i32, x0: i32, x1: i32) -> &mut [u32] {
        let base = (y * self.ancho) as usize;
        &mut self.puntos[base + x0 as usize..base + x1 as usize]
    }

    fn trazar(&mut self, t: &Trazo, corte: Caja) {
        match &t.forma {
            Forma::Lisa(color) => {
                let c = argb(*color);
                for y in corte.y0..corte.y1 {
                    let f = self.fila(y, corte.x0, corte.x1);
                    if color.a() == 255 {
                        f.fill(c);
                    } else {
                        f.iter_mut().for_each(|p| *p = sobre(c, *p));
                    }
                }
            }
            Forma::Copia { tex, u, v, tinte } => {
                let Some(t) = self.texturas.get(tex) else { return };
                let base = self.ancho as usize;
                let blanca = *tinte == Color32::WHITE;
                if !t.repite {
                    let y0 = corte.y0.max(-*v);
                    let y1 = corte.y1.min(t.h - *v);
                    let x0 = corte.x0.max(-*u);
                    let x1 = corte.x1.min(t.w - *u);
                    if x0 >= x1 || y0 >= y1 {
                        return;
                    }
                    let tx0 = (x0 + *u) as usize;
                    let len = (x1 - x0) as usize;
                    for y in y0..y1 {
                        let ty = (y + *v) as usize;
                        let origen = &t.puntos[ty * t.w as usize + tx0..ty * t.w as usize + tx0 + len];
                        let destino = &mut self.puntos[y as usize * base + x0 as usize..y as usize * base + x1 as usize];
                        if blanca {
                            for (p, &c) in destino.iter_mut().zip(origen) {
                                if c != Color32::TRANSPARENT {
                                    *p = sobre(argb(c), *p);
                                }
                            }
                        } else {
                            for (p, &c) in destino.iter_mut().zip(origen) {
                                if c != Color32::TRANSPARENT {
                                    *p = sobre(argb(por(c, *tinte)), *p);
                                }
                            }
                        }
                    }
                } else if t.w > 0 && t.h > 0 {
                    let mut ty = (corte.y0 + *v).rem_euclid(t.h);
                    let tx_inicio = (corte.x0 + *u).rem_euclid(t.w);
                    for y in corte.y0..corte.y1 {
                        let fila_tex = &t.puntos[ty as usize * t.w as usize..(ty as usize + 1) * t.w as usize];
                        if fila_tex.iter().any(|&c| c != Color32::TRANSPARENT) {
                            let destino = &mut self.puntos[y as usize * base + corte.x0 as usize..y as usize * base + corte.x1 as usize];
                            let mut tx = tx_inicio;
                            for p in destino {
                                let c = fila_tex[tx as usize];
                                if c != Color32::TRANSPARENT {
                                    *p = sobre(argb(if blanca { c } else { por(c, *tinte) }), *p);
                                }
                                tx += 1;
                                if tx == t.w {
                                    tx = 0;
                                }
                            }
                        }
                        ty += 1;
                        if ty == t.h {
                            ty = 0;
                        }
                    }
                }
            }
            Forma::Triangulo { v, tex } => {
                let t = tex.and_then(|id| self.texturas.get(&id));
                triangulo(&mut self.puntos, self.ancho, v, t, corte);
            }
        }
    }
}

impl Textura {
    fn muestra(&self, u: f32, v: f32) -> [f32; 4] {
        let (x, y) = (u * self.w as f32 - 0.5, v * self.h as f32 - 0.5);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let punto = |dx: i32, dy: i32| {
            let ajustar = |n: i32, tope: i32| if self.repite { n.rem_euclid(tope) } else { n.clamp(0, tope - 1) };
            let (px, py) = (ajustar(x.floor() as i32 + dx, self.w), ajustar(y.floor() as i32 + dy, self.h));
            self.puntos[(py * self.w + px) as usize].to_array()
        };
        let (a, b, c, d) = (punto(0, 0), punto(1, 0), punto(0, 1), punto(1, 1));
        std::array::from_fn(|i| {
            let arriba = f32::from(a[i]) * (1.0 - fx) + f32::from(b[i]) * fx;
            let abajo = f32::from(c[i]) * (1.0 - fx) + f32::from(d[i]) * fx;
            arriba * (1.0 - fy) + abajo * fy
        })
    }
}

fn triangulo(puntos: &mut [u32], ancho: i32, v: &[Vertex; 3], tex: Option<&Textura>, corte: Caja) {
    let fijo = |n: f32| (n * FIJO) as i64;
    let mut p = v.map(|v| (fijo(v.pos.x), fijo(v.pos.y)));
    let mut v = *v;
    let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
    if area == 0 {
        return;
    }
    if area < 0 {
        p.swap(1, 2);
        v.swap(1, 2);
    }
    let area = area.abs() as f32;
    let uno = FIJO as i64;
    // CRÍTICO: cada arista se evalúa en enteros y con la regla de arriba a la izquierda; si no, los triángulos vecinos dejan rayas o pintan dos veces el borde.
    let aristas: [(i64, i64, i64); 3] = std::array::from_fn(|i| {
        let (a, b) = (p[(i + 1) % 3], p[(i + 2) % 3]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let suya = (dy == 0 && dx > 0) || dy < 0;
        let c = dx * (uno / 2 - a.1) - dy * (uno / 2 - a.0) - i64::from(!suya);
        (-dy * uno, dx * uno, c)
    });
    let iguales = v[0].color == v[1].color && v[0].color == v[2].color;
    let liso = argb(v[0].color);
    let colores = v.map(|v| v.color.to_array().map(f32::from));
    for y in corte.y0..corte.y1 {
        let (mut x0, mut x1) = (i64::from(corte.x0), i64::from(corte.x1));
        for (a, b, c) in aristas {
            let k = b * i64::from(y) + c;
            match a.signum() {
                0 if k < 0 => x1 = x0,
                0 => {}
                1 => x0 = x0.max((-k).div_euclid(a) + i64::from((-k).rem_euclid(a) != 0)),
                _ => x1 = x1.min(k.div_euclid(-a) + 1),
            }
        }
        if x0 >= x1 {
            continue;
        }
        let base = (y * ancho) as usize;
        let f = &mut puntos[base + x0 as usize..base + x1 as usize];
        if iguales && tex.is_none() {
            if liso >> 24 == 255 {
                f.fill(liso);
            } else {
                f.iter_mut().for_each(|p| *p = sobre(liso, *p));
            }
            continue;
        }
        let peso = |i: usize, x: i64| {
            let (a, b, c) = aristas[i];
            (a * x + b * i64::from(y) + c) as f32 / area
        };
        let (b0, b1) = (peso(1, x0), peso(2, x0));
        let (d0, d1) = (aristas[1].0 as f32 / area, aristas[2].0 as f32 / area);
        let mezcla = |a: f32, b: f32, c: f32| (a + (b - a) * b0 + (c - a) * b1, (b - a) * d0 + (c - a) * d1);
        let canales: [(f32, f32); 4] = std::array::from_fn(|i| mezcla(colores[0][i], colores[1][i], colores[2][i]));
        let (u, v_) = (mezcla(v[0].uv.x, v[1].uv.x, v[2].uv.x), mezcla(v[0].uv.y, v[1].uv.y, v[2].uv.y));
        for (n, p) in f.iter_mut().enumerate() {
            let n = n as f32;
            let mut c = canales.map(|(a, d)| a + d * n);
            if let Some(t) = tex {
                let m = t.muestra(u.0 + u.1 * n, v_.0 + v_.1 * n);
                for i in 0..4 {
                    c[i] *= m[i] / 255.0;
                }
            }
            let [r, g, b, a] = c.map(|v| (v + 0.5).clamp(0.0, 255.0) as u32);
            if a | r | g | b != 0 {
                *p = sobre(a << 24 | r.min(a) << 16 | g.min(a) << 8 | b.min(a), *p);
            }
        }
    }
}

fn extremos(v: [f32; 3]) -> (f32, f32) {
    (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]))
}

fn argb(c: Color32) -> u32 {
    u32::from(c.a()) << 24 | u32::from(c.r()) << 16 | u32::from(c.g()) << 8 | u32::from(c.b())
}

fn por(a: Color32, b: Color32) -> Color32 {
    if b == Color32::WHITE {
        return a;
    }
    let (a, b) = (a.to_array(), b.to_array());
    let m = |i: usize| ((u32::from(a[i]) * u32::from(b[i]) + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(m(0), m(1), m(2), m(3))
}

#[inline]
fn sobre(encima: u32, debajo: u32) -> u32 {
    let resto = 255 - (encima >> 24);
    if resto == 0 {
        return encima;
    }
    let par = |v: u32| {
        let t = (v & 0x00ff_00ff) * resto + 0x0080_0080;
        ((t + ((t >> 8) & 0x00ff_00ff)) >> 8) & 0x00ff_00ff
    };
    encima.wrapping_add(par(debajo) | par(debajo >> 8) << 8)
}

struct Mezcla(u64);

impl Hasher for Mezcla {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, b: &[u8]) {
        for t in b.chunks(8) {
            let mut n = [0; 8];
            n[..t.len()].copy_from_slice(t);
            self.write_u64(u64::from_le_bytes(n));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_i32(&mut self, n: i32) {
        self.write_u64(n as u32 as u64);
    }
}
