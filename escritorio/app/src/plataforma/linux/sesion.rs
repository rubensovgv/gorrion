use super::portal::APP;
use gorrion_nucleo::{
    contrato::APIProvider,
    fallo::{Fallo, Res, informe},
    idioma::t,
    plataforma::Llavero,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Mutex, mpsc::channel},
    thread,
    time::Duration,
};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{ObjectPath, OwnedFd, OwnedObjectPath, OwnedValue, Value},
};

const SECRETOS: &str = "org.freedesktop.secrets";

fn cerrado<E: std::fmt::Display>(e: E) -> Fallo {
    informe("llavero", &e);
    Fallo::di(t("No se pudo guardar la clave", "Could not save the key"))
}

/// SEGURIDAD: las claves solo viven en Secret Service (GNOME Keyring, KWallet o KeePassXC).
pub struct Secretos;

fn atributos(p: APIProvider) -> HashMap<&'static str, &'static str> {
    HashMap::from([("xdg:schema", APP), ("provider", p.name())])
}

type Secreto = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

struct Boveda {
    con: Connection,
    sesion: OwnedObjectPath,
}

impl Boveda {
    fn abrir() -> zbus::Result<Self> {
        let con = Connection::session()?;
        let s = Proxy::new(&con, SECRETOS, "/org/freedesktop/secrets", "org.freedesktop.Secret.Service")?;
        let (_, sesion): (OwnedValue, OwnedObjectPath) =
            s.call("OpenSession", &("plain", Value::from("")))?;
        Ok(Self { con, sesion })
    }

    fn servicio(&self) -> zbus::Result<Proxy<'_>> {
        Proxy::new(&self.con, SECRETOS, "/org/freedesktop/secrets", "org.freedesktop.Secret.Service")
    }

    fn abrir_cerrojo(&self, ruta: &ObjectPath) -> zbus::Result<bool> {
        let (listos, aviso): (Vec<OwnedObjectPath>, OwnedObjectPath) =
            self.servicio()?.call("Unlock", &(vec![ruta],))?;
        if !listos.is_empty() {
            return Ok(true);
        }
        self.preguntar(&aviso)
    }

    fn preguntar(&self, aviso: &OwnedObjectPath) -> zbus::Result<bool> {
        if aviso.as_str() == "/" {
            return Ok(true);
        }
        let p = Proxy::new(&self.con, SECRETOS, aviso.as_ref(), "org.freedesktop.Secret.Prompt")?;
        let mut fin = p.receive_signal("Completed")?;
        p.call::<_, _, ()>("Prompt", &("",))?;
        let (tx, rx) = channel();
        thread::spawn(move || {
            let _ = tx.send(fin.next().and_then(|m| m.body().deserialize::<(bool, OwnedValue)>().ok().map(|r| r.0)));
        });
        let negado = rx.recv_timeout(Duration::from_secs(120));
        if negado.is_err() {
            let _: zbus::Result<()> = p.call("Dismiss", &());
        }
        Ok(negado == Ok(Some(false)))
    }

    fn buscar(&self, p: APIProvider) -> zbus::Result<Option<OwnedObjectPath>> {
        let (abiertos, cerrados): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) =
            self.servicio()?.call("SearchItems", &(atributos(p),))?;
        if let Some(r) = abiertos.into_iter().next() {
            return Ok(Some(r));
        }
        match cerrados.into_iter().next() {
            Some(r) if self.abrir_cerrojo(&r)? => Ok(Some(r)),
            _ => Ok(None),
        }
    }

    fn hay(&self, p: APIProvider) -> zbus::Result<bool> {
        let (abiertos, cerrados): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) =
            self.servicio()?.call("SearchItems", &(atributos(p),))?;
        Ok(!abiertos.is_empty() || !cerrados.is_empty())
    }

    fn leer(&self, p: APIProvider) -> zbus::Result<Option<String>> {
        let Some(ruta) = self.buscar(p)? else { return Ok(None) };
        let item = Proxy::new(&self.con, SECRETOS, ruta, "org.freedesktop.Secret.Item")?;
        let s: Secreto = item.call("GetSecret", &(&self.sesion,))?;
        Ok(String::from_utf8(s.2).ok().filter(|s| !s.is_empty()))
    }

    fn guardar(&self, p: APIProvider, clave: &str) -> zbus::Result<bool> {
        let mut coleccion: OwnedObjectPath = self.servicio()?.call("ReadAlias", &("default",))?;
        if coleccion.as_str() == "/" {
            let props = HashMap::from([("org.freedesktop.Secret.Collection.Label", Value::from("Login"))]);
            let (nueva, aviso): (OwnedObjectPath, OwnedObjectPath) =
                self.servicio()?.call("CreateCollection", &(props, "default"))?;
            if !self.preguntar(&aviso)? {
                return Ok(false);
            }
            coleccion = if nueva.as_str() == "/" {
                self.servicio()?.call("ReadAlias", &("default",))?
            } else {
                nueva
            };
        }
        if !self.abrir_cerrojo(&coleccion)? {
            return Ok(false);
        }
        let c = Proxy::new(&self.con, SECRETOS, coleccion, "org.freedesktop.Secret.Collection")?;
        let props = HashMap::from([
            ("org.freedesktop.Secret.Item.Label", Value::from(format!("Gorrión · {}", p.name()))),
            ("org.freedesktop.Secret.Item.Attributes", Value::from(atributos(p))),
        ]);
        let secreto = (&self.sesion, Vec::<u8>::new(), clave.as_bytes(), "text/plain");
        let (_, aviso): (OwnedObjectPath, OwnedObjectPath) = c.call("CreateItem", &(props, secreto, true))?;
        self.preguntar(&aviso)
    }

    fn borrar(&self, p: APIProvider) -> zbus::Result<()> {
        if let Some(ruta) = self.buscar(p)? {
            let item = Proxy::new(&self.con, SECRETOS, ruta, "org.freedesktop.Secret.Item")?;
            let aviso: OwnedObjectPath = item.call("Delete", &())?;
            self.preguntar(&aviso)?;
        }
        Ok(())
    }
}

