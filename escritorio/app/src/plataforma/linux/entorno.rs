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
