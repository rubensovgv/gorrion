mod comun;
use comun::*;
use gorrion_nucleo::{almacen::Almacen, audio, contrato::*, fallo::Fallo, modelo::Gorrion};
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

fn lista(raiz: &Path, f: &Arc<Falsa>, motor: impl FnOnce(&mut gorrion_nucleo::transcripcion::Motor) + Send + 'static) -> Gorrion {
    let g = abrir(raiz, f, motor);
    g.ajustar(|s| {
        s.engine = EngineID::WhisperTurbo;
        s.background_audio = BackgroundAudio::Keep;
        s.rescue_with_api = false;
    });
    g.arrancar();
    g.al_dia();
    g
}

fn grabando(g: &Gorrion) -> bool {
    matches!(g.estado().phase, DictationPhase::Recording { .. })
}

fn quieto(g: &Gorrion) -> bool {
    g.estado().phase == DictationPhase::Idle
}

fn entrada(estado: EntryStatus, hace: i64, error: Option<&str>) -> HistoryEntry {
    HistoryEntry {
        id: Uuid::new_v4(),
        created: chrono::Utc::now() - chrono::Duration::seconds(hace),
        resolved: None,
        duration: 1.0,
        text: if matches!(estado, EntryStatus::Done | EntryStatus::NeedsReview) { "Texto".into() } else { "".into() },
        engine: None,
        status: estado,
        error: error.map(String::from),
        app: None,
        processing: None,
        has_audio: true,
    }
}

fn sembrar(raiz: &Path, limite: usize, entradas: &[HistoryEntry]) {
    let mut a = Almacen::abrir(raiz).unwrap();
    a.guardar("settings", &AppSettings { history_limit: limite, engine: EngineID::WhisperTurbo, ..Default::default() })
        .unwrap();
    for e in entradas {
        std::fs::write(a.audio(e.id), audio::bytes(&voz_de(1))).unwrap();
    }
    a.guardar_historial(entradas, &serde_json::json!({"days": {}}), None).unwrap();
}

fn audios(raiz: &Path) -> usize {
    std::fs::read_dir(raiz).unwrap().flatten().filter(|a| a.path().extension().is_some_and(|e| e == "pcm")).count()
}

#[test]
fn mantener_y_soltar() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    *f.audio.lock().unwrap() = voz_de(5);
    let g = lista(raiz.path(), &f, dice("Hola a todos."));
    let t = Instant::now();
    g.tecla(ShortcutAction::Toggle, true, t);
    assert!(cierto(2.0, || grabando(&g)));
    assert!(f.cancelable.load(Ordering::Relaxed));
    g.tecla(ShortcutAction::Toggle, false, t + Duration::from_millis(900));
    assert!(cierto(5.0, || g.estado().history.first().is_some_and(|e| e.status == EntryStatus::Done)));
    assert!(cierto(2.0, || !f.pegados.lock().unwrap().is_empty()));
    let e = g.estado();
    assert_eq!(e.history[0].text, "Hola a todos.");
    assert_eq!(e.history[0].app.as_deref(), Some("Editor"));
    assert_eq!(*f.hechos.lock().unwrap(), ["copia", "pega"]);
    assert!(matches!(e.notice, Some(Notice::Delivered { words: 3, pasted: true, reason: None, .. })));
    assert_eq!(e.stats.words_total, 3);
    assert!(quieto(&g) && !f.cancelable.load(Ordering::Relaxed));
    g.cerrar();
}

#[test]
fn toque_corto_sigue_grabando() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    *f.retraso.lock().unwrap() = Duration::from_millis(500);
    let g = lista(raiz.path(), &f, dice("Hola."));
    let t = Instant::now();
    g.tecla(ShortcutAction::Toggle, true, t);
    pausa(120);
    assert_eq!(g.estado().phase, DictationPhase::Starting);
    g.tecla(ShortcutAction::Toggle, false, t + Duration::from_millis(80));
    assert!(cierto(2.0, || grabando(&g)));
    pausa(200);
    assert!(grabando(&g));
    g.cancelar();
    g.al_dia();
    let e = g.estado();
    assert_eq!(e.history[0].status, EntryStatus::Cancelled);
    assert_eq!(e.notice, Some(Notice::Cancelled(e.history[0].id)));
    assert!(audios(raiz.path()) == 1 && f.copias.lock().unwrap().is_empty());
    g.cerrar();
}

