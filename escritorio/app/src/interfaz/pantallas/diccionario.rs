use super::historial::{llano, nada_con};
use crate::{
    interfaz::{
        aparato::{Vista, desplazar, vacio},
        dibujo::Icono,
        piezas::*,
        tema::*,
    },
    orden::{Modelo, Orden},
};
use egui::{Align2, Id, Rect, Ui, pos2, vec2};
use gorrion_nucleo::{
    contrato::{DictionaryTerm, Estado},
    idioma::t,
};

fn partir(s: &str) -> Vec<String> {
    s.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

pub fn pintar(ui: &mut Ui, zona: Rect, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    let dentro = zona.shrink2(vec2(28.0, 0.0));
    let mut d = Derecha { x: dentro.right(), y: dentro.top() + 16.0, aire: 10.0 };
    let b = Boton::texto(t("Añadir", "Add")).peso(Peso::Principal).activa(!v.f.nueva.trim().is_empty());
    let mut anadir = d.boton(ui, Id::unique("anadir"), b).clicked();
    let ancho = (d.x - dentro.left() - 10.0) / 2.0;
    let campo = |i: f32| Rect::from_min_size(dentro.min + vec2(i * (ancho + 10.0), 0.0), vec2(ancho, 32.0));
    anadir |= Campo::nuevo(t("Palabra o nombre", "Word or name")).poner(ui, Id::unique("nueva"), campo(0.0), &mut v.f.nueva).1;
    let marcador = t("Lo que a veces entiende mal", "What it sometimes mishears");
    anadir |= Campo::nuevo(marcador).poner(ui, Id::unique("suena"), campo(1.0), &mut v.f.suena).1;
    let nueva = v.f.nueva.trim().to_string();
    if anadir && !nueva.is_empty() {
        v.f.repetida = e.terms.iter().any(|x| x.term.to_lowercase() == nueva.to_lowercase());
        if !v.f.repetida {
            let mut termino = DictionaryTerm::new(&nueva);
            termino.sounds_like = partir(&v.f.suena);
            m.ordenar(Orden::PonerTermino(termino));
            v.f.nueva.clear();
            v.f.suena.clear();
            ui.memory_mut(|m| m.request_focus(Id::unique("nueva")));
        }
    }

    let y = dentro.top() + 32.0 + 14.0 + 16.0;
    let mut d = Derecha { x: dentro.right() - 190.0, y, aire: 10.0 };
    let buscar = Rect::from_min_size(pos2(dentro.right() - 180.0, y - 16.0), vec2(180.0, 32.0));
    Campo::nuevo(t("Buscar", "Search")).icono(Icono::Lupa).poner(ui, Id::unique("busca-termino"), buscar, &mut v.f.busca_termino);
    if e.importable_handy_terms > 0 {
        let texto = format!("{} {} {}", t("Traer", "Import"), e.importable_handy_terms, t("de Handy", "from Handy"));
        if d.boton(ui, Id::unique("handy"), Boton::texto(&texto)).clicked() {
            m.ordenar(Orden::ImportarHandy);
        }
    }
    let (cuenta, tinta) = if v.f.repetida {
        (t("Esa palabra ya está", "Already in the list").to_string(), AVISO)
    } else if e.terms.len() == 1 {
        (t("1 palabra", "1 word").into(), LUZ_MEDIA)
    } else {
        (format!("{} {}", e.terms.len(), t("palabras", "words")), LUZ_MEDIA)
    };
    escribir(ui, pos2(dentro.left(), y), Align2::LEFT_CENTER, &cuenta, letra::normal(12.0), tinta);

    let lista = Rect::from_min_max(pos2(zona.left(), y + 16.0 + 14.0), zona.max);
    let busca = llano(&v.f.busca_termino);
    let mut vistos: Vec<(String, &DictionaryTerm)> = e
        .terms
        .iter()
        .map(|x| (llano(&x.term), x))
        .filter(|(k, x)| busca.is_empty() || k.contains(&busca) || x.sounds_like.iter().any(|s| llano(s).contains(&busca)))
        .collect();
    vistos.sort_by(|a, b| a.0.cmp(&b.0));
    if vistos.is_empty() {
        let texto = if e.terms.is_empty() {
            t("Añade nombres y palabras que quieras ver bien escritas", "Add names and words you want spelled right").into()
        } else {
            nada_con(&v.f.busca_termino)
        };
        vacio(ui, lista, &texto);
        return;
    }
    desplazar(ui, lista, "terminos", 0, |ui| {
        for par in vistos.chunks(2) {
            let r = renglon(ui, 42.0);
            if !ui.is_rect_visible(r) {
                continue;
            }
            let ancho = (r.width() - 28.0) / 2.0;
            for (i, (_, x)) in par.iter().enumerate() {
                let z = Rect::from_min_size(r.min + vec2(i as f32 * (ancho + 28.0), 0.0), vec2(ancho, 42.0));
                termino(ui, m, v, x, z);
            }
        }
    });
}

fn termino(ui: &mut Ui, m: &dyn Modelo, v: &mut Vista, x: &DictionaryTerm, z: Rect) {
    raya(ui, z);
    let mut d = Derecha::de(z, 0.0);
    if v.f.editando == Some(x.id) {
        d.aire = 6.0;
        let mut guardar = d.boton(ui, Id::unique("guardar-termino"), Boton::texto(t("Guardar", "Save"))).clicked();
        let ancho = (d.x - z.left() - 6.0) / 2.0;
        let campo = |i: f32| Rect::from_min_size(pos2(z.left() + i * (ancho + 6.0), z.center().y - 16.0), vec2(ancho, 32.0));
        guardar |= Campo::nuevo(t("Palabra", "Word")).poner(ui, Id::unique("edita-palabra"), campo(0.0), &mut v.f.palabra).1;
        guardar |= Campo::nuevo(t("Entiende mal", "Mishears")).poner(ui, Id::unique("edita-suena"), campo(1.0), &mut v.f.mal).1;
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            v.f.editando = None;
        }
        if guardar {
            let mut nuevo = x.clone();
            nuevo.term = v.f.palabra.trim().into();
            nuevo.sounds_like = partir(&v.f.mal);
            if !nuevo.term.is_empty() {
                m.ordenar(Orden::PonerTermino(nuevo));
            }
            v.f.editando = None;
        }
        return;
    }
    let nombre = format!("{} {}", t("Borrar", "Delete"), x.term);
    if d.boton(ui, Id::unique(("borra", x.id)), Boton::icono(Icono::Papelera, 14.0, &nombre).ayuda(t("Borrar", "Delete"))).clicked() {
        m.ordenar(Orden::BorrarTermino(x.id));
    }
    let nombre = format!("{} {}", t("Editar", "Edit"), x.term);
    if d.boton(ui, Id::unique(("edita", x.id)), Boton::icono(Icono::Lapiz, 13.0, &nombre).ayuda(t("Editar", "Edit"))).clicked() {
        v.f.palabra = x.term.clone();
        v.f.mal = x.sounds_like.join(", ");
        v.f.editando = Some(x.id);
        ui.memory_mut(|m| m.request_focus(Id::unique("edita-palabra")));
    }
    let hueco = d.x - z.left() - 4.0;
    let r = escribir_corto(ui, z.left_center(), Align2::LEFT_CENTER, &x.term, letra::normal(14.0), LUZ, hueco);
    let resto = hueco - r.width() - 8.0;
    if !x.sounds_like.is_empty() && resto > 20.0 {
        let suena = x.sounds_like.join(", ");
        let r = escribir_corto(ui, pos2(r.right() + 8.0, z.center().y), Align2::LEFT_CENTER, &suena, letra::normal(12.0), LUZ_MEDIA, resto);
        ayuda(ui.interact(r, Id::unique(("suena", x.id)), egui::Sense::hover()), &suena);
    }
}
