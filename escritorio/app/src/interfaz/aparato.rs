use super::{
    bienvenida::{self, Ensayo, Saludo},
    dibujo::{Icono, icono, tapar_esquinas},
    formato,
    pantallas,
    piezas::*,
    tema::*,
    vuelo,
};
use crate::orden::{Modelo, Orden, elegir, sirve};
use egui::{Align, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, Role, pos2, vec2};
use gorrion_nucleo::{
    contrato::{AppSettings, DictationPhase, EngineID, Estado, ShortcutAction},
    idioma::t,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pagina {
    Actividad,
    Historial,
    Diccionario,
    Modelos,
    Atajos,
    Apariencia,
    Ajustes,
}

impl Pagina {
    pub const TODAS: [Self; 7] =
        [Self::Actividad, Self::Historial, Self::Diccionario, Self::Modelos, Self::Atajos, Self::Apariencia, Self::Ajustes];

    pub fn clave(self) -> &'static str {
        ["actividad", "historial", "diccionario", "modelos", "atajos", "apariencia", "ajustes"][self as usize]
    }

    pub fn titulo(self) -> &'static str {
        match self {
            Self::Actividad => t("Actividad", "Activity"),
            Self::Historial => t("Historial", "History"),
            Self::Diccionario => t("Diccionario", "Dictionary"),
            Self::Modelos => t("Modelos", "Models"),
            Self::Atajos => t("Atajos", "Shortcuts"),
            Self::Apariencia => t("Apariencia", "Appearance"),
            Self::Ajustes => t("Ajustes", "Settings"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Momento {
    Inicio,
    Fin,
}

pub trait Sonidos: Send + Sync {
    fn sintonia(&self, nombre: &'static str, ajustes: &AppSettings);
    fn parar_sintonia(&self);
    fn timbre(&self, momento: Momento, ajustes: &AppSettings, salida: f32);
}

pub struct Mudo;

impl Sonidos for Mudo {
    fn sintonia(&self, _: &'static str, _: &AppSettings) {}
    fn parar_sintonia(&self) {}
    fn timbre(&self, _: Momento, _: &AppSettings, _: f32) {}
}

#[derive(Default)]
pub struct Formularios {
    pub busqueda: String,
    pub nueva: String,
    pub suena: String,
    pub busca_termino: String,
    pub repetida: bool,
    pub editando: Option<Uuid>,
    pub palabra: String,
    pub mal: String,
    pub proveedor: Option<gorrion_nucleo::contrato::APIProvider>,
    pub clave: String,
    pub capturando: Option<ShortcutAction>,
    pub nombre: Option<String>,
    pub prueba_fin: Option<f64>,
}

pub struct Vista {
    pub pagina: Pagina,
    anterior: Option<Pagina>,
    pub entrada: Option<Uuid>,
    pub ir_a_entrada: bool,
    pub borrando: Option<(Uuid, f64)>,
    pub vuelo: Option<f64>,
    pub saludo: Option<Saludo>,
    pub ensayo: Option<Ensayo>,
    pub pios: Option<f64>,
    pub encima: Option<Uuid>,
    pub f: Formularios,
    pub ondas: Arc<Mutex<HashMap<Uuid, Option<Vec<f32>>>>>,
    pub sonidos: Arc<dyn Sonidos>,
    pub ver_isla: bool,
    pub con_isla: bool,
    parpadeo: (f64, u8, u32),
}

impl Vista {
    pub fn nueva(sonidos: Arc<dyn Sonidos>) -> Self {
        Self {
            pagina: Pagina::Actividad,
            anterior: None,
            entrada: None,
            ir_a_entrada: false,
            borrando: None,
            vuelo: None,
            saludo: None,
            ensayo: None,
            pios: None,
            encima: None,
            f: Formularios::default(),
            ondas: Arc::default(),
            sonidos,
            ver_isla: false,
            con_isla: true,
            parpadeo: (0.0, 0, 0),
        }
    }

    pub fn apartar(&mut self, m: &dyn Modelo, id: Uuid, ahora: f64) {
        self.confirmar_borrado(m);
        self.borrando = Some((id, ahora + 6.0));
    }

    pub fn confirmar_borrado(&mut self, m: &dyn Modelo) {
        if let Some((id, _)) = self.borrando.take() {
            m.ordenar(Orden::Borrar(id));
        }
    }

    pub fn callar(&mut self, m: &dyn Modelo) {
        let e = m.estado();
        if let Some(id) = e.playing {
            m.ordenar(Orden::Reproducir(id));
        }
        if e.testing_microphone {
            m.ordenar(Orden::ProbarMicrofono);
        }
        if self.f.capturando.take().is_some() {
            m.ordenar(Orden::CapturarAtajo(false));
        }
    }

    fn cambiar_de_pagina(&mut self, m: &dyn Modelo) {
        if self.anterior == Some(self.pagina) {
            return;
        }
        self.callar(m);
        self.f = Formularios::default();
        match self.pagina {
            Pagina::Modelos => m.ordenar(Orden::CargarClaves),
            Pagina::Ajustes => m.ordenar(Orden::Refrescar),
            Pagina::Historial => self.ir_a_entrada = self.entrada.is_some(),
            _ => {}
        }
        self.anterior = Some(self.pagina);
    }
}

pub fn animar(ui: &Ui, ritmo: f32) {
    ui.ctx().request_repaint_after_secs(1.0 / ritmo);
}

pub fn graba(e: &Estado) -> bool {
    matches!(e.phase, DictationPhase::Recording { .. })
}

pub fn pintar(ui: &mut Ui, m: &dyn Modelo, v: &mut Vista) {
    let e = m.estado();
    let ahora = ui.input(|i| i.time);
    poner_acento(&e.settings.accent);
    ui.input(|i| {
        if i.key_pressed(egui::Key::Tab) {
            poner_teclado(true);
        } else if i.pointer.any_pressed() {
            poner_teclado(false);
        }
    });
    if let Some((_, hasta)) = v.borrando {
        if ahora >= hasta {
            v.confirmar_borrado(m);
        } else {
            ui.ctx().request_repaint_after_secs((hasta - ahora) as f32);
        }
    }
    if e.phase != DictationPhase::Idle {
        v.sonidos.parar_sintonia();
    }
    let toda = ui.max_rect();
    let esperando = v.saludo.as_ref().is_some_and(|s| s.salida.is_none());
    if !esperando {
        paginas_con_teclado(ui, v);
    }
    v.cambiar_de_pagina(m);
    ui.painter().rect_filled(toda, 0.0, CARCASA);
    let dentro = Rect::from_min_max(toda.min + vec2(20.0, 16.0), toda.max - vec2(16.0, 16.0));
    let izquierda = Rect::from_min_size(dentro.min, vec2(216.0, dentro.height()));
    let derecha = Rect::from_min_max(pos2(izquierda.right() + 20.0, dentro.top()), dentro.max);
    let mut constructor = UiBuilder::new().max_rect(toda).id_salt("aparato");
    if esperando {
        constructor = constructor.disabled();
    }
    let mut hijo = ui.new_child(constructor);
    if !esperando || v.ensayo.is_some() {
        panel(&mut hijo, izquierda, m, &e, v);
        pantalla(&mut hijo, derecha, m, &e, v);
    }
    if v.saludo.is_some() {
        bienvenida::pintar(ui, toda, m, v);
    }
}

fn paginas_con_teclado(ui: &Ui, v: &mut Vista) {
    use egui::Key;
    const N: [Key; 7] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7];
    for (p, k) in Pagina::TODAS.into_iter().zip(N) {
        if v.f.capturando.is_none() && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k)) {
            v.pagina = p;
        }
    }
    if v.f.capturando.is_none() && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Comma)) {
        v.pagina = Pagina::Ajustes;
    }
}