#[test]
fn cancelar_antes_del_audio() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    *f.retraso.lock().unwrap() = Duration::from_secs(1);
    let g = lista(raiz.path(), &f, dice("Hola."));
    g.empezar_o_parar();
    g.cancelar();
    assert!(cierto(1.0, || quieto(&g) && audios(raiz.path()) == 0));
    assert!(g.estado().history.is_empty());
    g.cerrar();
}

#[test]
fn el_audio_que_llega_al_cerrar_no_se_pierde() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    let carpeta = raiz.path().to_path_buf();
    *f.al_soltar.lock().unwrap() = Some(Box::new(move || {
        let pcm = std::fs::read_dir(carpeta).unwrap().flatten().map(|a| a.path());
        let pcm = pcm.filter(|a| a.extension().is_some_and(|x| x == "pcm")).last().unwrap();
        std::fs::write(pcm, [0u8; 64000]).unwrap();
    }));
    let g = lista(raiz.path(), &f, dice("Hola."));
    g.empezar_o_parar();
    pausa(150);
    g.cancelar();
    assert!(cierto(3.0, || g.estado().history.first().is_some_and(|e| e.duration == 1.0 && e.has_audio)));
    assert!(quieto(&g) && g.estado().history[0].status == EntryStatus::Cancelled);
    assert_eq!(audios(raiz.path()), 1);
    g.cerrar();
}

#[test]
fn sin_microfono_no_se_queda_abriendo() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    f.sin_micro.store(true, Ordering::Relaxed);
    let g = lista(raiz.path(), &f, dice("Hola."));
    g.empezar_o_parar();
    assert!(cierto(14.0, || matches!(&g.estado().notice, Some(Notice::Failed { entry: None, .. }))));
    assert!(quieto(&g) && g.estado().history.is_empty());
    g.cerrar();
}

#[test]
fn micro_sin_senal() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    f.mudo.store(true, Ordering::Relaxed);
    let g = lista(raiz.path(), &f, dice("Hola."));
    g.empezar_o_parar();
    pausa(150);
    g.empezar_o_parar();
    assert!(cierto(3.0, || g.estado().notice == Some(Notice::NoMicrophoneSignal)));
    assert_eq!(g.estado().phase, DictationPhase::Starting);
    assert!(cierto(5.0, || quieto(&g)));
    assert!(g.estado().history.is_empty());
    g.cerrar();
}

#[test]
fn micro_desconectado_prueba_el_habitual() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    f.sin_micro.store(true, Ordering::Relaxed);
    let g = lista(raiz.path(), &f, dice("Hola."));
    g.ajustar(|s| s.microphone_id = Some("elegido".into()));
    g.empezar_o_parar();
    assert!(cierto(4.0, || f.aperturas.lock().unwrap().len() >= 3));
    assert_eq!(f.aperturas.lock().unwrap()[..3], ["elegido", "elegido", "default"]);
    f.sin_micro.store(false, Ordering::Relaxed);
    assert!(cierto(3.0, || grabando(&g)));
    g.cancelar();
    g.cerrar();
}

