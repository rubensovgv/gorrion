import Foundation

extension LiveGorrion {
  func reloadModels() {
    models = pipeline.catalog.models.map { info in
      var m = info
      if downloads[m.id] != nil, let old = models.first(where: { $0.id == m.id }) {
        m.state = old.state
      }
      return m
    }
  }
  public func install(_ id: EngineID) {
    guard downloads[id] == nil, let i = models.firstIndex(where: { $0.id == id }) else { return }
    models[i].state = .downloading(
      progress: Double(pipeline.catalog.downloaded(id)) / Double(models[i].sizeBytes))
    downloads[id] = Task {
      defer { downloads[id] = nil }
      do {
        try await pipeline.catalog.install(id) { [weak self] state in
          await self?.progress(id, state)
        }
        models[i].state = .installed
      } catch is CancellationError { models[i].state = pipeline.catalog.models[i].state } catch {
        report("download", error)
        models[i].state =
          Task.isCancelled ? pipeline.catalog.models[i].state : .failed(message: message(error))
      }
    }
  }
  func progress(_ id: EngineID, _ state: ModelState) {
    if let index = models.firstIndex(where: { $0.id == id }) { models[index].state = state }
  }
  public func cancelInstall(_ id: EngineID) { downloads[id]?.cancel() }
  public func uninstall(_ id: EngineID) {
    guard !id.isCloud, downloads[id] == nil else { return }
    persist {
      try FileManager.default.removeItem(at: pipeline.catalog.folder(id))
      reloadModels()
      if settings.engine == id {
        if let local = EngineID.localPreference.first(where: { candidate in
          models.contains { $0.id == candidate && $0.state == .installed }
        }) {
          settings.engine = local
          settings.lastLocalEngine = local
        } else if let api = ([settings.lastAPIEngine] + EngineID.allCases).first(where: {
          $0.provider.map { [.valid, .unverified].contains(apiKeys[$0] ?? .missing) } ?? false
        }) {
          settings.engine = api
        }
      }
      if settings.fallbackEngine == id { settings.fallbackEngine = nil }
      if settings.lastLocalEngine == id { settings.lastLocalEngine = nil }
      Task { await pipeline.local.clear() }
    }
  }
  func saveTerms() { persist { try store.set("terms", terms) } }
  @discardableResult public func addTerm(_ term: String, soundsLike: [String]) -> Bool {
    let value = term.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !value.isEmpty, value.count <= 200,
      !terms.contains(where: { $0.term.caseInsensitiveCompare(value) == .orderedSame })
    else { return false }
    terms.insert(.init(term: value, soundsLike: soundsLike), at: 0)
    saveTerms()
    return true
  }
  public func updateTerm(_ term: DictionaryTerm) {
    guard let i = terms.firstIndex(where: { $0.id == term.id }),
      !term.term.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
      !terms.contains(where: {
        $0.id != term.id && $0.term.caseInsensitiveCompare(term.term) == .orderedSame
      })
    else { return }
    terms[i] = term
    saveTerms()
  }
  public func deleteTerm(_ id: UUID) {
    terms.removeAll { $0.id == id }
    saveTerms()
  }
  public func importHandyTerms() {
    for word in handy
    where !terms.contains(where: { $0.term.caseInsensitiveCompare(word) == .orderedSame }) {
      terms.append(.init(term: word))
    }
    saveTerms()
  }
  public func setShortcut(_ shortcut: Shortcut?, for action: ShortcutAction) {
    if let shortcut,
      action != .hold && (shortcut.keyCode == nil || [54, 61, 63].contains(shortcut.keyCode!))
    {
      return
    }
    shortcuts[action] = shortcut
    persist { try store.set("shortcuts", shortcuts) }
    register()
  }
  public func beginCapturingShortcut() {
    pressed = nil
    pressStarted = false
    capturing = true
    hotkeys.stop()
  }
  public func endCapturingShortcut() {
    capturing = false
    register()
  }
  var needsCancel: Bool {
    active != nil || current?.deliver == true || rescue != nil
      || queue.contains(where: { $0.deliver })
  }
  func updateCancel() {
    guard running, !capturing, configureKeys == nil else { return }
    if !needsCancel {
      hotkeys.cancelKey(nil)
      return
    }
    if let problem = shortcutProblems[.cancel], problem != .usedByOtherApp { return }
    shortcutProblems[.cancel] = hotkeys.cancelKey(shortcuts[.cancel]) ? nil : .usedByOtherApp
  }
  func register() {
    pressed = nil
    pressStarted = false
    if running && !capturing {
      shortcutProblems =
        configureKeys?(shortcuts, needsCancel)
        ?? hotkeys.configure(shortcuts, recording: needsCancel)
    }
  }
  func key(_ action: ShortcutAction, _ down: Bool, time: TimeInterval) {
    switch action {
    case .toggle:
      if down {
        guard pressed == nil else { return }
        pressed = time
        pressStarted = active == nil && phase != .starting
        startOrStop()
      } else {
        if let pressed, pressStarted, shortcuts[.toggle] == shortcuts[.hold],
          time - pressed > 0.35
        {
          released()
        }
        pressed = nil
      }
    case .hold:
      if down {
        pressStarted = false
        pressed = time
        begin(.hold)
      } else {
        if let pressed, time >= pressed {
          released()
        }
        pressed = nil
      }
    case .cancel: if down { cancel() }
    case .pasteLast: if down { pasteLast() }
    case .addToDictionary:
      if down {
        Task {
          guard
            let value = await Delivery.selected()?.trimmingCharacters(in: .whitespacesAndNewlines),
            !value.isEmpty, value.count <= 200,
            value.split(whereSeparator: { $0.isWhitespace }).count <= 6
          else {
            notice = .nothingSelected
            return
          }
          notice =
            addTerm(value, soundsLike: [])
            ? .addedToDictionary(term: value) : .alreadyInDictionary(term: value)
        }
      }
    }
  }
}
