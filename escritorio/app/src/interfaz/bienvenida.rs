use super::{
    aparato::{Vista, animar},
    dibujo::{Icono, icono},
    piezas::*,
    tema::*,
};
use crate::orden::{Modelo, Orden};
use egui::{Align2, Color32, Id, Key, Painter, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Role, pos2, vec2};
use gorrion_nucleo::{contrato::DictationPhase, idioma::t};
use image::{RgbaImage, imageops};
use std::sync::OnceLock;

pub const VUELO: f64 = 1.6;
pub const FIN: f64 = 2.35;
const ONDA: f64 = 0.5;
const PIO: f64 = 2.55;
const SUBE: f64 = 3.15;
const ESCRIBE: f64 = 3.45;
const PREGUNTA: f64 = 4.55;
const APERTURA: f64 = 1.15;
const MAXIMO: usize = 30;

#[derive(Clone, Debug, Default)]
pub struct Saludo {
    pub inicio: Option<f64>,
    pub salida: Option<f64>,
    pub lista: bool,
    pub nombre: String,
    pub pico: f64,
    pub espera: Option<f64>,
}

pub struct Ensayo {
    pub instante: f64,
    pub salida: Option<f64>,
    pub nombre: String,
    pub vuelo: Option<f64>,
}

pub fn limpio(s: &str) -> String {
    let junto = s.split_whitespace().collect::<Vec<_>>().join(" ");
    junto.chars().take(MAXIMO).collect::<String>().trim().into()
}

pub fn acotar(s: &mut String) {
    if s.chars().count() > MAXIMO {
        *s = s.chars().take(MAXIMO).collect();
    }
}

pub fn saludar(nombre: &str) -> String {
    if nombre.is_empty() { t("Hola", "Hi").into() } else { format!("{}, {nombre}", t("Hola", "Hi")) }
}

const COLS: usize = 58;
const FILAS: usize = 57;

fn picos() -> &'static [Vec<f64>] {
    static PICOS: OnceLock<Vec<Vec<f64>>> = OnceLock::new();
    PICOS.get_or_init(|| {
        ["lcd-cerrado", "lcd-medio", "lcd-abierto"]
            .iter()
            .filter_map(|n| original(n))
            .map(|i| {
                let negro = RgbaImage::from_fn(i.width(), i.height(), |x, y| {
                    let p = i.get_pixel(x, y).0;
                    let v = (u32::from(p[0]) * u32::from(p[3]) / 255) as u8;
                    image::Rgba([v, v, v, 255])
                });
                let chica = imageops::resize(&negro, COLS as u32, FILAS as u32, imageops::FilterType::CatmullRom);
                chica.pixels().map(|p| f64::from(p.0[0]) / 255.0).collect()
            })
            .collect()
    })
}

fn canto(s: f64, desde: f64, veces: f64, cada: f64) -> usize {
    let r = (s - desde) / cada;
    if r < 0.0 || r >= veces {
        return 0;
    }
    let f = r.fract();
    if !(0.2..=0.75).contains(&f) { 1 } else { 2 }
}

/// ARQUITECTURA: el pájaro espera a que miren la ventana, pero hay escritorios que la abren sin foco y no puede quedarse en negro.
const ESPERA: f64 = 1.0;