#[test]
fn sin_texto_se_conserva_el_audio() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    *f.audio.lock().unwrap() = voz_de(3);
    let falla = Arc::new(AtomicBool::new(true));
    let mira = falla.clone();
    let g = lista(raiz.path(), &f, move |m| {
        m.simulado = Some(Arc::new(move |_, _| {
            Some(if mira.load(Ordering::Relaxed) { Err(Fallo::general()) } else { Ok("Ahora sí.".into()) })
        }))
    });
    g.empezar_o_parar();
    assert!(cierto(2.0, || grabando(&g)));
    g.empezar_o_parar();
    assert!(cierto(5.0, || g.estado().history.first().is_some_and(|e| e.status == EntryStatus::Failed)));
    let id = g.estado().history[0].id;
    assert!(matches!(g.estado().notice, Some(Notice::Failed { entry: Some(e), .. }) if e == id));
    assert!(audio::duracion(&raiz.path().join(format!("{id}.pcm"))) >= 3.0);
    falla.store(false, Ordering::Relaxed);
    g.retranscribir(id, None);
    assert!(cierto(5.0, || g.estado().history[0].text == "Ahora sí."));
    assert!(cierto(1.0, || *f.hechos.lock().unwrap() == ["copia"]));
    g.cerrar();
}

#[test]
fn dictar_mientras_transcribe() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    *f.audio.lock().unwrap() = voz_de(2);
    let vez = Mutex::new(0);
    let g = lista(raiz.path(), &f, move |m| {
        m.simulado = Some(Arc::new(move |_, _| {
            let n = {
                let mut v = vez.lock().unwrap();
                *v += 1;
                *v
            };
            thread::sleep(Duration::from_millis(500));
            Some(Ok(["Primero", "Segundo", "Tercero"][n - 1].into()))
        }))
    });
    for _ in 0..3 {
        g.empezar_o_parar();
        assert!(cierto(2.0, || grabando(&g)));
        g.empezar_o_parar();
        assert!(cierto(2.0, || !grabando(&g)));
    }
    assert!(cierto(8.0, || f.pegados.lock().unwrap().len() == 3));
    let p = f.pegados.lock().unwrap().clone();
    assert_eq!(p.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Primero", "Segundo", "Tercero"]);
    assert!(p.windows(2).all(|w| w[1].1 - w[0].1 >= Duration::from_millis(490)));
    g.cerrar();
}

#[test]
fn espera_a_soltar_las_teclas() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    *f.audio.lock().unwrap() = voz_de(2);
    let g = lista(raiz.path(), &f, dice("Hola."));
    f.pulsadas.store(true, Ordering::Relaxed);
    g.empezar_o_parar();
    assert!(cierto(2.0, || grabando(&g)));
    g.empezar_o_parar();
    assert!(cierto(3.0, || g.estado().history.first().is_some_and(|e| e.status == EntryStatus::Done)));
    pausa(300);
    assert!(f.hechos.lock().unwrap().is_empty());
    f.pulsadas.store(false, Ordering::Relaxed);
    assert!(cierto(1.0, || *f.hechos.lock().unwrap() == ["copia", "pega"]));
    g.cerrar();
}

#[test]
fn dice_por_que_no_pega() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    *f.audio.lock().unwrap() = voz_de(2);
    *f.respuesta.lock().unwrap() = Err(Unpasted::Elevated);
    let g = lista(raiz.path(), &f, dice("Hola."));
    g.empezar_o_parar();
    assert!(cierto(2.0, || grabando(&g)));
    g.empezar_o_parar();
    assert!(cierto(4.0, || matches!(
        g.estado().notice,
        Some(Notice::Delivered { pasted: false, reason: Some(Unpasted::Elevated), .. })
    )));
    assert_eq!(*f.copias.lock().unwrap(), ["Hola."]);
    g.cerrar();
}

#[test]
fn recupera_tras_morir() {
    let raiz = tempfile::tempdir().unwrap();
    let suelto = Uuid::new_v4();
    sembrar(raiz.path(), 20, &[entrada(EntryStatus::Pending, 5, None)]);
    std::fs::write(raiz.path().join(format!("{suelto}.pcm")), audio::bytes(&voz_de(2))).unwrap();
    std::fs::write(raiz.path().join(format!("{}.pcm", Uuid::new_v4())), b"").unwrap();
    let f = Arc::new(Falsa::default());
    let g = lista(raiz.path(), &f, dice("Recuperado."));
    assert!(cierto(6.0, || {
        let e = g.estado();
        e.history.len() == 2 && e.history.iter().all(|h| h.text == "Recuperado.")
    }));
    assert!(audios(raiz.path()) == 2 && f.pegados.lock().unwrap().is_empty());
    g.cerrar();
}