fn panel(ui: &mut Ui, r: Rect, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    let marca = Rect::from_min_size(r.min + vec2(0.0, 30.0), vec2(52.0 * 487.0 / 480.0, 52.0));
    let toca = pulsable(ui, marca, Id::unique("marca"), true);
    if toca.clicked() {
        v.pios = Some(ui.input(|i| i.time));
        if e.phase == DictationPhase::Idle && !e.testing_microphone {
            v.sonidos.sintonia("piar", &e.settings);
        }
    }
    foco(ui, &toca, marca, 6.0, SERIGRAFIA_SUAVE);
    rotular(&toca, Role::Button, true, t("Que píe el gorrión", "Make the sparrow chirp"));
    let cuadro = pico_de_marca(ui, m, e, v);
    imagen(ui.painter(), ["marca", "marca-medio", "marca-abierto"][cuadro], marca, 0.0, Color32::WHITE);
    let mut j = egui::text::LayoutJob::default();
    let formato = egui::TextFormat { font_id: letra::fina(28.0), color: SERIGRAFIA, extra_letter_spacing: -0.8, ..Default::default() };
    j.append("gorrión", 0.0, formato);
    let g = ui.painter().layout_job(j);
    ui.painter().galley(pos2(marca.right() + 8.0, marca.center().y - g.size().y / 2.0), g, SERIGRAFIA);

    let teclas = Rect::from_min_size(pos2(r.left(), marca.bottom() + 18.0), vec2(216.0, 288.0));
    ui.painter().rect_filled(teclas, 12.0, JUNTA);
    for (i, p) in Pagina::TODAS.into_iter().enumerate() {
        let z = Rect::from_min_size(teclas.min + vec2(1.0, 1.0 + 41.0 * i as f32), vec2(214.0, 40.0));
        let puesta = v.pagina == p;
        let radios = CornerRadius { nw: 11 * u8::from(i == 0), ne: 11 * u8::from(i == 0), sw: 11 * u8::from(i == 6), se: 11 * u8::from(i == 6) };
        let q = tecla_fisica(ui, z, Id::unique(("pagina", i)), puesta, true, radios, TECLA);
        rotular_elegido(&q, Role::Button, puesta, p.titulo());
        ui.painter().text(z.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, p.titulo(), letra::normal(13.0), SERIGRAFIA);
        let led = if puesta { acento() } else { con_opacidad(REJILLA, 0.7) };
        ui.painter().circle_filled(z.right_center() - vec2(17.0, 0.0), 3.0, led);
        if q.clicked() {
            v.pagina = p;
        }
    }

    let abajo = r.bottom() - 84.0;
    let selector = Rect::from_min_max(pos2(r.left(), abajo - 40.0), pos2(r.right(), abajo - 14.0));
    altavoz(ui, Rect::from_min_max(pos2(r.left(), teclas.bottom() + 18.0), pos2(r.right(), selector.top() - 18.0)), m, graba(e));
    selector_motor(ui, selector, m, e);
    transporte(ui, Rect::from_min_max(pos2(r.left(), abajo), r.max), m, e);
}

