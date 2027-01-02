use crate::{
    interfaz::{
        aparato::{Vista, desplazar},
        dibujo::{aro, Icono, barra, icono},
        isla::{Estilo, Isla, Pulso, voz_de_muestra},
        piezas::*,
        tema::*,
    },
    orden::{Modelo, Orden},
};
use egui::{Align2, Color32, Id, Rect, Stroke, StrokeKind, Ui, Vec2, Role, pos2, vec2};
use gorrion_nucleo::{
    contrato::{DictationPhase, Estado},
    idioma::t,
};

pub fn pintar(ui: &mut Ui, zona: Rect, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    let elegido = Estilo::de(&e.settings.hud_style);
    let negro = e.settings.dark_bird;
    let quieta = quieto() || !ui.input(|i| i.focused);
    let ahora = ui.input(|i| i.time);
    desplazar(ui, zona, "apariencia", 0, |ui| {
        let r = renglon(ui, 28.0);
        escribir(ui, r.left_center(), Align2::LEFT_CENTER, t("Isla flotante", "Floating island"), letra::pixel(13.0), LUZ_MEDIA);
        if v.con_isla {
            let b = Boton::texto(t("Ver en pantalla", "Show on screen")).activa(e.phase == DictationPhase::Idle && e.notice.is_none());
            if Derecha::de(r, 0.0).boton(ui, Id::unique("ver-isla"), b).clicked() {
                v.ver_isla = true;
            }
        }
        ui.add_space(10.0);
        for (n, trio) in Estilo::TODOS.chunks(3).enumerate() {
            if n > 0 {
                ui.add_space(16.0);
            }
            let r = renglon(ui, 146.0 + 8.0 + 16.9);
            let ancho = (r.width() - 24.0) / 3.0;
            for (i, estilo) in trio.iter().enumerate() {
                let z = Rect::from_min_size(r.min + vec2(i as f32 * (ancho + 12.0), 0.0), vec2(ancho, r.height()));
                let q = pulsable(ui, z, Id::unique(("estilo", *estilo as u8)), true);
                rotular_elegido(&q, Role::RadioButton, *estilo == elegido, estilo.nombre());
                ficha(ui, z, *estilo, *estilo == elegido, negro, quieta, ahora);
                foco(ui, &q, z.expand(2.0), 11.0, LUZ_MEDIA);
                if q.clicked() {
                    let clave = estilo.clave();
                    m.ordenar(Orden::Ajustar(Box::new(move |a| a.hud_style = clave.into())));
                }
                if *estilo == Estilo::Gorrion {
                    invertir(ui, m, z, negro);
                }
            }
        }
        ui.add_space(26.0);
        grupo(ui, "Color");
        ui.add_space(12.0);
        let r = renglon(ui, 36.0);
        let puesto = Acento::de(&e.settings.accent);
        for (i, a) in Acento::TODOS.into_iter().enumerate() {
            let c = pos2(r.left() + 13.0 + 44.0 * i as f32, r.center().y);
            let z = Rect::from_center_size(c, Vec2::splat(36.0));
            let q = pulsable(ui, z, Id::unique(("color", i)), true);
            rotular_elegido(&q, Role::RadioButton, a == puesto, a.nombre());
            ui.painter().circle_filled(c, 13.0, a.color());
            if a == puesto {
                aro(ui.painter(), c, 17.25, Stroke::new(1.5, LUZ));
            }
            foco(ui, &q, z, 18.0, LUZ_MEDIA);
            if ayuda(q, a.nombre()).clicked() {
                m.ordenar(Orden::Ajustar(Box::new(move |s| s.accent = a.clave().into())));
            }
        }
    });
}

fn invertir(ui: &Ui, m: &dyn Modelo, z: Rect, negro: bool) {
    let nombre = if negro { t("Gorrión en blanco", "White sparrow") } else { t("Gorrión en negro", "Black sparrow") };
    let caja = Rect::from_min_size(z.max - vec2(22.0, 20.0), vec2(28.0, 24.0));
    let q = pulsable(ui, caja, Id::unique("invertir"), true);
    rotular(&q, Role::Button, true, nombre);
    let i = if negro { Icono::MediaDerecha } else { Icono::MediaIzquierda };
    icono(ui.painter(), i, caja.center(), 16.0, 1.2, LUZ);
    foco(ui, &q, caja, 6.0, LUZ_MEDIA);
    if ayuda(q, nombre).clicked() {
        m.ordenar(Orden::Ajustar(Box::new(|a| {
            a.dark_bird = !a.dark_bird;
            a.hud_style = Estilo::Gorrion.clave().into();
        })));
    }
}

