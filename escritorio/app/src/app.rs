use crate::{
    bandeja::{self, Bandeja, Icono, Peticion},
    cli::Pedido,
    control::Control,
    interfaz::{
        aparato::{self, Momento, Pagina, Sonidos, Vista},
        bienvenida::Saludo,
        isla::{Accion, hacer},
        piezas,
        raster::{Caja, Raster},
        tema,
    },
    isla_viva::IslaViva,
    orden::{Modelo, Orden},
    plataforma::{self, PROPIA, Toque, entorno},
    teclado,
    unica::Aviso,
};
use egui::{Color32, Context, ViewportId};
use gorrion_nucleo::{
    contrato::{DictationPhase, Estado},
    modelo::Gorrion,
};
use std::{
    num::NonZeroU32,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition},
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{KeyCode, PhysicalKey},
    window::{Theme, Window, WindowAttributes, WindowId},
};

pub enum Suceso {
    Modelo,
    Repintar(Duration),
    Toque(Toque),
    Pide(Peticion),
    Aviso(Aviso),
    Lector(accesskit_winit::Event),
}

impl From<accesskit_winit::Event> for Suceso {
    fn from(e: accesskit_winit::Event) -> Self {
        Self::Lector(e)
    }
}

static PINTANDO: AtomicBool = AtomicBool::new(false);
const TAMANO: (f64, f64) = (1060.0, 700.0);
const MINIMO: (f64, f64) = (940.0, 640.0);
const CUADRO: f64 = 1.0 / 60.0;

struct Ventana {
    ventana: Arc<Window>,
    estado: egui_winit::State,
    ctx: Context,
    raster: Raster,
    superficie: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    _pantalla: softbuffer::Context<Arc<Window>>,
    medida: (u32, u32),
    proximo: Option<f64>,
    ultimo: f64,
    pedido: bool,
    entera: bool,
    tapada: bool,
    sucias_prev: Vec<Caja>,
}

pub struct Programa {
    pub modelo: Arc<dyn Modelo>,
    pub vivo: Option<Gorrion>,
    pub sonidos: Arc<dyn Sonidos>,
    pub raiz: PathBuf,
    pub oculta: bool,
    pub bienvenida: bool,
}

struct App {
    p: Programa,
    correo: EventLoopProxy<Suceso>,
    reloj: Instant,
    vista: Vista,
    control: Control,
    visible: bool,
    despierta: Option<f64>,
    ventana: Option<Ventana>,
    isla: Option<IslaViva>,
    bandeja: Option<Bandeja>,
    icono: Option<(Icono, u64)>,
    lista: bool,
}

pub fn bucle() -> Result<EventLoop<Suceso>, String> {
    EventLoop::with_user_event().build().map_err(|e| e.to_string())
}

pub fn correr(bucle: EventLoop<Suceso>, p: Programa, con_bandeja: Option<Bandeja>) -> Result<(), String> {
    let correo = bucle.create_proxy();
    let mut vista = Vista::nueva(p.sonidos.clone());
    let toca = correo.clone();
    let isla = plataforma::Isla::abrir(Box::new(move |t| {
        let _ = toca.send_event(Suceso::Toque(t));
    }));
    vista.con_isla = isla.is_some();
    let visto = p.modelo.estado().notice_id;
    let mut app = App {
        control: Control::nuevo(visto),
        isla: isla.map(IslaViva::nueva),
        p,
        correo,
        reloj: Instant::now(),
        vista,
        visible: false,
        despierta: None,
        ventana: None,
        bandeja: con_bandeja,
        icono: None,
        lista: false,
    };
    bucle.run_app(&mut app).map_err(|e| e.to_string())
}

fn mover_a(d: Duration) -> f64 {
    d.as_secs_f64().min(86400.0)
}

impl App {
    fn ahora(&self) -> f64 {
        self.reloj.elapsed().as_secs_f64()
    }

