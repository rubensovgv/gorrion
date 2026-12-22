use crate::{
    interfaz::{
        aparato::{Momento, Vista, animar, desplazar},
        bienvenida, formato,
        isla::onda,
        piezas::*,
        tema::*,
    },
    orden::{Modelo, Orden},
};
use egui::{Align2, Id, Rect, Ui, pos2, vec2};
use gorrion_nucleo::{
    contrato::{AppSettings, BackgroundAudio, DictationPhase, Estado, PermissionState},
    idioma::{InterfaceLanguage, t},
};

pub const TIMBRES: [&str; 8] = ["gorrion", "grave", "trino", "gota", "madera", "campana", "suave", "consola"];

pub fn timbre(guardado: &str) -> &'static str {
    TIMBRES.into_iter().find(|x| *x == guardado).unwrap_or(TIMBRES[0])
}

fn nombre_de_timbre(clave: &str) -> &'static str {
    match clave {
        "grave" => t("Gorrión grave", "Low sparrow"),
        "trino" => t("Trino", "Trill"),
        "gota" => t("Gota", "Drop"),
        "madera" => t("Madera", "Wood"),
        "campana" => t("Campana", "Bell"),
        "suave" => t("Suave", "Soft"),
        "consola" => t("Consola", "Console"),
        _ => t("Gorrión", "Sparrow"),
    }
}

fn elegir<V: PartialEq + Clone + Send + 'static>(
    ui: &mut Ui, m: &dyn Modelo, titulo: &'static str, opciones: &[(V, String)], valor: &V, poner: fn(&mut AppSettings, V),
) {
    let r = fila(ui, titulo, None);
    if let Some(x) = Derecha::de(r, 0.0).selector(ui, Id::unique(("ajuste", titulo)), titulo, opciones, valor, None, true) {
        m.ordenar(Orden::Ajustar(Box::new(move |a| poner(a, x))));
    }
}

fn alternar(ui: &mut Ui, m: &dyn Modelo, titulo: &'static str, valor: bool, poner: fn(&mut AppSettings, bool)) {
    let r = fila(ui, titulo, None);
    if Derecha::de(r, 0.0).interruptor(ui, Id::unique(("ajuste", titulo)), valor, titulo) {
        m.ordenar(Orden::Ajustar(Box::new(move |a| poner(a, !valor))));
    }
}

