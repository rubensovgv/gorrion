use crate::idioma::InterfaceLanguage;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    time::Instant,
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EngineID {
    GroqTurbo,
    GroqLarge,
    OpenAI,
    ElevenLabs,
    Gemini,
    Deepgram,
    Mistral,
    ParakeetV3,
    WhisperTurbo,
    WhisperLarge,
    WhisperSmall,
    WhisperBase,
}

impl EngineID {
    pub const ALL: [Self; 12] = [
        Self::GroqTurbo,
        Self::GroqLarge,
        Self::OpenAI,
        Self::ElevenLabs,
        Self::Gemini,
        Self::Deepgram,
        Self::Mistral,
        Self::ParakeetV3,
        Self::WhisperTurbo,
        Self::WhisperLarge,
        Self::WhisperSmall,
        Self::WhisperBase,
    ];
    pub const LOCAL: [Self; 5] =
        [Self::ParakeetV3, Self::WhisperTurbo, Self::WhisperLarge, Self::WhisperSmall, Self::WhisperBase];

    pub fn is_cloud(self) -> bool {
        self.provider().is_some()
    }

    pub fn provider(self) -> Option<APIProvider> {
        match self {
            Self::GroqTurbo | Self::GroqLarge => Some(APIProvider::Groq),
            Self::OpenAI => Some(APIProvider::OpenAI),
            Self::ElevenLabs => Some(APIProvider::ElevenLabs),
            Self::Gemini => Some(APIProvider::Gemini),
            Self::Deepgram => Some(APIProvider::Deepgram),
            Self::Mistral => Some(APIProvider::Mistral),
            _ => None,
        }
    }

    pub fn raw(self) -> &'static str {
        match self {
            Self::GroqTurbo => "groqTurbo",
            Self::GroqLarge => "groqLarge",
            Self::OpenAI => "openAI",
            Self::ElevenLabs => "elevenLabs",
            Self::Gemini => "gemini",
            Self::Deepgram => "deepgram",
            Self::Mistral => "mistral",
            Self::ParakeetV3 => "parakeetV3",
            Self::WhisperTurbo => "whisperTurbo",
            Self::WhisperLarge => "whisperLarge",
            Self::WhisperSmall => "whisperSmall",
            Self::WhisperBase => "whisperBase",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.raw() == raw)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum APIProvider {
    Groq,
    OpenAI,
    ElevenLabs,
    Gemini,
    Deepgram,
    Mistral,
}

impl APIProvider {
    pub const ALL: [Self; 6] =
        [Self::Groq, Self::OpenAI, Self::ElevenLabs, Self::Gemini, Self::Deepgram, Self::Mistral];