fn ficha(ui: &mut Ui, z: Rect, estilo: Estilo, elegida: bool, negro: bool, quieta: bool, ahora: f64) {
    let marco = Rect::from_min_size(z.min, vec2(z.width(), 146.0));
    let claro = estilo == Estilo::Gorrion && negro;
    let mut hijo = ui.new_child(egui::UiBuilder::new().max_rect(marco).id_salt(("ficha", estilo as u8)));
    hijo.set_clip_rect(marco.intersect(ui.clip_rect()));
    imagen(hijo.painter(), if claro { "escritorio-claro" } else { "escritorio" }, marco, 10.0, Color32::WHITE);
    barra_de_tareas(&hijo, marco);
    let e = if estilo == Estilo::Larga { 0.72 } else { 0.9 };
    let isla = Isla::muestra(&hijo, estilo, Pulso::Graba(12.0 + if quieta { 0.0 } else { ahora % 3000.0 }), negro, e).parada(quieta).ritmo(0.5);
    let sitio = pos2(marco.center().x - isla.tam.x / 2.0, marco.bottom() - 62.0 - isla.tam.y);
    let voz = voz_de_muestra(if quieta { 4.0 } else { ahora });
    isla.pintar(&hijo, redondo(sitio, ui.pixels_per_point()), &voz, None);
    if elegida {
        ui.painter().rect_stroke(marco, 10.0, Stroke::new(2.0, acento()), StrokeKind::Inside);
    }
    let tinta = if elegida { LUZ } else { LUZ_MEDIA };
    escribir(ui, marco.left_bottom() + vec2(0.0, 8.0), Align2::LEFT_TOP, estilo.nombre(), letra::normal(13.0), tinta);
}

fn barra_de_tareas(ui: &Ui, marco: Rect) {
    let p = ui.painter();
    let fondo = Color32::from_white_alpha(71);
    let (lado, paso, alto) = if cfg!(windows) { (26.0, 42.0, 46.0) } else { (36.0, 41.0, 46.0) };
    let caja = if cfg!(windows) {
        Rect::from_min_max(pos2(marco.left(), marco.bottom() - alto), marco.max)
    } else {
        Rect::from_min_max(pos2(marco.left() - 20.0, marco.bottom() - 5.0 - alto), pos2(marco.right() + 20.0, marco.bottom() - 5.0))
    };
    if cfg!(windows) {
        p.rect_filled(caja, egui::CornerRadius { sw: 10, se: 10, nw: 0, ne: 0 }, fondo);
    } else {
        p.rect_filled(caja, 0.0, fondo);
    }
    p.hline(marco.x_range(), caja.top(), Stroke::new(1.0, Color32::from_white_alpha(60)));
    const COLORES: [(u8, u8, u8); 7] =
        [(76, 141, 255), (245, 245, 247), (255, 196, 61), (52, 58, 70), (240, 96, 84), (139, 147, 160), (64, 192, 128)];
    let centro = COLORES.len() as f32 / 2.0 - 0.5;
    for (i, (r, g, b)) in COLORES.into_iter().enumerate() {
        let c = pos2(marco.center().x + (i as f32 - centro) * paso, caja.center().y);
        let z = Rect::from_center_size(c, Vec2::splat(lado * 0.82));
        p.rect_filled(z, 7.0, Color32::from_rgb(r, g, b));
        let tinta = if i == 1 { gris(0.35) } else { Color32::from_white_alpha(235) };
        let u = lado / 36.0;
        let en = |x: f32, y: f32| c + vec2(x, y) * u;
        let raya = |a: (f32, f32), b: (f32, f32)| {
            let r = Rect::from_two_pos(en(a.0, a.1), en(b.0, b.1)).expand(0.9 * u);
            barra(p, r, 0.9 * u, tinta);
        };
        match i {
            0 => {
                p.rect_stroke(Rect::from_two_pos(en(-7.0, -5.0), en(7.0, 5.0)), 2.0, Stroke::new(1.6 * u, tinta), StrokeKind::Middle);
                p.line(vec![en(-6.5, -4.0), en(0.0, 1.0), en(6.5, -4.0)], Stroke::new(1.6 * u, tinta));
            }
            1 => [-5.0, 0.0, 5.0].iter().for_each(|y| raya((-6.0, *y), (if *y > 0.0 { 1.0 } else { 6.0 }, *y))),
            2 => {
                raya((-7.0, -4.5), (-2.0, -4.5));
                p.rect_filled(Rect::from_two_pos(en(-7.5, -3.0), en(7.5, 6.0)), 1.5, tinta);
            }
            3 => {
                p.line(vec![en(-6.0, -4.0), en(-2.0, 0.0), en(-6.0, 4.0)], Stroke::new(1.8 * u, tinta));
                raya((0.0, 4.0), (6.0, 4.0));
            }
            4 => [(-6.0, 3.0), (-2.0, 6.0), (2.0, 4.0), (6.0, 7.0)].iter().for_each(|(x, h)| raya((*x, -h), (*x, *h))),
            5 => {
                aro(p, c, 5.0 * u, Stroke::new(3.0 * u, tinta));
            }
            _ => {
                p.rect_filled(Rect::from_two_pos(en(-7.0, -6.0), en(7.0, 4.0)), 3.5, tinta);
                p.add(egui::Shape::convex_polygon(vec![en(-4.0, 3.0), en(1.0, 3.0), en(-4.0, 7.5)], tinta, Stroke::NONE));
            }
        }
    }
}
