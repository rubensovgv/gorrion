use crate::orden::{Lista, Modelo, Orden};
use chrono::{Datelike, Duration, Local, Utc};
use gorrion_nucleo::{
    catalogo::Catalogo,
    contrato::*,
    idioma::{self, InterfaceLanguage, t},
    modelo::atajos_iniciales,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Instant,
};
use uuid::Uuid;

/// ARQUITECTURA: el modelo de mentira de las capturas. Ningún dato sale de nadie.
pub struct Demo {
    e: Mutex<Arc<Estado>>,
    reloj: Mutex<f64>,
}

fn onda_de(s: f64) -> f32 {
    ((s * 3.0).sin() * (s * 13.0).cos() * 0.6 + (s * 26.0).sin() * 0.25).abs() as f32 + 0.05
}

impl Demo {
    pub fn nueva(idioma: InterfaceLanguage) -> Self {
        idioma::usar(idioma);
        let mut e = Estado { shortcuts: atajos_iniciales(), importable_handy_terms: 12, ..Default::default() };
        e.settings.interface_language = idioma;
        e.microphones = vec![
            AudioDevice { id: "1".into(), name: t("Micrófono integrado", "Built-in microphone").into() },
            AudioDevice { id: "2".into(), name: t("Auriculares", "Headphones").into() },
        ];
        e.microphone_permission = PermissionState::Granted;
        e.paste_permission = PermissionState::Granted;
        e.api_keys = BTreeMap::from([
            (APIProvider::Groq, APIKeyState::Valid),
            (APIProvider::OpenAI, APIKeyState::Valid),
            (APIProvider::ElevenLabs, APIKeyState::Invalid),
            (APIProvider::Deepgram, APIKeyState::Unverified),
            (APIProvider::Gemini, APIKeyState::Missing),
            (APIProvider::Mistral, APIKeyState::Missing),
        ]);
        e.history = historial();
        let palabras = "Kubernetes Figma Supabase Parakeet UI A/B API Shopify GitHub Claude Notion Klaviyo Vercel Groq Whisper AirPods Gorrión MacBook CoreML Webflow Canva Slack Swift Postgres Astro Docker Linear Blender";
        e.terms = palabras
            .split(' ')
            .enumerate()
            .map(|(i, p)| DictionaryTerm { uses: 90 - i as u64 * 3, ..DictionaryTerm::new(p) })
            .collect();
        e.stats = totales();
        let estados = [
            ModelState::Installed,
            ModelState::FoundOnDisk("Handy".into()),
            ModelState::Downloading(0.48),
            ModelState::NotInstalled,
            ModelState::Failed(t("Sin conexión", "No connection").into()),
        ];
        e.models = Catalogo::nuevo(&std::env::temp_dir().join("gorrion-demo")).modelos();
        for (m, s) in e.models.iter_mut().zip(estados) {
            m.state = s;
        }
        Self { e: Mutex::new(Arc::new(e)), reloj: Mutex::new(0.0) }
    }

    pub fn cambiar(&self, f: impl FnOnce(&mut Estado)) {
        f(Arc::make_mut(&mut self.e.lock().unwrap()));
    }

    pub fn hora(&self, s: f64) {
        *self.reloj.lock().unwrap() = s;
    }

    pub fn avisar(&self, n: Option<Notice>) {
        self.cambiar(|e| {
            e.notice_id += 1;
            e.notices.extend(n.clone().map(|n| (e.notice_id, n)));
            e.notice = n;
        });
    }
}

