use crate::{
    contrato::{APIProvider, AppSettings, EngineID, EntryStatus, HistoryEntry},
    fallo::{Fallo, Res},
    idioma::t,
};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ficha {
    id: Uuid,
    date: DateTime<Utc>,
    duration: f64,
    text: String,
    engine: Option<EngineID>,
    status: EntryStatus,
    error: Option<String>,
    app: Option<String>,
    time: Option<f64>,
    resolved_at: Option<DateTime<Utc>>,
}

impl From<&HistoryEntry> for Ficha {
    fn from(e: &HistoryEntry) -> Self {
        Self {
            id: e.id,
            date: e.created,
            duration: e.duration,
            text: e.text.clone(),
            engine: e.engine,
            status: e.status,
            error: e.error.as_deref().map(codigo),
            app: e.app.clone(),
            time: e.processing,
            resolved_at: e.resolved,
        }
    }
}

pub struct Almacen {
    pub raiz: PathBuf,
    db: Connection,
}

impl Almacen {
    pub fn abrir(raiz: &Path) -> Res<Self> {
        std::fs::create_dir_all(raiz)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(raiz, std::fs::Permissions::from_mode(0o700));
        }
        let archivo = raiz.join("Gorrion.sqlite");
        let existia = archivo.exists();
        let db = Connection::open(&archivo)?;
        db.busy_timeout(Duration::from_secs(1))?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA cache_size = -256;
             PRAGMA temp_store = MEMORY;
             CREATE TABLE IF NOT EXISTS state (name TEXT PRIMARY KEY, value BLOB NOT NULL)",
        )?;
        let yo = Self { raiz: raiz.into(), db };
        if !existia {
            yo.guardar("settings", &AppSettings::default())?;
        }
        Ok(yo)
    }

    pub fn audio(&self, id: Uuid) -> PathBuf {
        self.raiz.join(format!("{id}.pcm"))
    }

    pub fn guardar<T: Serialize + ?Sized>(&self, nombre: &str, valor: &T) -> Res<()> {
        Self::escribir(&self.db, nombre, valor)
    }

    fn escribir<T: Serialize + ?Sized>(db: &Connection, nombre: &str, valor: &T) -> Res<()> {
        db.execute("INSERT OR REPLACE INTO state VALUES (?1, ?2)", params![nombre, serde_json::to_vec(valor)?])?;
        Ok(())
    }

    fn crudo(&self, nombre: &str) -> Res<Option<Vec<u8>>> {
        Ok(self
            .db
            .query_row("SELECT CAST(value AS BLOB) FROM state WHERE name = ?1", [nombre], |f| f.get(0))
            .optional()?)
    }

    pub fn leer<T: DeserializeOwned>(&self, nombre: &str, si_no: T) -> Res<T> {
        match self.crudo(nombre)? {
            Some(datos) => Ok(serde_json::from_slice(&datos)?),
            None => Ok(si_no),
        }
    }

    pub fn ajustes(&self) -> Res<AppSettings> {
        match self.crudo("settings")? {
            Some(datos) => migrar(&datos),
            None => Ok(AppSettings { welcomed: true, ..AppSettings::default() }),
        }
    }

    pub fn historial(&self) -> Res<Vec<HistoryEntry>> {
        let Some(datos) = self.crudo("history")? else { return Ok(Vec::new()) };
        let mut vistos = HashSet::new();
        let mut valida = |f: &Ficha| f.duration >= 0.0 && f.duration.is_finite() && vistos.insert(f.id);
        let entera: Option<Vec<Ficha>> =
            serde_json::from_slice(&datos).ok().filter(|l: &Vec<Ficha>| l.iter().all(&mut valida));
        let fichas = match entera {
            Some(l) => l,
            None => {
                self.db.execute(
                    "INSERT INTO state SELECT ?1, value FROM state WHERE name = 'history'",
                    [format!("damaged-{}", Uuid::new_v4())],
                )?;
                let sueltas: Vec<Value> = serde_json::from_slice(&datos).unwrap_or_default();
                let mut vistos = HashSet::new();
                sueltas
                    .into_iter()
                    .filter_map(|v| serde_json::from_value::<Ficha>(v).ok())
                    .filter(|f| f.duration >= 0.0 && f.duration.is_finite() && vistos.insert(f.id))
                    .collect()
            }
        };
        Ok(fichas
            .into_iter()
            .map(|f| HistoryEntry {
                has_audio: self.audio(f.id).exists(),
                id: f.id,
                created: f.date,
                resolved: f.resolved_at,
                duration: f.duration,
                text: f.text,
                engine: f.engine,
                status: f.status,
                error: f.error.as_deref().map(etiqueta),
                app: f.app,
                processing: f.time,
            })
            .collect())
    }

    pub fn guardar_historial<T: Serialize>(
        &mut self, entradas: &[HistoryEntry], totales: &T, borrar: Option<&HashSet<Uuid>>,
    ) -> Res<()> {
        let fichas: Vec<Ficha> = entradas.iter().map(Ficha::from).collect();
        let tx = self.db.transaction()?;
        Self::escribir(&tx, "history", &fichas)?;
        Self::escribir(&tx, "totals", totales)?;
        if let Some(borrar) = borrar {
            Self::escribir(&tx, "deleting", borrar)?;
        }
        tx.commit()?;
        Ok(())
    }
}