pub fn boca(niveles: &[f32]) -> usize {
    match niveles.iter().copied().fold(0.0, f32::max) {
        x if x < 0.14 => 0,
        x if x < 0.36 => 1,
        _ => 2,
    }
}

fn canto(s: f64, pasos: &[(usize, f64)]) -> Option<(usize, f64)> {
    let mut hasta = 0.0;
    for &(cuadro, d) in pasos {
        hasta += d;
        if s < hasta {
            return Some((cuadro, (hasta - s).max(0.004)));
        }
    }
    None
}

fn pico_de_marca(ui: &Ui, m: &dyn Modelo, e: &Estado, v: &mut Vista) -> usize {
    if quieto() {
        return 0;
    }
    if e.testing_microphone {
        animar(ui, 14.0);
        return boca(&m.niveles(3));
    }
    let ahora = ui.input(|i| i.time);
    if let Some(desde) = v.pios {
        let pio = [(1, 0.025), (2, 0.09), (1, 0.03), (0, 0.025)];
        let largo: f64 = pio.iter().map(|p| p.1).sum();
        let s = ahora - desde;
        if s < largo * 3.0 {
            let (cuadro, falta) = canto(s % largo, &pio).unwrap_or((0, 0.025));
            ui.ctx().request_repaint_after_secs(falta as f32);
            return cuadro;
        }
        v.pios = None;
    }
    if !ui.input(|i| i.focused) {
        v.parpadeo.0 = 0.0;
        return 0;
    }
    let azar = |n: u32| {
        let x = (f64::from(n) * 12.9898).sin() * 43758.5453;
        x - x.floor()
    };
    let (cuando, veces, semilla) = v.parpadeo;
    let nueva = |s: u32| (ahora + 5.0 + 9.0 * azar(s), 1 + (azar(s + 7) * 3.0) as u8, s + 1);
    if cuando == 0.0 {
        v.parpadeo = nueva(semilla);
        ui.ctx().request_repaint_after_secs((v.parpadeo.0 - ahora) as f32);
        return 0;
    }
    let s = ahora - cuando;
    if s < 0.0 {
        ui.ctx().request_repaint_after_secs(-s as f32);
        return 0;
    }
    let gesto = [(1, 0.05), (2, 0.11), (1, 0.05), (0, 0.09)];
    if s >= 0.3 * f64::from(veces) {
        v.parpadeo = nueva(semilla);
        ui.ctx().request_repaint_after_secs((v.parpadeo.0 - ahora) as f32);
        return 0;
    }
    let (cuadro, falta) = canto(s % 0.3, &gesto).unwrap_or((0, 0.05));
    ui.ctx().request_repaint_after_secs(falta as f32);
    cuadro
}

