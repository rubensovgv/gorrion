use egui::{
    Color32, ColorImage, Context, FontData, FontDefinitions, FontFamily, FontId, Id, Painter, Pos2, Rect, Shape, TextureHandle,
    TextureOptions, pos2, vec2,
};
use gorrion_nucleo::idioma::t;
use image::{RgbaImage, imageops};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
};

pub const fn gris(v: f32) -> Color32 {
    Color32::from_gray((v * 255.0 + 0.5) as u8)
}

pub const CARCASA: Color32 = gris(0.905);
pub const CARCASA_CLARA: Color32 = gris(0.965);
pub const TECLA: Color32 = gris(0.945);
pub const TECLA_HUNDIDA: Color32 = gris(0.865);
pub const JUNTA: Color32 = gris(0.13);
pub const SERIGRAFIA: Color32 = gris(0.12);
pub const SERIGRAFIA_SUAVE: Color32 = gris(0.38);
pub const REJILLA: Color32 = gris(0.70);
pub const PANTALLA: Color32 = gris(0.045);
pub const PANTALLA_ALTA: Color32 = gris(0.105);
pub const PANTALLA_ACTIVA: Color32 = gris(0.16);
pub const TRAMA: Color32 = gris(0.075);
pub const LINEA: Color32 = gris(0.17);
pub const LUZ: Color32 = gris(0.955);
pub const LUZ_MEDIA: Color32 = gris(0.62);
pub const LUZ_BAJA: Color32 = gris(0.55);
pub const APAGADA: Color32 = gris(0.25);
pub const SOBRE_ACENTO: Color32 = gris(0.05);
pub const AVISO: Color32 = Acento::Naranja.color();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acento {
    Naranja,
    Ambar,
    Verde,
    Turquesa,
    Azul,
    Violeta,
    Rosa,
}

impl Acento {
    pub const TODOS: [Self; 7] =
        [Self::Naranja, Self::Ambar, Self::Verde, Self::Turquesa, Self::Azul, Self::Violeta, Self::Rosa];

    pub fn de(s: &str) -> Self {
        Self::TODOS.into_iter().find(|a| a.clave() == s).unwrap_or(Self::Naranja)
    }

    pub fn clave(self) -> &'static str {
        ["naranja", "ambar", "verde", "turquesa", "azul", "violeta", "rosa"][self as usize]
    }

    pub const fn color(self) -> Color32 {
        match self {
            Self::Naranja => Color32::from_rgb(255, 90, 23),
            Self::Ambar => Color32::from_rgb(255, 184, 13),
            Self::Verde => Color32::from_rgb(51, 204, 102),
            Self::Turquesa => Color32::from_rgb(26, 199, 199),
            Self::Azul => Color32::from_rgb(69, 148, 255),
            Self::Violeta => Color32::from_rgb(163, 128, 255),
            Self::Rosa => Color32::from_rgb(255, 112, 173),
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Naranja => t("Naranja", "Orange"),
            Self::Ambar => t("Ámbar", "Amber"),
            Self::Verde => t("Verde", "Green"),
            Self::Turquesa => t("Turquesa", "Teal"),
            Self::Azul => t("Azul", "Blue"),
            Self::Violeta => t("Violeta", "Violet"),
            Self::Rosa => t("Rosa", "Pink"),
        }
    }
}

static ACENTO: AtomicU8 = AtomicU8::new(0);
static QUIETO: AtomicBool = AtomicBool::new(false);
static CON_TECLADO: AtomicBool = AtomicBool::new(false);

pub fn poner_acento(clave: &str) {
    ACENTO.store(Acento::de(clave) as u8, Ordering::Relaxed);
}

pub fn acento() -> Color32 {
    Acento::TODOS[ACENTO.load(Ordering::Relaxed) as usize].color()
}

pub fn poner_quieto(si: bool) {
    QUIETO.store(si, Ordering::Relaxed);
}

pub fn quieto() -> bool {
    QUIETO.load(Ordering::Relaxed)
}

pub fn poner_teclado(si: bool) {
    CON_TECLADO.store(si, Ordering::Relaxed);
}

pub fn con_teclado() -> bool {
    CON_TECLADO.load(Ordering::Relaxed)
}

pub fn con_opacidad(c: Color32, o: f32) -> Color32 {
    c.gamma_multiply(o.clamp(0.0, 1.0))
}

