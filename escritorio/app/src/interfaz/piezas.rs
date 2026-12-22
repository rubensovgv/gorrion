use super::{
    dibujo::{Icono, barra, icono},
    tema::*,
};
use egui::{
    Align2, Color32, CursorIcon, FontId, Galley, Id, Key, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, Role,
    epaint::text::{LayoutJob, TextFormat, TextWrapping},
    pos2, vec2,
};
use gorrion_nucleo::idioma::t;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

/// ARQUITECTURA: cierto cuando hay un lector de pantalla escuchando.
pub static LECTOR: AtomicBool = AtomicBool::new(false);

pub fn letras(ui: &Ui, texto: &str, letra: FontId, color: Color32) -> Arc<Galley> {
    ui.painter().layout_no_wrap(texto.to_string(), letra, color)
}

pub fn parrafo(ui: &Ui, texto: &str, letra: FontId, color: Color32, ancho: f32, renglones: usize, aire: f32) -> Arc<Galley> {
    let alto = ui.painter().layout_no_wrap("X".into(), letra.clone(), color).size().y;
    let formato = TextFormat { font_id: letra, color, line_height: (aire > 0.0).then_some(alto + aire), ..Default::default() };
    let mut j = LayoutJob::single_section(texto.to_string(), formato);
    j.wrap = TextWrapping { max_width: ancho, max_rows: renglones, break_anywhere: renglones == 1, overflow_character: Some('…') };
    ui.painter().layout_job(j)
}

pub fn escribir(ui: &Ui, sitio: Pos2, ancla: Align2, texto: &str, letra: FontId, color: Color32) -> Rect {
    let g = letras(ui, texto, letra, color);
    let r = ancla.anchor_size(sitio, g.size());
    ui.painter().galley(r.min, g, color);
    leer(ui, r, texto);
    r
}

pub fn escribir_corto(ui: &Ui, sitio: Pos2, ancla: Align2, texto: &str, letra: FontId, color: Color32, ancho: f32) -> Rect {
    let g = parrafo(ui, texto, letra, color, ancho.max(1.0), 1, 0.0);
    let r = ancla.anchor_size(sitio, g.size());
    ui.painter().galley(r.min, g, color);
    leer(ui, r, texto);
    r
}

pub fn en_base(ui: &Ui, x: f32, base: f32, ancla: egui::Align, texto: &str, letra: FontId, color: Color32) -> Rect {
    let arriba = base - 1.005 * letra.size;
    escribir(ui, pos2(x, arriba), Align2([ancla, egui::Align::Min]), texto, letra, color)
}

pub fn leer(ui: &Ui, r: Rect, texto: &str) {
    if LECTOR.load(Ordering::Relaxed) && !texto.is_empty() {
        let id = ui.scope_id().with(("texto", (r.min.x * 4.0) as i32, (r.min.y * 4.0) as i32));
        let r = ui.interact(r, id, Sense::hover());
        r.widget_info(|| WidgetInfo::labeled(Role::Label, true, texto));
    }
}

pub fn rotular(r: &Response, tipo: Role, activa: bool, rotulo: &str) {
    r.widget_info(|| WidgetInfo::labeled(tipo, activa, rotulo));
}

pub fn rotular_elegido(r: &Response, tipo: Role, elegido: bool, rotulo: &str) {
    r.widget_info(|| WidgetInfo::selected(tipo, true, elegido, rotulo));
}

pub fn foco(ui: &Ui, r: &Response, zona: Rect, radio: f32, color: Color32) {
    if r.gained_focus() && con_teclado() {
        r.scroll_to_me(None);
    }
    if r.has_focus() && con_teclado() {
        ui.painter().rect_stroke(zona.expand(2.0), radio + 2.0, Stroke::new(1.0, color), StrokeKind::Outside);
    }
}

pub fn ayuda(r: Response, texto: &str) -> Response {
    r.on_hover_ui(|ui| {
        ui.label(egui::RichText::new(texto).font(letra::normal(12.0)).color(SERIGRAFIA));
    })
}

