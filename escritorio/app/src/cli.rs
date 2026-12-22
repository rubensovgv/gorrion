use gorrion_nucleo::{
    almacen::Almacen,
    catalogo::Catalogo,
    contrato::{APIKeyState, APIProvider, DictionaryTerm, EngineID, ModelState},
    fallo::{Corte, Fallo, Res},
    idioma::{self, t},
    modelo::raiz_habitual,
    palabras,
    plataforma::Llavero,
    red::Internet,
    transcripcion::Motor,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

const ACCIONES: [&str; 6] =
    ["--import-key", "--import-groq-key", "--list-models", "--install-model", "--transcribe", "--import-handy"];
const MODOS: [&str; 10] = [
    "--salir",
    "--alternar",
    "--oculta",
    "--demo",
    "--capturas",
    "--ingles",
    "--vuelo",
    "--bienvenida",
    "--version",
    "--help",
];
const CON_VALOR: [&str; 3] = ["--data-dir", "--engine", "--language"];

pub struct Pedido(Vec<String>);

impl Pedido {
    pub fn nuevo(v: Vec<String>) -> Self {
        Self(v)
    }

    pub fn hay(&self, que: &str) -> bool {
        self.0.iter().any(|a| a == que)
    }

    pub fn valor(&self, que: &str) -> Option<&str> {
        let i = self.0.iter().position(|a| a == que)?;
        self.0.get(i + 1).map(String::as_str).filter(|v| !v.starts_with("--"))
    }

    pub fn raiz(&self) -> PathBuf {
        self.valor("--data-dir").map_or_else(raiz_habitual, PathBuf::from)
    }

    pub fn desconocida(&self) -> Option<&str> {
        let vale = |a: &str| ACCIONES.contains(&a) || MODOS.contains(&a) || CON_VALOR.contains(&a);
        self.0.iter().map(String::as_str).find(|a| a.starts_with("--") && !vale(a))
    }

    pub fn accion(&self) -> Option<&'static str> {
        ACCIONES.into_iter().find(|a| self.hay(a))
    }
}

pub fn ayuda() -> &'static str {
    t(
        "gorrion [--oculta] [--alternar] [--data-dir CARPETA]
  --alternar                         Empieza o termina un dictado en la app abierta
  --oculta                           Abre sin ventana
  --salir                            Cierra la app abierta
  --list-models
  --install-model MODELO
  --transcribe ARCHIVO.wav [--engine MODELO] [--language es|auto]
  --import-key PROVEEDOR ARCHIVO     Guarda la clave en el almacén seguro del sistema
  --import-handy",
        "gorrion [--oculta] [--alternar] [--data-dir FOLDER]
  --alternar                         Start or finish a dictation in the running app
  --oculta                           Open without a window
  --salir                            Quit the running app
  --list-models
  --install-model MODEL
  --transcribe FILE.wav [--engine MODEL] [--language en|auto]
  --import-key PROVIDER FILE         Save the key in the system's secure store
  --import-handy",
    )
}

pub fn hacer(p: &Pedido, accion: &str, llavero: Arc<dyn Llavero>) -> i32 {
    match correr(p, accion, llavero) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{}", e.mensaje());
            1
        }
    }
}

fn correr(p: &Pedido, accion: &str, llavero: Arc<dyn Llavero>) -> Res<()> {
    let raiz = p.raiz();
    let almacen = Almacen::abrir(&raiz)?;
    let mut settings = almacen.ajustes()?;
    idioma::usar(settings.interface_language);
    let mal = || Fallo::di(t("Argumentos incorrectos", "Invalid arguments"));
    let catalogo = Catalogo::nuevo(&raiz);
    let red = Internet::nueva();
    let motor_de = |n: &str| EngineID::parse(n).ok_or_else(mal);
    let mut terms: Vec<DictionaryTerm> = almacen.leer("terms", Vec::new())?;
    match accion {
        "--list-models" => {
            for m in catalogo.modelos() {
                let puesto = m.state == ModelState::Installed;
                println!("{} {} {}", m.id.raw(), m.size, if puesto { t("Instalado", "Installed") } else { t("Disponible", "Available") });
            }
        }
        "--import-key" | "--import-groq-key" => {
            let uno = p.valor(accion).ok_or_else(mal)?;
            let (proveedor, archivo) = if accion == "--import-key" {
                let cual = APIProvider::ALL.into_iter().find(|x| x.name().eq_ignore_ascii_case(uno)).ok_or_else(mal)?;
                (cual, p.valor(uno).ok_or_else(mal)?)
            } else {
                (APIProvider::Groq, uno)
            };
            let clave = std::fs::read_to_string(archivo)?.trim().to_string();
            if proveedor.comprobar(&*red, &clave) == APIKeyState::Invalid {
                return Err(Fallo::di(t("No se pudo validar la clave", "Could not verify key")));
            }
            llavero.guardar(proveedor, Some(&clave))?;
        }
        "--install-model" => {
            let id = motor_de(p.valor(accion).ok_or_else(mal)?)?;
            catalogo.instalar(id, &*red, &Corte::default(), &|_| {})?;
        }
        "--import-handy" => {
            let Some(_solo) = crate::unica::conseguir(&raiz)? else {
                return Err(Fallo::di(t("Cierra Gorrión y vuelve a intentarlo", "Quit Gorrión and try again")));
            };
            terms = almacen.leer("terms", Vec::new())?;
            let antes = terms.len();
            for palabra in palabras::handy() {
                if !terms.iter().any(|x| palabras::clave(&x.term) == palabras::clave(&palabra)) {
                    terms.push(DictionaryTerm::new(&palabra));
                }
            }
            almacen.guardar("terms", &terms)?;
            println!("{} {}", t("Términos importados", "Imported terms"), terms.len() - antes);
        }
        _ => {
            let archivo = p.valor(accion).ok_or_else(mal)?;
            if let Some(n) = p.valor("--engine") {
                settings.engine = motor_de(n)?;
            }
            if let Some(l) = p.valor("--language") {
                settings.language = (l != "auto").then(|| l.to_string());
            }
            let desde = Instant::now();
            let motor = Motor::nuevo(catalogo, red, Arc::new(move |p| llavero.leer(p)));
            let r = motor.archivo(Path::new(archivo), &settings, &terms, &Corte::default());
            motor.local.vaciar();
            let r = r?;
            println!("{}", r.text);
            eprintln!("{} {:.3} s", r.engine.raw(), desde.elapsed().as_secs_f64());
            if r.review {
                eprintln!("{}", t("Revisa el texto", "Review the transcript"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(s: &str) -> Pedido {
        Pedido::nuevo(s.split_whitespace().map(String::from).collect())
    }

    #[test]
    fn entiende_los_argumentos() {
        let p = de("--transcribe a.wav --engine parakeetV3");
        assert_eq!(p.accion(), Some("--transcribe"));
        assert_eq!(p.valor("--transcribe"), Some("a.wav"));
        assert_eq!(p.valor("--engine"), Some("parakeetV3"));
        assert_eq!(p.desconocida(), None);
        assert_eq!(de("--trasncribe a.wav").desconocida(), Some("--trasncribe"));
        assert_eq!(de("--engine --language es").valor("--engine"), None);
    }
}
