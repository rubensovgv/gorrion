mod comun;
use comun::*;
use gorrion_nucleo::{
    anticipo::Anticipo,
    audio,
    catalogo::{Archivo, Catalogo},
    contrato::*,
    fallo::{Corte, Fallo},
    red::{FalloRed, Flujo, Peticion, Red, Respuesta},
    transcripcion::{Limites, Motor},
};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

type Contesta = Box<dyn Fn(usize) -> Result<Respuesta, FalloRed> + Send + Sync>;
struct Guion {
    contesta: Contesta,
    peticiones: Mutex<Vec<Peticion>>,
}
impl Guion {
    fn nuevo(f: impl Fn(usize) -> Result<Respuesta, FalloRed> + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self { contesta: Box::new(f), peticiones: Mutex::default() })
    }
    fn cuantas(&self) -> usize {
        self.peticiones.lock().unwrap().len()
    }
}
impl Red for Guion {
    fn enviar(&self, p: &Peticion) -> Result<Respuesta, FalloRed> {
        let n = {
            let mut l = self.peticiones.lock().unwrap();
            l.push(p.clone());
            l.len()
        };
        (self.contesta)(n)
    }
    fn abrir(&self, _: &str, _: u64) -> Result<Flujo, FalloRed> {
        Err(FalloRed::SinConexion)
    }
}

fn responde(codigo: u16, cuerpo: &str, cabeceras: &[(&str, &str)]) -> Respuesta {
    Respuesta {
        codigo,
        cuerpo: cuerpo.into(),
        cabeceras: cabeceras.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
    }
}

fn motor(raiz: &Path, clave: Option<&str>) -> Motor {
    let clave = clave.map(String::from);
    Motor::nuevo(Catalogo::nuevo(raiz), Arc::new(SinRed), Arc::new(move |_| clave.clone()))
}

fn instalar(m: &Motor, id: EngineID) {
    std::fs::create_dir_all(m.catalogo.carpeta(id)).unwrap();
    std::fs::write(m.catalogo.ruta(id), b"").unwrap();
}

fn ajustes(engine: EngineID) -> AppSettings {
    AppSettings { engine, ..AppSettings::default() }
}

#[test]
fn proveedores() {
    let audio: Vec<f32> = (0..16000).map(|i| ((i as f64 / 12.0).sin() * 0.25) as f32).collect();
    let terms = [DictionaryTerm::new("Papelink")];
    for (id, modelo, campo) in [
        (EngineID::GroqTurbo, "whisper-large-v3-turbo", "prompt"),
        (EngineID::GroqLarge, "whisper-large-v3", "prompt"),
        (EngineID::OpenAI, "gpt-transcribe", "keywords[]"),
        (EngineID::ElevenLabs, "scribe_v3", "keyterms"),
        (EngineID::Deepgram, "nova-3", "keyterm"),
        (EngineID::Gemini, "gemini-transcribe-1", "custom_vocabulary"),
        (EngineID::Mistral, "voxtral-mini-transcribe-3-1", "context_bias"),
    ] {
        let p = id.provider().unwrap();
        let bien = match id {
            EngineID::Deepgram => {
                r#"{"results":{"channels":[{"alternatives":[{"transcript":"Hola"}]}]}}"#
            }
            EngineID::Gemini => {
                r#"{"status":"completed","steps":[{"type":"model_output","content":[{"text":"Hola"}]}]}"#
            }
            _ => r#"{"text":"Hola"}"#,
        };
        for codigo in [200u16, 401, 402, 429, 503, 0] {
            let red = Guion::nuevo(move |_| {
                if codigo == 0 { Err(FalloRed::SinConexion) } else { Ok(responde(codigo, bien, &[])) }
            });
            let r = p.transcribir(&*red, &audio, id, Some("es"), &terms, "secreta", &Corte::default());
            match r {
                Ok(t) => assert!(codigo == 200 && t == "Hola"),
                Err(e) => assert!(codigo != 200 && e.mensaje().contains(p.name()), "{id:?} {codigo} {e:?}"),
            }
            assert_eq!(red.cuantas(), if codigo == 503 { 2 } else { 1 }, "{id:?} {codigo}");
            let peticion = red.peticiones.lock().unwrap()[0].clone();
            let todo = peticion.url.clone() + &String::from_utf8_lossy(&peticion.cuerpo);
            assert!(peticion.metodo == "POST" && !peticion.url.contains("secreta"));
            for trozo in [modelo, campo, "Papelink", "es"] {
                assert!(todo.contains(trozo), "{id:?} sin {trozo}");
            }
        }
    }
}