pub fn pulsable(ui: &Ui, zona: Rect, id: Id, activa: bool) -> Response {
    let r = ui.interact(zona, id, if activa { Sense::click() } else { Sense::hover() });
    if activa { r.on_hover_cursor(CursorIcon::PointingHand) } else { r }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Peso {
    Principal,
    Normal,
    Mudo,
}

#[derive(Clone, Copy)]
pub enum Cara<'a> {
    Texto(&'a str),
    TextoDe(&'a str, f32),
    Icono(Icono, f32),
}

pub struct Boton<'a> {
    pub cara: Cara<'a>,
    pub peso: Peso,
    pub activa: bool,
    pub nombre: &'a str,
    pub ayuda: &'a str,
}

impl<'a> Boton<'a> {
    pub fn texto(texto: &'a str) -> Self {
        Self { cara: Cara::Texto(texto), peso: Peso::Normal, activa: true, nombre: texto, ayuda: "" }
    }

    pub fn icono(i: Icono, lado: f32, nombre: &'a str) -> Self {
        Self { cara: Cara::Icono(i, lado), peso: Peso::Mudo, activa: true, nombre, ayuda: "" }
    }

    pub fn minimo(mut self, ancho: f32) -> Self {
        if let Cara::Texto(s) = self.cara {
            self.cara = Cara::TextoDe(s, ancho);
        }
        self
    }

    pub fn peso(mut self, peso: Peso) -> Self {
        self.peso = peso;
        self
    }

    pub fn activa(mut self, si: bool) -> Self {
        self.activa = si;
        self
    }

    pub fn ayuda(mut self, texto: &'a str) -> Self {
        self.ayuda = texto;
        self
    }

    pub fn ancho(&self, ui: &Ui) -> f32 {
        let dentro = match self.cara {
            Cara::Texto(s) => letras(ui, s, letra::media(12.0), LUZ).size().x,
            Cara::TextoDe(s, m) => letras(ui, s, letra::media(12.0), LUZ).size().x.max(m),
            Cara::Icono(_, lado) => lado,
        };
        dentro + if self.peso == Peso::Mudo { 16.0 } else { 24.0 }
    }

    pub fn poner(self, ui: &Ui, id: Id, izquierda: Pos2) -> Response {
        let zona = Rect::from_min_size(pos2(izquierda.x, izquierda.y - 14.0), vec2(self.ancho(ui), 28.0));
        let r = pulsable(ui, zona, id, self.activa);
        let encima = ui.ctx().animate_bool_with_time(id.with("encima"), r.hovered() && self.activa, 0.12);
        let opaco = if !self.activa { 0.5 } else if r.is_pointer_button_down_on() { 0.75 } else { 1.0 };
        let (fondo, tinta) = match self.peso {
            Peso::Principal if self.activa => (acento(), SOBRE_ACENTO),
            Peso::Principal => (PANTALLA_ACTIVA, LUZ),
            Peso::Normal => (entre(PANTALLA_ACTIVA, gris(0.215), encima), LUZ),
            Peso::Mudo => (con_opacidad(PANTALLA_ALTA, encima), entre(LUZ_MEDIA, LUZ, encima)),
        };
        let p = ui.painter();
        p.rect_filled(zona, 7.0, con_opacidad(fondo, opaco));
        let tinta = con_opacidad(tinta, opaco);
        match self.cara {
            Cara::Texto(s) | Cara::TextoDe(s, _) => {
                p.text(zona.center(), Align2::CENTER_CENTER, s, letra::media(12.0), tinta);
            }
            Cara::Icono(i, lado) => icono(p, i, zona.center(), lado, 1.1, tinta),
        }
        foco(ui, &r, zona, 7.0, LUZ_MEDIA);
        rotular(&r, Role::Button, self.activa, self.nombre);
        if self.ayuda.is_empty() { r } else { ayuda(r, self.ayuda) }
    }
}

pub struct Derecha {
    pub x: f32,
    pub y: f32,
    pub aire: f32,
}

impl Derecha {
    pub fn de(r: Rect, aire: f32) -> Self {
        Self { x: r.right(), y: r.center().y, aire }
    }

    pub fn hueco(&mut self, ancho: f32) -> Pos2 {
        self.x -= ancho;
        let p = pos2(self.x, self.y);
        self.x -= self.aire;
        p
    }

    pub fn boton(&mut self, ui: &Ui, id: Id, b: Boton) -> Response {
        let sitio = self.hueco(b.ancho(ui));
        b.poner(ui, id, sitio)
    }

    pub fn texto(&mut self, ui: &Ui, texto: &str, letra: FontId, color: Color32) -> Rect {
        let r = escribir(ui, pos2(self.x, self.y), Align2::RIGHT_CENTER, texto, letra, color);
        self.x = r.left() - self.aire;
        r
    }

    pub fn interruptor(&mut self, ui: &Ui, id: Id, activo: bool, rotulo: &str) -> bool {
        let sitio = self.hueco(36.0);
        let zona = Rect::from_min_size(pos2(sitio.x, sitio.y - 14.0), vec2(36.0, 28.0));
        let r = pulsable(ui, zona, id, true);
        let f = ui.ctx().animate_bool_with_time(id.with("activo"), activo, if quieto() { 0.0 } else { 0.14 });
        let caja = zona.shrink2(vec2(0.0, 4.0));
        let p = ui.painter();
        p.rect_filled(caja, 6.0, entre(PANTALLA_ACTIVA, acento(), f));
        let pomo = Rect::from_min_size(pos2(caja.left() + 3.0 + 16.0 * f, caja.top() + 3.0), Vec2::splat(14.0));
        p.rect_filled(pomo, 4.0, entre(LUZ_MEDIA, SOBRE_ACENTO, f));
        foco(ui, &r, caja, 6.0, LUZ_MEDIA);
        rotular_elegido(&r, Role::Switch, activo, rotulo);
        r.clicked()
    }

    pub fn selector<V: PartialEq + Clone>(
        &mut self, ui: &mut Ui, id: Id, rotulo: &str, opciones: &[(V, String)], valor: &V, elegido: Option<&str>, activa: bool,
    ) -> Option<V> {
        let visto = elegido.or_else(|| opciones.iter().find(|o| o.0 == *valor).map(|o| o.1.as_str())).unwrap_or("").to_string();
        let tope = 300.0;
        let g = parrafo(ui, &visto, letra::media(12.0), LUZ, tope, 1, 0.0);
        let sitio = self.hueco(g.size().x + 12.0 + 8.0 + 9.0 + 12.0);
        let zona = Rect::from_min_size(pos2(sitio.x, sitio.y - 14.0), vec2(g.size().x + 41.0, 28.0));
        let r = pulsable(ui, zona, id, activa);
        let o = if activa { 1.0 } else { 0.5 };
        let encima = ui.ctx().animate_bool_with_time(id.with("encima"), r.hovered() && activa, 0.12);
        let p = ui.painter();
        p.rect_filled(zona, 7.0, con_opacidad(entre(PANTALLA_ACTIVA, gris(0.215), encima), o));
        let tinta = con_opacidad(LUZ, o);
        p.galley_with_override_text_color(pos2(zona.left() + 12.0, zona.center().y - g.size().y / 2.0), g, tinta);
        icono(p, Icono::Abajo, pos2(zona.right() - 16.5, zona.center().y), 10.0, 1.3, con_opacidad(LUZ_MEDIA, o));
        foco(ui, &r, zona, 7.0, LUZ_MEDIA);
        r.widget_info(|| {
            let mut i = WidgetInfo::labeled(Role::ComboBox, activa, rotulo);
            i.current_text_value = Some(visto.clone());
            i
        });
        menu(&r, opciones, Some(valor))
    }

    pub fn volumen(&mut self, ui: &Ui, id: Id, valor: f64, rotulo: &str) -> (Option<f64>, bool) {
        const PASOS: i32 = 10;
        const PASO: f32 = 8.0;
        let sitio = self.hueco(PASO * PASOS as f32);
        let zona = Rect::from_min_size(pos2(sitio.x, sitio.y - 14.0), vec2(PASO * PASOS as f32, 28.0));
        let r = ui.interact(zona, id, Sense::click_and_drag());
        let nivel = ((valor * f64::from(PASOS)).round() as i32).clamp(1, PASOS);
        let mut nuevo = nivel;
        let mut soltar = false;
        if let Some(q) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.clicked() || r.dragged()) {
            nuevo = (((q.x - zona.left()) / PASO).ceil() as i32).clamp(1, PASOS);
        }
        if r.clicked() || r.drag_stopped() {
            soltar = true;
        }
        if r.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() },
                );
            });
            let mueve = ui.input(|i| {
                i32::from(i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp))
                    - i32::from(i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown))
            });
            if mueve != 0 {
                nuevo = (nivel + mueve).clamp(1, PASOS);
                soltar = true;
            }
            if con_teclado() {
                ui.painter().hline(zona.x_range(), zona.bottom() - 0.5, Stroke::new(1.0, LUZ_MEDIA));
            }
        }
        for i in 1..=PASOS {
            let c = pos2(zona.left() + PASO * (i as f32 - 0.5), zona.center().y);
            let b = Rect::from_center_size(c, vec2(4.0, 4.0 + i as f32 * 1.4));
            barra(ui.painter(), b, 1.5, if i <= nivel { LUZ } else { PANTALLA_ACTIVA });
        }
        r.widget_info(|| {
            let mut i = WidgetInfo::slider(true, f64::from(nivel * 10), rotulo);
            i.current_text_value = Some(format!("{} %", nivel * 10));
            i
        });
        ((nuevo != nivel).then_some(f64::from(nuevo) / f64::from(PASOS)), soltar)
    }
}

