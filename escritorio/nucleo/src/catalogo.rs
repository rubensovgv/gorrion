use crate::{
    contrato::{EngineID, ModelInfo, ModelState},
    fallo::{Corte, Fallo, Res},
    idioma::t,
    red::Red,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Clone, Debug)]
pub struct Archivo {
    pub nombre: String,
    pub bytes: u64,
    pub huella: String,
    pub url: String,
}

const WHISPER: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/";
const PARAKEET: &str =
    "https://huggingface.co/ggml-org/parakeet-GGUF/resolve/35156454d1a39de06863303dd209fd2bed6ee079/";

impl EngineID {
    pub fn archivo(self) -> Option<Archivo> {
        let (base, nombre, bytes, huella) = match self {
            Self::ParakeetV3 => (
                PARAKEET,
                "ggml-parakeet-tdt-0.6b-v3-q8_0.bin",
                668_757_119,
                "4d64e9e96c2792186d072fde0034df0ad670cf680a2f53069052ead827fd600e",
            ),
            Self::WhisperTurbo => (
                WHISPER,
                "ggml-large-v3-turbo-q5_0.bin",
                574_041_195,
                "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
            ),
            Self::WhisperLarge => (
                WHISPER,
                "ggml-large-v3-q5_0.bin",
                1_081_140_203,
                "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1",
            ),
            Self::WhisperSmall => (
                WHISPER,
                "ggml-small.bin",
                487_601_967,
                "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
            ),
            Self::WhisperBase => (
                WHISPER,
                "ggml-base.bin",
                147_951_465,
                "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
            ),
            _ => return None,
        };
        Some(Archivo { nombre: nombre.into(), bytes, huella: huella.into(), url: format!("{base}{nombre}") })
    }
}

impl Archivo {
    pub fn valido(&self, archivo: &Path, corte: &Corte) -> bool {
        let Ok(mut f) = File::open(archivo) else { return false };
        if f.metadata().map(|m| m.len()).unwrap_or(0) != self.bytes {
            return false;
        }
        let mut suma = Sha256::new();
        let mut trozo = vec![0; 1 << 20];
        loop {
            match f.read(&mut trozo) {
                Ok(0) => break,
                Ok(n) => suma.update(&trozo[..n]),
                Err(_) => return false,
            }
            if corte.cortado() {
                return false;
            }
        }
        suma.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() == self.huella
    }
}

#[derive(Clone)]
pub struct Catalogo {
    pub raiz: PathBuf,
    pub prueba: Option<Archivo>,
}

impl Catalogo {
    pub fn nuevo(raiz: &Path) -> Self {
        Self { raiz: raiz.into(), prueba: None }
    }

    fn archivo(&self, id: EngineID) -> Option<Archivo> {
        self.prueba.clone().or_else(|| id.archivo())
    }

    pub fn carpeta(&self, id: EngineID) -> PathBuf {
        self.raiz.join("Models").join(id.raw())
    }

    fn parcial(&self, id: EngineID) -> PathBuf {
        self.raiz.join("Models").join(format!("{}.partial", id.raw()))
    }

    pub fn ruta(&self, id: EngineID) -> PathBuf {
        self.carpeta(id).join(self.archivo(id).map(|a| a.nombre).unwrap_or_default())
    }

    fn origen(&self, a: &Archivo) -> Option<PathBuf> {
        let datos = dirs::data_dir();
        let casa = dirs::home_dir();
        [
            datos.as_ref().map(|d| d.join("com.pais.handy/models")),
            datos.map(|d| d.join("Handy/models")),
            casa.as_ref().map(|c| c.join(".cache/whisper.cpp")),
            casa.map(|c| c.join("whisper.cpp/models")),
        ]
        .into_iter()
        .flatten()
        .map(|c| c.join(&a.nombre))
        .find(|r| fs::metadata(r).is_ok_and(|m| m.len() == a.bytes))
    }

    pub fn instalados(&self) -> Vec<EngineID> {
        EngineID::LOCAL
            .into_iter()
            .filter(|&id| self.archivo(id).is_some_and(|a| self.carpeta(id).join(&a.nombre).exists()))
            .collect()
    }

