use crate::{
    interfaz::{
        aparato::{Vista, animar, desplazar, vacio},
        dibujo::{Icono, barra},
        formato,
        piezas::*,
        tema::*,
    },
    orden::{Modelo, Orden, sirve},
};
use egui::{Align, Align2, CursorIcon, Id, Label, Rect, RichText, Sense, Ui, Role, pos2, vec2};
use gorrion_nucleo::{
    contrato::{EngineID, EntryStatus, Estado, HistoryEntry},
    idioma::t,
};
use std::collections::HashMap;
use uuid::Uuid;

pub fn llano(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            _ => c,
        })
        .collect()
}

pub fn nada_con(busqueda: &str) -> String {
    format!("{}{busqueda}{}", t("Nada con «", "Nothing for “"), t("»", "”"))
}

pub fn pintar(ui: &mut Ui, zona: Rect, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    let ahora = ui.input(|i| i.time);
    let borrando = v.borrando.map(|b| b.0);
    let mut zona = zona;
    if !e.history.is_empty() {
        let campo = Rect::from_min_size(zona.min + vec2(28.0, 0.0), vec2(zona.width() - 56.0, 32.0));
        Campo::nuevo(t("Buscar", "Search")).icono(Icono::Lupa).poner(ui, Id::unique("buscar"), campo, &mut v.f.busqueda);
        zona.min.y += 46.0;
    }
    if borrando.is_some() {
        let r = Rect::from_min_max(pos2(zona.left(), zona.bottom() - 52.0), zona.max);
        ui.painter().rect_filled(r, 0.0, PANTALLA_ALTA);
        escribir(ui, r.left_center() + vec2(28.0, 0.0), Align2::LEFT_CENTER, t("Dictado borrado", "Dictation deleted"), letra::normal(13.0), LUZ);
        let mut d = Derecha::de(r.shrink2(vec2(28.0, 0.0)), 0.0);
        if d.boton(ui, Id::unique("deshacer"), Boton::texto(t("Deshacer", "Undo"))).clicked() {
            v.borrando = None;
        }
        zona.max.y -= 52.0;
    }
    let busca = llano(&v.f.busqueda);
    let vistas: Vec<&HistoryEntry> =
        e.history.iter().filter(|h| Some(h.id) != borrando && (busca.is_empty() || llano(&h.text).contains(&busca))).collect();
    if let Some(id) = e.playing.filter(|id| !vistas.iter().any(|h| h.id == *id)) {
        m.ordenar(Orden::Reproducir(id));
    }
    if vistas.is_empty() {
        let texto = if busca.is_empty() { t("Tus dictados aparecerán aquí", "Your dictations will appear here").into() } else { nada_con(&v.f.busqueda) };
        vacio(ui, zona, &texto);
        return;
    }
    desplazar(ui, zona, "historial", 0, |ui| {
        let mut dia = String::new();
        for h in vistas {
            let suyo = formato::dia(h.created);
            if suyo != dia {
                ui.add_space(14.0);
                grupo(ui, &suyo);
                ui.add_space(6.0);
                dia = suyo;
            }
            let antes = ui.cursor().top();
            fila_de(ui, m, e, v, h, ahora);
            if v.ir_a_entrada && v.entrada == Some(h.id) {
                let r = Rect::from_min_max(pos2(zona.left(), antes), pos2(zona.right(), ui.cursor().top()));
                ui.scroll_to_rect(r, Some(Align::Min));
                v.ir_a_entrada = false;
            }
        }
    });
}