    fn atender_modelo(&mut self) {
        let e = self.p.modelo.estado();
        let ahora = self.ahora();
        let c = self.control.paso(&e, self.p.modelo.nivel(), ahora);
        if e.settings.sounds && c.inicio {
            self.p.sonidos.timbre(Momento::Inicio, &e.settings, self.p.modelo.factor_salida());
        }
        if e.settings.sounds && c.fin {
            self.despedir();
        }
        if c.quitar {
            self.p.modelo.ordenar(Orden::QuitarAviso);
        }
        self.visible = c.visible;
        self.despierta = self.control.despertar(ahora);
        if let Some(i) = &mut self.isla {
            if c.visible || !i.escondida() {
                i.pedir(ahora);
            }
        }
        self.pintar_bandeja(&e);
        self.pedir_ventana(ahora);
    }

    fn despedir(&self) {
        let (m, s) = (self.p.modelo.clone(), self.p.sonidos.clone());
        let _ = std::thread::Builder::new().name("despedida".into()).spawn(move || {
            m.esperar_salida();
            let e = m.estado();
            if !matches!(e.phase, DictationPhase::Recording { .. }) {
                s.timbre(Momento::Fin, &e.settings, 1.0);
            }
        });
    }

    fn pintar_bandeja(&mut self, e: &Estado) {
        let Some(b) = &self.bandeja else { return };
        let icono = Icono::de(e);
        let huella = if cfg!(windows) { 0 } else { bandeja::huella(e) };
        if self.icono != Some((icono, huella)) {
            self.icono = Some((icono, huella));
            b.pintar(icono);
        }
    }

    fn pedir_ventana(&mut self, cuando: f64) {
        if let Some(v) = &mut self.ventana {
            let cuando = cuando.max(v.ultimo + CUADRO);
            v.proximo = Some(v.proximo.map_or(cuando, |p| p.min(cuando)));
        }
    }

    fn abrir(&mut self, bucle: &ActiveEventLoop, pagina: Option<Pagina>) {
        if let Some(p) = pagina {
            self.vista.pagina = p;
        }
        self.p.modelo.ordenar(Orden::Refrescar);
        if self.p.modelo.estado().settings.engine.is_cloud() {
            self.p.modelo.ordenar(Orden::CargarClaves);
        }
        let correo = self.correo.clone();
        let _ = std::thread::Builder::new().name("entorno".into()).spawn(move || {
            tema::poner_quieto(entorno::movimiento_reducido());
            let _ = correo.send_event(Suceso::Repintar(Duration::ZERO));
        });
        if self.ventana.is_some() && !self.sin_ficha() {
            self.cerrar_ventana();
        }
        if let Some(v) = &self.ventana {
            v.ventana.set_minimized(false);
            v.ventana.set_visible(true);
            v.ventana.focus_window();
            return;
        }
        match self.crear(bucle) {
            Ok(v) => self.ventana = Some(v),
            Err(e) => {
                entorno::aviso_grave(&e);
                if self.bandeja.is_none() {
                    bucle.exit();
                }
                return;
            }
        }
        let ahora = self.ahora();
        if self.p.modelo.estado().settings.welcomed && !self.p.bienvenida {
            self.vista.vuelo = Some(ahora + 0.25);
        } else {
            self.vista.saludo = Some(Saludo::default());
        }
        self.pedir_ventana(ahora);
    }

    /// ARQUITECTURA: en Wayland una ventana abierta no puede traerse al frente; con el permiso del escritorio se abre de nuevo.
    fn sin_ficha(&self) -> bool {
        bandeja::FICHA.lock().map_or(true, |f| f.is_none()) || !en_wayland()
    }