#[test]
fn limite_de_groq() {
    let raiz = tempfile::tempdir().unwrap();
    let mut m = motor(raiz.path(), Some("k"));
    let red = Guion::nuevo(|n| {
        Ok(if n == 1 {
            responde(429, "{}", &[("Retry-After", "0.15")])
        } else {
            responde(200, r#"{"text":"La respuesta de la segunda petición."}"#, &[])
        })
    });
    m.red = red.clone();
    let (x, s) = (voz_de(3), AppSettings { last_api_engine: EngineID::GroqTurbo, ..AppSettings::default() });
    let inicio = Instant::now();
    let r = m.transcribir(&x, EngineID::GroqTurbo, &s, &[], &Corte::default()).unwrap();
    assert!(r.text.contains("segunda") && inicio.elapsed() >= Duration::from_millis(140));
    assert_eq!(red.cuantas(), 2);

    instalar(&m, EngineID::WhisperTurbo);
    let red = Guion::nuevo(|_| Ok(responde(429, "{}", &[("Retry-After", "7")])));
    m.red = red.clone();
    m.simulado = Some(Arc::new(|_, id| (!id.is_cloud()).then(|| Ok("Resultado del motor local.".into()))));
    let motivos = Arc::new(Mutex::new(Vec::new()));
    let apunta = motivos.clone();
    m.rescate = Some(Arc::new(move |_, r| apunta.lock().unwrap().push(r)));
    m.leer_clave = Arc::new(|_| Some("k".into()));
    let inicio = Instant::now();
    let simulado = m.simulado.clone().unwrap();
    m.simulado = Some(Arc::new(move |x, id| {
        if id.is_cloud() { Some(Err(Fallo::Limite(7.0))) } else { simulado(x, id) }
    }));
    for _ in 0..2 {
        let r = m.transcribir(&x, EngineID::GroqTurbo, &s, &[], &Corte::default()).unwrap();
        assert!(r.engine == EngineID::WhisperTurbo && r.text == "Resultado del motor local.");
    }
    assert!(inicio.elapsed() < Duration::from_secs(6));
    assert_eq!(motivos.lock().unwrap().last(), Some(&RescueReason::Limit));
}

#[test]
fn silencio_no_sale() {
    let raiz = tempfile::tempdir().unwrap();
    let mut m = motor(raiz.path(), Some("k"));
    let red = Guion::nuevo(|_| Err(FalloRed::SinConexion));
    m.red = red.clone();
    let r = m
        .transcribir(&[0.0; 64000], EngineID::GroqTurbo, &AppSettings::default(), &[], &Corte::default())
        .unwrap();
    assert!(r.text.is_empty() && red.cuantas() == 0);
}

#[test]
fn respaldo_si_falla_o_se_cuelga() {
    let raiz = tempfile::tempdir().unwrap();
    let mut m = motor(raiz.path(), None);
    instalar(&m, EngineID::WhisperTurbo);
    m.limite = Some(0.1);
    let s = AppSettings::default();
    for cuelga in [false, true] {
        m.simulado = Some(Arc::new(move |_, id| {
            if id == EngineID::GroqTurbo {
                if cuelga {
                    thread::sleep(Duration::from_secs(2));
                }
                return Some(Err(Fallo::general()));
            }
            Some(Ok("Texto recuperado".into()))
        }));
        let r = m
            .resolver(&[0.1; 16000], 1.0, EngineID::GroqTurbo, &s, &[], true, &Limites::default(), &Corte::default())
            .unwrap();
        assert!(r.id == EngineID::WhisperTurbo && r.text == "Texto recuperado");
    }
}

#[test]
fn rescate_privado() {
    let raiz = tempfile::tempdir().unwrap();
    let mut m = motor(raiz.path(), Some("k"));
    let bucle = "Es un poco más lento pero sigue siendo rápido. ".repeat(40);
    let x = voz_de(8);
    for modo in 0..4 {
        let s = AppSettings {
            fallback_enabled: false,
            rescue_with_api: modo != 3,
            ..ajustes(EngineID::WhisperTurbo)
        };
        let llamadas = Arc::new(Mutex::new(Vec::new()));
        let (apunta, bucle) = (llamadas.clone(), bucle.clone());
        m.simulado = Some(Arc::new(move |_, id| {
            let n = {
                let mut l = apunta.lock().unwrap();
                l.push(id);
                l.len()
            };
            Some(if id.is_cloud() {
                Ok("Esta es una respuesta correcta del motor de respaldo.".into())
            } else if modo >= 2 {
                Err(Fallo::general())
            } else if modo == 0 && n > 1 {
                Ok("Texto corto bueno.".into())
            } else {
                Ok(bucle.clone())
            })
        }));
        let r = m
            .resolver(&x, 8.0, s.engine, &s, &[], true, &Limites::default(), &Corte::default())
            .unwrap();
        let fuera = llamadas.lock().unwrap().iter().any(|e| e.is_cloud());
        assert_eq!(fuera, modo == 2, "modo {modo}");
        match modo {
            0 => assert_eq!(r.text, "Texto corto bueno."),
            1 => assert!(r.text == "Es un poco más lento pero sigue siendo rápido." && r.review),
            3 => assert!(r.text.is_empty() && r.review),
            _ => {}
        }
    }
}

#[test]
fn el_diccionario_no_se_dicta_solo() {
    let raiz = tempfile::tempdir().unwrap();
    let mut m = motor(raiz.path(), None);
    let s = ajustes(EngineID::WhisperTurbo);
    let terms = [DictionaryTerm::new("Zorvex")];
    let x = voz_de(1);
    for (voz, con_pista, sin_pista, sale, veces) in [
        (0.19, "Zorvex.", "Gracias.", "", 2),
        (0.19, "Zorvex, me gusta.", "", "", 2),
        (0.19, "Zorvex.", "zorvex", "Zorvex.", 2),
        (0.19, "Sí.", "Sí, sí.", "Sí.", 1),
        (0.80, "Zorvex.", "Gracias.", "Zorvex.", 1),
    ] {
        let llamadas = Arc::new(Mutex::new(0));
        let n = llamadas.clone();
        m.simulado = Some(Arc::new(move |_, _| {
            let mut n = n.lock().unwrap();
            *n += 1;
            Some(Ok(if *n == 1 { con_pista } else { sin_pista }.into()))
        }));
        let r = m.resolver(&x, voz, s.engine, &s, &terms, true, &Limites::default(), &Corte::default()).unwrap();
        assert_eq!((r.text.as_str(), r.review, *llamadas.lock().unwrap()), (sale, false, veces), "{voz} {sin_pista}");
    }
}

#[test]
fn local_vacio_no_sale() {
    let raiz = tempfile::tempdir().unwrap();
    for voz in [0.064, 0.1, 0.3] {
        let mut m = motor(raiz.path(), Some("k"));
        let fuera = Arc::new(AtomicUsize::new(0));
        let cuenta = fuera.clone();
        m.simulado = Some(Arc::new(move |_, id| {
            if id.is_cloud() {
                cuenta.fetch_add(1, Ordering::Relaxed);
            }
            Some(Ok(if id.is_cloud() { "Texto" } else { "" }.into()))
        }));
        let s = ajustes(EngineID::WhisperTurbo);
        let r = m
            .resolver(&[0.01; 48000], voz, s.engine, &s, &[], true, &Limites::default(), &Corte::default())
            .unwrap();
        assert!(r.text.is_empty() && fuera.load(Ordering::Relaxed) == 0);
    }
}

#[test]
fn llave_bloqueada() {
    let raiz = tempfile::tempdir().unwrap();
    let mut m = motor(raiz.path(), None);
    instalar(&m, EngineID::WhisperTurbo);
    m.leer_clave = Arc::new(|_| {
        thread::sleep(Duration::from_secs(6));
        None
    });
    m.simulado = Some(Arc::new(|_, id| {
        Some(if id.is_cloud() { Err(Fallo::general()) } else { Ok("Resultado local.".into()) })
    }));
    let inicio = Instant::now();
    let r = m
        .transcribir(&voz_de(2), EngineID::GroqTurbo, &AppSettings::default(), &[], &Corte::default())
        .unwrap();
    assert!(r.engine == EngineID::WhisperTurbo && inicio.elapsed() < Duration::from_secs(5));
}

#[test]
fn anticipo_crece() {
    let raiz = tempfile::tempdir().unwrap();
    let archivo = raiz.path().join("audio");
    let x = voz_de(100);
    let datos = audio::bytes(&x);
    std::fs::write(&archivo, &datos[..64000]).unwrap();
    let anticipo = Arc::new(Anticipo::default());
    let mut m = motor(raiz.path(), None);
    let llamadas = Arc::new(AtomicUsize::new(0));
    let cuenta = llamadas.clone();
    let texto: String = (0..180).map(|i| format!("palabra{i} ")).collect::<String>().trim().into();
    let dicho = texto.clone();
    m.simulado = Some(Arc::new(move |_, _| {
        cuenta.fetch_add(1, Ordering::Relaxed);
        Some(Ok(dicho.clone()))
    }));
    let corte = Corte::default();
    let (a, c, ruta) = (anticipo.clone(), corte.clone(), archivo.clone());
    let h = thread::spawn(move || a.seguir(&ruta, &m, &ajustes(EngineID::WhisperTurbo), &[], &c));
    pausa(1300);
    assert_eq!(llamadas.load(Ordering::Relaxed), 0);
    let mut f = std::fs::OpenOptions::new().append(true).open(&archivo).unwrap();
    f.write_all(&datos[64000..]).unwrap();
    let pieza = audio::trozos(&x, 90, false).remove(0);
    assert!(cierto(8.0, || anticipo.buscar(&pieza).is_some()));
    assert_eq!(anticipo.buscar(&pieza).unwrap().text, texto);
    corte.cortar();
    h.join().unwrap();
}

struct Servidor(Vec<u8>, usize);
impl Red for Servidor {
    fn enviar(&self, _: &Peticion) -> Result<Respuesta, FalloRed> {
        Err(FalloRed::SinConexion)
    }
    fn abrir(&self, _: &str, desde: u64) -> Result<Flujo, FalloRed> {
        let d = desde as usize;
        let hasta = (d + self.1).min(self.0.len());
        Ok(Flujo {
            codigo: 206,
            rango: Some(format!("bytes {d}-{}/{}", self.0.len() - 1, self.0.len())),
            datos: Box::new(std::io::Cursor::new(self.0[d..hasta].to_vec())),
        })
    }
}

#[test]
fn descarga_reanudada_y_comprobada() {
    let raiz = tempfile::tempdir().unwrap();
    let datos = vec![1u8; 100_000];
    let huella: String = Sha256::digest(&datos).iter().map(|b| format!("{b:02x}")).collect();
    let mut c = Catalogo::nuevo(raiz.path());
    c.prueba =
        Some(Archivo { nombre: "modelo".into(), bytes: 100_000, huella, url: "https://example.invalid".into() });
    let parcial = raiz.path().join("Models/parakeetV3.partial");
    std::fs::create_dir_all(&parcial).unwrap();
    std::fs::write(parcial.join("modelo"), &datos[..75_000]).unwrap();
    let pasos = Mutex::new(Vec::new());
    c.instalar(EngineID::ParakeetV3, &Servidor(datos.clone(), 20_000), &Corte::default(), &|s| {
        pasos.lock().unwrap().push(s)
    })
    .unwrap();
    assert_eq!(std::fs::read(c.ruta(EngineID::ParakeetV3)).unwrap(), datos);
    assert_eq!(pasos.lock().unwrap()[0], ModelState::Downloading(0.75));

    let malo = Catalogo { raiz: raiz.path().join("otro"), ..c.clone() };
    let r = malo.instalar(EngineID::ParakeetV3, &Servidor(vec![2; 100_000], 100_000), &Corte::default(), &|_| {});
    assert!(r.is_err() && !malo.ruta(EngineID::ParakeetV3).exists());
}

#[test]
fn parakeet_no_calla_con_cortes_a_media_palabra() {
    let (Ok(modelo), Ok(raiz)) = (std::env::var("GORRION_PRUEBA_MODELO"), std::env::var("GORRION_MOTOR"))
    else {
        return eprintln!("sin GORRION_PRUEBA_MODELO: no se prueba");
    };
    let voz = audio::wav(&std::fs::read(Path::new(&raiz).join("voz.wav")).unwrap()).unwrap();
    let local = gorrion_nucleo::local::Local::default();
    for (desde, cola, hueco, fin, g) in [
        (132_137, 12_451, 1_153, 52_023, 1.6),
        (108_087, 10_301, 4_703, 92_073, 0.5),
        (107_794, 11_862, 3_186, 64_126, 0.15),
        (106_816, 15_168, 1_904, 56_064, 1.0),
        (132_236, 13_828, 3_884, 56_244, 1.0),
        (133_800, 7_400, 2_200, 40_200, 1.0),
    ] {
        let mut x = voz[desde..desde + cola].to_vec();
        x.resize(cola + hueco, 0.0);
        x.extend_from_slice(&voz[..fin]);
        x.iter_mut().for_each(|v| *v = (*v * g).clamp(-1.0, 1.0));
        let x = gorrion_nucleo::voz::analizar(&x, Some(EngineID::ParakeetV3)).muestras;
        let texto = local
            .transcribir(&x, EngineID::ParakeetV3, Path::new(&modelo), None, "", &Corte::default())
            .unwrap();
        assert!(texto.split_whitespace().count() > 2, "{desde} {fin}: {texto:?}");
    }
}