fn fila_de(ui: &mut Ui, m: &dyn Modelo, e: &Estado, v: &mut Vista, h: &HistoryEntry, ahora: f64) {
    let abierta = v.entrada == Some(h.id);
    let sonando = e.playing == Some(h.id);
    let rehaciendo = e.retranscribing.contains(&h.id) || h.status == EntryStatus::Pending;
    let con_texto = !h.text.is_empty() && !rehaciendo;
    let total = ui.available_width();
    let ancho = if abierta { (total - 60.0).min(620.0) } else { total - 60.0 - 16.0 - 122.0 };
    let (texto, tinta) = if rehaciendo {
        (t("Transcribiendo", "Transcribing"), LUZ_MEDIA)
    } else if h.text.is_empty() {
        (if h.status == EntryStatus::Cancelled { t("Cancelado", "Cancelled") } else { t("Sin transcribir", "Not transcribed") }, LUZ_MEDIA)
    } else {
        (h.text.as_str(), LUZ)
    };
    let aire = if abierta { 5.0 } else { 3.0 };
    let g = parrafo(ui, texto, letra::normal(14.0), tinta, ancho, if abierta { usize::MAX } else { 2 }, aire);
    let alto = alto_parrafo(&g, aire);
    let aviso = match h.status {
        EntryStatus::Failed => h.error.clone(),
        EntryStatus::NeedsReview => Some(t("Puede faltar texto", "Text may be missing").to_string()),
        _ => None,
    }
    .map(|s| parrafo(ui, &s, letra::normal(12.0), AVISO, ancho, 4, 0.0));
    let alto_aviso = aviso.as_ref().map_or(0.0, |a| a.size().y + 5.0);
    let cabeza = renglon(ui, 24.0 + alto + alto_aviso);
    let arriba = cabeza.top() + 12.0;
    let q = pulsable(ui, cabeza, Id::unique(("fila", h.id)), true);
    rotular_elegido(&q, Role::DisclosureTriangle, abierta, &format!("{}. {texto}", formato::hora(h.created)));
    foco(ui, &q, cabeza.shrink(3.0), 5.0, LUZ_MEDIA);
    en_base(ui, cabeza.left(), arriba + 14.07, Align::Min, &formato::hora(h.created), letra::pixel(13.0), LUZ_MEDIA);
    let x = cabeza.left() + 60.0;
    if abierta && con_texto {
        let zona = Rect::from_min_size(pos2(x, arriba - aire / 2.0), vec2(ancho, alto + aire));
        let mut hijo = ui.new_child(egui::UiBuilder::new().max_rect(zona).id_salt(("texto", h.id)));
        let r = RichText::new(texto).font(letra::normal(14.0)).color(LUZ).line_height(Some(18.2 + aire));
        hijo.add(Label::new(r).selectable(true).wrap());
    } else {
        pintar_parrafo(ui, pos2(x, arriba), g, aire);
    }
    if let Some(a) = aviso {
        ui.painter().galley(pos2(x, arriba + alto + 5.0), a, AVISO);
    }
    if q.clicked() {
        v.entrada = (!abierta).then_some(h.id);
        v.ir_a_entrada = !abierta;
        ui.ctx().request_repaint();
    }
    if !abierta {
        let encima = v.encima == Some(h.id) || ui.rect_contains_pointer(cabeza);
        let centro = arriba + 9.1;
        let mut d = Derecha { x: cabeza.right(), y: centro, aire: 6.0 };
        if encima && !h.text.is_empty() {
            let w = Boton::texto(t("Copiar", "Copy")).minimo(50.0).ancho(ui);
            if boton_copiar(ui, Id::unique(("copiar", h.id)), pos2(cabeza.right() - w, centro)) {
                m.ordenar(Orden::Copiar(h.id));
            }
        } else {
            en_base(ui, cabeza.right(), arriba + 14.07, Align::Max, &formato::reloj(h.duration), letra::pixel(13.0), LUZ_MEDIA);
        }
        d.x -= 86.0;
        if h.has_audio && (encima || sonando) {
            oir(ui, m, h.id, sonando, Peso::Mudo, &mut d);
        }
        raya_debajo(ui);
        return;
    }
    if h.has_audio {
        reproductor(ui, m, e, v, h, sonando);
        ui.add_space(14.0);
    }
    let r = renglon(ui, 28.0);
    let mut x = r.left() + 60.0;
    let y = r.center().y;
    if !h.text.is_empty() {
        if boton_copiar(ui, Id::unique(("copiar", h.id)), pos2(x, y)) {
            m.ordenar(Orden::Copiar(h.id));
        }
        x += Boton::texto(t("Copiar", "Copy")).minimo(50.0).ancho(ui) + 8.0;
    }
    if h.has_audio {
        let peso = if h.text.is_empty() { Peso::Principal } else { Peso::Normal };
        let b = Boton::texto(t("Volver a transcribir", "Transcribe again")).peso(peso).activa(!rehaciendo);
        let w = b.ancho(ui);
        if b.poner(ui, Id::unique(("otra-vez", h.id)), pos2(x, y)).clicked() {
            m.ordenar(Orden::Retranscribir(h.id, None));
        }
        x += w + 8.0;
        let b = Boton::texto(t("Con otro motor", "With another engine")).peso(Peso::Mudo).activa(!rehaciendo);
        let w = b.ancho(ui);
        let q = b.poner(ui, Id::unique(("otro-motor", h.id)), pos2(x, y));
        x += w + 8.0;
        let motores: Vec<_> = EngineID::ALL.into_iter().filter(|k| sirve(e, *k)).map(|k| (k, formato::motor(k).to_string())).collect();
        if let Some(k) = menu(&q, &motores, None) {
            m.ordenar(Orden::Retranscribir(h.id, Some(k)));
        }
    }
    let mut d = Derecha::de(r, 8.0);
    let b = Boton::icono(Icono::Papelera, 14.0, t("Borrar dictado", "Delete dictation")).ayuda(t("Borrar", "Delete"));
    if d.boton(ui, Id::unique(("borrar", h.id)), b).clicked() {
        if sonando {
            m.ordenar(Orden::Reproducir(h.id));
        }
        v.apartar(m, h.id, ahora);
    }
    let pie: Vec<String> = [
        h.app.clone(),
        h.engine.map(|k| formato::motor(k).to_string()),
        h.processing.map(|p| format!("{} s", formato::decimal(p))),
    ]
    .into_iter()
    .flatten()
    .collect();
    escribir_corto(ui, pos2(d.x, y), Align2::RIGHT_CENTER, &pie.join(" · "), letra::normal(12.0), LUZ_MEDIA, d.x - x);
    ui.add_space(16.0);
    raya_debajo(ui);
}

