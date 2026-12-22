use zbus::{blocking::Connection, zvariant::OwnedValue};

pub fn idioma() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|v| std::env::var(v).ok()).find(|v| !v.is_empty())
}

fn ajuste(c: &Connection, grupo: &str, clave: &str) -> Option<OwnedValue> {
    c.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.Settings"),
        "ReadOne",
        &(grupo, clave),
    )
    .ok()?
    .body()
    .deserialize()
    .ok()
}

pub fn movimiento_reducido() -> bool {
    let Ok(c) = zbus::blocking::connection::Builder::session()
        .map(|b| b.method_timeout(std::time::Duration::from_secs(2)))
        .and_then(|b| b.build())
    else {
        return false;
    };
    let numero = |v: OwnedValue| u32::try_from(v).ok();
    if ajuste(&c, "org.freedesktop.appearance", "reduced-motion").and_then(numero) == Some(1) {
        return true;
    }
    let animar = ajuste(&c, "org.gnome.desktop.interface", "enable-animations").and_then(|v| bool::try_from(v).ok());
    let factor = ajuste(&c, "org.kde.kdeglobals.KDE", "AnimationDurationFactor").and_then(|v| String::try_from(v).ok());
    animar == Some(false) || factor.and_then(|f| f.parse::<f64>().ok()) == Some(0.0)
}

pub fn aviso_grave(texto: &str) {
    eprintln!("{texto}");
    let _ = std::process::Command::new("notify-send").args(["-u", "critical", "-i", "app.gorrion.Gorrion", "Gorrión", texto]).status();
}

pub fn consola() {}

pub fn soltar_memoria() {
    #[cfg(target_env = "gnu")]
    unsafe {
        libc::malloc_trim(0);
    }
}

/// ARQUITECTURA: se bloquean antes de crear ningún hilo; así solo las recibe el que espera aquí y la app cierra en orden.
pub fn al_terminar(f: impl FnOnce() + Send + 'static) {
    unsafe {
        let mut s: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut s);
        for n in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&mut s, n);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &s, std::ptr::null_mut());
        let _ = std::thread::Builder::new().name("fin".into()).spawn(move || {
            let mut n = 0;
            libc::sigwait(&s, &mut n);
            f();
        });
    }
}

const FICHA: &str = "applications/app.gorrion.Gorrion.desktop";
const SIMBOLICO: &str = "icons/hicolor/symbolic/apps/app.gorrion.Gorrion-symbolic.svg";

pub fn hay_simbolico() -> bool {
    let sistema = std::env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::env::split_paths(&sistema).chain(dirs::data_dir()).any(|d| d.join(SIMBOLICO).exists())
}

/// ARQUITECTURA: GNOME solo da atajos a apps con ficha en el menú. La AppImage no instala nada, así que la pone ella y la rehace si se mueve.
pub fn presentarse() {
    let (Some(imagen), Some(datos)) = (std::env::var_os("APPIMAGE"), dirs::data_dir()) else { return };
    if ["/usr/share", "/usr/local/share"].iter().any(|d| std::path::Path::new(d).join(FICHA).exists()) {
        let _ = std::fs::remove_file(datos.join(FICHA));
        return;
    }
    let imagen = imagen.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%");
    let ficha = include_str!("../../../../empaquetado/app.gorrion.Gorrion.desktop")
        .replace("Exec=gorrion", &format!("Exec=\"{imagen}\""));
    let icono: &[u8] = include_bytes!("../../../../empaquetado/iconos/256.png");
    let simbolico: &[u8] = include_bytes!("../../../../empaquetado/iconos/simbolico.svg");
    for (ruta, que) in [
        (FICHA, ficha.as_bytes()),
        ("icons/hicolor/256x256/apps/app.gorrion.Gorrion.png", icono),
        (SIMBOLICO, simbolico),
    ] {
        let ruta = datos.join(ruta);
        if std::fs::read(&ruta).is_ok_and(|x| x == que) {
            continue;
        }
        if let Some(c) = ruta.parent() {
            let _ = std::fs::create_dir_all(c);
        }
        let _ = std::fs::write(ruta, que);
    }
}