pub fn menu<V: PartialEq + Clone>(r: &Response, opciones: &[(V, String)], valor: Option<&V>) -> Option<V> {
    let mut nuevo = None;
    let marco = egui::Frame::new().fill(PANTALLA_ALTA).stroke(Stroke::new(1.0, gris(0.25))).corner_radius(9.0).inner_margin(5.0);
    egui::Popup::menu(r).frame(marco).gap(6.0).align(egui::RectAlign::BOTTOM_END).show(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let ancho = opciones.iter().map(|o| letras(ui, &o.1, letra::normal(13.0), LUZ).size().x).fold(0.0, f32::max) + 44.0;
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            for (i, (v, texto)) in opciones.iter().enumerate() {
                let (zona, r) = ui.allocate_exact_size(vec2(ancho.max(r.rect.width() - 10.0), 30.0), Sense::click());
                let r = r.on_hover_cursor(CursorIcon::PointingHand);
                if r.hovered() || r.has_focus() {
                    ui.painter().rect_filled(zona, 5.0, gris(0.19));
                }
                let puesto = valor == Some(v);
                if puesto {
                    icono(ui.painter(), Icono::Visto, pos2(zona.left() + 14.0, zona.center().y), 9.0, 1.4, acento());
                }
                let x = zona.left() + if valor.is_some() { 28.0 } else { 14.0 };
                ui.painter().text(pos2(x, zona.center().y), Align2::LEFT_CENTER, texto, letra::normal(13.0), LUZ);
                rotular_elegido(&r, Role::ListBoxOption, puesto, texto);
                if i == 0 && con_teclado() && ui.memory(|m| m.focused().is_none()) {
                    r.request_focus();
                }
                if r.clicked() {
                    nuevo = Some(v.clone());
                    ui.close();
                }
            }
        });
    });
    nuevo
}

