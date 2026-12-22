use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icono {
    Lupa,
    Abajo,
    Copiar,
    Equis,
    Visto,
    Lapiz,
    Papelera,
    Tocar,
    Parar,
    Llave,
    Fuera,
    Entrar,
    MediaDerecha,
    MediaIzquierda,
}

struct Pluma<'a> {
    p: &'a Painter,
    c: Pos2,
    e: f32,
    trazo: Stroke,
}

impl Pluma<'_> {
    fn en(&self, x: f32, y: f32) -> Pos2 {
        self.c + vec2(x, y) * self.e
    }

    fn linea(&self, puntos: &[(f32, f32)]) {
        let v: Vec<Pos2> = puntos.iter().map(|(x, y)| self.en(*x, *y)).collect();
        for extremo in [v[0], v[v.len() - 1]] {
            self.p.circle_filled(extremo, self.trazo.width / 2.0, self.trazo.color);
        }
        self.p.line(v, self.trazo);
    }

    fn cerrada(&self, puntos: Vec<Pos2>) {
        self.p.add(Shape::closed_line(puntos, self.trazo));
    }
}

pub fn icono(p: &Painter, cual: Icono, centro: Pos2, lado: f32, grosor: f32, color: Color32) {
    let l = Pluma { p, c: centro, e: lado / 16.0, trazo: Stroke::new(grosor, color) };
    match cual {
        Icono::Lupa => {
            aro(p, l.en(-1.0, -0.9), 4.5 * l.e, l.trazo);
            l.linea(&[(2.4, 2.5), (5.2, 5.3)]);
        }
        Icono::Abajo => l.linea(&[(-5.6, -2.8), (0.0, 2.8), (5.6, -2.8)]),
        Icono::Equis => {
            l.linea(&[(-5.4, -5.4), (5.4, 5.4)]);
            l.linea(&[(5.4, -5.4), (-5.4, 5.4)]);
        }
        Icono::Visto => l.linea(&[(-5.6, 0.6), (-1.8, 5.0), (5.6, -5.4)]),
        Icono::Entrar => {
            l.linea(&[(-6.4, 0.0), (6.2, 0.0)]);
            l.linea(&[(1.4, -5.0), (6.4, 0.0), (1.4, 5.0)]);
        }
        Icono::Fuera => {
            l.linea(&[(-4.6, 4.6), (4.4, -4.4)]);
            l.linea(&[(-2.6, -4.6), (4.6, -4.6), (4.6, 2.6)]);
        }
        Icono::Copiar => {
            let redonda = |cx: f32, cy: f32, desde: f32| (0..=4).map(move |i| PI * (desde + i as f32 / 8.0)).map(move |a| (cx + 1.2 * a.cos(), cy + 1.2 * a.sin()));
            let pasar = |v: Vec<(f32, f32)>| v.into_iter().map(|(x, y)| l.en(x, y)).collect::<Vec<_>>();
            let mut delante = vec![(-1.8, -3.8), (2.6, 0.6)];
            delante.extend(redonda(1.4, 6.4, 0.0));
            delante.extend(redonda(-5.2, 6.4, 0.5));
            delante.extend(redonda(-5.2, -2.6, 1.0));
            l.cerrada(pasar(delante));
            l.linea(&[(-1.8, -3.6), (-1.8, 0.8), (2.4, 0.8)]);
            let mut detras = vec![(-3.4, -4.4)];
            detras.extend(redonda(-2.2, -5.8, 1.0));
            detras.extend([(1.6, -7.0), (6.0, -2.6)]);
            detras.extend(redonda(4.8, 3.6, 0.0));
            detras.push((3.4, 4.8));
            p.add(Shape::line(pasar(detras), l.trazo));
            l.linea(&[(1.8, -6.8), (1.8, -2.6), (5.8, -2.6)]);
        }
        Icono::Papelera => {
            l.linea(&[(-5.8, -4.9), (5.8, -4.9)]);
            l.linea(&[(-2.2, -5.0), (-2.0, -7.0), (2.0, -7.0), (2.2, -5.0)]);
            l.linea(&[(-4.8, -4.8), (-4.1, 6.0), (-3.0, 7.1), (3.0, 7.1), (4.1, 6.0), (4.8, -4.8)]);
            for (a, b) in [(-2.2, -1.9), (0.0, 0.0), (2.2, 1.9)] {
                l.linea(&[(a, -2.4), (b, 4.8)]);
            }
        }
        Icono::Lapiz => {
            let v = [(-5.4, 5.4), (-4.6, 3.6), (2.5, -3.5), (3.5, -2.5), (-3.6, 4.6)].map(|(x, y)| l.en(x, y)).to_vec();
            p.add(Shape::convex_polygon(v, color, Stroke::new(0.3, color)));
            p.circle_filled(l.en(4.8, -4.8), 0.9 * l.e, color);
        }
        Icono::Llave => {
            aro(p, l.en(0.0, -4.0), 3.5 * l.e, l.trazo);
            p.circle_filled(l.en(0.0, -4.9), 0.9 * l.e, color);
            l.linea(&[(-1.3, -0.8), (-1.3, 5.6), (0.0, 7.2), (1.8, 5.4), (0.6, 4.2), (1.8, 3.0), (0.6, 1.8), (1.3, 0.9), (1.3, -0.8)]);
        }
        Icono::Tocar => {
            p.add(Shape::convex_polygon(vec![l.en(-4.6, -6.0), l.en(6.2, 0.0), l.en(-4.6, 6.0)], color, Stroke::new(grosor, color)));
        }
        Icono::Parar => {
            p.rect_filled(Rect::from_center_size(centro, Vec2::splat(10.6 * l.e)), 1.5, color);
        }
        Icono::MediaDerecha | Icono::MediaIzquierda => {
            let r = 6.2 * l.e;
            aro(p, centro, r, l.trazo);
            let giro = if cual == Icono::MediaDerecha { -PI / 2.0 } else { PI / 2.0 };
            let v = (0..=20).map(|i| centro + Vec2::angled(giro + PI * i as f32 / 20.0) * r).collect();
            p.add(Shape::convex_polygon(v, color, Stroke::NONE));
        }
    }
}