    fn crear(&mut self, bucle: &ActiveEventLoop) -> Result<Ventana, String> {
        let monitor = bucle.primary_monitor().or_else(|| bucle.available_monitors().next());
        let libre = monitor.as_ref().map(|m| m.size().to_logical::<f64>(m.scale_factor()));
        let (lw, lh) = libre.filter(|t| t.width > 0.0).map_or((f64::MAX, f64::MAX), |t| (t.width - 16.0, t.height - 96.0));
        let zoom = (lw / MINIMO.0).min(lh / MINIMO.1).clamp(0.5, 1.0);
        let (w, h) = self.recordada().unwrap_or(TAMANO);
        let minimo = LogicalSize::new(MINIMO.0 * zoom, MINIMO.1 * zoom);
        let a = WindowAttributes::default()
            .with_title("Gorrión")
            .with_theme(Some(Theme::Light))
            .with_window_icon(icono_ventana())
            .with_min_inner_size(minimo)
            .with_inner_size(LogicalSize::new(w.min(lw).max(minimo.width), h.min(lh).max(minimo.height)))
            .with_visible(false);
        let ventana = Arc::new(bucle.create_window(vestir_ventana(a)).map_err(|e| e.to_string())?);
        if let Some(m) = monitor {
            let (t, s, o) = (m.size(), ventana.outer_size(), m.position());
            let x = o.x + (t.width as i32 - s.width as i32) / 2;
            let y = o.y + (t.height as i32 - s.height as i32) / 3;
            ventana.set_outer_position(PhysicalPosition::new(x.max(o.x), y.max(o.y)));
        }
        let ctx = Context::default();
        tema::vestir(&ctx);
        ctx.set_zoom_factor(zoom as f32);
        let correo = self.correo.clone();
        ctx.set_request_repaint_callback(move |i| {
            if !PINTANDO.load(Ordering::Relaxed) {
                let _ = correo.send_event(Suceso::Repintar(i.delay));
            }
        });
        let escala = ventana.scale_factor() as f32;
        let mut estado = egui_winit::State::new(ctx.clone(), ViewportId::ROOT, &ventana, Some(escala), Some(Theme::Light), None);
        piezas::LECTOR.store(false, Ordering::Relaxed);
        estado.init_accesskit(bucle, &ventana, self.correo.clone());
        let pantalla = softbuffer::Context::new(ventana.clone()).map_err(|e| e.to_string())?;
        let superficie = softbuffer::Surface::new(&pantalla, ventana.clone()).map_err(|e| e.to_string())?;
        ventana.set_visible(true);
        ventana.focus_window();
        ventana.request_redraw();
        Ok(Ventana {
            ventana,
            estado,
            ctx,
            raster: Raster::default(),
            superficie,
            _pantalla: pantalla,
            medida: (0, 0),
            proximo: None,
            ultimo: f64::NEG_INFINITY,
            pedido: false,
            entera: true,
            tapada: false,
            sucias_prev: Vec::new(),
        })
    }

    fn recordada(&self) -> Option<(f64, f64)> {
        let s = std::fs::read_to_string(self.p.raiz.join("ventana")).ok()?;
        let (w, h) = s.trim().split_once(' ')?;
        Some((w.parse().ok()?, h.parse().ok()?)).filter(|(w, h)| (100.0..9000.0).contains(w) && (100.0..9000.0).contains(h))
    }

    // CRÍTICO: al cerrar hay que soltar la ventana entera; si Gorrión se quedara activa sin ella, el dictado no se pegaría en la app de delante.
    fn cerrar_ventana(&mut self) {
        let Some(v) = self.ventana.take() else { return };
        if !v.ventana.is_maximized() {
            let t = v.ventana.inner_size().to_logical::<f64>(v.ventana.scale_factor());
            let _ = std::fs::write(self.p.raiz.join("ventana"), format!("{} {}", t.width, t.height));
        }
        PROPIA.store(false, Ordering::Relaxed);
        self.vista.callar(&*self.p.modelo);
        self.vista.confirmar_borrado(&*self.p.modelo);
        self.vista.sonidos.parar_sintonia();
        self.vista.vuelo = None;
        self.vista.saludo = None;
        self.vista.ondas.lock().unwrap_or_else(|e| e.into_inner()).clear();
        teclado::vaciar();
        drop(v);
        entorno::soltar_memoria();
    }