pub struct Campo<'a> {
    pub marcador: &'a str,
    pub icono: Option<Icono>,
    pub secreto: bool,
    pub letra: f32,
    pub liso: bool,
}

impl<'a> Campo<'a> {
    pub fn nuevo(marcador: &'a str) -> Self {
        Self { marcador, icono: None, secreto: false, letra: 13.0, liso: false }
    }

    pub fn icono(mut self, i: Icono) -> Self {
        self.icono = Some(i);
        self
    }

    pub fn secreto(mut self) -> Self {
        self.secreto = true;
        self
    }

    pub fn poner(self, ui: &mut Ui, id: Id, zona: Rect, texto: &mut String) -> (Response, bool) {
        let mut x = zona.left() + 11.0;
        let con_foco = ui.memory(|m| m.has_focus(id));
        if !self.liso {
            ui.painter().rect(zona, 7.0, PANTALLA_ALTA, Stroke::new(1.0, if con_foco { LUZ_MEDIA } else { LINEA }), StrokeKind::Inside);
        }
        if let Some(i) = self.icono {
            icono(ui.painter(), i, pos2(x + 6.0, zona.center().y), 14.0, 1.1, LUZ_MEDIA);
            x += 20.0;
        }
        let dentro = Rect::from_min_max(pos2(x, zona.top()), pos2(zona.right() - 11.0, zona.bottom()));
        let letra = letra::normal(self.letra);
        if texto.is_empty() {
            escribir_corto(ui, dentro.left_center(), Align2::LEFT_CENTER, self.marcador, letra.clone(), LUZ_BAJA, dentro.width());
        }
        let alto = letras(ui, "X", letra.clone(), LUZ).size().y;
        let caja = Rect::from_center_size(dentro.center(), vec2(dentro.width(), alto));
        let borde = ui.interact(zona, id.with("borde"), Sense::click()).on_hover_cursor(CursorIcon::Text);
        let mut hijo = ui.new_child(egui::UiBuilder::new().max_rect(caja).id_salt(id));
        hijo.set_clip_rect(dentro.intersect(ui.clip_rect()));
        let r = hijo.put(
            caja,
            egui::TextEdit::singleline(texto)
                .id(id)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .password(self.secreto)
                .font(letra)
                .text_color(LUZ)
                .desired_width(dentro.width()),
        );
        if borde.clicked() {
            r.request_focus();
        }
        let intro = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        (r.accessible_name(self.marcador), intro)
    }
}

