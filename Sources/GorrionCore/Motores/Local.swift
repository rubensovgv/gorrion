internal import CWhisper
import FluidAudio
import Foundation
import Synchronization

struct UncertainSpeech: Error { let text: String }
private final class StopFlag: Sendable {
  let cancelled = Atomic<Bool>(false)
  let deadline: Double
  init(_ count: Int) {
    deadline = Date.timeIntervalSinceReferenceDate + max(25, Double(count) / 8000)
  }
}

private final class Whisper {
  let ctx: OpaquePointer
  init(_ path: String) throws {
    _ = Voice.quiet
    var config = whisper_context_default_params()
    config.use_gpu = true
    config.flash_attn = true
    guard let c = whisper_init_from_file_with_params(path, config) else {
      throw Failure(t("No se pudo abrir Whisper", "Could not open Whisper"))
    }
    ctx = c
  }
  deinit { whisper_free(ctx) }
  func run(
    _ x: [Float], language: String?, prompt: String, flag: StopFlag, full: Bool = false,
    checkEnd: Bool = true
  )
    throws -> String
  {
    var p = whisper_full_default_params(WHISPER_SAMPLING_GREEDY)
    p.print_progress = false
    p.print_realtime = false
    p.print_timestamps = false
    p.print_special = false
    p.no_context = true
    p.temperature = full ? 0.4 : 0
    p.temperature_inc = 0.2
    p.n_threads = 4
    p.abort_callback_user_data = Unmanaged.passUnretained(flag).toOpaque()
    p.abort_callback = { ptr in
      let flag = Unmanaged<StopFlag>.fromOpaque(ptr!).takeUnretainedValue()
      return flag.cancelled.load(ordering: .relaxed)
        || Date.timeIntervalSinceReferenceDate > flag.deadline
    }
    let status = (language ?? "auto").withCString { lang in
      prompt.withCString { hint in
        p.language = lang
        p.initial_prompt = prompt.isEmpty ? nil : hint
        return whisper_full(ctx, p, x, Int32(x.count))
      }
    }
    guard status == 0 else { throw Failure(t("Whisper no terminó", "Whisper did not finish")) }
    let segments = 0..<whisper_full_n_segments(ctx)
    var uncertain = false
    var verify = false
    let frames = Voice.probabilities(x)
    let text = segments.compactMap { i -> String? in
      let raw = String(cString: whisper_full_get_segment_text(ctx, i))
      let start = max(0, min(frames.count, Int(whisper_full_get_segment_t0(ctx, i)) * 160 / 512))
      let end = max(
        start, min(frames.count, Int(whisper_full_get_segment_t1(ctx, i)) * 160 / 512 + 1))
      let count = whisper_full_n_tokens(ctx, i)
      let scores = (0..<count).map { whisper_full_get_token_data(ctx, i, $0).plog }
      let average = scores.reduce(0, +) / Float(max(1, count))
      let silence = whisper_full_get_segment_no_speech_prob(ctx, i)
      let voiced = frames[start..<end].count { $0 > 0.12 }
      if !frames.isEmpty && voiced == 0 && end > start + 6 {
        let nearby = frames[max(0, start - 15)..<min(frames.count, end + 15)]
        if silence > 0.65 && average < -0.8 && nearby.allSatisfy({ $0 < 0.05 }) {
          return nil
        }
        uncertain = true
      }
      if i == segments.last, average < -0.35 { verify = true }
      if (average < -1 || silence > 0.8) && voiced < 8 { uncertain = true }
      return raw
    }.joined()
    if verify, checkEnd, x.count > 16 * 16000 {
      try Task.checkCancellation()
      let tail = Array(x.suffix(12 * 16000)) + [Float](repeating: 0, count: 8000)
      let other = try? run(tail, language: language, prompt: "", flag: flag, checkEnd: false)
      if Voice.confirmedEnd(text, other ?? "") == nil { uncertain = true }
    }
    if uncertain && !text.isEmpty { throw UncertainSpeech(text: text) }
    if !full, Voice.looping(text, seconds: Double(x.count) / 16000) {
      try Task.checkCancellation()
      return try run(
        x, language: language, prompt: prompt, flag: flag, full: true, checkEnd: checkEnd)
    }
    return text
  }
}
actor Local {
  private var whisper: Whisper?
  var loaded: Bool { whisper != nil || parakeet != nil }
  private var parakeet: AsrManager?
  private var file: URL?
  private var processing = 0
  func releaseIfIdle() {
    guard !Task.isCancelled, processing == 0 else { return }
    clear()
  }

  func clear() {
    whisper = nil
    parakeet = nil
    file = nil

  }
  func prepare(_ id: EngineID, path: URL) throws {
    try Task.checkCancellation()
    if file != path {
      clear()
      file = path
    }
    if id == .parakeetV3 {
      if parakeet == nil { parakeet = AsrManager(models: try AsrModels.loadLocal(from: path)) }
    } else if whisper == nil {
      whisper = try Whisper(path.path)
    }
  }
  func run(_ samples: [Float], id: EngineID, path: URL, language: String?, prompt: String)
    async throws -> String
  {
    try prepare(id, path: path)
    processing += 1
    defer { processing -= 1 }
    if id == .parakeetV3 {
      let manager = parakeet!
      var state = try TdtDecoderState()
      let hint = language.flatMap(Language.init(rawValue:))
      var input = samples
      if samples.count < 48000, let peak = samples.map(abs).max(), peak > 0 {
        input = samples.map { $0 * (0.6 / peak) }
      }
      let result = try await manager.transcribe(input, decoderState: &state, language: hint)
      if samples.count < 48000 && Voice.clean(result.text, trailingSilence: false).isEmpty {
        var fresh = try TdtDecoderState()
        let padded = [Float](repeating: 0, count: 3200) + input
        return try await manager.transcribe(padded, decoderState: &fresh, language: hint).text
      }
      return result.text
    }

    try Task.checkCancellation()
    let flag = StopFlag(samples.count)
    let engine = whisper!
    return try await withTaskCancellationHandler {
      try engine.run(samples, language: language, prompt: prompt, flag: flag)
    } onCancel: {
      flag.cancelled.store(true, ordering: .relaxed)
    }
  }
}
