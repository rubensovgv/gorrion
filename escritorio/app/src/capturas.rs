use crate::{
    demo::Demo,
    interfaz::{
        aparato::{self, Mudo, Pagina, Vista},
        bienvenida::{self, Ensayo, Saludo},
        isla::{EstadoIsla, Isla, sombra},
        raster::Raster,
        tema, vuelo,
    },
    orden::{Modelo, Orden},
};
use egui::{Color32, Context, Pos2, RawInput, Rect, Ui, vec2};
use gorrion_nucleo::{
    contrato::*,
    idioma::{InterfaceLanguage, t},
};
use std::{path::Path, sync::Arc, time::{Duration, Instant}};
use uuid::Uuid;

pub struct Estudio {
    ctx: Context,
    raster: Raster,
    ahora: f64,
    escala: f32,
}

impl Estudio {
    pub fn nuevo(escala: f32) -> Self {
        let ctx = Context::default();
        tema::vestir(&ctx);
        Self { ctx, raster: Raster::default(), ahora: 0.0, escala }
    }

    pub fn cuadro(&mut self, w: f32, h: f32, fondo: Color32, paso: f64, pintar: &mut dyn FnMut(&mut Ui)) {
        self.ahora += paso;
        let mut entrada = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
            time: Some(self.ahora),
            focused: true,
            ..Default::default()
        };
        if let Some(v) = entrada.viewports.get_mut(&egui::ViewportId::ROOT) {
            v.native_pixels_per_point = Some(self.escala);
        }
        let mut s = self.ctx.run_ui(entrada, |ui| pintar(ui));
        let figuras = self.ctx.tessellate(s.shapes, s.pixels_per_point);
        let tam = ((w * self.escala).round() as i32, (h * self.escala).round() as i32);
        self.raster.pintar(&figuras, &s.textures_delta, s.pixels_per_point, tam, fondo);
        s.textures_delta.clear();
    }

    fn guardar(&self, archivo: &Path) {
        let (w, h) = (self.raster.ancho as u32, self.raster.alto as u32);
        let i = image::RgbaImage::from_fn(w, h, |x, y| {
            let p = self.raster.puntos[(y * w + x) as usize];
            let a = p >> 24;
            let c = |n: u32| if a == 0 { 0 } else { (((p >> n) & 255) * 255 / a).min(255) as u8 };
            image::Rgba([c(16), c(8), c(0), a as u8])
        });
        if let Err(e) = i.save(archivo) {
            eprintln!("{}: {e}", archivo.display());
        }
    }
}

pub fn hacer(dir: &Path, idioma: InterfaceLanguage, vuelo_: bool, saludo: bool) {
    let _ = std::fs::create_dir_all(dir);
    let m = Demo::nueva(idioma);
    let mut v = Vista::nueva(Arc::new(Mudo));
    let mut s = Estudio::nuevo(2.0);
    if vuelo_ {
        v.vuelo = Some(0.0);
        for i in 0..80 {
            v.ensayo = Some(Ensayo { instante: 0.0, salida: None, nombre: String::new(), vuelo: Some(f64::from(i) / 30.0) });
            s.cuadro(1060.0, 700.0, Color32::BLACK, 1.0 / 30.0, &mut |ui| aparato::pintar(ui, &m, &mut v));
            s.guardar(&dir.join(format!("vuelo-{i:02}.png")));
        }
        return;
    }
    if saludo {
        presentar(dir, &m, &mut v, &mut s);
        return;
    }
    let mut foto = |v: &mut Vista, nombre: &str, w: f32, h: f32| {
        for _ in 0..4 {
            s.cuadro(w, h, Color32::BLACK, 0.3, &mut |ui| aparato::pintar(ui, &m, v));
        }
        s.guardar(&dir.join(format!("{nombre}.png")));
    };
    let ids: Vec<Uuid> = m.estado().history.iter().map(|h| h.id).collect();
    for p in Pagina::TODAS {
        v.pagina = p;
        v.entrada = (p == Pagina::Historial).then_some(ids[1]);
        foto(&mut v, p.clave(), 1060.0, 700.0);
    }
    for p in [Pagina::Ajustes, Pagina::Modelos] {
        v.pagina = p;
        foto(&mut v, &format!("{}-entero", p.clave()), 1060.0, 920.0);
    }
    v.pagina = Pagina::Apariencia;
    foto(&mut v, "apariencia-minimo", 940.0, 640.0);
    m.cambiar(|e| e.settings.dark_bird = true);
    foto(&mut v, "apariencia-negro", 940.0, 640.0);
    m.cambiar(|e| e.settings.dark_bird = false);
    for a in tema::Acento::TODOS {
        m.cambiar(|e| {
            e.settings.accent = a.clave().into();
            e.settings.hud_style = "circulo".into();
        });
        foto(&mut v, &format!("apariencia-{}", a.clave()), 940.0, 640.0);
    }
    m.cambiar(|e| {
        e.settings.accent = "naranja".into();
        e.settings.hud_style = "consola".into();
    });
    v.pagina = Pagina::Modelos;
    foto(&mut v, "modelos-minimo", 940.0, 640.0);
    v.pagina = Pagina::Ajustes;
    foto(&mut v, "ajustes-probando", 940.0, 640.0);
    m.ordenar(Orden::ProbarMicrofono);
    foto(&mut v, "ajustes-probando", 940.0, 640.0);
    m.ordenar(Orden::ProbarMicrofono);
    v.pagina = Pagina::Historial;
    v.entrada = None;
    v.borrando = Some((ids[0], f64::MAX));
    foto(&mut v, "historial-deshacer", 940.0, 640.0);
    v.borrando = None;
    m.cambiar(|e| {
        e.playing = Some(ids[1]);
        e.playback = 0.4;
    });
    foto(&mut v, "historial-sonando", 940.0, 640.0);
    m.cambiar(|e| e.playing = None);
    v.pagina = Pagina::Atajos;
    m.cambiar(|e| {
        e.capabilities = Capabilities { desktop: "GNOME".into(), cancel_key: false, selection: false, shortcuts_by_desktop: true, ..Default::default() };
        e.shortcut_labels = BTreeMapDe::from([(ShortcutAction::Toggle, "Ctrl+Space".into()), (ShortcutAction::Hold, "Ctrl+Space".into())]);
    });
    foto(&mut v, "atajos-escritorio", 940.0, 640.0);
    m.cambiar(|e| {
        e.capabilities = Capabilities::default();
        e.shortcut_labels.clear();
        e.shortcut_problems = BTreeMapDe::from([
            (ShortcutAction::Toggle, ShortcutProblem::UsedBySystem),
            (ShortcutAction::PasteLast, ShortcutProblem::UsedByOtherApp),
        ]);
        e.shortcuts.remove(&ShortcutAction::Cancel);
    });
    v.f.capturando = Some(ShortcutAction::Hold);
    foto(&mut v, "atajos-avisos", 940.0, 640.0);
    v.f.capturando = None;
    m.ordenar(Orden::EmpezarOParar);
    v.pagina = Pagina::Actividad;
    foto(&mut v, "actividad-grabando", 940.0, 640.0);
    m.hora(0.7);
    foto(&mut v, "actividad-grabando-2", 940.0, 640.0);
    islas(dir, &m);
}

