use std::{fs::File, path::Path};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aviso {
    Abrir(Option<String>),
    Alternar,
    Salir,
}

/// ARQUITECTURA: el cerrojo protege los datos, así que va con su carpeta. Quien no lo consigue avisa a la que ya está abierta y termina.
pub struct Unica {
    _cerrojo: File,
}

pub fn conseguir(raiz: &Path) -> std::io::Result<Option<Unica>> {
    std::fs::create_dir_all(raiz)?;
    let f = File::options().create(true).truncate(false).write(true).open(raiz.join("gorrion.lock"))?;
    match f.try_lock() {
        Ok(()) => Ok(Some(Unica { _cerrojo: f })),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// CRÍTICO: el instalador no toca los archivos hasta que la app abierta ha guardado el audio y ha terminado.
pub fn salir(raiz: &Path) -> bool {
    for i in 0..150 {
        match conseguir(raiz) {
            Ok(Some(_)) => return true,
            Ok(None) if i % 25 == 0 => drop(avisar(raiz, &Aviso::Salir)),
            Ok(None) => {}
            Err(_) => return false,
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

fn clave(raiz: &Path) -> String {
    let ruta = std::fs::canonicalize(raiz).unwrap_or_else(|_| raiz.into());
    let h = ruta.to_string_lossy().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3));
    format!("gorrion-{h:016x}")
}

#[cfg(unix)]
mod sistema {
    use super::{Aviso, clave};
    use std::{
        io::{Read, Write},
        os::unix::net::{UnixListener, UnixStream},
        path::{Path, PathBuf},
        time::Duration,
    };

    fn ruta(raiz: &Path) -> PathBuf {
        match std::env::var_os("XDG_RUNTIME_DIR") {
            Some(d) if !d.is_empty() => PathBuf::from(d).join(format!("{}.sock", clave(raiz))),
            _ => raiz.join("gorrion.sock"),
        }
    }

    pub fn avisar(raiz: &Path, a: &Aviso) -> bool {
        let texto = match a {
            Aviso::Abrir(ficha) => format!("abrir {}", ficha.as_deref().unwrap_or("")),
            Aviso::Alternar => "alternar".into(),
            Aviso::Salir => "salir".into(),
        };
        UnixStream::connect(ruta(raiz)).and_then(|mut s| s.write_all(texto.as_bytes())).is_ok()
    }

    pub fn escuchar(raiz: &Path, f: impl Fn(Aviso) + Send + 'static) {
        let ruta = ruta(raiz);
        let _ = std::fs::remove_file(&ruta);
        let Ok(oye) = UnixListener::bind(&ruta) else { return };
        let _ = std::fs::set_permissions(&ruta, std::os::unix::fs::PermissionsExt::from_mode(0o600));
        let _ = std::thread::Builder::new().name("unica".into()).spawn(move || {
            for s in oye.incoming().flatten() {
                let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
                let mut texto = String::new();
                if s.take(4096).read_to_string(&mut texto).is_err() {
                    continue;
                }
                match texto.split_once(' ') {
                    Some(("abrir", ficha)) => f(Aviso::Abrir(Some(ficha.to_string()).filter(|s| !s.is_empty()))),
                    None if texto == "alternar" => f(Aviso::Alternar),
                    None if texto == "salir" => f(Aviso::Salir),
                    _ => {}
                }
            }
        });
    }
}

#[cfg(windows)]
mod sistema {
    use super::{Aviso, clave};
    use std::path::Path;
    use windows::{
        Win32::{
            Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
            System::Threading::{CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects},
            UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow},
        },
        core::HSTRING,
    };

    fn nombre(raiz: &Path, que: &str) -> HSTRING {
        HSTRING::from(format!("Local\\{}-{que}", clave(raiz)))
    }

    fn suceso(raiz: &Path, que: &str) -> Option<HANDLE> {
        unsafe { CreateEventW(None, false, false, &nombre(raiz, que)).ok() }
    }

    pub fn avisar(raiz: &Path, a: &Aviso) -> bool {
        let que = match a {
            Aviso::Abrir(_) => "abrir",
            Aviso::Alternar => "alternar",
            Aviso::Salir => "salir",
        };
        unsafe {
            let Ok(s) = OpenEventW(EVENT_MODIFY_STATE, false, &nombre(raiz, que)) else { return false };
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let hecho = SetEvent(s).is_ok();
            let _ = CloseHandle(s);
            hecho
        }
    }

    pub fn escuchar(raiz: &Path, f: impl Fn(Aviso) + Send + 'static) {
        let (Some(a), Some(b), Some(c)) = (suceso(raiz, "abrir"), suceso(raiz, "alternar"), suceso(raiz, "salir")) else { return };
        let todos = [a, b, c].map(|h| h.0 as isize);
        let _ = std::thread::Builder::new().name("unica".into()).spawn(move || {
            let todos = todos.map(|h| HANDLE(h as *mut _));
            loop {
                match unsafe { WaitForMultipleObjects(&todos, false, INFINITE) }.0.wrapping_sub(WAIT_OBJECT_0.0) {
                    0 => f(Aviso::Abrir(None)),
                    1 => f(Aviso::Alternar),
                    2 => f(Aviso::Salir),
                    _ => return,
                }
            }
        });
    }
}

pub use sistema::{avisar, escuchar};

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_segunda_avisa_a_la_primera() {
        let raiz = std::env::temp_dir().join(format!("gorrion-unica-{}", std::process::id()));
        let primera = conseguir(&raiz).unwrap();
        assert!(primera.is_some());
        assert!(conseguir(&raiz).unwrap().is_none());
        let (tx, rx) = std::sync::mpsc::channel();
        escuchar(&raiz, move |a| tx.send(a).unwrap());
        assert!(avisar(&raiz, &Aviso::Alternar));
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap(), Aviso::Alternar);
        drop(primera);
        assert!(conseguir(&raiz).unwrap().is_some());
    }
}