    pub fn modelos(&self) -> Vec<ModelInfo> {
        EngineID::LOCAL
            .into_iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let a = self.archivo(id)?;
                let p = id == EngineID::ParakeetV3;
                let state = if self.carpeta(id).join(&a.nombre).exists() {
                    ModelState::Installed
                } else if let Some(o) = self.origen(&a) {
                    ModelState::FoundOnDisk(
                        o.parent()
                            .and_then(|c| c.file_name())
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    )
                } else {
                    ModelState::NotInstalled
                };
                Some(ModelInfo {
                    id,
                    name: [
                        "Parakeet V3",
                        "Whisper Large V3 Turbo",
                        "Whisper Large V3",
                        "Whisper Small",
                        "Whisper Base",
                    ][i],
                    size: a.bytes,
                    speed: [5, 2, 1, 3, 4][i],
                    accuracy: [3, 3, 3, 2, 1][i],
                    languages: if p { t("25 idiomas", "25 languages") } else { t("99 idiomas", "99 languages") },
                    page: if p {
                        "https://huggingface.co/ggml-org/parakeet-GGUF"
                    } else {
                        "https://huggingface.co/ggerganov/whisper.cpp"
                    },
                    state,
                })
            })
            .collect()
    }

    pub fn descargado(&self, id: EngineID) -> u64 {
        self.archivo(id)
            .map(|a| fs::metadata(self.parcial(id).join(&a.nombre)).map(|m| m.len()).unwrap_or(0).min(a.bytes))
            .unwrap_or(0)
    }

    pub fn instalar(&self, id: EngineID, red: &dyn Red, corte: &Corte, avance: &dyn Fn(ModelState)) -> Res<()> {
        let a = self.archivo(id).ok_or_else(|| Fallo::di(t("Modelo desconocido", "Unknown model")))?;
        if self.ruta(id).exists() {
            return Ok(());
        }
        let parcial = self.parcial(id);
        fs::create_dir_all(&parcial)?;
        let destino = parcial.join(&a.nombre);
        avance(ModelState::Downloading(self.descargado(id) as f64 / a.bytes as f64));
        if !destino.exists() {
            if let Some(o) = self.origen(&a).filter(|o| a.valido(o, corte)) {
                fs::copy(o, &destino)?;
            }
        }
        corte.comprobar()?;
        if self.descargado(id) < a.bytes {
            self.bajar(&a, &destino, red, corte, avance)?;
        }
        corte.comprobar()?;
        avance(ModelState::Verifying);
        let bueno = a.valido(&destino, corte);
        corte.comprobar()?;
        if !bueno {
            fs::remove_file(&destino)?;
            return Err(Fallo::di(t("El archivo está dañado", "Corrupt file")));
        }
        let carpeta = self.carpeta(id);
        if carpeta.exists() {
            fs::remove_dir_all(&carpeta)?;
        }
        fs::rename(&parcial, &carpeta)?;
        Ok(())
    }

    fn bajar(
        &self, a: &Archivo, destino: &Path, red: &dyn Red, corte: &Corte, avance: &dyn Fn(ModelState),
    ) -> Res<()> {
        let mut f = OpenOptions::new().create(true).write(true).truncate(false).open(destino)?;
        let mut offset = f.seek(SeekFrom::End(0))?;
        let mut cortes = 0;
        let mut ultimo = Instant::now();
        let sin_red = || Fallo::di(t("Sin conexión", "No connection"));
        while offset < a.bytes {
            let mut flujo = red.abrir(&a.url, offset).map_err(|_| sin_red())?;
            match flujo.codigo {
                206 if flujo.rango.as_deref().is_some_and(|r| r.starts_with(&format!("bytes {offset}-"))) => {}
                200 => {
                    f.set_len(0)?;
                    offset = f.seek(SeekFrom::Start(0))?;
                }
                _ => return Err(Fallo::di(t("Falló la descarga", "Download failed"))),
            }
            let antes = offset;
            let mut trozo = vec![0; 1 << 16];
            loop {
                corte.comprobar()?;
                match flujo.datos.read(&mut trozo) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if offset + n as u64 > a.bytes {
                            return Err(Fallo::di(t("Tamaño incorrecto", "Wrong file size")));
                        }
                        f.write_all(&trozo[..n])?;
                        offset += n as u64;
                        if ultimo.elapsed().as_millis() >= 125 {
                            ultimo = Instant::now();
                            avance(ModelState::Downloading(offset as f64 / a.bytes as f64));
                        }
                    }
                }
            }
            cortes = if offset > antes { 0 } else { cortes + 1 };
            if offset < a.bytes {
                if cortes >= 3 {
                    return Err(Fallo::di(t("Descarga incompleta", "Incomplete download")));
                }
                corte.esperar(1.0)?;
            }
        }
        f.sync_all()?;
        Ok(())
    }
}