    fn salir(&mut self, bucle: &ActiveEventLoop) {
        self.cerrar_ventana();
        if let Some(g) = &self.p.vivo {
            g.cerrar();
        }
        if let Some(b) = self.bandeja.take() {
            b.cerrar();
        }
        bucle.exit();
    }

    fn pintar(&mut self) {
        let ahora = self.ahora();
        let Some(v) = &mut self.ventana else { return };
        let t = v.ventana.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(t.width), NonZeroU32::new(t.height)) else {
            v.proximo = None;
            return;
        };
        let ajena = !std::mem::take(&mut v.pedido);
        v.ultimo = ahora;
        v.proximo = None;
        let mut entrada = v.estado.take_egui_input(&v.ventana);
        entrada.time = Some(ahora);
        PINTANDO.store(true, Ordering::Relaxed);
        let vista = &mut self.vista;
        let mut s = v.ctx.run_ui(entrada, |ui| aparato::pintar(ui, &*self.p.modelo, vista));
        PINTANDO.store(false, Ordering::Relaxed);
        v.estado.handle_platform_output(&v.ventana, s.platform_output);
        let figuras = v.ctx.tessellate(s.shapes, s.pixels_per_point);
        let tam = (t.width as i32, t.height as i32);
        let sucias = v.raster.pintar(&figuras, &s.textures_delta, s.pixels_per_point, tam, Color32::BLACK);
        s.textures_delta.clear();
        if v.medida != (t.width, t.height) {
            v.entera = v.superficie.resize(w, h).is_ok();
            v.medida = (t.width, t.height);
            v.sucias_prev.clear();
        }
        if ajena || v.entera || !sucias.is_empty() {
            let entera = ajena || v.entera;
            v.entera = presentar(v, &sucias, entera).is_err();
            if v.entera {
                v.sucias_prev.clear();
            } else {
                v.sucias_prev = sucias;
            }
        }
        let espera = s.viewport_output.get(&ViewportId::ROOT).map_or(f64::MAX, |x| mover_a(x.repaint_delay));
        if espera < 3600.0 {
            self.pedir_ventana(ahora + espera);
        }
        if std::mem::take(&mut self.vista.ver_isla) {
            let e = self.p.modelo.estado();
            if let Some(i) = self.isla.as_mut().filter(|_| !self.visible && e.phase == DictationPhase::Idle) {
                i.ensenar(&e, ahora);
            }
        }
    }

    fn pintar_isla(&mut self, bucle: &ActiveEventLoop) {
        let ahora = self.ahora();
        let Some(i) = &mut self.isla else { return };
        let accion = i.cuadro(&*self.p.modelo, &self.control.isla, self.visible, ahora);
        if i.escondida() && !self.visible {
            self.control.oculta();
        }
        let Some(a) = accion else { return };
        hacer(&*self.p.modelo, a);
        if let Accion::Ver(id) = a {
            self.vista.entrada = Some(id);
            self.vista.ir_a_entrada = true;
            self.abrir(bucle, Some(Pagina::Historial));
        }
        if matches!(a, Accion::Ver(_) | Accion::Cerrar | Accion::Recuperar(_)) {
            self.control.cerrar();
            self.p.modelo.ordenar(Orden::QuitarAviso);
        }
        self.atender_modelo();
    }

    fn enfocada(&mut self, si: bool) {
        PROPIA.store(si, Ordering::Relaxed);
        if si {
            self.p.modelo.ordenar(Orden::Refrescar);
            let ahora = self.ahora();
            if let Some(s) = self.vista.saludo.as_mut().filter(|s| s.inicio.is_none()) {
                s.inicio = Some(ahora);
            }
        }
    }
}

