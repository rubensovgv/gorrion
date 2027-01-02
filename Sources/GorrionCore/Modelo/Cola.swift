import AppKit

struct Job {
  let token = UUID()
  let id: UUID
  let settings: AppSettings
  let deliver: Bool
  var originID: String? = nil
  var cache: PrefixCache? = nil
  var closing: Task<Void, Never>? = nil
  var settling: (@Sendable () -> Bool)? = nil
  var cut: (@Sendable () -> Bool)? = nil
  var rescueEngine: EngineID? = nil
}
extension LiveGorrion {
  static var unsaved: String {
    t("No se pudo guardar el final del audio", "The end of the audio could not be saved")
  }
  public func startOrStop() {
    if active != nil || phase == .starting { released() } else { begin(.toggle) }
  }
  func begin(_ mode: RecordingMode) {
    guard active == nil, phase != .starting else { return }
    mark("tecla")
    stopTrial(rearm: false)
    idleRelease?.cancel()
    preload()
    stopPlayback()
    pendingFinish = false
    voiceMeter.reset()
    originID = delivery.identifier
    phase = .starting
    notice = nil
    let token = UUID()
    generation = token
    // CRÍTICO: el arranque tiene 12 s de límite en una tarea propia, pase lo que pase en la captura.
    startLimit?.cancel()
    startLimit = Task {
      try? await Task.sleep(for: .seconds(12))
      if !Task.isCancelled, generation == token, phase == .starting {
        failRecording(Failure(t("No se pudo iniciar la grabación", "Recording could not start")))
      }
    }
    Task {
      if microphonePermission == .notDetermined { await requestMicrophone() }
      guard generation == token, phase == .starting else { return }
      guard microphonePermission == .granted else {
        failRecording(Failure(t("Permite el acceso al micrófono", "Allow microphone access")))
        return
      }
      let entry = HistoryEntry(
        id: UUID(), createdAt: .now, duration: 0, text: "", engine: settings.engine,
        status: .pending, errorMessage: nil,
        appName: NSWorkspace.shared.frontmostApplication?.localizedName, processingTime: nil,
        hasAudio: true)
      active = entry
      activityChanged()
      updateCancel()
      if capture.stopped.load(ordering: .relaxed) { capture = Capture(meter: voiceMeter, fondo: fondo) }
      let input = capture
      let url = store.audio(entry.id)
      let options = settings
      if let provider = options.engine.provider { Task { await provider.client.warm() } }
      let previous = draining
      let pending = arming
      draining = nil
      opening = Task { [self] in
        do {
          if let simulateInput {
            try await simulateInput(input, url)
            return
          }
          if let previous { await previous.detach() }
          await pending?.value
          try Task.checkCancellation()
          var current = options
          current.microphoneID = settings.microphoneID
          try await input.start(url, current) { [weak self] error in
            if self?.active?.id == entry.id { self?.failRecording(error) }
          }
        } catch { if active?.id == entry.id { failRecording(error) } }
      }
      if !options.engine.isCloud {
        let cache = PrefixCache()
        let dict = terms
        let p = pipeline
        prefix = cache
        advance = Task {
          await cache.process(file: url, pipeline: p, options: options, terms: dict)
        }
      }
      // CRÍTICO: un micro Bluetooth entrega silencio digital un par de segundos mientras entra en
      // modo llamada, y el del iPhone tarda en despertar; ahí los avisos esperan más.
      let slow = input.real && simulateInput == nil && !Devices.standby(options.microphoneID)
      watchdog?.cancel()
      watchdog = Task {
        let start = ProcessInfo.processInfo.systemUptime
        var firstBeat: Double?
        var retries = 0
        var warned = false
        var gapped = false
        var lastCheck = start
        while !Task.isCancelled, active?.id == entry.id {
          try? await Task.sleep(
            for: .milliseconds(phase == .starting ? 20 : 250),
            tolerance: .milliseconds(phase == .starting ? 5 : 50))
          guard !Task.isCancelled, active?.id == entry.id else { return }
          let now = ProcessInfo.processInfo.systemUptime
          let beat = input.heartbeat.load(ordering: .acquiring)
          let opened = input.opened.load(ordering: .acquiring)
          let signal = voiceMeter.nonzero.load(ordering: .acquiring)
          if beat > 0, firstBeat == nil { firstBeat = beat }
          if !gapped, input.gaps.load(ordering: .relaxed) > 0 {
            gapped = true
            notice = .failed(
              entryID: nil, message: t("Se ha perdido parte del audio", "Some audio was lost"))
          }
          if let firstBeat, phase == .starting, signal > 0 || now - firstBeat >= (slow ? 4 : 1.5) {
            phase = .recording(since: .now, mode: mode)
            mark("grabando")
          }
          if pendingFinish, beat > 0 { finish() }
          if signal > opened && now - signal < 1 {
            retries = 0
            if notice == .noMicrophoneSignal { notice = nil }
          }
          if !warned, now - start > (slow ? 5 : 2),
            beat == 0 || !voiceMeter.signal.load(ordering: .relaxed)
          {
            notice = .noMicrophoneSignal
            warned = true
          }
          if now - lastCheck > 5 {
            lastCheck = now
            do { try Capture.checkSpace(url.deletingLastPathComponent()) } catch {
              failRecording(error)
              return
            }
          }
          let silent =
            signal > 0 && beat > opened && now - max(signal, opened, firstBeat ?? now) >= 3
          let stalled = now - max(beat, opened, start) >= 5
          if silent || stalled {
            if notice != .noMicrophoneSignal { notice = .noMicrophoneSignal }
            // CRÍTICO: la reconexión va en otra tarea, de una en una; si el sistema no contesta,
            // este vigilante sigue corriendo.
            if stalled, opened > 0, simulateInput == nil, !reviving {
              let uid = retries % 2 == 0 ? settings.microphoneID : nil
              retries += 1
              reviving = true
              Task {
                await input.changed(uid)
                if generation == token { reviving = false }
              }
            }
          }
        }
      }
    }
  }
  func failRecording(_ error: Error) {
    report("capture", error)
    let id = active?.id
    end(
      active.map { duration(store.audio($0.id)) > 0 } == true ? .pending : .failed,
      error: message(error))
    let saved = id.flatMap { candidate in history.first { $0.id == candidate && $0.hasAudio }?.id }
    notice = .failed(entryID: saved, message: message(error))
  }
  func released() {
    if phase == .starting && (active == nil || capture.heartbeat.load(ordering: .acquiring) == 0) {
      guard !pendingFinish else { return }
      pendingFinish = true
      let token = generation
      Task { [weak self] in
        try? await Task.sleep(for: .seconds(5))
        guard let self, self.generation == token, self.pendingFinish else { return }
        if self.capture.heartbeat.load(ordering: .acquiring) > 0 {
          self.finish()
          return
        }
        self.end(.cancelled)
        self.notice = .noMicrophoneSignal
      }
    } else {
      finish()
    }
  }
  public func finish() {
    guard let entry = active, capture.heartbeat.load(ordering: .acquiring) > 0 else { return }
    pendingFinish = false
    let delay = capture.wireless.load(ordering: .relaxed) ? 250 : 110
    Task {
      try? await Task.sleep(for: .milliseconds(delay))
      if active?.id == entry.id { end(.pending) }
    }
  }
  public func cancel() {
    if active != nil || phase == .starting {
      end(.cancelled)
      return
    }
    let job: Job
    if let index = queue.lastIndex(where: { $0.deliver }) {
      job = queue.remove(at: index)
    } else {
      guard let running = current, running.deliver || rescue != nil else { return }
      job = running
      retranscribing.remove(job.id)
      work?.cancel()
      timeout?.cancel()
      current = nil
      rescue = nil
    }
    updateCancel()
    if let i = history.firstIndex(where: { $0.id == job.id }), history[i].text.isEmpty {
      if history[i].status != .failed { history[i].status = .cancelled }
      saveHistory()
      notice = .cancelled(entryID: job.id)
    }
    restorePhase()
    next()
  }
  func end(_ status: EntryStatus, error: String? = nil) {
    generation = UUID()
    watchdog?.cancel()
    startLimit?.cancel()
    reviving = false
    guard var entry = active else {
      if phase == .starting { restorePhase() }
      scheduleRelease()
      return
    }
    active = nil
    advance?.cancel()
    let cached = prefix
    prefix = nil
    let input = capture
    input.stopped.store(true, ordering: .relaxed)
    opening?.cancel()
    draining = input
    input.unsettled.store(true, ordering: .releasing)
    let closing = Task { await input.stop() }
    if input.real, simulateInput == nil, warmInput == nil {
      let following = Capture(meter: voiceMeter, fondo: fondo)
      capture = following
      arm(following, after: closing)
    }
    // CRÍTICO: la toma no está escrita hasta que el disco ha admitido su cola; ese intento tiene su
    // propio límite.
    let unsaved = Self.unsaved
    let written = Task { [weak self] in
      await Self.wait(closing, seconds: 10)
      for _ in 0..<350 where !Task.isCancelled && input.unsettled.load(ordering: .acquiring) {
        try? await Task.sleep(for: .milliseconds(100))
      }
      if let self, self.draining === input { self.draining = nil }
      guard !Task.isCancelled, let self, input.unsaved.load(ordering: .acquiring) else { return }
      self.notice = .failed(entryID: entry.id, message: unsaved)
      if let i = self.history.firstIndex(where: { $0.id == entry.id }) {
        self.history[i].errorMessage = unsaved
        self.saveHistory()
      }
    }

    let file = store.audio(entry.id)
    entry.hasAudio = FileManager.default.fileExists(atPath: file.path)
    entry.duration = duration(file)
    if entry.duration == 0 {
      updateCancel()
      let base = entry
      let origin = originID
      let options = settings
      // CRÍTICO: la cola de la toma se escribe al cerrar la captura. Si entonces hay audio, la toma
      // entra en el historial como cualquier otra; solo se borra un archivo que se sabe vacío.
      Task {
        await written.value
        guard let bytes = try? Audio.size(file) else { return }
        guard bytes > 0 else {
          try? FileManager.default.removeItem(at: file)
          return
        }
        var late = base
        late.duration = Double(bytes) / 64000
        late.hasAudio = true
        late.status = status
        late.errorMessage = input.unsaved.load(ordering: .acquiring) ? unsaved : error
        history.insert(late, at: 0)
        if status == .pending {
          queue.insert(
            Job(
              id: late.id, settings: options, deliver: true, originID: origin, cache: cached,
              cut: { input.unsaved.load(ordering: .acquiring) }),
            at: queue.firstIndex { !$0.deliver } ?? queue.endIndex)
        }
        saveHistory()
        updateCancel()
        if active == nil, phase != .starting { restorePhase() }
        next()
      }
      restorePhase()
      next()
      return
    }
    entry.status = status
    entry.errorMessage = error
    history.insert(entry, at: 0)
    if status == .pending {
      queue.insert(
        Job(
          id: entry.id, settings: settings, deliver: true, originID: originID, cache: cached,
          closing: written, settling: { input.unsettled.load(ordering: .acquiring) },
          cut: { input.unsaved.load(ordering: .acquiring) }),
        at: queue.firstIndex { !$0.deliver } ?? queue.endIndex)
    }
    Task {
      await written.value
      if let i = history.firstIndex(where: { $0.id == entry.id }) {
        history[i].duration = duration(file)
        saveHistory()
      }
    }

    updateCancel()
    if status == .cancelled { notice = .cancelled(entryID: entry.id) }
    saveHistory()
    restorePhase()
    next()
  }
  func restorePhase() {
    if let job = current ?? queue.first,
      job.deliver || rescue != nil || queue.contains(where: { $0.deliver })
    {
      phase = .transcribing(since: .now, engine: job.rescueEngine ?? job.settings.engine)
    } else {
      phase = .idle
    }
  }
  public func retranscribe(_ id: UUID, with engine: EngineID?) {
    guard let entry = history.first(where: { $0.id == id }), entry.hasAudio, !busy(id) else {
      return
    }
    var options = settings
    options.engine = engine ?? settings.engine
    retranscribing.insert(id)
    queue.append(Job(id: id, settings: options, deliver: false))
    next()
  }
  func busy(_ id: UUID) -> Bool { current?.id == id || queue.contains { $0.id == id } }
  func next() {
    activityChanged()
    guard current == nil, !queue.isEmpty else { return }
    let job = queue.removeFirst()
    current = job
    updateCancel()
    if active == nil, phase != .starting { restorePhase() }
    let start = Date()
    let url = store.audio(job.id)
    let dict = terms
    work = Task { [self] in
      var job = job
      do {
        if let closing = job.closing {
          let (stream, out) = AsyncStream<Void>.makeStream()
          let waiter = Task {
            await closing.value
            out.finish()
          }
          let deadline = Task {
            try await Task.sleep(for: .seconds(2))
            out.finish()
          }
          for await _ in stream {}
          waiter.cancel()
          deadline.cancel()
          // CRÍTICO: mientras el disco no haya admitido la cola de la toma no se transcribe; la
          // espera tiene su propio límite por si la captura no llega a contestar.
          for _ in 0..<350 where job.settling?() == true {
            try await Task.sleep(for: .milliseconds(100))
          }
          // CRÍTICO: si se agota la espera y la toma sigue sin estar escrita, lo que salga no se
          // da por completo.
          if job.settling?() == true { job.cut = { true } }
        }
        try Task.checkCancellation()
        var processor = pipeline
        processor.cache = job.cache
        let done = job
        processor.rescue = { [weak self] engine, reason in
          await self?.showRescue(done, engine, reason)
        }
        let result = try await processor.transcribe(url, settings: done.settings, terms: dict)
        await complete(done, start, .success(result))
      } catch { await complete(job, start, .failure(error)) }
    }
  }
  func showRescue(_ job: Job, _ engine: EngineID, _ reason: RescueReason) {
    guard current?.token == job.token else { return }
    current?.rescueEngine = engine
    guard active == nil, phase != .starting else { return }
    rescue = reason
    updateCancel()
    phase = .transcribing(since: .now, engine: engine)
  }
  private func accepts(_ candidate: Transcript, over entry: HistoryEntry) -> Bool {
    guard !candidate.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
      return false
    }
    guard !Voice.looping(candidate.text, seconds: entry.duration) else { return false }
    if !candidate.review { return true }
    guard entry.status == .needsReview else { return false }
    return contentCount(candidate.text) >= contentCount(entry.text)
  }
  private func contentCount(_ text: String) -> Int {
    let words = text.split(whereSeparator: { $0.isWhitespace }).map { Words.key(String($0)) }.filter
    { !$0.isEmpty }
    var i = 0
    var total = 0
    while i < words.count {
      var length = 1
      for n in 1..<(min(96, (words.count - i) / 2) + 1) where words[i] == words[i + n] {
        if words[i..<i + n].elementsEqual(words[i + n..<i + 2 * n]) {
          length = n
          break
        }
      }
      let phrase = words[i..<i + length]
      total += length
      i += length
      while i + length <= words.count && words[i..<i + length].elementsEqual(phrase) { i += length }
    }
    return total
  }
  func complete(_ job: Job, _ start: Date, _ result: Result<Transcript, Error>) async {
    guard current?.token == job.token, !Task.isCancelled else { return }
    timeout?.cancel()
    defer {
      if current?.token == job.token {
        current = nil
        rescue = nil
        updateCancel()
      }
      retranscribing.remove(job.id)
      if history.count > settings.historyLimit { saveHistory() }
      if active == nil, phase != .starting { restorePhase() }
      next()
    }
    guard let i = history.firstIndex(where: { $0.id == job.id }) else { return }
    if case .success(let candidate) = result,
      !history[i].text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
      !accepts(candidate, over: history[i])
    {
      notice = .failed(
        entryID: nil,
        message: t("Se conserva el texto anterior.", "Previous text kept."),
        api: candidate.attemptedAPI
      )
      return
    }
    history[i].processingTime = Date().timeIntervalSince(start)
    switch result {
    case .failure(let e):
      report("transcribe", e)
      if history[i].text.isEmpty { history[i].status = .failed }
      history[i].errorMessage = message(e)
      saveHistory()
      notice = .failed(entryID: job.id, message: message(e), api: (e as? Failure)?.api)
    case .success(let r):
      if history[i].status != .pending { history[i].resolvedAt = .now }
      guard !r.text.isEmpty else {
        if history[i].text.isEmpty {
          history[i].status = .failed
          history[i].errorMessage = t("No se detectó voz", "No speech detected")
        }
        saveHistory()
        notice = .noSpeech
        return
      }
      let text = r.text + (job.settings.trailingSpace ? " " : "")
      let fresh = history[i].text.isEmpty
      history[i].text = text
      history[i].engine = r.engine
      // CRÍTICO: si el final del audio no llegó al disco, el texto se entrega pero no como
      // completo: queda para revisar y con el motivo.
      let cut = job.cut?() == true
      history[i].status = r.review || cut ? .needsReview : .done
      history[i].errorMessage = cut ? Self.unsaved : nil
      if fresh {
        totals.add(history[i])
        for n in terms.indices where r.used.contains(terms[n].id) { terms[n].uses += 1 }
        saveTerms()
      }
      saveHistory()
      if fresh { await deliver(job, text, r) }
    }
  }

  var holdingRecording: Bool {
    pressed != nil && (active != nil || phase == .starting)
      && (!pressStarted || shortcuts[.toggle] == shortcuts[.hold])
  }

  private func deliver(_ job: Job, _ text: String, _ result: Transcript) async {
    if delivering != nil {
      pendingDeliveries.append((job, text, result))
      return
    }
    let count = sendCopy(text)
    guard job.deliver, job.settings.autoPaste, count != nil, holdingRecording || delivery.held()
    else {
      await postDelivery(job, text, result, count)
      return
    }
    delivering = Task { [weak self] in
      guard let self, !Task.isCancelled else { return }
      await postDelivery(job, text, result, count)
      while !Task.isCancelled, !pendingDeliveries.isEmpty {
        let (next, message, transcript) = pendingDeliveries.removeFirst()
        await postDelivery(next, message, transcript, sendCopy(message))
      }
      if !Task.isCancelled { delivering = nil }
    }
  }

  private func postDelivery(_ job: Job, _ text: String, _ result: Transcript, _ count: Int?) async {
    let outcome = await delivery.deliver(
      count, enabled: job.deliver && job.settings.autoPaste, origin: job.originID
    ) { self.holdingRecording }
    guard !Task.isCancelled else { return }
    if outcome == .copia {
      notice = .failed(entryID: job.id, message: t("No se pudo copiar", "Could not copy"))
      return
    }
    notice = .delivered(
      words: text.split(whereSeparator: { $0.isWhitespace }).count, pasted: outcome == .pegado,
      fallback: result.attemptedAPI ?? (result.engine != job.settings.engine ? result.engine : nil),
      incomplete: result.review || job.cut?() == true)
    if outcome == .pegado, !pendingDeliveries.isEmpty {
      try? await Task.sleep(for: .milliseconds(500) - Delivery.pasteDelay)
    }
  }
}
