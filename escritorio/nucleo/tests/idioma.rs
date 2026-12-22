mod comun;
use comun::{Falsa, abrir, dice};
use gorrion_nucleo::{almacen::Almacen, contrato::*, idioma::InterfaceLanguage};
use std::sync::Arc;

#[test]
fn idioma_al_momento() {
    let raiz = tempfile::tempdir().unwrap();
    let e = HistoryEntry {
        id: uuid::Uuid::new_v4(),
        created: chrono::Utc::now(),
        resolved: None,
        duration: 1.0,
        text: String::new(),
        engine: None,
        status: EntryStatus::Failed,
        error: Some("No se detectó voz".into()),
        app: None,
        processing: None,
        has_audio: false,
    };
    let mut a = Almacen::abrir(raiz.path()).unwrap();
    a.guardar_historial(&[e], &serde_json::json!({"days": {}}), None).unwrap();
    let g = abrir(raiz.path(), &Arc::new(Falsa::default()), dice(""));
    for (idioma, modelo, error) in [
        (InterfaceLanguage::En, "25 languages", "No speech detected"),
        (InterfaceLanguage::Es, "25 idiomas", "No se detectó voz"),
    ] {
        g.ajustar(move |s| s.interface_language = idioma);
        g.al_dia();
        assert_eq!(g.estado().models[0].languages, modelo);
        assert_eq!(g.estado().history[0].error.as_deref(), Some(error));
    }
    g.cerrar();
}
