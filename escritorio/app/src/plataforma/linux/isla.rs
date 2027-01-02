use crate::plataforma::{Pantalla, Tocar, Toque};
use std::{sync::Arc, thread};
use x11rb::{
    connection::{Connection, RequestConnection},
    protocol::{
        Event,
        randr::ConnectionExt as _,
        shape::{self, ConnectionExt as _},
        xproto::*,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

x11rb::atom_manager! {
    Atomos: AtomosCookie {
        _NET_ACTIVE_WINDOW,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_NOTIFICATION,
        _NET_WM_BYPASS_COMPOSITOR,
        _NET_WM_NAME,
        _NET_WORKAREA,
        UTF8_STRING,
        RESOURCE_MANAGER,
    }
}

/// ARQUITECTURA: ventana X11 sin gestor (también en Wayland, por XWayland). Por eso nunca puede recibir el foco.
pub struct Isla {
    con: Arc<RustConnection>,
    raiz: Window,
    ventana: Window,
    lapiz: Gcontext,
    fondo: u8,
    compositor: Atom,
    atomos: Atomos,
    lugar: Option<(i32, i32, u32, u32)>,
    recorte: Vec<[i32; 4]>,
    es_compuesto: bool,
}

impl Isla {
    pub fn abrir(tocar: Tocar) -> Option<Self> {
        let (con, n) = x11rb::connect(None).ok()?;
        let con = Arc::new(con);
        let pantalla = con.setup().roots.get(n)?;
        let raiz = pantalla.root;
        let visual = pantalla.allowed_depths.iter().find(|d| d.depth == 32).and_then(|d| {
            d.visuals.iter().find(|v| v.class == VisualClass::TRUE_COLOR && v.red_mask == 0xff0000)
        });
        let (fondo, visual) = visual.map_or((pantalla.root_depth, pantalla.root_visual), |v| (32, v.visual_id));
        let mapa = con.generate_id().ok()?;
        con.create_colormap(ColormapAlloc::NONE, mapa, raiz, visual).ok()?;
        let ventana = con.generate_id().ok()?;
        con.create_window(
            fondo,
            ventana,
            raiz,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &CreateWindowAux::new()
                .override_redirect(1)
                .background_pixel(0)
                .border_pixel(0)
                .colormap(mapa)
                .event_mask(
                    EventMask::BUTTON_PRESS
                        | EventMask::BUTTON_RELEASE
                        | EventMask::POINTER_MOTION
                        | EventMask::LEAVE_WINDOW,
                ),
        )
        .ok()?
        .check()
        .ok()?;
        let atomos = Atomos::new(&*con).ok()?.reply().ok()?;
        let reemplazo = PropMode::REPLACE;
        let tipo = [atomos._NET_WM_WINDOW_TYPE_NOTIFICATION];
        con.change_property32(reemplazo, ventana, atomos._NET_WM_WINDOW_TYPE, AtomEnum::ATOM, &tipo).ok()?;
        con.change_property32(reemplazo, ventana, atomos._NET_WM_BYPASS_COMPOSITOR, AtomEnum::CARDINAL, &[2]).ok()?;
        con.change_property8(reemplazo, ventana, AtomEnum::WM_CLASS, AtomEnum::STRING, b"gorrion-isla\0Gorrion\0")
            .ok()?;
        con.change_property8(reemplazo, ventana, atomos._NET_WM_NAME, atomos.UTF8_STRING, "Gorrión".as_bytes())
            .ok()?;
        let lapiz = con.generate_id().ok()?;
        con.create_gc(lapiz, ventana, &CreateGCAux::new().graphics_exposures(0)).ok()?;
        let compositor =
            con.intern_atom(false, format!("_NET_WM_CM_S{n}").as_bytes()).ok()?.reply().ok()?.atom;
        con.flush().ok()?;
        let oye = con.clone();
        thread::Builder::new()
            .name("isla".into())
            .spawn(move || {
                while let Ok(e) = oye.wait_for_event() {
                    let toque = match e {
                        Event::MotionNotify(e) => Toque::Mover(e.root_x.into(), e.root_y.into()),
                        Event::ButtonPress(e) if e.detail == 1 => Toque::Pulsar(e.root_x.into(), e.root_y.into()),
                        Event::ButtonRelease(e) if e.detail == 1 => Toque::Soltar(e.root_x.into(), e.root_y.into()),
                        Event::LeaveNotify(e) if e.mode == NotifyMode::NORMAL => Toque::Salir,
                        _ => continue,
                    };
                    tocar(toque);
                }
            })
            .ok()?;
        Some(Self { con, raiz, ventana, lapiz, fondo, compositor, atomos, lugar: None, recorte: Vec::new(), es_compuesto: false })
    }

    fn escala(&self) -> f32 {
        let r = self
            .con
            .get_property(false, self.raiz, self.atomos.RESOURCE_MANAGER, AtomEnum::STRING, 0, 1 << 16)
            .ok()
            .and_then(|c| c.reply().ok());
        r.and_then(|r| {
            String::from_utf8_lossy(&r.value)
                .lines()
                .find_map(|l| l.strip_prefix("Xft.dpi:")?.trim().parse::<f32>().ok())
        })
        .map_or(1.0, |d| (d / 96.0).clamp(1.0, 4.0))
    }

    fn foco(&self) -> Option<(i32, i32)> {
        let w = self
            .con
            .get_property(false, self.raiz, self.atomos._NET_ACTIVE_WINDOW, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?
            .value32()?
            .next()
            .filter(|w| *w != 0)?;
        let g = self.con.get_geometry(w).ok()?.reply().ok()?;
        let t = self.con.translate_coordinates(w, self.raiz, 0, 0).ok()?.reply().ok()?;
        Some((i32::from(t.dst_x) + i32::from(g.width) / 2, i32::from(t.dst_y) + i32::from(g.height) / 2))
    }

    pub fn pantalla(&self, activa: bool) -> Option<Pantalla> {
        let escala = self.escala();
        let raton = || {
            let p = self.con.query_pointer(self.raiz).ok()?.reply().ok()?;
            Some((i32::from(p.root_x), i32::from(p.root_y)))
        };
        let punto = activa.then(|| self.foco().or_else(raton)).flatten();
        let monitores = self
            .con
            .randr_get_monitors(self.raiz, true)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.monitors)
            .unwrap_or_default();
        let dentro = |m: &&x11rb::protocol::randr::MonitorInfo| {
            punto.is_some_and(|(x, y)| {
                let (a, b) = (i32::from(m.x), i32::from(m.y));
                x >= a && y >= b && x < a + i32::from(m.width) && y < b + i32::from(m.height)
            })
        };
        let m = monitores
            .iter()
            .find(dentro)
            .or_else(|| monitores.iter().find(|m| m.primary))
            .or(monitores.first());
        let mut p = match m {
            Some(m) => Pantalla {
                x: m.x.into(),
                y: m.y.into(),
                w: m.width.into(),
                h: m.height.into(),
                escala,
            },
            None => {
                let g = self.con.get_geometry(self.raiz).ok()?.reply().ok()?;
                Pantalla { x: 0, y: 0, w: g.width.into(), h: g.height.into(), escala }
            }
        };
        let libre = self
            .con
            .get_property(false, self.raiz, self.atomos._NET_WORKAREA, AtomEnum::CARDINAL, 0, 4)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| Some(r.value32()?.collect::<Vec<_>>()))
            .filter(|v| v.len() == 4);
        if let Some(v) = libre.filter(|_| monitores.len() < 2) {
            let (x, y, w, h) = (v[0] as i32, v[1] as i32, v[2] as i32, v[3] as i32);
            if w > p.w / 2 && h > p.h / 2 {
                p = Pantalla { x, y, w, h, escala };
            }
        }
        Some(p)
    }

    fn compuesto(&self) -> bool {
        self.fondo == 32
            && self
                .con
                .get_selection_owner(self.compositor)
                .ok()
                .and_then(|c| c.reply().ok())
                .is_some_and(|r| r.owner != x11rb::NONE)
    }

    pub fn pintar(&mut self, x: i32, y: i32, w: u32, h: u32, puntos: &[u32]) {
        let _ = self.volcar(x, y, w, h, puntos);
    }

    fn volcar(&mut self, x: i32, y: i32, w: u32, h: u32, puntos: &[u32]) -> Option<()> {
        let c = &self.con;
        let nueva = self.lugar.is_none();
        if nueva {
            self.es_compuesto = self.compuesto();
        }
        if self.lugar != Some((x, y, w, h)) {
            c.configure_window(self.ventana, &ConfigureWindowAux::new().x(x).y(y).width(w).height(h)).ok()?;
        }
        let corte = if self.es_compuesto { 1 } else { 128 };
        let recorte = franjas(w, h, puntos, corte);
        if nueva || recorte != self.recorte {
            let modo = if corte == 1 { shape::SK::INPUT } else { shape::SK::BOUNDING };
            let zonas: Vec<Rectangle> = recorte
                .iter()
                .map(|r| Rectangle { x: r[0] as i16, y: r[1] as i16, width: r[2] as u16, height: r[3] as u16 })
                .collect();
            c.shape_rectangles(shape::SO::SET, modo, ClipOrdering::YX_BANDED, self.ventana, 0, 0, &zonas).ok()?;
            self.recorte = recorte;
        }
        if nueva {
            c.configure_window(self.ventana, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE)).ok()?;
            c.map_window(self.ventana).ok()?;
        }
        self.lugar = Some((x, y, w, h));
        let bytes = unsafe { std::slice::from_raw_parts(puntos.as_ptr().cast::<u8>(), puntos.len() * 4) };
        let por_fila = w as usize * 4;
        let filas = (c.maximum_request_bytes().saturating_sub(64) / por_fila).max(1);
        for (i, trozo) in bytes.chunks(por_fila * filas).enumerate() {
            c.put_image(
                ImageFormat::Z_PIXMAP,
                self.ventana,
                self.lapiz,
                w as u16,
                (trozo.len() / por_fila) as u16,
                0,
                (i * filas) as i16,
                0,
                self.fondo,
                trozo,
            )
            .ok()?;
        }
        c.flush().ok()
    }

    pub fn ocultar(&mut self) {
        if self.lugar.take().is_some() {
            let _ = self.con.unmap_window(self.ventana);
            let _ = self.con.flush();
        }
    }
}

fn franjas(w: u32, h: u32, puntos: &[u32], corte: u32) -> Vec<[i32; 4]> {
    let mut r: Vec<[i32; 4]> = Vec::new();
    for (y, fila) in puntos.chunks(w as usize).take(h as usize).enumerate() {
        let lleno = |p: &u32| p >> 24 >= corte;
        let Some(a) = fila.iter().position(lleno) else { continue };
        let ancho = (fila.iter().rposition(lleno).unwrap_or(a) + 1 - a) as i32;
        let (a, y) = (a as i32, y as i32);
        match r.last_mut() {
            Some(u) if u[0] == a && u[2] == ancho && u[1] + u[3] == y => u[3] += 1,
            _ => r.push([a, y, ancho, 1]),
        }
    }
    r
}