#[test]
fn cerrar_grabando_no_pierde() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    *f.audio.lock().unwrap() = voz_de(3);
    let g = lista(raiz.path(), &f, dice("Hola."));
    g.empezar_o_parar();
    assert!(cierto(2.0, || grabando(&g)));
    g.cerrar();
    let a = Almacen::abrir(raiz.path()).unwrap();
    let h = a.historial().unwrap();
    assert!(h.len() == 1 && h[0].status == EntryStatus::Pending && h[0].duration >= 3.0);
}

#[test]
fn limite_del_historial() {
    let raiz = tempfile::tempdir().unwrap();
    let e = [
        entrada(EntryStatus::Cancelled, 0, None),
        entrada(EntryStatus::Failed, 1, Some("No speech detected")),
        entrada(EntryStatus::NeedsReview, 2, None),
        entrada(EntryStatus::Done, 3, None),
        entrada(EntryStatus::Failed, 4, Some("No se detectó voz")),
        entrada(EntryStatus::Cancelled, 8, None),
        entrada(EntryStatus::Failed, 900_000, Some("Sin conexión")),
    ];
    sembrar(raiz.path(), 20, &e);
    let f = Arc::new(Falsa::default());
    let g = lista(raiz.path(), &f, dice("Listo"));
    let ids = |g: &Gorrion| g.estado().history.iter().map(|x| x.id).collect::<Vec<_>>();
    g.ajustar(|s| s.history_limit = 4);
    g.al_dia();
    assert_eq!(ids(&g), [e[0].id, e[1].id, e[2].id, e[3].id, e[6].id]);
    g.ajustar(|s| s.history_limit = 2);
    g.al_dia();
    assert_eq!(ids(&g), [e[0].id, e[1].id, e[6].id]);
    assert_eq!(audios(raiz.path()), 3);
    g.retranscribir(e[6].id, None);
    assert!(cierto(5.0, || ids(&g) == [e[0].id, e[6].id]));
    assert_eq!(g.estado().history[1].text, "Listo");
    g.cerrar();
}

#[test]
fn repetir_no_empeora() {
    let raiz = tempfile::tempdir().unwrap();
    let e = entrada(EntryStatus::Done, 0, None);
    sembrar(raiz.path(), 20, std::slice::from_ref(&e));
    let f = Arc::new(Falsa::default());
    let g = lista(raiz.path(), &f, dice(""));
    g.retranscribir(e.id, None);
    assert!(cierto(5.0, || matches!(g.estado().notice, Some(Notice::Failed { .. }))));
    assert!(g.estado().history[0].text == "Texto" && g.estado().history[0].status == EntryStatus::Done);
    g.cerrar();
}

#[test]
fn historial_danado() {
    let raiz = tempfile::tempdir().unwrap();
    sembrar(raiz.path(), 20, &[entrada(EntryStatus::Done, 0, None)]);
    let db = rusqlite::Connection::open(raiz.path().join("Gorrion.sqlite")).unwrap();
    db.execute("UPDATE state SET value = replace(CAST(value AS TEXT), ']', ',1]') WHERE name = 'history'", [])
        .unwrap();
    assert_eq!(Almacen::abrir(raiz.path()).unwrap().historial().unwrap().len(), 1);
    db.execute("UPDATE state SET value = X'00' WHERE name = 'history'", []).unwrap();
    assert!(Almacen::abrir(raiz.path()).unwrap().historial().unwrap().is_empty());
    let copias: i64 =
        db.query_row("SELECT count(*) FROM state WHERE name LIKE 'damaged-%'", [], |f| f.get(0)).unwrap();
    assert_eq!(copias, 2);
}

