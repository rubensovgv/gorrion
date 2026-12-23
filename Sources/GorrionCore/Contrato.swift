import Foundation
import Observation

public enum EngineID: String, Codable, CaseIterable, Sendable, Identifiable {
    case groqTurbo, groqLarge
    case openAI, elevenLabs, gemini, deepgram, mistral
    case parakeetV3, whisperTurbo, whisperLarge, whisperSmall, whisperBase
    public var id: String { rawValue }
    public static let localPreference: [EngineID] = [.whisperTurbo, .parakeetV3, .whisperLarge, .whisperSmall, .whisperBase]
    public var isCloud: Bool { provider != nil }
    public var provider: APIProvider? {
        switch self {
        case .groqTurbo, .groqLarge: .groq
        case .openAI: .openAI
        case .elevenLabs: .elevenLabs
        case .gemini: .gemini
        case .deepgram: .deepgram
        case .mistral: .mistral
        case .parakeetV3, .whisperTurbo, .whisperLarge, .whisperSmall, .whisperBase: nil
        }
    }
}

public enum APIProvider: String, Codable, CaseIterable, Sendable, Identifiable {
    case groq, openAI, elevenLabs, gemini, deepgram, mistral
    public var id: String { rawValue }
}

public enum ModelState: Equatable, Sendable {
    case notInstalled
    case foundOnDisk(source: String)
    case downloading(progress: Double)
    case verifying
    case installed
    case failed(message: String)
}

public struct ModelInfo: Identifiable, Equatable, Sendable {
    public let id: EngineID
    public let name: String
    public let sizeBytes: Int64
    public let speed: Int
    public let accuracy: Int
    public let languages: String
    public let pageURL: URL
    public var state: ModelState
    public init(id: EngineID, name: String, sizeBytes: Int64, speed: Int, accuracy: Int, languages: String, pageURL: URL, state: ModelState) {
        self.id = id; self.name = name; self.sizeBytes = sizeBytes; self.speed = speed
        self.accuracy = accuracy; self.languages = languages; self.pageURL = pageURL; self.state = state
    }
}

public enum RecordingMode: Sendable, Equatable { case toggle, hold }

public enum DictationPhase: Equatable, Sendable {
    case idle
    case starting
    case recording(since: Date, mode: RecordingMode)
    case transcribing(since: Date, engine: EngineID)
}

public enum RescueReason: Sendable, Equatable { case failed, limit }

public enum Notice: Equatable, Sendable {
    case delivered(words: Int, pasted: Bool, fallback: EngineID?, incomplete: Bool)
    case cancelled(entryID: UUID)
    case noSpeech
    case noMicrophoneSignal
    case failed(entryID: UUID?, message: String, api: EngineID? = nil)
    case addedToDictionary(term: String)
    case alreadyInDictionary(term: String)
    case nothingSelected
}

public enum EntryStatus: String, Codable, Sendable { case done, cancelled, failed, pending, needsReview }

public struct HistoryEntry: Identifiable, Equatable, Sendable {
    public let id: UUID
    public var createdAt: Date
    var resolvedAt: Date?
    public var duration: TimeInterval
    public var text: String
    public var engine: EngineID?
    public var status: EntryStatus
    public var errorMessage: String?
    public var appName: String?
    public var processingTime: TimeInterval?
    public var hasAudio: Bool
    public init(id: UUID, createdAt: Date, duration: TimeInterval, text: String, engine: EngineID?, status: EntryStatus, errorMessage: String?, appName: String?, processingTime: TimeInterval?, hasAudio: Bool) {
        self.id = id; self.createdAt = createdAt; self.duration = duration; self.text = text
        self.engine = engine; self.status = status; self.errorMessage = errorMessage
        self.appName = appName; self.processingTime = processingTime; self.hasAudio = hasAudio
    }
}

public struct DictionaryTerm: Identifiable, Equatable, Codable, Sendable {
    public let id: UUID
    public var term: String
    public var soundsLike: [String]
    public var uses: Int
    public var createdAt: Date
    public init(id: UUID = UUID(), term: String, soundsLike: [String] = [], uses: Int = 0, createdAt: Date = .now) {
        self.id = id; self.term = term; self.soundsLike = soundsLike; self.uses = uses; self.createdAt = createdAt
    }
}

public struct DayStat: Identifiable, Equatable, Sendable {
    public let day: Date
    public var words: Int
    public var seconds: TimeInterval
    public var dictations: Int
    public var id: Date { day }
    public init(day: Date, words: Int, seconds: TimeInterval, dictations: Int) {
        self.day = day; self.words = words; self.seconds = seconds; self.dictations = dictations
    }
}

public struct Stats: Equatable, Sendable {
    public var days: [DayStat] = []
    public var wordsToday = 0
    public var wordsThisMonth = 0
    public var wordsTotal = 0
    public var wordsLocal = 0
    public var wordsCloud = 0
    public var secondsTotal: TimeInterval = 0
    public var dictationsTotal = 0
    public var currentStreak = 0
    public var bestStreak = 0
    public var wordsPerMinute = 0
    public var secondsSaved: TimeInterval = 0
    public init() {}
}