pub fn entre(a: Color32, b: Color32, f: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * f.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

pub fn suave(v: f64) -> f64 {
    let x = v.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub mod letra {
    use super::{FontFamily, FontId};

    fn de(nombre: &str, t: f32) -> FontId {
        FontId::new(t, FontFamily::Name(nombre.into()))
    }

    pub fn fina(t: f32) -> FontId {
        de("fina", t)
    }

    pub fn normal(t: f32) -> FontId {
        de("normal", t)
    }

    pub fn media(t: f32) -> FontId {
        de("media", t)
    }

    pub fn puntos(t: f32) -> FontId {
        de("puntos", t)
    }

    pub fn pixel(t: f32) -> FontId {
        de("pixel", t)
    }
}

macro_rules! recurso {
    ($r:literal) => {
        include_bytes!(concat!("../../../../Sources/Gorrion/Resources/", $r))
    };
}

pub fn vestir(ctx: &Context) {
    let mut f = FontDefinitions::empty();
    let fuentes: [(&str, &'static [u8]); 5] = [
        ("normal", recurso!("Fonts/Geist-Regular.ttf")),
        ("fina", recurso!("Fonts/Geist-Light.ttf")),
        ("media", recurso!("Fonts/Geist-Medium.ttf")),
        ("puntos", recurso!("Fonts/GeistPixel-Circle.ttf")),
        ("pixel", recurso!("Fonts/GeistPixel-Square.ttf")),
    ];
    for (nombre, datos) in fuentes {
        f.font_data.insert(nombre.into(), Arc::new(FontData::from_static(datos)));
        let lista = if nombre == "normal" { vec!["normal".into()] } else { vec![nombre.into(), "normal".into()] };
        f.families.insert(FontFamily::Name(nombre.into()), lista);
    }
    f.families.insert(FontFamily::Proportional, vec!["normal".into()]);
    f.families.insert(FontFamily::Monospace, vec!["pixel".into(), "normal".into()]);
    ctx.set_fonts(f);
    crate::letras::respaldo(ctx);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = vec2(0.0, 0.0);
        s.spacing.scroll.bar_width = 0.0;
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.6;
        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.selection.bg_fill = gris(0.32);
        v.selection.stroke = egui::Stroke::new(1.0, LUZ);
        v.text_cursor.stroke = egui::Stroke::new(1.5, acento());
        v.window_fill = LUZ;
        v.window_stroke = egui::Stroke::NONE;
        v.popup_shadow = egui::Shadow::NONE;
        v.menu_corner_radius = 6.into();
        v.override_text_color = None;
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.bg_stroke = egui::Stroke::NONE;
        }
        for (_, letra) in s.text_styles.iter_mut() {
            *letra = letra::normal(13.0);
        }
    });
}

pub fn original(nombre: &str) -> Option<RgbaImage> {
    let datos: &[u8] = match nombre {
        "marca" => recurso!("Ave/marca.png"),
        "marca-medio" => recurso!("Ave/marca-medio.png"),
        "marca-abierto" => recurso!("Ave/marca-abierto.png"),
        "lcd-cerrado" => recurso!("Ave/lcd-cerrado.png"),
        "lcd-medio" => recurso!("Ave/lcd-medio.png"),
        "lcd-abierto" => recurso!("Ave/lcd-abierto.png"),
        "tinta" => recurso!("Ave/tinta.png"),
        "escritorio" => recurso!("Ave/escritorio.png"),
        "escritorio-claro" => recurso!("Ave/escritorio-claro.png"),
        "vuelo-1" => recurso!("Ave/vuelo-1.png"),
        "vuelo-2" => recurso!("Ave/vuelo-2.png"),
        "vuelo-3" => recurso!("Ave/vuelo-3.png"),
        "vuelo-4" => recurso!("Ave/vuelo-4.png"),
        "vuelo-5" => recurso!("Ave/vuelo-5.png"),
        "vuelo-6" => recurso!("Ave/vuelo-6.png"),
        _ => return None,
    };
    image::load_from_memory(datos).ok().map(|i| i.to_rgba8())
}

/// ARQUITECTURA: el reescalado necesita el color ya multiplicado por el alfa; si no, el borde del pájaro sale con un halo.
pub fn reescalar(mut i: RgbaImage, w: u32, h: u32) -> RgbaImage {
    for p in i.pixels_mut() {
        let a = u32::from(p.0[3]);
        for c in &mut p.0[..3] {
            *c = ((u32::from(*c) * a + 127) / 255) as u8;
        }
    }
    let mut r = imageops::resize(&i, w.max(1), h.max(1), imageops::FilterType::CatmullRom);
    for p in r.pixels_mut() {
        let a = p.0[3];
        for c in &mut p.0[..3] {
            *c = (*c).min(a);
        }
    }
    r
}

