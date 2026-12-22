import AVFoundation
import Foundation

extension LiveGorrion {
  func duration(_ url: URL) -> Double {
    Double((try? Audio.size(url)) ?? 0) / 64000
  }
  func recover() {
    persist {
      history.removeAll { item in
        let file = store.audio(item.id)
        guard item.text.isEmpty, item.duration == 0, (try? Audio.size(file)) == 0 else {
          return false
        }
        try? FileManager.default.removeItem(at: file)
        return true
      }
      let deleting = try store.read("deleting", Set<UUID>())
      for file in try FileManager.default.contentsOfDirectory(
        at: store.root, includingPropertiesForKeys: [.creationDateKey])
      where file.pathExtension == "pcm" {
        guard let id = UUID(uuidString: file.deletingPathExtension().lastPathComponent),
          !deleting.contains(id), !history.contains(where: { $0.id == id })
        else { continue }
        if try Audio.size(file) == 0 {
          try? FileManager.default.removeItem(at: file)
          continue
        }
        history.append(
          .init(
            id: id,
            createdAt: try file.resourceValues(forKeys: [.creationDateKey]).creationDate ?? .now,
            duration: duration(file), text: "", engine: nil, status: .pending, errorMessage: nil,
            appName: nil, processingTime: nil, hasAudio: true))
      }
      for i in history.indices where history[i].status == .pending && !busy(history[i].id) {
        history[i].status = .failed
        if running, history[i].hasAudio, history[i].duration > 0 {
          retranscribe(history[i].id, with: history[i].engine)
        }
      }
      history.sort { $0.createdAt > $1.createdAt }
      saveHistory()
    }
  }
  func saveHistory(removing removed: UUID? = nil) {
    var count = 0
    var expired = Set<UUID>()
    let sorted = history.sorted {
      ($0.resolvedAt ?? $0.createdAt) > ($1.resolvedAt ?? $1.createdAt)
    }
    let kept = sorted.filter { entry in
      if entry.id == removed {
        expired.insert(entry.id)
        return false
      }
      if entry.status == .pending { return true }
      if entry.status == .failed, entry.text.isEmpty,
        HistoryError.code(entry.errorMessage) != "noVoice"
      {
        return true
      }
      count += 1
      guard count > max(1, settings.historyLimit), !busy(entry.id),
        active?.id != entry.id, !retranscribing.contains(entry.id), playingEntry != entry.id
      else { return true }
      expired.insert(entry.id)
      return false
    }.sorted { $0.createdAt > $1.createdAt }
    persist {
      var pending = try store.read("deleting", Set<UUID>())
      pending.formUnion(expired)
      try store.exec("BEGIN IMMEDIATE")
      do {
        try store.set("history", kept.map(Record.init))
        try store.set("totals", totals)
        if !expired.isEmpty { try store.set("deleting", pending) }
        try store.exec("COMMIT")
      } catch {
        try store.exec("ROLLBACK")
        throw error
      }
      if history != kept { history = kept }
      guard !pending.isEmpty else { return }
      let failed = pending.filter { id in
        unlink(store.audio(id).path) != 0 && errno != ENOENT
      }
      if failed != pending { try store.set("deleting", failed) }
      if !failed.isEmpty {
        throw Failure(t("No se pudo borrar el audio", "Could not delete audio"))
      }
    }
  }
  public func delete(_ id: UUID) {
    guard !busy(id), history.contains(where: { $0.id == id }) else { return }
    if playingEntry == id { stopPlayback() }
    saveHistory(removing: id)
  }
  var last: String? { history.first { !$0.text.isEmpty }?.text }
  public func copyLast() { if let last { _ = Delivery.copy(last) } }
  public func copy(_ id: UUID) {
    if let text = history.first(where: { $0.id == id })?.text, !text.isEmpty {
      _ = Delivery.copy(text)
    }
  }
  public func pasteLast() {
    guard let last, let change = Delivery.copy(last) else { return }
    Task {
      if await delivery.deliver(change, enabled: true, origin: delivery.identifier) != .pegado {
        notice = .failed(
          entryID: nil, message: t("Texto copiado. Pega con ⌘V", "Text copied. Paste with ⌘V"))
      }
    }
  }
  func stopPlayback() {
    playback?.cancel()
    playback = nil
    player?.stop()
    player = nil
    playingEntry = nil
    playbackProgress = 0
  }
  public func togglePlayback(_ id: UUID) {
    guard active == nil, !testingMicrophone else { return }
    switch phase {
    case .starting, .recording: return
    case .idle, .transcribing: break
    }
    if playingEntry == id {
      stopPlayback()
      return
    }
    stopPlayback()
    playingEntry = id
    let file = store.audio(id)
    let load = loadPlayback
    playback = Task { [weak self] in
      do {
        try Task.checkCancellation()
        let data = try await load(file)
        guard let self, !Task.isCancelled, self.playingEntry == id else { return }
        let p = try AVAudioPlayer(data: data)
        if self.playbackProgress > 0 { p.currentTime = p.duration * self.playbackProgress }
        guard self.startPlayback(p) else {
          throw Failure(t("No se pudo reproducir", "Playback failed"))
        }
        self.player = p
        while !Task.isCancelled, p.isPlaying {
          self.playbackProgress = p.currentTime / max(0.01, p.duration)
          try await Task.sleep(for: .milliseconds(80))
        }
        if !Task.isCancelled { self.stopPlayback() }
      } catch {
        guard let self, !Task.isCancelled, self.playingEntry == id else { return }
        self.stopPlayback()
        self.notice = .failed(entryID: id, message: message(error))
      }
    }
  }
  public func seekPlayback(to fraction: Double) {
    guard playingEntry != nil, fraction.isFinite else { return }
    playbackProgress = min(1, max(0, fraction))
    if let player { player.currentTime = player.duration * playbackProgress }
  }
  public func waveform(for id: UUID, buckets: Int) async -> [Float] {
    let file = store.audio(id)
    return await Task.detached {
      guard buckets > 0, let x = try? Audio.read(file), !x.isEmpty else { return [] }
      return (0..<buckets).map { i in
        let a = i * x.count / buckets
        let b = max(a + 1, (i + 1) * x.count / buckets)
        return x[a..<b].reduce(Float.zero) { max($0, abs($1)) }
      }
    }.value
  }
}