fn migrar(datos: &[u8]) -> Res<AppSettings> {
    let mut s: AppSettings = match serde_json::from_slice(datos) {
        Ok(s) => s,
        Err(_) => {
            let Value::Object(campos) = serde_json::from_slice(datos)? else { return Err(Fallo::guardar()) };
            let mut base = serde_json::to_value(AppSettings { welcomed: true, ..AppSettings::default() })?;
            for (k, v) in campos {
                let mut candidata = base.clone();
                candidata[&k] = v;
                if serde_json::from_value::<AppSettings>(candidata.clone()).is_ok() {
                    base = candidata;
                }
            }
            serde_json::from_value(base)?
        }
    };
    if !(1..=10000).contains(&s.history_limit) {
        s.history_limit = 20;
    }
    s.fallback_engine = s.fallback_engine.filter(|e| !e.is_cloud());
    s.language = s.language.filter(|l| {
        (2..=8).contains(&l.chars().count()) && l.chars().all(|c| c.is_alphabetic() || c == '-')
    });
    s.sound_volume = if s.sound_volume.is_finite() { s.sound_volume.clamp(0.0, 1.0) } else { 0.5 };
    Ok(s)
}

const ETIQUETAS: [(&str, &str, &str); 22] = [
    ("missingKey", "Sin clave", "Key missing"),
    ("noVoice", "No se detectó voz", "No speech detected"),
    ("empty", "Sin texto", "Empty transcript"),
    ("offline", "Sin conexión", "No connection"),
    ("timeout", "Se agotó el tiempo", "Transcription timed out"),
    ("failed", "No se pudo completar la operación", "Operation failed"),
    ("noAudio", "No llega audio", "No audio received"),
    ("space", "Queda poco espacio", "Low disk space"),
    ("microphone", "Sin micrófono", "No microphone"),
    ("permission", "Permite el acceso al micrófono", "Allow microphone access"),
    ("open", "No se pudo iniciar la grabación", "Recording could not start"),
    ("whisper", "Whisper no terminó", "Whisper did not finish"),
    ("model", "El modelo no terminó", "The model did not finish"),
    ("modelLoad", "No se pudo abrir el modelo", "Could not open the model"),
    ("save", "No se pudo guardar el historial", "Could not save history"),
    ("limit", "Límite alcanzado", "Rate limit reached"),
    ("credit", "Sin saldo", "No credit left"),
    ("key", "Clave rechazada", "Key rejected"),
    ("audio", "Audio rechazado", "Audio rejected"),
    ("response", "Respuesta incorrecta", "Invalid response"),
    ("unavailable", "No responde", "No response"),
    ("emptyAudio", "Audio vacío", "Empty audio"),
];

pub fn codigo(valor: &str) -> String {
    for p in APIProvider::ALL {
        let n = p.name();
        if let Some(resto) = valor.strip_prefix(n) {
            if resto == " sin clave" || resto == " key missing" {
                return format!("{n} · missingKey");
            }
        }
    }
    let (antes, ultimo) = valor.rsplit_once(" · ").map_or(("", valor), |(a, b)| (a, b));
    match ETIQUETAS.iter().find(|(_, es, en)| *es == ultimo || *en == ultimo) {
        Some((k, _, _)) if antes.is_empty() => k.to_string(),
        Some((k, _, _)) => format!("{antes} · {k}"),
        None => valor.into(),
    }
}

pub fn etiqueta(valor: &str) -> String {
    let c = codigo(valor);
    let (antes, ultimo) = c.rsplit_once(" · ").map_or(("", c.as_str()), |(a, b)| (a, b));
    match ETIQUETAS.iter().find(|(k, _, _)| *k == ultimo) {
        Some((_, es, en)) if antes.is_empty() => t(es, en).into(),
        Some((_, es, en)) => format!("{antes} · {}", t(es, en)),
        None => valor.into(),
    }
}