fn altavoz(ui: &Ui, r: Rect, m: &dyn Modelo, grabando: bool) {
    let paso = 8.0;
    let (cols, filas) = ((r.width() / paso) as usize, (r.height() / paso).max(0.0) as usize);
    if cols == 0 || filas == 0 {
        return;
    }
    let origen = r.min + (r.size() - vec2((cols - 1) as f32, (filas - 1) as f32) * paso) / 2.0;
    let niveles = if grabando && !quieto() && ui.input(|i| i.focused) { m.niveles(cols.min(64)) } else { Vec::new() };
    if !niveles.is_empty() {
        animar(ui, 20.0);
    }
    let apagado = Color32::from_rgba_unmultiplied(33, 33, 33, 199);
    let p = ui.painter();
    p.extend((0..cols).flat_map(|x| {
        let alto = niveles.get(x).map_or(0.0, |n| n * filas as f32 * 0.5);
        (0..filas).map(move |f| {
            let d = (f as f32 - (filas - 1) as f32 / 2.0).abs();
            let c = origen + vec2(x as f32, f as f32) * paso;
            egui::Shape::circle_filled(c, 1.6, if d < alto { acento() } else { apagado })
        })
    }));
}

fn mejor_local(e: &Estado) -> Option<EngineID> {
    let preferido = e.settings.last_local_engine.or(e.settings.fallback_engine).filter(|m| sirve(e, *m));
    preferido.or_else(|| EngineID::LOCAL.into_iter().find(|m| sirve(e, *m)))
}

fn selector_motor(ui: &Ui, r: Rect, m: &dyn Modelo, e: &Estado) {
    let nube = e.settings.engine.is_cloud();
    let tinta = |si: bool| if si { SERIGRAFIA } else { SERIGRAFIA_SUAVE };
    escribir(ui, r.left_center(), Align2::LEFT_CENTER, "Local", letra::media(12.0), tinta(!nube));
    escribir(ui, r.right_center(), Align2::RIGHT_CENTER, "API", letra::media(12.0), tinta(nube));
    let caja = Rect::from_center_size(r.center(), vec2(74.0, 26.0));
    let local = mejor_local(e);
    let activa = !nube || local.is_some();
    let q = pulsable(ui, caja, Id::unique("motor"), activa);
    let f = ui.ctx().animate_bool_with_time(Id::unique("motor-f"), nube, if quieto() { 0.0 } else { 0.16 });
    let o = if activa { 1.0 } else { 0.5 };
    ui.painter().rect_filled(caja, 7.0, con_opacidad(JUNTA, o));
    let pomo = Rect::from_min_size(caja.min + vec2(3.0 + 34.0 * f, 3.0), vec2(34.0, 20.0));
    ui.painter().rect_filled(pomo, 5.0, con_opacidad(TECLA, o));
    for i in -1..=1 {
        let raya = Rect::from_center_size(pomo.center() + vec2(4.0 * i as f32, 0.0), vec2(1.0, 9.0));
        ui.painter().rect_filled(raya, 0.0, con_opacidad(REJILLA, o));
    }
    foco(ui, &q, caja, 7.0, SERIGRAFIA_SUAVE);
    q.widget_info(|| {
        let mut i = egui::WidgetInfo::labeled(Role::Button, activa, t("Motor", "Engine"));
        i.current_text_value = Some(if nube { "API" } else { "Local" }.into());
        i
    });
    if q.clicked() {
        if !nube {
            elegir(m, e.settings.last_api_engine);
        } else if let Some(l) = local {
            elegir(m, l);
        }
    }
}