pub fn raya(ui: &Ui, r: Rect) {
    ui.painter().rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 1.0), r.max), 0.0, LINEA);
}

pub fn renglon(ui: &mut Ui, alto: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), alto), Sense::hover()).0
}

pub fn fila(ui: &mut Ui, titulo: &str, detalle: Option<&str>) -> Rect {
    let r = renglon(ui, 46.0);
    let c = r.left_center();
    match detalle {
        Some(d) => {
            escribir(ui, c - vec2(0.0, 1.5), Align2::LEFT_BOTTOM, titulo, letra::normal(13.0), LUZ);
            escribir(ui, c + vec2(0.0, 1.5), Align2::LEFT_TOP, d, letra::normal(12.0), LUZ_MEDIA);
        }
        None => {
            escribir(ui, c, Align2::LEFT_CENTER, titulo, letra::normal(13.0), LUZ);
        }
    }
    raya(ui, r);
    r
}

pub fn grupo(ui: &mut Ui, titulo: &str) -> Rect {
    let r = renglon(ui, 17.0);
    escribir(ui, r.left_center(), Align2::LEFT_CENTER, titulo, letra::pixel(13.0), LUZ_MEDIA);
    r
}

pub fn ancho_tecla(ui: &Ui, texto: &str) -> f32 {
    let w = letras(ui, texto, letra::media(12.0), SERIGRAFIA).size().x;
    if texto.chars().count() > 1 { (w + 18.0).max(26.0) } else { w.max(26.0) }
}

pub fn tecla(ui: &Ui, izquierda: Pos2, texto: &str) -> f32 {
    let w = ancho_tecla(ui, texto);
    let r = Rect::from_min_size(pos2(izquierda.x, izquierda.y - 13.0), vec2(w, 26.0));
    ui.painter().rect_filled(r, 6.0, TECLA);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, texto, letra::media(12.0), SERIGRAFIA);
    w
}

pub fn tecla_fisica(ui: &Ui, zona: Rect, id: Id, hundida: bool, activa: bool, radios: egui::CornerRadius, fondo: Color32) -> Response {
    let r = pulsable(ui, zona, id, activa);
    let encima = ui.ctx().animate_bool_with_time(id.with("encima"), r.hovered() && activa, 0.12);
    let abajo = hundida || r.is_pointer_button_down_on();
    let color = if abajo { TECLA_HUNDIDA } else { entre(fondo, Color32::WHITE, encima) };
    ui.painter().rect_filled(zona, radios, color);
    if r.has_focus() && con_teclado() {
        ui.painter().rect_stroke(zona.shrink(3.0), 6.0, Stroke::new(1.0, SERIGRAFIA_SUAVE), StrokeKind::Inside);
    }
    r
}

pub fn boton_copiar(ui: &Ui, id: Id, izquierda: Pos2) -> bool {
    let ahora = ui.input(|i| i.time);
    let hasta: f64 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
    let hecho = hasta > ahora;
    if hecho {
        ui.ctx().request_repaint_after_secs((hasta - ahora) as f32);
    }
    let r = Boton::texto(if hecho { t("Copiado", "Copied") } else { t("Copiar", "Copy") }).minimo(50.0).poner(ui, id, izquierda);
    if r.clicked() {
        ui.data_mut(|d| d.insert_temp(id, ahora + 1.4));
        ui.ctx().request_repaint();
    }
    r.clicked()
}

pub fn ancho_copiar(ui: &Ui) -> f32 {
    Boton::texto(t("Copiado", "Copied")).minimo(50.0).ancho(ui).max(Boton::texto(t("Copiar", "Copy")).minimo(50.0).ancho(ui))
}

pub fn alto_parrafo(g: &Galley, aire: f32) -> f32 {
    g.size().y - aire
}

pub fn pintar_parrafo(ui: &Ui, sitio: Pos2, g: Arc<Galley>, aire: f32) {
    ui.painter().galley(sitio - vec2(0.0, aire / 2.0), g, LUZ);
}