    pub fn name(self) -> &'static str {
        match self {
            Self::Groq => "Groq",
            Self::OpenAI => "OpenAI",
            Self::ElevenLabs => "ElevenLabs",
            Self::Gemini => "Gemini",
            Self::Deepgram => "Deepgram",
            Self::Mistral => "Mistral",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ModelState {
    NotInstalled,
    FoundOnDisk(String),
    Downloading(f64),
    Verifying,
    Installed,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelInfo {
    pub id: EngineID,
    pub name: &'static str,
    pub size: u64,
    pub speed: u8,
    pub accuracy: u8,
    pub languages: &'static str,
    pub page: &'static str,
    pub state: ModelState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordingMode {
    Toggle,
    Hold,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DictationPhase {
    #[default]
    Idle,
    Starting,
    Recording { since: Instant, mode: RecordingMode },
    Transcribing { since: Instant, engine: EngineID },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RescueReason {
    Failed,
    Limit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpasted {
    Setting,
    Own,
    Elevated,
    Permission,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    Delivered { words: usize, pasted: bool, reason: Option<Unpasted>, fallback: Option<EngineID>, incomplete: bool },
    Cancelled(Uuid),
    NoSpeech,
    NoMicrophoneSignal,
    Failed { entry: Option<Uuid>, message: String, api: Option<EngineID> },
    AddedToDictionary(String),
    AlreadyInDictionary(String),
    NothingSelected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryStatus {
    Done,
    Cancelled,
    Failed,
    Pending,
    NeedsReview,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryEntry {
    pub id: Uuid,
    pub created: DateTime<Utc>,
    pub resolved: Option<DateTime<Utc>>,
    pub duration: f64,
    pub text: String,
    pub engine: Option<EngineID>,
    pub status: EntryStatus,
    pub error: Option<String>,
    pub app: Option<String>,
    pub processing: Option<f64>,
    pub has_audio: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryTerm {
    pub id: Uuid,
    pub term: String,
    #[serde(default)]
    pub sounds_like: Vec<String>,
    #[serde(default)]
    pub uses: u64,
    pub created_at: DateTime<Utc>,
}

impl DictionaryTerm {
    pub fn new(term: &str) -> Self {
        Self { id: Uuid::new_v4(), term: term.into(), sounds_like: Vec::new(), uses: 0, created_at: Utc::now() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayStat {
    pub day: NaiveDate,
    pub words: u64,
    pub seconds: f64,
    pub dictations: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub days: Vec<DayStat>,
    pub words_today: u64,
    pub words_month: u64,
    pub words_total: u64,
    pub words_local: u64,
    pub words_cloud: u64,
    pub seconds_total: f64,
    pub dictations_total: u64,
    pub current_streak: u64,
    pub best_streak: u64,
    pub words_per_minute: u64,
    pub seconds_saved: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutAction {
    Toggle,
    Hold,
    AddToDictionary,
    PasteLast,
    Cancel,
}

impl ShortcutAction {
    pub const ALL: [Self; 5] =
        [Self::Toggle, Self::Hold, Self::AddToDictionary, Self::PasteLast, Self::Cancel];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

impl Modifiers {
    pub fn any(self) -> bool {
        self.ctrl || self.alt || self.shift || self.meta
    }
}

/// ARQUITECTURA: `code` es la posición física de la tecla con los nombres del estándar W3C («KeyV», «Space»).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Shortcut {
    pub code: String,
    #[serde(default)]
    pub modifiers: Modifiers,
}

pub type Shortcuts = BTreeMap<ShortcutAction, Shortcut>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutProblem {
    UsedBySystem,
    UsedByOtherApp,
    Duplicated(ShortcutAction),
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackgroundAudio {
    Keep,
    #[default]
    Lower,
    Mute,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub interface_language: InterfaceLanguage,
    pub engine: EngineID,
    pub last_api_engine: EngineID,
    pub last_local_engine: Option<EngineID>,
    pub fallback_enabled: bool,
    pub rescue_with_api: bool,
    pub fallback_engine: Option<EngineID>,
    pub language: Option<String>,
    pub microphone_id: Option<String>,
    pub auto_paste: bool,
    pub remove_fillers: bool,
    pub trailing_space: bool,
    pub sounds: bool,
    pub sound_volume: f64,
    pub sound_name: String,
    pub background_audio: BackgroundAudio,
    pub launch_at_login: bool,
    pub history_limit: usize,
    pub hud_on_active_screen: bool,
    pub user_name: String,
    pub welcomed: bool,
    pub hud_style: String,
    pub accent: String,
    pub dark_bird: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            interface_language: InterfaceLanguage::System,
            engine: EngineID::GroqTurbo,
            last_api_engine: EngineID::GroqTurbo,
            last_local_engine: None,
            fallback_enabled: true,
            rescue_with_api: true,
            fallback_engine: None,
            language: Some("es".into()),
            microphone_id: None,
            auto_paste: true,
            remove_fillers: true,
            trailing_space: false,
            sounds: true,
            sound_volume: 0.5,
            sound_name: "gorrion".into(),
            background_audio: BackgroundAudio::Lower,
            launch_at_login: false,
            history_limit: 20,
            hud_on_active_screen: true,
            user_name: String::new(),
            welcomed: false,
            hud_style: "consola".into(),
            accent: "naranja".into(),
            dark_bird: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PermissionState {
    Granted,
    Denied,
    #[default]
    NotDetermined,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum APIKeyState {
    #[default]
    Missing,
    Checking,
    Valid,
    Invalid,
    Unverified,
}

/// ARQUITECTURA: lo que este escritorio permite. La interfaz lo dice; nunca lo simula.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub desktop: String,
    pub shortcuts: bool,
    pub hold: bool,
    pub cancel_key: bool,
    pub paste: bool,
    pub selection: bool,
    pub tray: bool,
    pub shortcuts_by_desktop: bool,
}

impl Default for Capabilities {
    fn default() -> Self {
        Self {
            desktop: String::new(),
            shortcuts: true,
            hold: true,
            cancel_key: true,
            paste: true,
            selection: true,
            tray: true,
            shortcuts_by_desktop: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Estado {
    pub phase: DictationPhase,
    pub notice: Option<Notice>,
    pub notice_id: u64,
    pub notices: Vec<(u64, Notice)>,
    pub rescue: Option<RescueReason>,
    pub testing_microphone: bool,
    pub history: Vec<HistoryEntry>,
    pub retranscribing: HashSet<Uuid>,
    pub playing: Option<Uuid>,
    pub playback: f64,
    pub stats: Stats,
    pub terms: Vec<DictionaryTerm>,
    pub models: Vec<ModelInfo>,
    pub settings: AppSettings,
    pub shortcuts: Shortcuts,
    pub shortcut_problems: BTreeMap<ShortcutAction, ShortcutProblem>,
    pub shortcut_labels: BTreeMap<ShortcutAction, String>,
    pub microphones: Vec<AudioDevice>,
    pub microphone_permission: PermissionState,
    pub paste_permission: PermissionState,
    pub api_keys: BTreeMap<APIProvider, APIKeyState>,
    pub importable_handy_terms: usize,
    pub capabilities: Capabilities,
}