fn historial() -> Vec<HistoryEntry> {
    let textos = [
        t("Mañana revisamos las fotos del catálogo antes de subirlas.", "Let's go over the catalogue photos tomorrow before we upload them."),
        t("Pásame el enlace de la presentación cuando puedas.", "Send me the link to the deck when you can."),
        t("La portada necesita un poco más de aire.", "The cover needs a little more breathing room."),
        t("He dejado los bocetos en la carpeta compartida.", "I left the sketches in the shared folder."),
        t("¿Puedes confirmar la reunión del jueves?", "Can you confirm Thursday's meeting?"),
        t("Me gusta más la versión con el fondo claro.", "I prefer the version with the light background."),
        t("Hay que revisar el formulario de contacto.", "We need to check the contact form."),
        t("Guarda una copia antes de cambiar el titular.", "Save a copy before you change the headline."),
        t("La prueba termina el viernes a las seis.", "The trial ends on Friday at six."),
        t("El pedido ya ha salido del taller.", "The order has left the workshop."),
        t("Vamos a preparar tres vídeos para la semana que viene.", "Let's get three videos ready for next week."),
        t("Acuérdate de pedir las muestras.", "Remember to order the samples."),
        t("La segunda foto queda mejor en móvil.", "The second photo looks better on mobile."),
        t("Te mando la última versión por correo.", "I'll email you the latest version."),
    ];
    let apps = [t("Notas", "Notes"), "Firefox", t("Mensajes", "Messages")];
    textos
        .into_iter()
        .enumerate()
        .map(|(i, texto)| {
            let status = match i {
                3 => EntryStatus::Failed,
                6 => EntryStatus::Cancelled,
                9 => EntryStatus::Pending,
                11 => EntryStatus::NeedsReview,
                _ => EntryStatus::Done,
            };
            let hecho = matches!(status, EntryStatus::Done | EntryStatus::NeedsReview);
            HistoryEntry {
                id: Uuid::from_u128(i as u128 + 1),
                created: Utc::now() - Duration::seconds((i * i * 1600) as i64),
                resolved: None,
                duration: (i + 5) as f64,
                text: if hecho { texto.into() } else { String::new() },
                engine: Some(if i % 2 == 0 { EngineID::GroqTurbo } else { EngineID::ParakeetV3 }),
                status,
                error: (status == EntryStatus::Failed).then(|| t("Sin conexión", "No connection").into()),
                app: Some(apps[i % 3].into()),
                processing: Some(0.68),
                has_audio: true,
            }
        })
        .collect()
}

fn totales() -> Stats {
    let hoy = Local::now().date_naive();
    let mut s = Stats::default();
    for i in (0..182u64).rev() {
        let day = hoy - Duration::days(i as i64);
        let words = if i % 13 == 9 { 0 } else { (i * 793 + 728) % 2300 };
        s.days.push(DayStat { day, words, seconds: words as f64 * 0.45, dictations: words / 24 });
        s.words_total += words;
        s.seconds_total += words as f64 * 0.45;
        s.dictations_total += words / 24;
        if (day.year(), day.month()) == (hoy.year(), hoy.month()) {
            s.words_month += words;
        }
    }
    s.words_today = 728;
    s.words_cloud = s.words_total * 2 / 3;
    s.words_local = s.words_total - s.words_cloud;
    s.current_streak = 9;
    s.best_streak = 12;
    s.words_per_minute = 133;
    s.seconds_saved = s.words_total as f64 * 1.5 - s.seconds_total;
    s
}

impl Modelo for Demo {
    fn estado(&self) -> Arc<Estado> {
        self.e.lock().unwrap().clone()
    }

    fn niveles(&self, cuantos: usize) -> Vec<f32> {
        let s = *self.reloj.lock().unwrap() + 100.0;
        (0..cuantos).map(|i| onda_de(s - (cuantos - i) as f64 * 0.035)).collect()
    }

    fn onda(&self, _: Uuid, cubos: usize, lista: Lista) {
        lista(self.niveles(cubos));
    }

    fn ordenar(&self, orden: Orden) {
        self.cambiar(|e| match orden {
            Orden::EmpezarOParar => {
                e.phase = match e.phase {
                    DictationPhase::Recording { .. } => DictationPhase::Idle,
                    _ => DictationPhase::Recording { since: Instant::now(), mode: RecordingMode::Toggle },
                }
            }
            Orden::Ajustar(f) => {
                f(&mut e.settings);
                idioma::usar(e.settings.interface_language);
            }
            Orden::Reproducir(id) => e.playing = (e.playing != Some(id)).then_some(id),
            Orden::Saltar(f) => e.playback = f,
            Orden::ProbarMicrofono => e.testing_microphone = !e.testing_microphone,
            Orden::Borrar(id) => e.history.retain(|h| h.id != id),
            _ => {}
        });
    }
}
