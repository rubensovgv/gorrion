use crate::{
    interfaz::{
        isla::{Accion, Estilo, EstadoIsla, Isla, Pulso, sombra, voz_de_muestra},
        raster::Raster,
        tema,
    },
    orden::Modelo,
    plataforma::{self, Pantalla, Toque, entorno},
};
use egui::{Color32, Context, Event, Id, Modifiers, PointerButton, Pos2, RawInput, Rect, ViewportId, pos2, vec2};
use gorrion_nucleo::contrato::Estado;

const LIENZO: (f32, f32) = (520.0, 84.0);
const SOMBRA: f32 = 14.0;
const SEPARACION: f32 = 16.0;

struct Muestra {
    desde: f64,
    aviso: u64,
}

struct Arrastre {
    raton: (i32, i32),
    corrida: (i32, i32),
}

/// ARQUITECTURA: la isla se pinta con su propio contexto y se copia a una ventana del sistema que nunca recibe el foco.
pub struct IslaViva {
    ventana: plataforma::Isla,
    ctx: Option<Context>,
    raster: Option<Raster>,
    puntos: Vec<u32>,
    eventos: Vec<Event>,
    sitio: Option<Pantalla>,
    corrida: (i32, i32),
    arrastre: Option<Arrastre>,
    muestra: Option<Muestra>,
    alfa: f32,
    alfa_en: f64,
    puesta: Option<(i32, i32, u32, u32, u8)>,
    origen: (i32, i32),
    caja: Rect,
    pub proximo: Option<f64>,
    ultimo: f64,
}

impl IslaViva {
    pub fn nueva(ventana: plataforma::Isla) -> Self {
        Self {
            ventana,
            ctx: None,
            raster: None,
            puntos: Vec::new(),
            eventos: Vec::new(),
            sitio: None,
            corrida: (0, 0),
            arrastre: None,
            muestra: None,
            alfa: 0.0,
            alfa_en: 0.0,
            puesta: None,
            origen: (0, 0),
            caja: Rect::NOTHING,
            proximo: None,
            ultimo: f64::NEG_INFINITY,
        }
    }

    pub fn ensenar(&mut self, e: &Estado, ahora: f64) {
        self.muestra = Some(Muestra { desde: ahora, aviso: e.notice_id });
        self.pedir(ahora);
    }

    pub fn pedir(&mut self, cuando: f64) {
        let cuando = cuando.max(self.ultimo + 1.0 / 60.0);
        self.proximo = Some(self.proximo.map_or(cuando, |p| p.min(cuando)));
    }

    pub fn tocar(&mut self, t: Toque, isla: &mut EstadoIsla, ahora: f64) {
        let Some(p) = self.sitio else { return };
        let punto = |x: i32, y: i32| pos2((x - self.origen.0) as f32 / p.escala, (y - self.origen.1) as f32 / p.escala);
        let boton = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        if self.muestra.is_some() {
            return;
        }
        match t {
            Toque::Mover(x, y) => {
                if let Some(a) = &self.arrastre {
                    self.corrida = (a.corrida.0 + x - a.raton.0, a.corrida.1 + y - a.raton.1);
                } else {
                    isla.encima = self.caja.contains(punto(x, y));
                    self.eventos.push(Event::PointerMoved(punto(x, y)));
                }
            }
            Toque::Pulsar(x, y) => {
                self.eventos.extend([Event::PointerMoved(punto(x, y)), boton(punto(x, y), true)]);
                self.arrastre = Some(Arrastre { raton: (x, y), corrida: self.corrida });
            }
            Toque::Soltar(x, y) => {
                self.eventos.push(boton(punto(x, y), false));
                self.arrastre = None;
            }
            Toque::Salir => {
                if self.arrastre.is_none() {
                    isla.encima = false;
                    self.eventos.push(Event::PointerGone);
                }
            }
        }
        self.pedir(ahora);
    }