fn presentar(v: &mut Ventana, sucias: &[Caja], entera: bool) -> Result<(), softbuffer::SoftBufferError> {
    let (w, h) = v.medida;
    let mut b = v.superficie.buffer_mut()?;
    let edad = b.age();
    let entera = entera || !(edad == 1 || edad == 2);
    if entera {
        for (d, o) in b.iter_mut().zip(&v.raster.puntos) {
            *d = o & 0xFF_FFFF;
        }
        v.ventana.pre_present_notify();
        return b.present();
    }
    let copiar = |b: &mut [u32], c: Caja| {
        let (x0, y0) = (c.x0.clamp(0, w as i32), c.y0.clamp(0, h as i32));
        let (x1, y1) = (c.x1.clamp(x0, w as i32), c.y1.clamp(y0, h as i32));
        for y in y0..y1 {
            let (i, j) = ((y * w as i32 + x0) as usize, (y * w as i32 + x1) as usize);
            for (d, o) in b[i..j].iter_mut().zip(&v.raster.puntos[i..j]) {
                *d = o & 0xFF_FFFF;
            }
        }
    };
    if edad == 2 {
        for &c in &v.sucias_prev {
            copiar(&mut b, c);
        }
    }
    let mut danos = Vec::with_capacity(sucias.len());
    for &c in sucias {
        copiar(&mut b, c);
        let (Some(cw), Some(ch)) = (NonZeroU32::new((c.x1 - c.x0) as u32), NonZeroU32::new((c.y1 - c.y0) as u32)) else { continue };
        if c.x1 as u32 <= w && c.y1 as u32 <= h {
            danos.push(softbuffer::Rect { x: c.x0 as u32, y: c.y0 as u32, width: cw, height: ch });
        }
    }
    v.ventana.pre_present_notify();
    b.present_with_damage(&danos)
}

fn icono_ventana() -> Option<winit::window::Icon> {
    let i = image::load_from_memory(include_bytes!("../iconos/gorrion-128.png")).ok()?.to_rgba8();
    let (w, h) = i.dimensions();
    winit::window::Icon::from_rgba(i.into_raw(), w, h).ok()
}

#[cfg(target_os = "linux")]
fn en_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
}

#[cfg(not(target_os = "linux"))]
fn en_wayland() -> bool {
    false
}

#[cfg(target_os = "linux")]
fn vestir_ventana(a: WindowAttributes) -> WindowAttributes {
    use winit::platform::{startup_notify::WindowAttributesExtStartupNotify, wayland, x11};
    let a = wayland::WindowAttributesExtWayland::with_name(a, "app.gorrion.Gorrion", "gorrion");
    let a = x11::WindowAttributesExtX11::with_name(a, "app.gorrion.Gorrion", "gorrion");
    match bandeja::FICHA.lock().ok().and_then(|mut f| f.take()) {
        Some(f) => a.with_activation_token(winit::window::ActivationToken::from_raw(f)),
        None => a,
    }
}

#[cfg(windows)]
fn vestir_ventana(a: WindowAttributes) -> WindowAttributes {
    use winit::platform::windows::{Color, WindowAttributesExtWindows};
    let c = tema::CARCASA;
    a.with_title_background_color(Some(Color::from_rgb(c.r(), c.g(), c.b())))
}

#[cfg(target_os = "macos")]
fn vestir_ventana(a: WindowAttributes) -> WindowAttributes {
    a
}

impl ApplicationHandler<Suceso> for App {
    fn resumed(&mut self, bucle: &ActiveEventLoop) {
        if std::mem::replace(&mut self.lista, true) {
            return;
        }
        self.atender_modelo();
        if !self.p.oculta {
            self.abrir(bucle, None);
        }
    }