pub fn pintar(ui: &mut Ui, r: Rect, m: &dyn Modelo, v: &mut Vista) {
    let ahora = ui.input(|i| i.time);
    let e = m.estado();
    let Some(mut g) = v.saludo.clone() else { return };
    if v.ensayo.is_none() && g.inicio.is_none() {
        let falta = *g.espera.get_or_insert(ahora) + ESPERA - ahora;
        if falta <= 0.0 {
            g.inicio = Some(ahora);
        } else {
            ui.ctx().request_repaint_after_secs(falta as f32);
        }
    }
    let ensayo = v.ensayo.as_ref().map(|x| (x.instante, x.salida, x.nombre.clone()));
    let quieta = quieto();
    let (s, x) = match (&ensayo, g.inicio) {
        (Some((s, x, _)), _) => (*s, *x),
        (None, None) => (0.0, None),
        (None, Some(i)) => (if g.lista || quieta { 60.0 } else { ahora - i }, g.salida.map(|x| ahora - x)),
    };
    if ensayo.is_none() {
        if let Some(x) = x {
            if x >= if quieta { 1.2 } else { FIN } {
                v.saludo = None;
                ui.ctx().request_repaint();
                return;
            }
            animar(ui, 60.0);
        } else if g.inicio == Some(ahora) && e.phase == DictationPhase::Idle && e.settings.sounds {
            v.sonidos.sintonia("bienvenida", &e.settings);
        }
        if g.inicio.is_some() && x.is_none() && !g.lista {
            let q = ui.interact(r, Id::unique("saltar"), Sense::click());
            let teclas = ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space) || i.key_pressed(Key::Escape));
            if s >= PREGUNTA || quieta || q.clicked() || teclas {
                g.lista = true;
                ui.input_mut(|i| {
                    i.consume_key(egui::Modifiers::NONE, Key::Enter);
                    i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
                });
                ui.memory_mut(|m| m.request_focus(Id::unique("tu-nombre")));
            }
            animar(ui, 60.0);
        }
    }
    let tecleo = ((g.pico - ahora) / 0.07).ceil().clamp(0.0, 2.0) as usize;
    if tecleo > 0 {
        animar(ui, 30.0);
    }
    let pico = match x {
        Some(x) => canto(x, 0.1, 3.0, 0.13),
        None if s < 60.0 && s >= ESCRIBE => canto(s, ESCRIBE, 5.0, 0.19),
        None => tecleo.max(canto(s, PIO, 3.0, 0.13)),
    };
    let p = ui.painter().clone();
    if quieta {
        let o = 1.0 - suave((x.unwrap_or(0.0) - 0.8) / 0.4) as f32;
        p.rect_filled(r, 0.0, con_opacidad(PANTALLA, o));
        cabeza(&p, r, 60.0, None, 0, o);
    } else {
        fondo(&p, r, s, x);
        cabeza(&p, r, s, x, pico, 1.0);
    }

    let nombre = ensayo.as_ref().map_or(g.nombre.clone(), |x| x.2.clone());
    let frase = if x.is_none() { t("Hola, ¿cómo te llamas?", "Hi, what's your name?").into() } else { saludar(&limpio(&nombre)) };
    let letras_vistas = if quieta { 99.0 } else { x.map_or((s - ESCRIBE) * 24.0, |x| (x - 0.1) * 26.0).max(0.0) } as usize;
    let mut cuerpo = 38.0;
    let mut galera = letras(ui, &frase, letra::puntos(cuerpo), LUZ);
    let tope = r.width() - 120.0;
    if galera.size().x > tope {
        cuerpo = (cuerpo * tope / galera.size().x).max(19.0);
        galera = letras(ui, &frase, letra::puntos(cuerpo), LUZ);
    }
    let caja = Align2::CENTER_CENTER.anchor_size(r.center() + vec2(0.0, 118.0), galera.size());
    let visto: String = frase.chars().take(letras_vistas).collect();
    let o = x.map_or(1.0, |x| 1.0 - suave((x - APERTURA) / 0.18)) as f32;
    p.text(caja.min, Align2::LEFT_TOP, visto, letra::puntos(cuerpo), con_opacidad(LUZ, o));
    leer(ui, caja, &frase);

    let opaca = match (&ensayo, x) {
        (_, Some(_)) => 0.0,
        (Some((s, _, _)), None) => suave((s - PREGUNTA) / 0.3) as f32,
        (None, None) => ui.ctx().animate_bool_with_time(Id::unique("casilla"), g.lista, if quieta { 0.0 } else { 0.3 }),
    };
    if opaca > 0.0 && casilla(ui, r, &mut g, ensayo.map(|x| x.2), opaca, ahora) && x.is_none() {
        let nombre = limpio(&g.nombre);
        if e.phase == DictationPhase::Idle && e.settings.sounds {
            v.sonidos.sintonia("entrada", &e.settings);
        }
        m.ordenar(Orden::Ajustar(Box::new(move |a| {
            a.user_name = nombre;
            a.welcomed = true;
        })));
        g.salida = Some(ahora);
        v.vuelo = (!quieta).then_some(ahora + VUELO);
        ui.ctx().request_repaint();
    }
    v.saludo = Some(g);
}

fn casilla(ui: &mut Ui, r: Rect, g: &mut Saludo, fijo: Option<String>, o: f32, ahora: f64) -> bool {
    let z = Rect::from_center_size(r.center() + vec2(0.0, 192.0), vec2(340.0, 52.0));
    ui.painter().rect(z, 13.0, con_opacidad(PANTALLA_ALTA, o), Stroke::new(1.0, con_opacidad(LUZ_MEDIA, 0.55 * o)), StrokeKind::Inside);
    let boton = Rect::from_min_max(pos2(z.right() - 50.0, z.top() + 6.0), z.max - vec2(6.0, 6.0));
    let campo = Rect::from_min_max(z.min + vec2(11.0, 0.0), pos2(boton.left() - 6.0 + 11.0, z.bottom()));
    let mut intro = false;
    if let Some(n) = fijo {
        let vacia = n.is_empty();
        let texto = if vacia { t("Tu nombre", "Your name") } else { &n };
        let tinta = con_opacidad(if vacia { LUZ_BAJA } else { LUZ }, o);
        ui.painter().text(z.left_center() + vec2(22.0, 0.0), Align2::LEFT_CENTER, texto, letra::normal(18.0), tinta);
    } else {
        let campo_ = Campo { marcador: t("Tu nombre", "Your name"), icono: None, secreto: false, letra: 18.0, liso: true };
        let (q, i) = campo_.poner(ui, Id::unique("tu-nombre"), campo, &mut g.nombre);
        intro = i;
        if q.changed() {
            acotar(&mut g.nombre);
            g.pico = ahora + 0.14;
        }
    }
    let q = pulsable(ui, boton, Id::unique("entrar"), true);
    ui.painter().rect_filled(boton, 8.0, con_opacidad(acento(), if q.is_pointer_button_down_on() { 0.7 } else { o }));
    icono(ui.painter(), Icono::Entrar, boton.center(), 16.0, 1.9, con_opacidad(SOBRE_ACENTO, o));
    foco(ui, &q, boton, 8.0, LUZ);
    rotular(&q, Role::Button, true, t("Entrar", "Enter"));
    intro || q.clicked()
}