#[test]
fn ajustes_persisten_y_migran() {
    let raiz = tempfile::tempdir().unwrap();
    let a = Almacen::abrir(raiz.path()).unwrap();
    assert!(!a.ajustes().unwrap().welcomed);
    a.guardar("settings", &serde_json::json!({"historyLimit": 37, "engine": "inventado", "accent": "azul", "otro": 1}))
        .unwrap();
    let s = a.ajustes().unwrap();
    assert!(s.welcomed && s.history_limit == 37 && s.accent == "azul" && s.engine == EngineID::GroqTurbo);
}

#[test]
fn atajos_repetidos_y_diccionario() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    let g = lista(raiz.path(), &f, dice(""));
    assert!(!f.registro.lock().unwrap().contains_key(&ShortcutAction::Hold));
    assert!(g.estado().shortcut_problems.is_empty());
    let pegar = g.estado().shortcuts[&ShortcutAction::PasteLast].clone();
    g.poner_atajo(Some(pegar), ShortcutAction::AddToDictionary);
    g.al_dia();
    assert_eq!(
        g.estado().shortcut_problems.get(&ShortcutAction::PasteLast),
        Some(&ShortcutProblem::Duplicated(ShortcutAction::AddToDictionary))
    );
    *f.seleccion.lock().unwrap() = Some(" Papelink ".into());
    let ahora = Instant::now();
    g.tecla(ShortcutAction::AddToDictionary, true, ahora);
    assert!(cierto(1.0, || g.estado().notice == Some(Notice::AddedToDictionary("Papelink".into()))));
    g.tecla(ShortcutAction::AddToDictionary, true, ahora);
    assert!(cierto(1.0, || g.estado().notice == Some(Notice::AlreadyInDictionary("Papelink".into()))));
    *f.seleccion.lock().unwrap() = None;
    g.tecla(ShortcutAction::AddToDictionary, true, ahora);
    assert!(cierto(1.0, || g.estado().notice == Some(Notice::NothingSelected)));
    assert_eq!(g.estado().terms.len(), 1);
    g.cerrar();
}

#[test]
fn claves_solo_cuando_hacen_falta() {
    let raiz = tempfile::tempdir().unwrap();
    let f = Arc::new(Falsa::default());
    f.claves.lock().unwrap().insert(APIProvider::Mistral, "guardada".into());
    let g = lista(raiz.path(), &f, dice(""));
    assert!(cierto(1.0, || g.estado().api_keys[&APIProvider::Mistral] == APIKeyState::Unverified));
    pausa(100);
    assert_eq!(f.lecturas.load(Ordering::Relaxed), 0);
    g.cargar_claves();
    assert!(cierto(1.0, || f.lecturas.load(Ordering::Relaxed) == APIProvider::ALL.len()));
    g.poner_clave(APIProvider::Groq, "secreta-1234".into());
    assert!(cierto(2.0, || g.estado().api_keys[&APIProvider::Groq] == APIKeyState::Unverified));
    g.cerrar();
    for a in std::fs::read_dir(raiz.path()).unwrap().flatten() {
        let datos = std::fs::read(a.path()).unwrap_or_default();
        assert!(!datos.windows(12).any(|w| w == b"secreta-1234"), "{:?}", a.path());
    }
}

#[test]
fn reproducir_y_probar() {
    let raiz = tempfile::tempdir().unwrap();
    let e = entrada(EntryStatus::Done, 0, None);
    sembrar(raiz.path(), 20, std::slice::from_ref(&e));
    let f = Arc::new(Falsa::default());
    let g = lista(raiz.path(), &f, dice(""));
    g.reproducir(e.id);
    g.al_dia();
    assert_eq!(g.estado().playing, Some(e.id));
    assert!(cierto(2.0, || g.estado().playing.is_none()));
    g.probar_microfono();
    g.al_dia();
    assert!(g.estado().testing_microphone);
    pausa(150);
    g.probar_microfono();
    assert!(cierto(3.0, || !g.estado().testing_microphone));
    g.cerrar();
}