    fn user_event(&mut self, bucle: &ActiveEventLoop, s: Suceso) {
        match s {
            Suceso::Modelo => self.atender_modelo(),
            Suceso::Repintar(d) => self.pedir_ventana(self.ahora() + mover_a(d)),
            Suceso::Toque(t) => {
                let ahora = self.ahora();
                if let Some(i) = &mut self.isla {
                    i.tocar(t, &mut self.control.isla, ahora);
                }
                self.despierta = self.control.despertar(ahora);
            }
            Suceso::Pide(Peticion::Abrir(p)) => self.abrir(bucle, p),
            Suceso::Pide(Peticion::Salir | Peticion::Fin) => self.salir(bucle),
            Suceso::Aviso(Aviso::Abrir(ficha)) => {
                if ficha.is_some() {
                    *bandeja::FICHA.lock().unwrap_or_else(|e| e.into_inner()) = ficha;
                }
                self.abrir(bucle, None);
            }
            Suceso::Aviso(Aviso::Salir) => self.salir(bucle),
            Suceso::Aviso(Aviso::Alternar) => self.p.modelo.ordenar(Orden::EmpezarOParar),
            Suceso::Lector(e) => {
                let Some(v) = &mut self.ventana else { return };
                match e.window_event {
                    accesskit_winit::WindowEvent::InitialTreeRequested => {
                        piezas::LECTOR.store(true, Ordering::Relaxed);
                        v.ctx.enable_accesskit();
                    }
                    accesskit_winit::WindowEvent::ActionRequested(r) => v.estado.on_accesskit_action_request(r),
                    accesskit_winit::WindowEvent::AccessibilityDeactivated => piezas::LECTOR.store(false, Ordering::Relaxed),
                }
                self.pedir_ventana(self.ahora());
            }
        }
    }

    fn window_event(&mut self, bucle: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let ahora = self.ahora();
        let Some(v) = &mut self.ventana else { return };
        let r = v.estado.on_window_event(&v.ventana, &e);
        match e {
            WindowEvent::RedrawRequested => return self.pintar(),
            WindowEvent::CloseRequested => return self.cerrar_ventana(),
            WindowEvent::Focused(si) => {
                v.entera = true;
                self.enfocada(si);
            }
            WindowEvent::Occluded(si) => {
                v.tapada = si;
                v.entera = true;
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => v.entera = true,
            WindowEvent::ModifiersChanged(m) => teclado::modificadores(m.state()),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => {
                if let PhysicalKey::Code(c) = event.physical_key {
                    if self.vista.f.capturando.is_some() {
                        teclado::pulsar(c);
                    } else if teclado::solo_control() {
                        match c {
                            KeyCode::KeyW => return self.cerrar_ventana(),
                            KeyCode::KeyQ => return self.salir(bucle),
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
        if r.repaint {
            self.pedir_ventana(ahora);
        }
    }

    fn about_to_wait(&mut self, bucle: &ActiveEventLoop) {
        let ahora = self.ahora();
        if self.despierta.is_some_and(|t| t <= ahora) {
            self.atender_modelo();
        }
        if self.isla.as_ref().and_then(|i| i.proximo).is_some_and(|t| t <= ahora) {
            self.pintar_isla(bucle);
        }
        let visible = |v: &Ventana| !v.tapada && v.ventana.is_minimized() != Some(true);
        if let Some(v) = self.ventana.as_mut().filter(|v| visible(v)) {
            if v.proximo.is_some_and(|t| t <= ahora) {
                v.proximo = None;
                v.pedido = true;
                v.ventana.request_redraw();
            }
        }
        let ventana = self.ventana.as_ref().filter(|v| visible(v)).and_then(|v| v.proximo);
        let citas = [ventana, self.isla.as_ref().and_then(|i| i.proximo), self.despierta];
        let proxima = citas.into_iter().flatten().reduce(f64::min);
        bucle.set_control_flow(match proxima {
            Some(t) => ControlFlow::WaitUntil(self.reloj + Duration::from_secs_f64(t.clamp(0.0, 1e9))),
            None => ControlFlow::Wait,
        });
    }
}

pub fn arrancar_con(p: &Pedido) -> (bool, bool) {
    (p.hay("--oculta") || p.hay("--alternar"), p.hay("--bienvenida"))
}