impl Drop for Boveda {
    fn drop(&mut self) {
        if let Ok(p) = Proxy::new(&self.con, SECRETOS, self.sesion.as_ref(), "org.freedesktop.Secret.Session") {
            let _: zbus::Result<()> = p.call("Close", &());
        }
    }
}

impl Llavero for Secretos {
    fn hay(&self, p: APIProvider) -> bool {
        Boveda::abrir().and_then(|b| b.hay(p)).unwrap_or(false)
    }

    fn leer(&self, p: APIProvider) -> Option<String> {
        Boveda::abrir()
            .and_then(|b| b.leer(p))
            .map_err(|e| informe("llavero", &e))
            .ok()
            .flatten()
    }

    fn guardar(&self, p: APIProvider, clave: Option<&str>) -> Res<()> {
        let b = Boveda::abrir().map_err(cerrado)?;
        match clave {
            Some(k) => match b.guardar(p, k).map_err(cerrado)? {
                true => Ok(()),
                false => Err(cerrado("cancelado")),
            },
            None => b.borrar(p).map_err(cerrado),
        }
    }
}

#[derive(Default)]
pub struct Vela(Mutex<Option<OwnedFd>>);

impl Vela {
    pub fn poner(&self, activo: bool) {
        let mut d = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if activo == d.is_some() {
            return;
        }
        *d = activo
            .then(|| {
                let con = Connection::system().ok()?;
                let p = Proxy::new(
                    &con,
                    "org.freedesktop.login1",
                    "/org/freedesktop/login1",
                    "org.freedesktop.login1.Manager",
                )
                .ok()?;
                p.call("Inhibit", &("sleep:idle", "Gorrión", t("Dictando", "Dictating"), "block")).ok()
            })
            .flatten();
    }
}

fn entrada() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("autostart").join(format!("{APP}.desktop")))
}

pub fn ejecutable() -> PathBuf {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .unwrap_or_else(|| "gorrion".into())
}

pub fn arrancar_solo(activo: bool) -> Res<()> {
    let ruta = entrada().ok_or_else(Fallo::general)?;
    if !activo {
        return match std::fs::remove_file(&ruta) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        };
    }
    if let Some(c) = ruta.parent() {
        std::fs::create_dir_all(c)?;
    }
    let programa = ejecutable().to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%");
    std::fs::write(
        ruta,
        format!(
            "[Desktop Entry]\nType=Application\nName=Gorrión\nExec=\"{programa}\" --oculta\nIcon={APP}\nX-GNOME-Autostart-enabled=true\n"
        ),
    )?;
    Ok(())
}

pub fn memoria() -> u64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| {
            let leer = |clave: &str| {
                s.lines()
                    .find(|l| l.starts_with(clave))?
                    .split_whitespace()
                    .nth(1)?
                    .parse::<u64>()
                    .ok()
            };
            leer("MemAvailable:").or_else(|| leer("MemTotal:"))
        })
        .map_or(8 << 30, |k| k * 1024)
}