fn transporte(ui: &Ui, r: Rect, m: &dyn Modelo, e: &Estado) {
    let grabando = graba(e);
    let trabajando = matches!(e.phase, DictationPhase::Transcribing { .. });
    ui.painter().rect_filled(r, 12.0, JUNTA);
    let dentro = r.shrink(1.0);
    let corte = dentro.right() - 84.0;
    let grande = Rect::from_min_max(dentro.min, pos2(corte - 1.0, dentro.bottom()));
    let q = tecla_fisica(ui, grande, Id::unique("grabar"), grabando, true, CornerRadius { nw: 11, sw: 11, ne: 0, se: 0 }, TECLA);
    if grabando {
        ui.painter().rect_filled(Rect::from_center_size(grande.center(), Vec2::splat(18.0)), 3.0, SERIGRAFIA);
    } else {
        ui.painter().circle_filled(grande.center(), 11.0, acento());
    }
    rotular(&q, Role::Button, true, if grabando { t("Terminar y transcribir", "Finish and transcribe") } else { t("Grabar", "Record") });
    if ayuda(q, if grabando { t("Terminar", "Finish") } else { t("Grabar", "Record") }).clicked() {
        m.ordenar(Orden::EmpezarOParar);
    }
    let mitad = dentro.center().y;
    let arriba = Rect::from_min_max(pos2(corte, dentro.top()), pos2(dentro.right(), mitad - 0.5));
    let abajo = Rect::from_min_max(pos2(corte, mitad + 0.5), dentro.max);
    let hay = e.history.iter().any(|h| !h.text.is_empty());
    let q = tecla_fisica(ui, arriba, Id::unique("copiar"), false, hay, CornerRadius { ne: 11, ..CornerRadius::ZERO }, TECLA);
    icono(ui.painter(), Icono::Copiar, arriba.center(), 16.0, 1.1, con_opacidad(SERIGRAFIA, if hay { 1.0 } else { 0.35 }));
    rotular(&q, Role::Button, hay, t("Copiar la última transcripción", "Copy last transcription"));
    if ayuda(q, t("Copiar la última", "Copy last")).clicked() {
        m.ordenar(Orden::CopiarUltimo);
    }
    let puede = grabando || trabajando;
    let q = tecla_fisica(ui, abajo, Id::unique("cancelar"), false, puede, CornerRadius { se: 11, ..CornerRadius::ZERO }, TECLA);
    icono(ui.painter(), Icono::Equis, abajo.center(), 14.0, 1.3, con_opacidad(SERIGRAFIA, if puede { 1.0 } else { 0.35 }));
    rotular(&q, Role::Button, puede, t("Cancelar", "Cancel"));
    if ayuda(q, t("Cancelar", "Cancel")).clicked() {
        m.ordenar(Orden::Cancelar);
    }
}

