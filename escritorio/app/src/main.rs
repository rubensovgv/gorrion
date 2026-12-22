#![windows_subsystem = "windows"]

use gorrion_app::{
    app::{self, Programa, Suceso},
    bandeja::{Bandeja, Peticion},
    capturas,
    cli::{self, Pedido},
    demo::Demo,
    orden::{Modelo, Orden},
    plataforma::{entorno, sistema},
    sonido::Parlante,
    unica::{self, Aviso},
};
use gorrion_nucleo::{
    idioma::{self, InterfaceLanguage, t},
    modelo::{Gorrion, Opciones},
    red::Internet,
};
use std::{path::Path, process::exit, sync::Arc};

fn main() {
    let p = Pedido::nuevo(std::env::args().skip(1).collect());
    idioma::sistema(entorno::idioma().as_deref());
    if std::env::args().len() > 1 {
        entorno::consola();
    }
    if let Some(mala) = p.desconocida() {
        eprintln!("{} {mala}\n{}", t("No conozco", "Unknown option"), cli::ayuda());
        exit(64);
    }
    if p.hay("--help") {
        println!("{}", cli::ayuda());
        return;
    }
    if p.hay("--version") {
        println!("Gorrión {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let raiz = p.raiz();
    if p.hay("--salir") {
        exit(i32::from(raiz.exists() && !unica::salir(&raiz)));
    }
    if let Some(a) = p.accion() {
        exit(cli::hacer(&p, a, sistema(&raiz).plataforma.llavero));
    }
    if let Some(dir) = p.valor("--capturas") {
        let i = if p.hay("--ingles") { InterfaceLanguage::En } else { InterfaceLanguage::Es };
        capturas::hacer(Path::new(dir), i, p.hay("--vuelo"), p.hay("--bienvenida"));
        return;
    }
    if let Err(e) = abrir(&p, &raiz) {
        entorno::aviso_grave(&e);
        exit(1);
    }
}

fn abrir(p: &Pedido, raiz: &Path) -> Result<(), String> {
    let datos = |e: &dyn std::fmt::Display| format!("{}\n{e}", t("Gorrión no puede abrir sus datos", "Gorrión can't open its data"));
    let demo = p.hay("--demo");
    let alternar = p.hay("--alternar");
    let cerrojo = if demo { None } else { unica::conseguir(raiz).map_err(|e| datos(&e))? };
    if cerrojo.is_none() && !demo {
        let ficha = std::env::var("XDG_ACTIVATION_TOKEN").ok().filter(|s| !s.is_empty());
        let aviso = if alternar { Aviso::Alternar } else { Aviso::Abrir(ficha) };
        let avisada = (0..80).any(|i| {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            unica::avisar(raiz, &aviso)
        });
        if !avisada {
            return Err(t("Gorrión ya está abierta, pero no responde", "Gorrión is already open but isn't responding").into());
        }
        return Ok(());
    }
    let bucle = {
        let fin = Arc::new(std::sync::OnceLock::<winit::event_loop::EventLoopProxy<Suceso>>::new());
        let f = fin.clone();
        entorno::al_terminar(move || match f.get() {
            Some(c) => drop(c.send_event(Suceso::Pide(Peticion::Salir))),
            None => exit(0),
        });
        let b = app::bucle()?;
        let _ = fin.set(b.create_proxy());
        b
    };
    entorno::presentarse();
    let s = sistema(raiz);
    let sonidos = Arc::new(Parlante::nuevo(s.plataforma.altavoz.clone()));
    let correo = bucle.create_proxy();
    let (modelo, vivo): (Arc<dyn Modelo>, _) = if demo {
        (Arc::new(Demo::nueva(if p.hay("--ingles") { InterfaceLanguage::En } else { InterfaceLanguage::System })), None)
    } else {
        let g = Gorrion::abrir(Opciones {
            raiz: raiz.into(),
            plataforma: s.plataforma,
            red: Internet::nueva(),
            fondo: true,
            avisar: Arc::new(move || drop(correo.send_event(Suceso::Modelo))),
            ajustar_motor: None,
        })
        .map_err(|e| datos(&e.mensaje()))?;
        (Arc::new(g.clone()), Some(g))
    };
    let e = modelo.estado();
    if !e.settings.welcomed && (!e.history.is_empty() || e.stats.words_total > 0) {
        modelo.ordenar(Orden::Ajustar(Box::new(|s| s.welcomed = true)));
        if let Some(g) = &vivo {
            g.al_dia();
        }
    }
    let (correo, cierra) = (bucle.create_proxy(), vivo.clone());
    let bandeja = Bandeja::abrir(
        modelo.clone(),
        Arc::new(move |q| match (q, &cierra) {
            (Peticion::Fin, Some(g)) => {
                g.cerrar();
                drop(correo.send_event(Suceso::Pide(Peticion::Salir)));
            }
            (q, _) => drop(correo.send_event(Suceso::Pide(q))),
        }),
    );
    s.propio.con_bandeja(bandeja.is_some());
    if let Some(g) = &vivo {
        g.arrancar();
        g.refrescar();
        if alternar {
            g.empezar_o_parar();
        }
        let correo = bucle.create_proxy();
        unica::escuchar(raiz, move |a| drop(correo.send_event(Suceso::Aviso(a))));
    }
    let (oculta, bienvenida) = app::arrancar_con(p);
    app::correr(bucle, Programa { modelo, vivo, sonidos, raiz: raiz.into(), oculta, bienvenida }, bandeja)
}