    pub fn cuadro(&mut self, m: &dyn Modelo, isla: &EstadoIsla, visible: bool, ahora: f64) -> Option<Accion> {
        self.proximo = None;
        self.ultimo = ahora;
        let e = m.estado();
        let pasado = self.muestra.as_ref().map(|x| ahora - x.desde);
        if visible || pasado.is_some_and(|s| s >= 5.5) || self.muestra.as_ref().is_some_and(|x| x.aviso != e.notice_id) {
            self.muestra = None;
        }
        let ensayo = self.muestra.as_ref().map(|x| ahora - x.desde);
        let meta = if visible || ensayo.is_some() { 1.0 } else { 0.0 };
        self.fundir(meta, ahora);
        if self.alfa == 0.0 && meta == 0.0 {
            self.guardar();
            return None;
        }
        if self.sitio.is_none() {
            self.sitio = self.ventana.pantalla(e.settings.hud_on_active_screen);
        }
        let p = self.sitio?;
        let ctx = self.ctx.get_or_insert_with(|| {
            let ctx = Context::default();
            tema::vestir(&ctx);
            ctx
        });
        let mut entrada = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(LIENZO.0, LIENZO.1))),
            time: Some(ahora),
            events: std::mem::take(&mut self.eventos),
            ..Default::default()
        };
        if let Some(v) = entrada.viewports.get_mut(&ViewportId::ROOT) {
            v.native_pixels_per_point = Some(p.escala);
        }
        tema::poner_acento(&e.settings.accent);
        let estilo = Estilo::de(&e.settings.hud_style);
        let mut accion = None;
        let mut caja = Rect::NOTHING;
        let mut suelta = estilo.suelta();
        let mut s = ctx.run_ui(entrada, |ui| {
            let (viva, clave) = match ensayo {
                Some(s) => {
                    let pulso = match s {
                        s if s < 3.2 => Pulso::Graba(s),
                        s if s < 4.6 => Pulso::Trabaja(s - 3.2),
                        _ => Pulso::Listo,
                    };
                    (Isla::muestra(ui, estilo, pulso, e.settings.dark_bird, 1.0), None)
                }
                None => (Isla::componer(ui, &e, isla), Some(Id::unique("isla"))),
            };
            suelta = estilo.suelta() && viva.suelta();
            let k = p.escala;
            let origen = pos2(((LIENZO.0 - viva.tam.x) / 2.0 * k).round() / k, ((LIENZO.1 - viva.tam.y) / 2.0 * k).round() / k);
            caja = Rect::from_min_size(origen, viva.tam);
            if !suelta {
                sombra(ui.painter(), caja);
            }
            let voz_falsa = voz_de_muestra(ahora);
            let voz: &dyn Fn(usize) -> Vec<f32> = if ensayo.is_some() { &voz_falsa } else { &|n| m.niveles(n) };
            accion = accion.or(viva.pintar(ui, origen, voz, clave));
        });
        if self.arrastre.is_some() && ctx.egui_is_using_pointer() {
            self.arrastre = None;
        }
        self.caja = caja;
        let figuras = ctx.tessellate(s.shapes, s.pixels_per_point);
        let px = |v: f32| (v * p.escala).round() as i32;
        let raster = self.raster.get_or_insert_with(Raster::default);
        let sucias = raster.pintar(&figuras, &s.textures_delta, s.pixels_per_point, (px(LIENZO.0), px(LIENZO.1)), Color32::TRANSPARENT);
        s.textures_delta.clear();
        self.volcar(p, if suelta { 2.0 } else { SOMBRA }, !sucias.is_empty());
        if let Some(v) = s.viewport_output.get(&ViewportId::ROOT).filter(|v| v.repaint_delay.as_secs() < 3600) {
            self.pedir(ahora + v.repaint_delay.as_secs_f64());
        }
        if self.alfa != meta {
            self.pedir(ahora);
        } else if let Some(s) = ensayo {
            if s < 4.6 {
                self.pedir(ahora);
            } else {
                self.pedir(ahora + (5.5 - s).max(0.01));
            }
        }
        accion
    }

    fn fundir(&mut self, meta: f32, ahora: f64) {
        let paso = if self.alfa == meta { 0.0 } else { (ahora - self.alfa_en).min(0.05) as f32 };
        self.alfa_en = ahora;
        self.alfa = match meta {
            _ if tema::quieto() => meta,
            1.0 => (self.alfa + (paso / 0.12).max(0.15)).min(1.0),
            _ => (self.alfa - (paso / 0.14).max(0.1)).max(0.0),
        };
    }

    fn guardar(&mut self) {
        if self.sitio.take().is_some() {
            self.ventana.ocultar();
            self.corrida = (0, 0);
            self.arrastre = None;
            self.puesta = None;
            self.eventos.clear();
            self.eventos.push(Event::PointerGone);
            self.ctx = None;
            self.raster = None;
            self.puntos = Vec::new();
            entorno::soltar_memoria();
        }
    }

    pub fn escondida(&self) -> bool {
        self.sitio.is_none()
    }

    fn volcar(&mut self, p: Pantalla, margen: f32, cambia: bool) {
        let Some(raster) = &self.raster else { return };
        let k = p.escala;
        let zona = self.caja.expand(margen);
        let (w, h) = (raster.ancho, raster.alto);
        let x0 = ((zona.left() * k).floor() as i32).clamp(0, w);
        let y0 = ((zona.top() * k).floor() as i32).clamp(0, h);
        let x1 = ((zona.right() * k).ceil() as i32).clamp(x0, w);
        let y1 = ((zona.bottom() * k).ceil() as i32).clamp(y0, h);
        let ancho = (self.caja.width() * k).round() as i32;
        let (alto, izquierda) = ((self.caja.height() * k).round() as i32, (self.caja.left() * k).round() as i32);
        let arriba = (self.caja.top() * k).round() as i32;
        // CRÍTICO: la isla crece desde el centro; si está arrastrada a un borde, los botones de un fallo quedarían fuera de la pantalla.
        let x = (p.x + (p.w - ancho) / 2 + self.corrida.0).min(p.x + p.w - ancho).max(p.x);
        let y = (p.y + p.h - (SEPARACION * k) as i32 - alto + self.corrida.1).min(p.y + p.h - alto).max(p.y);
        self.origen = (x - izquierda, y - arriba);
        let alfa = (self.alfa * 255.0).round() as u8;
        let puesta = (self.origen.0 + x0, self.origen.1 + y0, (x1 - x0) as u32, (y1 - y0) as u32, alfa);
        if (!cambia && self.puesta == Some(puesta)) || x1 <= x0 || y1 <= y0 {
            return;
        }
        self.puesta = Some(puesta);
        self.puntos.clear();
        self.puntos.reserve((puesta.2 * puesta.3) as usize);
        for y in y0..y1 {
            let fila = &raster.puntos[(y * w + x0) as usize..(y * w + x1) as usize];
            if alfa == 255 {
                self.puntos.extend_from_slice(fila);
            } else {
                let a = u32::from(alfa);
                self.puntos.extend(fila.iter().map(|c| {
                    let canal = |n: u32| (((c >> n) & 255) * a / 255) << n;
                    canal(24) | canal(16) | canal(8) | canal(0)
                }));
            }
        }
        self.ventana.pintar(puesta.0, puesta.1, puesta.2, puesta.3, &self.puntos);
    }
}