fn pantalla(ui: &mut Ui, r: Rect, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    ui.painter().rect_filled(r, 19.5, CARCASA_CLARA);
    let r = r.shrink(1.5);
    ui.painter().rect_filled(r, 0.0, PANTALLA);
    trama(ui.painter(), r);
    let nombre = &e.settings.user_name;
    let titulo = if v.pagina == Pagina::Actividad && !nombre.is_empty() { bienvenida::saludar(nombre) } else { v.pagina.titulo().into() };
    let base = r.top() + 24.0 + 1.005 * 22.0;
    let hueco = estado(ui, r.right() - 28.0, base, e);
    let ancho = hueco - r.left() - 28.0 - 16.0;
    let q = escribir_corto(ui, pos2(r.left() + 28.0, r.top() + 24.0), Align2::LEFT_TOP, &titulo, letra::pixel(22.0), LUZ, ancho);
    let zona = Rect::from_min_max(pos2(r.left(), q.bottom() + 18.0), r.max);
    let mut hijo = ui.new_child(UiBuilder::new().max_rect(zona).id_salt(("pagina", v.pagina as usize)));
    hijo.set_clip_rect(zona.intersect(ui.clip_rect()));
    match v.pagina {
        Pagina::Actividad => pantallas::actividad::pintar(&mut hijo, zona, m, e, v),
        Pagina::Historial => pantallas::historial::pintar(&mut hijo, zona, m, e, v),
        Pagina::Diccionario => pantallas::diccionario::pintar(&mut hijo, zona, m, e, v),
        Pagina::Modelos => pantallas::modelos::pintar(&mut hijo, zona, m, e, v),
        Pagina::Atajos => pantallas::atajos::pintar(&mut hijo, zona, m, e, v),
        Pagina::Apariencia => pantallas::apariencia::pintar(&mut hijo, zona, m, e, v),
        Pagina::Ajustes => pantallas::ajustes::pintar(&mut hijo, zona, m, e, v),
    }
    let saliendo = v.saludo.as_ref().is_none_or(|s| s.salida.is_some());
    if let Some(inicio) = v.vuelo.filter(|_| e.phase == DictationPhase::Idle && !quieto() && saliendo) {
        let s = v.ensayo.as_ref().and_then(|x| x.vuelo).unwrap_or(ui.input(|i| i.time) - inicio);
        if s < vuelo::DURACION {
            let q = ui.interact(r, Id::unique("vuelo"), Sense::click());
            vuelo::pintar(ui.painter(), r, s.max(0.0));
            animar(ui, 60.0);
            if q.clicked() {
                v.vuelo = None;
            }
        } else {
            v.vuelo = None;
        }
    }
    tapar_esquinas(ui.painter(), r, 18.0, CARCASA_CLARA);
    tapar_esquinas(ui.painter(), r.expand(1.5), 19.5, CARCASA);
    ui.painter().rect_stroke(r, 18.0, Stroke::new(2.0, Color32::BLACK), StrokeKind::Inside);
}

fn estado(ui: &Ui, x: f32, base: f32, e: &Estado) -> f32 {
    let poner = |s: &str, c| en_base(ui, x, base, Align::Max, s, letra::pixel(13.0), c).left();
    match &e.phase {
        DictationPhase::Idle => poner(formato::motor(e.settings.engine), LUZ_MEDIA),
        DictationPhase::Starting => poner(t("Abriendo micro", "Opening mic"), LUZ_MEDIA),
        DictationPhase::Recording { since, .. } => {
            let s = since.elapsed().as_secs_f64();
            ui.ctx().request_repaint_after_secs((1.0 - s.fract()) as f32 + 0.005);
            let izquierda = poner(&formato::reloj(s), LUZ);
            ui.painter().circle_filled(pos2(izquierda - 11.5, base - 4.6), 3.5, acento());
            izquierda - 15.0
        }
        DictationPhase::Transcribing { engine, .. } => {
            poner(&format!("{} {}", t("Transcribiendo con", "Transcribing with"), formato::motor(*engine)), LUZ)
        }
    }
}

pub fn desplazar(ui: &mut Ui, zona: Rect, clave: &str, arriba: i8, dentro: impl FnOnce(&mut Ui)) {
    let mut hijo = ui.new_child(UiBuilder::new().max_rect(zona).id_salt(clave));
    hijo.set_clip_rect(zona.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical()
        .id_salt(clave)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(&mut hijo, |ui| {
            let margen = egui::Margin { left: 28, right: 28, top: arriba, bottom: 28 };
            egui::Frame::new().inner_margin(margen).show(ui, |ui| {
                ui.set_width(zona.width() - 56.0);
                dentro(ui);
            });
        });
}

pub fn vacio(ui: &Ui, zona: Rect, texto: &str) {
    let c = zona.center() - vec2(0.0, 30.0);
    let alto = 74.0;
    let total = alto + 14.0 + 17.0;
    let cabeza = Rect::from_min_size(pos2(c.x - alto * 365.0 / 720.0, c.y - total / 2.0), vec2(alto * 365.0 / 360.0, alto));
    imagen(ui.painter(), "lcd-cerrado", cabeza, 0.0, con_opacidad(Color32::WHITE, 0.5));
    escribir(ui, pos2(c.x, cabeza.bottom() + 14.0), Align2::CENTER_TOP, texto, letra::normal(13.0), LUZ_MEDIA);
}