public enum ShortcutAction: String, Codable, CaseIterable, Sendable, Identifiable {
    case toggle, hold, addToDictionary, pasteLast, cancel
    public var id: String { rawValue }
}

public struct Shortcut: Codable, Equatable, Hashable, Sendable {
    public var keyCode: UInt16?
    public var modifiers: UInt
    public init(keyCode: UInt16?, modifiers: UInt) { self.keyCode = keyCode; self.modifiers = modifiers }
}

public enum ShortcutProblem: Equatable, Sendable {
    case usedBySystem
    case usedByOtherApp
    case duplicated(with: ShortcutAction)
}

public struct AudioDevice: Identifiable, Equatable, Hashable, Sendable {
    public let id: String
    public let name: String
    public init(id: String, name: String) { self.id = id; self.name = name }
}

public enum BackgroundAudio: String, Codable, Sendable, CaseIterable { case keep, lower, mute }

public struct AppSettings: Codable, Equatable, Sendable {
    public var interfaceLanguage: InterfaceLanguage = .system
    public var engine: EngineID = .groqTurbo
    public var lastAPIEngine: EngineID = .groqTurbo
    public var lastLocalEngine: EngineID? = nil
    public var fallbackEnabled = true
    public var rescueWithAPI = true
    public var fallbackEngine: EngineID? = nil
    public var language: String? = "es"
    public var microphoneID: String? = nil
    public var alwaysReady = false
    public var autoPaste = true
    public var removeFillers = true
    public var trailingSpace = false
    public var sounds = true
    public var soundVolume = 0.5
    public var soundName = "gorrion"
    public var backgroundAudio: BackgroundAudio = .lower
    public var launchAtLogin = false
    public var historyLimit = 20
    public var hudOnActiveScreen = true
    public var userName = ""
    public var welcomed = false
    public var hudStyle = "consola"
    public var accent = "naranja"
    public var darkBird = false
    public init() {}
}

public enum PermissionState: Sendable, Equatable { case granted, denied, notDetermined }

public enum APIKeyState: Equatable, Sendable { case missing, checking, valid, invalid, unverified }

public protocol AudioMeter: AnyObject, Sendable {
    /// ARQUITECTURA: lectura sin bloqueo desde el bucle de dibujo; no pasa por Observation para no redibujar SwiftUI a 60 Hz.
    func levels(count: Int) -> [Float]
    var level: Float { get }
}

@MainActor
public protocol GorrionModel: AnyObject, Observable {
    var testingMicrophone: Bool { get }
    var rescue: RescueReason? { get }
    func loadAPIKeys()
    func toggleMicrophoneTest()
    var phase: DictationPhase { get }
    var notice: Notice? { get }
    var noticeID: Int { get }
    var meter: any AudioMeter { get }

    var history: [HistoryEntry] { get }
    var retranscribing: Set<UUID> { get }
    var playingEntry: UUID? { get }
    var playbackProgress: Double { get }
    var stats: Stats { get }
    var terms: [DictionaryTerm] { get }
    var models: [ModelInfo] { get }
    var settings: AppSettings { get set }
    var shortcuts: [ShortcutAction: Shortcut] { get }
    var shortcutProblems: [ShortcutAction: ShortcutProblem] { get }
    var microphones: [AudioDevice] { get }
    var microphonePermission: PermissionState { get }
    var accessibilityPermission: PermissionState { get }
    var apiKeys: [APIProvider: APIKeyState] { get }
    var importableHandyTerms: Int { get }

    var outputFactor: Float { get }
    func outputRestored() async
    func startOrStop()
    func finish()
    func cancel()
    func dismissNotice()

    func copyLast()
    func pasteLast()
    func copy(_ id: UUID)
    func retranscribe(_ id: UUID, with engine: EngineID?)
    func togglePlayback(_ id: UUID)
    func seekPlayback(to fraction: Double)
    func delete(_ id: UUID)
    func waveform(for id: UUID, buckets: Int) async -> [Float]

    @discardableResult func addTerm(_ term: String, soundsLike: [String]) -> Bool
    func updateTerm(_ term: DictionaryTerm)
    func deleteTerm(_ id: UUID)
    func importHandyTerms()

    func install(_ id: EngineID)
    func cancelInstall(_ id: EngineID)
    func uninstall(_ id: EngineID)

    func setShortcut(_ shortcut: Shortcut?, for action: ShortcutAction)
    func beginCapturingShortcut()
    func endCapturingShortcut()

    func setAPIKey(_ key: String, for provider: APIProvider) async
    func removeAPIKey(for provider: APIProvider)
    func requestMicrophone() async
    func requestAccessibility()
    func refreshPermissions()
}