pub fn aro(p: &Painter, centro: Pos2, radio: f32, trazo: Stroke) {
    p.circle_stroke(centro, radio - trazo.width / 2.0, trazo);
}

pub fn barra(p: &Painter, r: Rect, radio: f32, color: Color32) {
    let radio = radio.min(r.width() / 2.0).min(r.height() / 2.0);
    if radio * p.pixels_per_point() < 0.6 {
        p.rect_filled(r, 0.0, color);
        return;
    }
    let pasos = ((radio * p.pixels_per_point()).sqrt() * 1.6).ceil().clamp(3.0, 16.0) as usize;
    p.add(Shape::convex_polygon(contorno(r, radio, pasos), color, Stroke::NONE));
}

pub fn contorno(r: Rect, radio: f32, pasos: usize) -> Vec<Pos2> {
    let c = r.shrink(radio);
    let esquinas = [c.right_bottom(), c.left_bottom(), c.left_top(), c.right_top()];
    let mut v = Vec::with_capacity(4 * (pasos + 1));
    for (i, e) in esquinas.into_iter().enumerate() {
        v.extend((0..=pasos).map(|j| e + Vec2::angled(TAU / 4.0 * (i as f32 + j as f32 / pasos as f32)) * radio));
    }
    v.dedup_by(|a, b| a.distance_sq(*b) < 1e-6);
    v
}

pub fn arco(p: &Painter, centro: Pos2, radio: f32, desde: f32, hasta: f32, trazo: Stroke) {
    let n = ((hasta - desde).abs() / TAU * 64.0).ceil().max(2.0) as usize;
    let v: Vec<Pos2> = (0..=n).map(|i| centro + Vec2::angled(desde + (hasta - desde) * i as f32 / n as f32) * radio).collect();
    for e in [v[0], v[n]] {
        p.circle_filled(e, trazo.width / 2.0, trazo.color);
    }
    p.add(Shape::line(v, trazo));
}

pub fn tapar_esquinas(p: &Painter, r: Rect, radio: f32, color: Color32) {
    for (esquina, dx, dy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.right_bottom(), -1.0, -1.0), (r.left_bottom(), 1.0, -1.0)] {
        let c = esquina + vec2(dx, dy) * radio;
        let n = 16;
        let punto = |i: usize| {
            let a = TAU / 4.0 * i as f32 / n as f32;
            pos2(c.x - dx * a.cos() * radio, c.y - dy * a.sin() * radio)
        };
        let mut m = egui::Mesh::default();
        m.colored_vertex(esquina, color);
        for i in 0..=n {
            m.colored_vertex(punto(i), color);
        }
        for i in 1..=n as u32 {
            m.add_triangle(0, i, i + 1);
        }
        p.add(Shape::mesh(m));
    }
}