pub fn pintar(ui: &mut Ui, zona: Rect, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    let s = &e.settings;
    if let Some(cuando) = v.f.prueba_fin {
        let falta = cuando - ui.input(|i| i.time);
        if falta <= 0.0 {
            v.f.prueba_fin = None;
            if e.phase == DictationPhase::Idle {
                v.sonidos.timbre(Momento::Fin, s, 1.0);
            }
        } else {
            ui.ctx().request_repaint_after_secs(falta as f32);
        }
    }
    desplazar(ui, zona, "ajustes", 0, |ui| {
        grupo(ui, t("Voz", "Voice"));
        let mut micros = vec![(None, t("El del sistema", "System default").to_string())];
        micros.extend(e.microphones.iter().map(|x| (Some(x.id.clone()), x.name.clone())));
        elegir(ui, m, t("Micrófono", "Microphone"), &micros, &s.microphone_id, |a, x| a.microphone_id = x);

        let r = fila(ui, t("Probar el micrófono", "Test microphone"), None);
        let mut d = Derecha::de(r, 16.0);
        let texto = if e.testing_microphone { t("Parar", "Stop") } else { t("Probar", "Test") };
        if d.boton(ui, Id::unique("probar"), Boton::texto(texto)).clicked() {
            m.ordenar(Orden::ProbarMicrofono);
        }
        if e.testing_microphone {
            let sitio = d.hueco(220.0);
            onda(ui.painter(), Rect::from_min_size(pos2(sitio.x, sitio.y - 14.0), vec2(220.0, 28.0)), &|n| m.niveles(n), 1.0);
            animar(ui, 24.0);
        }

        let idiomas = [
            (Some("es"), t("Español", "Spanish")),
            (Some("en"), t("Inglés", "English")),
            (Some("it"), t("Italiano", "Italian")),
            (Some("pt"), t("Portugués", "Portuguese")),
            (Some("fr"), t("Francés", "French")),
            (Some("de"), t("Alemán", "German")),
            (None, t("Detectar solo", "Detect automatically")),
        ]
        .map(|(k, x)| (k.map(String::from), x.to_string()));
        elegir(ui, m, t("Idioma en que dictas", "Dictation language"), &idiomas, &s.language, |a, x| a.language = x);
        let fondo = [
            (BackgroundAudio::Keep, t("Seguir igual", "Keep playing")),
            (BackgroundAudio::Lower, t("Bajar", "Lower")),
            (BackgroundAudio::Mute, t("Silenciar", "Mute")),
        ]
        .map(|(k, x)| (k, x.to_string()));
        let titulo = t("Música y vídeos al dictar", "Music and video while dictating");
        elegir(ui, m, titulo, &fondo, &s.background_audio, |a, x| a.background_audio = x);
        sonido(ui, m, e, v);

        ui.add_space(28.0);
        grupo(ui, t("Texto", "Text"));
        alternar(ui, m, t("Pegar al terminar", "Paste when done"), s.auto_paste, |a, x| a.auto_paste = x);
        alternar(ui, m, t("Quitar muletillas", "Remove filler words"), s.remove_fillers, |a, x| a.remove_fillers = x);
        alternar(ui, m, t("Añadir un espacio al final", "Add a trailing space"), s.trailing_space, |a, x| a.trailing_space = x);

        ui.add_space(28.0);
        grupo(ui, "App");
        let r = fila(ui, t("Tu nombre", "Your name"), None);
        let nombre = v.f.nombre.get_or_insert_with(|| s.user_name.clone());
        let campo = Rect::from_min_size(pos2(r.right() - 200.0, r.center().y - 16.0), vec2(200.0, 32.0));
        if Campo::nuevo(t("Tu nombre", "Your name")).poner(ui, Id::unique("nombre"), campo, nombre).0.changed() {
            bienvenida::acotar(nombre);
            let n = bienvenida::limpio(nombre);
            m.ordenar(Orden::Ajustar(Box::new(move |a| a.user_name = n)));
        }
        let idiomas = [
            (InterfaceLanguage::System, t("El del sistema", "System default")),
            (InterfaceLanguage::Es, "Español"),
            (InterfaceLanguage::En, "English"),
        ]
        .map(|(k, x)| (k, x.to_string()));
        elegir(ui, m, t("Idioma de la app", "App language"), &idiomas, &s.interface_language, |a, x| a.interface_language = x);
        alternar(ui, m, t("Abrir al iniciar sesión", "Open at login"), s.launch_at_login, |a, x| a.launch_at_login = x);
        let topes = [10usize, 15, 20, 50, 100].map(|n| (n, n.to_string()));
        elegir(ui, m, t("Dictados que se guardan", "Dictations to keep"), &topes, &s.history_limit, |a, x| a.history_limit = x);
        permiso(ui, m, t("Permiso de micrófono", "Microphone access"), e.microphone_permission, || Orden::PedirMicrofono);
        let titulo = t("Permiso para pegar en otras apps", "Access to paste into other apps");
        if e.capabilities.paste {
            permiso(ui, m, titulo, e.paste_permission, || Orden::PedirPegado);
        } else {
            let r = fila(ui, titulo, None);
            let texto = t("Este escritorio no lo permite", "This desktop doesn’t allow it");
            Derecha::de(r, 0.0).texto(ui, texto, letra::normal(12.0), LUZ_MEDIA);
        }
        ui.add_space(28.0);
        let r = renglon(ui, 22.0);
        escribir(ui, r.min, Align2::LEFT_TOP, formato::CREDITOS, letra::normal(11.0), LUZ_MEDIA);
    });
}

fn sonido(ui: &mut Ui, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    let s = &e.settings;
    let titulo = t("Sonido al empezar y terminar", "Sound on start and finish");
    let r = fila(ui, titulo, None);
    let mut d = Derecha::de(r, 16.0);
    if d.interruptor(ui, Id::unique("sonidos"), s.sounds, titulo) {
        m.ordenar(Orden::Ajustar(Box::new(|a| a.sounds = !a.sounds)));
    }
    if !s.sounds {
        return;
    }
    let (nuevo, soltar) = d.volumen(ui, Id::unique("volumen"), s.sound_volume, t("Volumen del sonido", "Sound volume"));
    let mut a = s.clone();
    if let Some(x) = nuevo {
        a.sound_volume = x;
        m.ordenar(Orden::Ajustar(Box::new(move |a| a.sound_volume = x)));
    }
    if soltar {
        v.sonidos.timbre(Momento::Inicio, &a, 1.0);
    }
    let opciones = TIMBRES.map(|k| (k, nombre_de_timbre(k).to_string()));
    if let Some(k) = d.selector(ui, Id::unique("timbre"), t("Tipo de sonido", "Sound type"), &opciones, &timbre(&s.sound_name), None, true) {
        a.sound_name = k.into();
        m.ordenar(Orden::Ajustar(Box::new(move |a| a.sound_name = k.into())));
        v.sonidos.timbre(Momento::Inicio, &a, 1.0);
        v.f.prueba_fin = Some(ui.input(|i| i.time) + 0.7);
    }
}

fn permiso(ui: &mut Ui, m: &dyn Modelo, titulo: &str, p: PermissionState, orden: fn() -> Orden) {
    let r = fila(ui, titulo, None);
    let mut d = Derecha::de(r, 0.0);
    if p == PermissionState::Granted {
        d.texto(ui, t("Concedido", "Granted"), letra::normal(12.0), LUZ_MEDIA);
    } else if d.boton(ui, Id::unique(("permiso", titulo)), Boton::texto(t("Permitir", "Allow")).peso(Peso::Principal)).clicked() {
        m.ordenar(orden());
    }
}
