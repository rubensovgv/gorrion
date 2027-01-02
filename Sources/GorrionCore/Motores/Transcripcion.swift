import Foundation

struct Transcript: Sendable {
  let text: String
  let engine: EngineID
  let review: Bool
  let used: Set<UUID>
  var attemptedAPI: EngineID? = nil
}
struct Pipeline: Sendable {
  let catalog: Catalog
  let local = Local()
  var client = Network.session
  var getKey: @Sendable (APIProvider) -> String? = { Key.read($0) }
  let quota = Quota()
  var rescue: @Sendable (EngineID, RescueReason) async -> Void = { _, _ in }
  func key(_ provider: APIProvider) async -> String? {
    let (stream, out) = AsyncStream<String>.makeStream()
    let lookup = Task.detached {
      if let value = getKey(provider) { out.yield(value) }
      out.finish()
    }
    let timer = Task {
      try await Task.sleep(for: .seconds(2))
      out.finish()
    }
    defer {
      lookup.cancel()
      timer.cancel()
    }
    for await value in stream { return value }
    return nil
  }
  var override: @Sendable ([Float], EngineID) async throws -> String? = { _, _ in nil }
  var limit: Double?
  var cache: PrefixCache?
  func transcribe(_ url: URL, settings: AppSettings, terms: [DictionaryTerm]) async throws
    -> Transcript
  {
    try await run(Audio.read(url), settings.engine, settings, terms)
  }
  struct Part: Sendable {
    let text: String
    let id: EngineID
    var review: Bool
    var failure: String? = nil
    var discarded = false
  }
  func request(
    _ audio: [Float], _ id: EngineID, _ options: AppSettings, _ terms: [DictionaryTerm],
    limits: DictationLimit
  )
    async throws -> String
  {
    let (stream, out) = AsyncThrowingStream<String, Error>.makeStream()
    let task = Task {
      do {
        try Task.checkCancellation()
        let raw: String
        if let simulated = try await override(audio, id) {
          raw = simulated
        } else if let provider = id.provider {
          guard let key = await limits.key(provider, pipeline: self) else {
            throw Failure(provider.name + t(" sin clave", " key missing"))
          }
          try Task.checkCancellation()
          raw = try await provider.client.run(
            audio, id: id, language: options.language, terms: terms, key: key, client: client)
        } else {
          raw = try await local.run(
            audio, id: id, path: catalog.path(id), language: options.language,
            prompt: Words.prompt(terms))
        }
        out.yield(raw)
        out.finish()
      } catch { out.finish(throwing: error) }
    }
    let timeout = Task {
      try await Task.sleep(for: .seconds(limit ?? max(45, Double(audio.count) / 10000)))
      out.finish(throwing: Failure(t("Se agotó el tiempo", "Transcription timed out")))
    }
    defer {
      task.cancel()
      timeout.cancel()
    }
    for try await value in stream { return value }
    throw CancellationError()
  }
  static let scarceVoice = 0.35
  static func endsQuiet(_ audio: [Float]) -> Bool {
    audio.count > 8000 && audio.suffix(8000).allSatisfy { abs($0) < 0.002 }
  }
  static func hasTerm(_ text: String, _ terms: [DictionaryTerm]) -> Bool {
    func words(_ s: String) -> String {
      " " + s.split(whereSeparator: \.isWhitespace).map { Words.key(String($0)) }
        .filter { !$0.isEmpty }.joined(separator: " ") + " "
    }
    let said = words(Words.correct(text, terms, fillers: false).0)
    return terms.contains { t in
      let term = words(t.term)
      return term.contains(where: { $0 != " " }) && said.contains(term)
    }
  }
  // ARQUITECTURA: con un clic o un soplido, Whisper repite el diccionario que recibe como pista.
  // Si sin esa pista dice otra cosa, no había voz. El audio se queda en Historial.
  func echoes(
    _ audio: [Float], _ engine: EngineID, _ options: AppSettings, _ terms: [DictionaryTerm],
    _ text: String, limits: DictationLimit
  ) async throws -> Bool {
    let plain: String
    do {
      plain = try await request(audio, engine, options, [], limits: limits)
    } catch let issue as UncertainSpeech {
      plain = issue.text
    } catch {
      try Task.checkCancellation()
      return false
    }
    func key(_ s: String) -> String {
      Words.key(Words.correct(s, terms, fillers: options.removeFillers).0)
    }
    return key(Voice.clean(plain, trailingSilence: Self.endsQuiet(audio))) != key(text)
  }
  func resolve(
    _ audio: [Float], voice: Double, id: EngineID, options: AppSettings, terms: [DictionaryTerm],
    split: Bool = true, limits: DictationLimit = DictationLimit()
  ) async throws -> Part {
    var best = Part(text: "", id: id, review: true)
    var reason = RescueReason.failed
    var bestLoops = true
    var onlyFillers = false
    var failure: String?
    let seconds = Double(audio.count) / 16000
    var engines = [id]
    if options.fallbackEnabled {
      let available = catalog.models.filter { $0.state == .installed }.map(\.id)
      for candidate in [options.fallbackEngine].compactMap({ $0 }) + EngineID.localPreference
      where available.contains(candidate) && !engines.contains(candidate) {
        engines.append(candidate)
      }
    }
    let hasLocal = engines.contains { !$0.isCloud }
    if id.isCloud ? options.fallbackEnabled : options.rescueWithAPI {
      for candidate in [options.lastAPIEngine] + EngineID.allCases
      where candidate.isCloud && !engines.contains(candidate) && candidate.provider != id.provider
        && !engines.contains(where: { $0.provider == candidate.provider })
      { engines.append(candidate) }
    }
    for engine in engines {
      try Task.checkCancellation()
      if engine != id, engine.isCloud,
        onlyFillers || !best.text.isEmpty || reason == .limit
          || (!id.isCloud && failure == nil && voice < 0.5)
      {
        break
      }
      if engine != id {
        if let provider = engine.provider, await limits.key(provider, pipeline: self) == nil {
          continue
        }
        await rescue(engine, reason)
      }
      for attempt in 0...1 {
        do {
          if attempt == 1 { await rescue(engine, reason) }
          if engine.provider == .groq {
            let delay = await quota.remaining(engine)
            let localOnly = await limits.local
            if localOnly || delay > 0 {
              reason = .limit
              failure = t("Límite alcanzado", "Rate limit reached")
              if hasLocal {
                await limits.preferLocal()
                break
              }
              await rescue(engine, reason)
              guard try await limits.wait(delay) else { break }
            }
          }
          if engine != id && engine.isCloud { await limits.recordAPI(engine) }
          let raw: String
          var uncertain = false
          do {
            raw = try await request(
              audio, engine, options, attempt == 0 ? terms : [], limits: limits)
          } catch let issue as UncertainSpeech {
            raw = issue.text
            uncertain = true
          }
          let text = Voice.clean(
            raw,
            trailingSilence: Self.endsQuiet(audio)
          )
          if !engine.isCloud && !text.isEmpty
            && ["es", "en", "pt", "fr", "de", "it"].contains(options.language ?? "")
            && text.range(of: #"[A-Za-zÀ-ž]"#, options: .regularExpression) == nil
            && text.contains(where: { $0.isLetter })
          {
            continue
          }
          if options.removeFillers, voice > 0, !text.isEmpty,
            Words.correct(text, [], fillers: true).0.isEmpty
          {
            onlyFillers = true
            break
          }
          if attempt == 0, engine != .parakeetV3, voice > 0, voice < Self.scarceVoice,
            Self.hasTerm(text, terms),
            try await echoes(audio, engine, options, terms, text, limits: limits)
          {
            return Part(text: "", id: id, review: false)
          }
          let loops = Voice.looping(text, seconds: seconds)
          if !uncertain, !Voice.doubtful(text, voice: voice), !loops {
            let unexpected =
              onlyFillers
              && ![
                "si", "no", "vale", "ok", "okay", "gracias", "deacuerdo", "claro", "bien",
                "perfecto", "correcto", "listo", "hola", "adios", "porfavor", "denada", "yes",
                "yeah", "nope", "thanks", "thankyou", "sure", "fine", "great", "please", "hello",
                "bye",
              ].contains(Words.key(text))
            return Part(text: text, id: engine, review: unexpected)
          }
          if !text.isEmpty
            && (best.text.isEmpty || (bestLoops && !loops)
              || (bestLoops == loops && text.count > best.text.count))
          {
            best = Part(text: text, id: engine, review: true)
            bestLoops = loops
          }

        } catch let rate as RateLimit {
          failure = t("Límite alcanzado", "Rate limit reached")
          await limits.recordFailure(engine, reason: rate.localizedDescription)
          await quota.note(engine, rate.seconds)
          reason = .limit
          if hasLocal {
            await limits.preferLocal()
            break
          }
          await rescue(engine, reason)
        } catch let issue as BrokenSpeech {
          if best.text.isEmpty {
            best = Part(text: issue.text, id: engine, review: true)
            bestLoops = Voice.looping(issue.text, seconds: seconds)
          }
          if split, audio.count > 64000 {
            await rescue(engine, reason)
            let middle = audio.count / 2
            let cut =
              stride(from: middle - 12000, to: middle + 12000, by: 320).min { a, b in
                audio[a..<a + 320].reduce(Float.zero) { $0 + abs($1) }
                  < audio[b..<b + 320].reduce(Float.zero) { $0 + abs($1) }
              } ?? middle
            do {
              let a = try await resolve(
                Array(audio[..<cut]), voice: voice / 2, id: engine, options: options, terms: [],
                split: false, limits: limits)
              let b = try await resolve(
                Array(audio[cut...]), voice: voice / 2, id: engine, options: options, terms: [],
                split: false, limits: limits)
              if !a.review && !b.review {
                return Part(
                  text: a.text + " " + b.text, id: a.id == id ? b.id : a.id, review: false)
              }
            } catch { try Task.checkCancellation() }
          }
          break
        } catch {
          try Task.checkCancellation()
          if engine.isCloud { await limits.recordFailure(engine, reason: message(error)) }
          if failure == nil { failure = message(error) }
          if engine.isCloud || !best.text.isEmpty { break }
        }
      }
    }
    try Task.checkCancellation()
    if onlyFillers && best.text.isEmpty { return Part(text: "", id: id, review: false) }
    return Part(text: Voice.collapsed(best.text), id: best.id, review: true, failure: failure)
  }
  func run(_ samples: [Float], _ id: EngineID, _ settings: AppSettings, _ terms: [DictionaryTerm])
    async throws -> Transcript
  {
    try Task.checkCancellation()
    let seconds =
      id.provider == .groq
      ? max(60, (samples.count + 127999) / 128000) : id.provider?.client.seconds ?? 90
    let ranges = Audio.chunkRanges(samples, seconds: seconds, balanced: id.provider == .groq)
    let limits = DictationLimit()
    var parts = [Int: Part]()
    try await withThrowingTaskGroup(of: (Int, Part).self) { group in
      let width = id.provider == .groq ? 3 : 1
      for (i, range) in ranges.enumerated() {
        if i >= width, let (n, p) = try await group.next() { parts[n] = p }
        let slice = ranges.count == 1 && range == 0..<samples.count ? samples : Array(samples[range])
        group.addTask {
          try Task.checkCancellation()
          if let cached = await cache?.get(slice) { return (i, cached) }
          let (audio, voice, review) = Voice.analyze(slice, engine: id)
          if audio.isEmpty { return (i, Part(text: "", id: id, review: false, discarded: review)) }
          var part = try await resolve(
            audio, voice: voice, id: id, options: settings, terms: terms, limits: limits)
          if review { part.review = true }
          return (i, part)
        }
      }
      for try await (n, p) in group { parts[n] = p }
    }
    let ordered = ranges.indices.compactMap { parts[$0] }
    let (text, used) = Words.correct(
      ordered.map(\.text).filter { !$0.isEmpty }.joined(separator: " "), terms,
      fillers: settings.removeFillers)
    if text.isEmpty, let api = await limits.attemptedAPI, let provider = api.provider {
      let reason = await limits.apiFailure ?? t("Sin texto", "Empty transcript")
      let prefix = provider.name + " · "
      throw Failure(reason.hasPrefix(prefix) ? reason : prefix + reason, api: api)
    }
    if text.isEmpty, ordered.contains(where: { $0.review }) {
      throw Failure(ordered.compactMap(\.failure).first ?? t("Sin texto", "Empty transcript"))
    }
    let rescued = ordered.filter { $0.id != id && !$0.text.isEmpty }
    return Transcript(
      text: text, engine: rescued.first(where: { $0.id.isCloud })?.id ?? rescued.first?.id ?? id,
      review: ordered.contains { $0.review || $0.discarded }, used: used,
      attemptedAPI: await limits.attemptedAPI)
  }
}
