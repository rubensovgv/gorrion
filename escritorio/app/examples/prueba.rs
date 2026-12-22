use gorrion_app::plataforma::{Isla, Toque, sistema};
use gorrion_nucleo::{
    contrato::{DictationPhase, EngineID},
    modelo::{Gorrion, Opciones},
};
use std::{path::PathBuf, sync::Arc, time::{Duration, Instant}};

fn main() {
    let raiz = PathBuf::from(std::env::args().nth(1).expect("carpeta"));
    let segundos: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(30);
    let s = sistema(&raiz);
    let mut isla = Isla::abrir(Box::new(|t: Toque| println!("toque {t:?}")));
    let g = Gorrion::abrir(Opciones {
        raiz,
        plataforma: s.plataforma,
        red: gorrion_nucleo::red::Internet::nueva(),
        fondo: true,
        avisar: Arc::new(|| {}),
        ajustar_motor: None,
    })
    .expect("abrir");
    g.ajustar(|a| {
        a.engine = EngineID::ParakeetV3;
        a.language = Some("en".into());
        a.welcomed = true;
    });
    g.arrancar();
    g.al_dia();
    println!("capacidades {:?}", g.estado().capabilities);
    println!("problemas {:?}", g.estado().shortcut_problems);
    println!("micros {:?}", g.estado().microphones);
    let fin = Instant::now() + Duration::from_secs(segundos);
    let mut antes = String::new();
    while Instant::now() < fin {
        let e = g.estado();
        let ahora = format!("{:?} {:?}", std::mem::discriminant(&e.phase), e.notice);
        if ahora != antes {
            println!("{:?} fase {:?} aviso {:?}", Instant::now(), e.phase, e.notice);
            antes = ahora;
        }
        if let Some(i) = &mut isla {
            if e.phase == DictationPhase::Idle {
                i.ocultar();
            } else if let Some(p) = i.pantalla(true) {
                let (w, h) = (194u32, 40u32);
                let puntos: Vec<u32> = (0..w * h)
                    .map(|n| {
                        let (x, y) = ((n % w) as f32 - 97.0, (n / w) as f32 - 20.0);
                        let d = ((x.abs() - 77.0).max(0.0)).hypot(y) - 20.0;
                        let a = ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u32;
                        a << 24 | (a * 12 / 255) * 0x010101
                    })
                    .collect();
                i.pintar(p.x + (p.w - w as i32) / 2, p.y + p.h - h as i32 - 16, w, h, &puntos);
            }
        }
        std::thread::sleep(Duration::from_millis(42));
    }
    for h in g.estado().history.iter() {
        println!("historial {:?} «{}» app {:?} {:.2} s", h.status, h.text, h.app, h.processing.unwrap_or(0.0));
    }
    g.cerrar();
}