type BTreeMapDe<K, V> = std::collections::BTreeMap<K, V>;

fn presentar(dir: &Path, m: &Demo, v: &mut Vista, s: &mut Estudio) {
    let (nombre, tecleo, entra) = ("Ana", 5.3, 7.0);
    v.saludo = Some(Saludo { inicio: Some(0.0), ..Default::default() });
    let total = ((entra + bienvenida::VUELO + vuelo::DURACION + 0.8) * 30.0) as usize;
    for i in 0..total {
        let ahora = i as f64 / 30.0;
        let x = (ahora >= entra).then(|| ahora - entra);
        if let Some(x) = x {
            m.cambiar(|e| e.settings.user_name = nombre.into());
            v.vuelo = (x - bienvenida::VUELO < vuelo::DURACION && x >= bienvenida::VUELO).then_some(0.0);
            v.saludo = (x <= bienvenida::FIN).then(|| Saludo { inicio: Some(0.0), salida: Some(entra), ..Default::default() });
        }
        let letras = ((ahora - tecleo) / 0.16).max(0.0) as usize;
        v.ensayo = Some(Ensayo {
            instante: ahora,
            salida: x,
            nombre: nombre.chars().take(letras).collect(),
            vuelo: x.map(|x| x - bienvenida::VUELO),
        });
        s.cuadro(1060.0, 700.0, Color32::BLACK, 1.0 / 30.0, &mut |ui| aparato::pintar(ui, m, v));
        s.guardar(&dir.join(format!("b-{i:03}.png")));
    }
}