fn fondo(p: &Painter, r: Rect, s: f64, x: Option<f64>) {
    let c = r.center();
    let lejos = f64::from(c.to_vec2().length());
    let abre = x.map_or(-1.0, |x| (x - APERTURA) / 0.75);
    if abre > 0.0 {
        let paso = 14.0f32;
        for i in 0..=(r.width() / paso) as i32 + 1 {
            for j in 0..=(r.height() / paso) as i32 + 1 {
                let q = r.min + vec2(i as f32, j as f32) * paso;
                let d = f64::from(q.distance(c)) / lejos;
                let radio = (1.0 - suave((abre - d * 0.62) / 0.38)) as f32 * paso * 0.76;
                if radio > 0.3 {
                    p.circle_filled(q, radio, PANTALLA);
                }
            }
        }
        return;
    }
    p.rect_filled(r, 0.0, PANTALLA);
    trama(p, r);
    let v = (s - ONDA) / 1.5;
    let apaga = 1.0 - suave((v - 0.75) / 0.35);
    if v > 0.0 && apaga > 0.0 {
        let radio = (1.0 - (1.0 - v.clamp(0.0, 1.0)).powf(2.2)) * (lejos + 190.0);
        let mut y = r.top() + 6.75;
        while y < r.bottom() {
            let mut a = r.left() + 6.75;
            while a < r.right() {
                let q = pos2(a, y);
                let atras = radio - f64::from(q.distance(c));
                if atras > -14.0 {
                    let luz = apaga * if atras < 0.0 { 1.0 + atras / 14.0 } else { (-atras / 62.0).exp() };
                    let n = ((luz * 5.0).round() as i32).min(5);
                    if n > 0 {
                        let d = (1.5 + 5.5 * luz) as f32;
                        p.add(Shape::circle_filled(q, d / 2.0, con_opacidad(LUZ, n as f32 / 5.0)));
                    }
                }
                a += 12.0;
            }
            y += 12.0;
        }
    }
    let piloto = suave((s - 0.12) / 0.1) * (1.0 - suave((s - 0.75) / 0.35));
    if piloto > 0.01 {
        let d = 9.0 + 5.0 * suave((s - ONDA) / 0.12);
        p.circle_filled(c, d as f32 / 2.0, con_opacidad(acento(), piloto as f32));
    }
}

fn cabeza(p: &Painter, r: Rect, s: f64, x: Option<f64>, pico: usize, o: f32) {
    let Some(q) = picos().get(pico) else { return };
    let paso = 5.0f32;
    let origen = r.center() - vec2(COLS as f32, FILAS as f32) * paso / 2.0 - vec2(0.0, suave((s - SUBE) / 0.5) as f32 * 95.0);
    let medio = COLS as f64 / 2.0;
    for f in 0..FILAS {
        for c in 0..COLS {
            let v = q[f * COLS + c];
            if v <= 0.14 {
                continue;
            }
            let azar = ((c as f64 * 12.9898 + f as f64 * 78.233).sin() * 43758.5453).rem_euclid(1.0);
            let d = (c as f64 - medio).hypot(f as f64 - medio) / medio;
            let nace = suave((s - ONDA - 0.25 - d * 0.45 - azar * 0.5) / 0.28);
            let muere = x.map_or(0.0, |x| suave((x - APERTURA - d * 0.12 - azar * 0.12) / 0.2));
            let vida = nace * (1.0 - muere);
            if vida <= 0.02 {
                continue;
            }
            let lado = paso * 0.84 * v.sqrt() as f32 * (0.4 + 0.6 * vida) as f32;
            let capa = ((vida * 5.0) as usize).min(4);
            let sitio = origen + vec2(c as f32 + 0.5, f as f32 + 0.5) * paso;
            let color: Color32 = con_opacidad(LUZ, o * (capa + 1) as f32 / 5.0);
            p.add(Shape::circle_filled(sitio, lado / 2.0, color));
        }
    }
}