type Clave = (&'static str, u32, u32, u32);
type Cajon = Arc<Mutex<HashMap<Clave, TextureHandle>>>;

fn textura(ctx: &Context, clave: Clave, hacer: impl FnOnce() -> Option<(RgbaImage, TextureOptions)>) -> Option<TextureHandle> {
    let cajon: Cajon = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cajon>(Id::unique("cajon")).clone());
    if let Some(t) = cajon.lock().ok()?.get(&clave) {
        return Some(t.clone());
    }
    let (i, opciones) = hacer()?;
    let puntos = i.pixels().map(|p| Color32::from_rgba_premultiplied(p.0[0], p.0[1], p.0[2], p.0[3])).collect();
    let imagen = ColorImage::new([i.width() as usize, i.height() as usize], puntos);
    let nueva = ctx.load_texture(clave.0, imagen, opciones);
    let mut c = cajon.lock().ok()?;
    c.retain(|k, _| k.0 != clave.0 || k.3 != clave.3 || (k.1.abs_diff(clave.1) > 0 && c_cerca(k, &clave)));
    c.insert(clave, nueva.clone());
    Some(nueva)
}

fn c_cerca(a: &Clave, b: &Clave) -> bool {
    a.1 * 5 < b.1 * 4 || b.1 * 5 < a.1 * 4
}

pub fn imagen(p: &Painter, nombre: &'static str, hueco: Rect, radio: f32, tinte: Color32) {
    let e = p.pixels_per_point();
    let (w, h) = ((hueco.width() * e).round() as u32, (hueco.height() * e).round() as u32);
    if w == 0 || h == 0 {
        return;
    }
    let clave = (nombre, w, h, (radio * e) as u32);
    let hacer = || {
        let i = original(nombre)?;
        let f = (w as f32 / i.width() as f32).max(h as f32 / i.height() as f32);
        let (gw, gh) = ((i.width() as f32 * f).round() as u32, (i.height() as f32 * f).round() as u32);
        let grande = reescalar(i, gw, gh);
        let mut r = imageops::crop_imm(&grande, (gw.saturating_sub(w)) / 2, (gh.saturating_sub(h)) / 2, w, h).to_image();
        if radio > 0.0 {
            esquinas(&mut r, radio * e);
        }
        Some((r, TextureOptions::NEAREST))
    };
    if let Some(t) = textura(p.ctx(), clave, hacer) {
        let origen = pos2((hueco.min.x * e).round() / e, (hueco.min.y * e).round() / e);
        let sitio = Rect::from_min_size(origen, vec2(w as f32, h as f32) / e);
        p.image(t.id(), sitio, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), tinte);
    }
}

fn esquinas(i: &mut RgbaImage, radio: f32) {
    let (w, h) = (i.width() as f32, i.height() as f32);
    for (x, y, p) in i.enumerate_pixels_mut() {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let dx = (radio - x).max(x - (w - radio)).max(0.0);
        let dy = (radio - y).max(y - (h - radio)).max(0.0);
        let a = (radio - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
        if a < 1.0 {
            p.0 = p.0.map(|c| (f32::from(c) * a).round() as u8);
        }
    }
}

/// ARQUITECTURA: la trama de la pantalla son miles de puntos; va en una baldosa que se repite, no en miles de figuras.
pub fn trama(p: &Painter, zona: Rect) {
    let e = p.pixels_per_point();
    let lado = (12.0 * e).round().max(4.0) as u32;
    let clave = ("trama", lado, lado, 0);
    let hacer = || {
        let (a, b) = (6.0 * e, 7.5 * e);
        let tapa = |n: u32| ((n as f32 + 1.0).min(b) - (n as f32).max(a)).clamp(0.0, 1.0);
        let r = RgbaImage::from_fn(lado, lado, |x, y| {
            let v = tapa(x) * tapa(y);
            let c = TRAMA.to_array().map(|c| (f32::from(c) * v).round() as u8);
            image::Rgba(c)
        });
        Some((r, TextureOptions::NEAREST_REPEAT))
    };
    if let Some(t) = textura(p.ctx(), clave, hacer) {
        let sitio = Rect::from_min_max(redondo(zona.min, e), redondo(zona.max, e));
        let n = sitio.size() * e / lado as f32;
        let mut m = egui::Mesh::with_texture(t.id());
        m.add_rect_with_uv(sitio, Rect::from_min_size(Pos2::ZERO, n), Color32::WHITE);
        p.add(Shape::mesh(m));
    }
}

pub fn redondo(p: Pos2, e: f32) -> Pos2 {
    pos2((p.x * e).round() / e, (p.y * e).round() / e)
}