fn raya_debajo(ui: &mut Ui) {
    let r = renglon(ui, 1.0);
    raya(ui, r);
}

fn oir(ui: &Ui, m: &dyn Modelo, id: Uuid, sonando: bool, peso: Peso, d: &mut Derecha) {
    let (i, nombre) = if sonando { (Icono::Parar, t("Parar", "Stop")) } else { (Icono::Tocar, t("Reproducir", "Play")) };
    if d.boton(ui, Id::unique(("oir", id)), Boton::icono(i, 12.0, nombre).peso(peso)).clicked() {
        m.ordenar(Orden::Reproducir(id));
    }
}

type Ondas = HashMap<Uuid, Option<Vec<f32>>>;

fn onda(ui: &Ui, m: &dyn Modelo, v: &Vista, id: Uuid) -> Vec<f32> {
    let mut ondas = v.ondas.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(o) = ondas.get(&id) {
        return o.clone().unwrap_or_default();
    }
    ondas.retain(|_: &Uuid, _: &mut Option<Vec<f32>>| false);
    ondas.insert(id, None);
    drop(ondas);
    let (destino, ctx): (std::sync::Arc<std::sync::Mutex<Ondas>>, _) = (v.ondas.clone(), ui.ctx().clone());
    m.onda(
        id,
        140,
        Box::new(move |x| {
            destino.lock().unwrap_or_else(|e| e.into_inner()).insert(id, Some(x));
            ctx.request_repaint();
        }),
    );
    Vec::new()
}

fn reproductor(ui: &mut Ui, m: &dyn Modelo, e: &Estado, v: &Vista, h: &HistoryEntry, sonando: bool) {
    let r = renglon(ui, 30.0);
    let y = r.center().y;
    let mut d = Derecha { x: r.left() + 96.0, y, aire: 0.0 };
    oir(ui, m, h.id, sonando, Peso::Normal, &mut d);
    let reloj = escribir(ui, r.right_center(), Align2::RIGHT_CENTER, &formato::reloj(h.duration), letra::pixel(13.0), LUZ_MEDIA);
    let z = Rect::from_min_max(pos2(r.left() + 110.0, r.top()), pos2(reloj.left() - 14.0, r.bottom()));
    let q = ui.interact(z, Id::unique(("onda", h.id)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    rotular(&q, Role::Slider, true, t("Ir a un punto del audio", "Seek in the audio"));
    let x = onda(ui, m, v, h.id);
    let n = (z.width() / 5.0) as usize;
    let corte = if sonando { e.playback as f32 * z.width() } else { 0.0 };
    if sonando {
        animar(ui, 20.0);
    }
    for i in 0..n {
        let nivel = if x.is_empty() { 0.0 } else { x[(i * x.len() / n).min(x.len() - 1)] };
        let alto = (nivel * z.height()).max(2.5);
        let izquierda = i as f32 * 5.0;
        let caja = Rect::from_min_size(pos2(z.left() + izquierda, y - alto / 2.0), vec2(2.5, alto));
        barra(ui.painter(), caja, 1.25, if izquierda < corte { acento() } else { LUZ_MEDIA });
    }
    if let Some(p) = q.interact_pointer_pos().filter(|_| q.clicked() || q.drag_stopped()) {
        if !sonando {
            m.ordenar(Orden::Reproducir(h.id));
        }
        m.ordenar(Orden::Saltar(f64::from(((p.x - z.left()) / z.width()).clamp(0.0, 1.0))));
    }
}