fn islas(dir: &Path, m: &Demo) {
    let mut s = Estudio::nuevo(2.0);
    let mut foto = |i: &EstadoIsla, nombre: &str, con_fondo: bool| {
        for _ in 0..3 {
            s.cuadro(340.0, if con_fondo { 72.0 } else { 66.0 }, Color32::TRANSPARENT, 0.3, &mut |ui| {
                let e = m.estado();
                tema::poner_acento(&e.settings.accent);
                let r = ui.max_rect();
                if con_fondo {
                    let mut malla = egui::Mesh::default();
                    for (x, c) in [(r.left(), Color32::WHITE), (r.center().x, Color32::from_rgb(77, 115, 153)), (r.right(), Color32::BLACK)] {
                        malla.colored_vertex(egui::pos2(x, r.top()), c);
                        malla.colored_vertex(egui::pos2(x, r.bottom()), c);
                    }
                    for n in [0, 2] {
                        malla.add_triangle(n, n + 1, n + 2);
                        malla.add_triangle(n + 1, n + 2, n + 3);
                    }
                    ui.painter().add(malla);
                }
                let isla = Isla::componer(ui, &e, i);
                let sitio = egui::pos2(r.center().x - isla.tam.x / 2.0, r.center().y - isla.tam.y / 2.0);
                if e.settings.hud_style != "gorrion" && e.settings.hud_style != "onda" {
                    sombra(ui.painter(), Rect::from_min_size(sitio, isla.tam));
                }
                isla.pintar(ui, tema::redondo(sitio, 2.0), &|n| m.niveles(n), Some(egui::Id::unique("isla")));
            });
        }
        s.guardar(&dir.join(format!("{nombre}.png")));
    };
    let mut i = EstadoIsla::default();
    let fase = |p: DictationPhase| m.cambiar(|e| e.phase = p);
    let graba = |hace: u64| DictationPhase::Recording { since: Instant::now() - Duration::from_secs(hace), mode: RecordingMode::Toggle };
    let trabaja = |engine| DictationPhase::Transcribing { since: Instant::now(), engine };
    for n in 1..=3 {
        m.hora(f64::from(n) * 0.45);
        foto(&i, &format!("hud-grabando-{n}"), false);
    }
    i.sin_senal = true;
    foto(&i, "hud-sin-senal", false);
    fase(DictationPhase::Starting);
    foto(&i, "hud-abriendo-sin-senal", false);
    i.sin_senal = false;
    fase(trabaja(EngineID::GroqTurbo));
    foto(&i, "hud-transcribiendo", false);
    m.cambiar(|e| e.rescue = Some(RescueReason::Failed));
    foto(&i, "hud-rescate", false);
    fase(trabaja(EngineID::WhisperTurbo));
    m.cambiar(|e| e.rescue = Some(RescueReason::Limit));
    foto(&i, "hud-limite", false);
    m.cambiar(|e| e.rescue = None);
    fase(DictationPhase::Idle);
    let id = Uuid::from_u128(1);
    let entregado = |pasted: bool, fallback, incomplete| Notice::Delivered {
        words: 128,
        pasted,
        reason: (!pasted).then_some(Unpasted::Other),
        fallback,
        incomplete,
    };
    let g = Some(EngineID::GroqTurbo);
    let sin_red = t("Sin conexión con Groq", "Can't reach Groq").to_string();
    let avisos = [
        ("listo", entregado(true, None, false)),
        ("copiado", entregado(false, None, false)),
        ("dudoso", entregado(true, None, true)),
        ("dudoso-api", entregado(true, g, true)),
        ("copiado-api", entregado(false, g, false)),
        ("otro-motor", entregado(true, g, false)),
        ("cancelado", Notice::Cancelled(id)),
        ("fallo", Notice::Failed { entry: Some(id), message: sin_red, api: None }),
        ("fallo-api", Notice::Failed { entry: Some(id), message: String::new(), api: g }),
        ("diccionario", Notice::AddedToDictionary("Kubernetes".into())),
        ("administrador", Notice::Delivered { words: 12, pasted: false, reason: Some(Unpasted::Elevated), fallback: None, incomplete: false }),
    ];
    for (n, a) in &avisos {
        i.aviso = Some(a.clone());
        foto(&i, &format!("hud-{n}"), false);
    }
    i.atrasado = true;
    i.aviso = Some(avisos[1].1.clone());
    foto(&i, "hud-atrasado", false);
    for estilo in ["minima", "larga", "circulo", "gorrion", "onda"] {
        m.cambiar(|e| e.settings.hud_style = estilo.into());
        i = EstadoIsla::default();
        fase(graba(12));
        foto(&i, &format!("isla-{estilo}-1-graba"), true);
        i.encima = true;
        foto(&i, &format!("isla-{estilo}-2-encima"), true);
        i.encima = false;
        fase(trabaja(EngineID::GroqTurbo));
        foto(&i, &format!("isla-{estilo}-3-transcribe"), true);
        fase(DictationPhase::Idle);
        i.aviso = Some(avisos[0].1.clone());
        foto(&i, &format!("isla-{estilo}-4-listo"), true);
        i.aviso = Some(avisos[8].1.clone());
        foto(&i, &format!("isla-{estilo}-5-fallo"), true);
    }
    i = EstadoIsla::default();
    m.cambiar(|e| {
        e.settings.hud_style = "gorrion".into();
        e.settings.dark_bird = true;
    });
    fase(graba(0));
    foto(&i, "isla-gorrion-negro", true);
    i.encima = true;
    foto(&i, "isla-gorrion-negro-encima", true);
    i.encima = false;
    m.cambiar(|e| e.settings.dark_bird = false);
    i.sin_senal = true;
    fase(graba(0));
    foto(&i, "isla-texto-sin-senal", true);
    i.sin_senal = false;
    fase(trabaja(EngineID::GroqTurbo));
    m.cambiar(|e| e.rescue = Some(RescueReason::Failed));
    foto(&i, "isla-texto-rescate", true);
    m.cambiar(|e| e.rescue = None);
    fase(DictationPhase::Idle);
    for n in [4, 6] {
        i.aviso = Some(avisos[n].1.clone());
        foto(&i, &format!("isla-texto-{}", avisos[n].0), true);
    }
}
