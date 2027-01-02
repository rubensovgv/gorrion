import Foundation
import Synchronization

private struct Level: Codable {
  let original: Float?
  var balance: Float?
  var expected: Float?
  var floor: Float?
  var muted = false
  init(_ output: OutputState, original known: Float? = nil, balance stereo: Float? = nil) {
    expected = output.adjustable ? output.volume : nil
    original = known ?? expected
    balance = stereo ?? output.balance
  }
  // CRÍTICO: el balance solo se anota al empezar, con la salida en música. Lo que se lee durante o
  // después de una llamada puede venir ya desviado, y devolverlo más tarde lo dejaría roto.
  static func call(_ output: OutputState) -> Level {
    var level = Level(output)
    level.balance = nil
    return level
  }
  func matches(_ value: Float?) -> Bool {
    guard let value, let expected else { return true }
    return abs(value - expected) < Self.step
  }
  func touched(_ value: Float?) -> Bool {
    guard let value, let original else { return true }
    return value > (floor ?? original) - Self.step && value < original + Self.step
  }
  // CRÍTICO: en llamada algunos auriculares solo tienen 16 escalones; una lectura redondeada no es
  // un cambio del usuario.
  static let step: Float = 0.035
}

private struct Recent {
  let original: Float
  let balance: Float?
  let lowered: Float
  let rate: Double
  let inputRate: Double
  let unseen: Bool
  let until = ContinuousClock.now + .seconds(10)
  let steady = ContinuousClock.now + .seconds(5)
  let unseenUntil = ContinuousClock.now + .seconds(60)
  func active(_ now: ContinuousClock.Instant = .now) -> Bool {
    (unseen && now < unseenUntil) || now < until
  }
  func needsWatch(_ now: ContinuousClock.Instant = .now) -> Bool {
    (unseen && now < unseenUntil) || (balance != nil && now < steady)
  }
  func left(_ s: OutputState) -> Bool {
    let now = ContinuousClock.now
    guard let v = s.volume, s.adjustable,
      now < until || (unseen && now < unseenUntil && (s.rate != rate || s.inputRate != inputRate))
    else { return false }
    return abs(v - lowered) < 0.004 && original - lowered > 0.01
  }
}

private struct SavedOutput: Codable {
  var rate: Double
  var inputRate: Double
  var callRate: Double?
  let microphone: String?
  var music: Level
  var call: Level?
  var inCall = false
  var inferred = false
  var level: Level {
    get { inCall ? call ?? music : music }
    set { if inCall { call = newValue } else { music = newValue } }
  }
  // CRÍTICO: si la salida cambió de frecuencia al entrar en llamada, al volver a su frecuencia ya
  // está en música aunque la entrada Bluetooth conserve la frecuencia de llamada.
  func changed(_ s: OutputState) -> Bool {
    if callRate != nil { return s.rate > 0 && rate > 0 && s.rate != rate }
    return (s.rate > 0 && rate > 0 && s.rate != rate)
      || (s.inputRate > 0 && inputRate > 0 && s.inputRate != inputRate)
  }
}

// ARQUITECTURA: Todo el estado mutable pertenece a queue. Los plazos de captura y de la interfaz
// se resuelven desde otra cola aunque un controlador no vuelva de CoreAudio.
final class Fondo: @unchecked Sendable {
  typealias Schedule = @Sendable (Int, @escaping @Sendable () -> Void) -> Void
  private let queue = DispatchQueue(label: "Gorrion.output", qos: .userInitiated)
  private let schedule: Schedule
  private let audio: any AudioOutput
  private let file: URL
  static let lowered: Float = 0.35
  let factor = Atomic<Float>(1)
  private var saved = [String: SavedOutput]()
  private var session: UUID?
  private var mode = BackgroundAudio.keep
  private var microphone: String?
  private var current: OutputState?
  private var revision = 0
  private var gap = false
  private var ignored = false
  private var busy = false
  private var watched = [UInt32]()
  private var watchedPending = Set<String>()
  private var observing = false
  private var watchPending = false
  private var settleVersion = 0
  private var watchExpiry: DispatchWorkItem?
  private var recent = [String: Recent]()
  private var retries = 0
  private var retrying = false
  private var deadline = ContinuousClock.now
  private var closed = false
  private var closing = false
  private var opened = ContinuousClock.now
  private var nextStep = ContinuousClock.now
  private var gate: AsyncStream<Void>.Continuation?
  private var waiters = [AsyncStream<Void>.Continuation]()

  init(
    _ root: URL, _ audio: any AudioOutput,
    schedule: @escaping Schedule = { ms, action in
      DispatchQueue.global(qos: .userInitiated).asyncAfter(
        deadline: .now() + .milliseconds(ms), execute: action)
    }
  ) {
    self.audio = audio
    self.schedule = schedule
    file = root.appendingPathComponent("output.json")
    queue.async { [self] in
      guard FileManager.default.fileExists(atPath: file.path) else { return }
      do {
        saved = try JSONDecoder().decode([String: SavedOutput].self, from: Data(contentsOf: file))
          .mapValues {
            var record = $0
            record.call?.balance = nil
            return record
          }
        for uid in saved.keys { restoreNow(uid, recovery: true) }
        watch()
      } catch { report("output recovery", error) }
    }
  }

  deinit {
    watchExpiry?.cancel()
    let audio = self.audio
    queue.async { audio.observe(nil) {} }
  }

  func begin(_ token: UUID, _ option: BackgroundAudio, _ device: String?) async {
    if let stream = start(token, option, device) { for await _ in stream {} }
  }

  func start(_ token: UUID, _ option: BackgroundAudio, _ device: String?) -> AsyncStream<Void>? {
    guard option != .keep else { return nil }
    let (stream, ready) = AsyncStream<Void>.makeStream()
    DispatchQueue.global().asyncAfter(deadline: .now() + .milliseconds(200)) { ready.finish() }
    queue.async { [self] in
      guard !closed else {
        ready.finish()
        return
      }
      gate?.finish()
      gate = ready
      revision += 1
      settleVersion += 1
      watchPending = false
      watchExpiry?.cancel()
      watchExpiry = nil
      observing = false
      watched = []
      watchedPending = []
      retries = 0
      retrying = false
      session = token
      microphone = device
      closing = false
      opened = .now
      mode = option
      guard let s = audio.read(nil, microphone: device) else {
        ready.finish()
        retry()
        return
      }
      if !s.own || !s.running { ready.finish() }
      select(s)
    }
    return stream
  }

  func end(_ token: UUID) {
    queue.async { [self] in
      guard session == token, !closing else { return }
      gate?.finish()
      closing = true
      revision += 1
      guard let s = current, saved[s.uid] != nil else {
        finish()
        return
      }
      if !ignored, s.bluetooth, let record = saved[s.uid], let v = record.music.original {
        recent[s.uid] = Recent(
          original: v, balance: record.music.balance, lowered: mode == .mute ? 0 : v * Self.lowered,
          rate: s.rate, inputRate: s.inputRate,
          unseen: s.own && (record.call == nil || record.inferred))
      }
      deadline = .now + .milliseconds(1500)
      checkReturn(100)
    }
  }

  func restored() async {
    let (stream, ready) = AsyncStream<Void>.makeStream()
    queue.async { [self] in
      if let uid = current?.uid, saved[uid] != nil { waiters.append(ready) } else { ready.finish() }
    }
    DispatchQueue.global().asyncAfter(deadline: .now() + 2.5) { ready.finish() }
    for await _ in stream {}
  }

  func shutdown() {
    let returned = DispatchSemaphore(value: 0)
    let (stream, ready) = AsyncStream<Void>.makeStream()
    ready.onTermination = { _ in returned.signal() }
    queue.async { [self] in
      if let session, let uid = current?.uid, saved[uid]?.inCall == true {
        waiters.append(ready)
        end(session)
      } else {
        ready.finish()
      }
    }
    _ = withExtendedLifetime(stream) { returned.wait(timeout: .now() + 1.3) }
    let done = DispatchSemaphore(value: 0)
    queue.async { [self] in
      closed = true
      for uid in saved.keys { restoreNow(uid) }
      finish()
      done.signal()
    }
    if done.wait(timeout: .now() + 0.25) == .timedOut { report("output shutdown", Store.failure) }
  }

  private func finish() {
    revision += 1
    settleVersion += 1
    watchPending = false
    observing = false
    watched = []
    watchedPending = []
    gate?.finish()
    gate = nil
    session = nil
    factor.store(1, ordering: .relaxed)
    current = nil
    recover()
    watch()
    startSettle([150, 250, 500, 1100, 2000, 3500])
    waiters.forEach { $0.finish() }
    waiters.removeAll()
  }

  private func startSettle(_ delays: [Int]) {
    settleVersion += 1
    settle(delays, token: settleVersion)
  }

  // CRÍTICO: si los auriculares ya venían de una llamada, el cambio de modo puede pasar sin aviso y
  // la música reaparece bajada. Se comprueba unos instantes después de terminar.
  private func settle(_ delays: [Int], token: Int) {
    guard !closed, !recent.isEmpty else { return }
    guard let ms = delays.first else {
      watch()
      return
    }
    later(ms) { f in
      guard f.session == nil, !f.closed, f.settleVersion == token else { return }
      f.raise()
      f.settle(Array(delays.dropFirst()), token: token)
    }
  }

  // CRÍTICO: escribir el volumen mientras los auriculares cambian de modo puede dejar un canal más
  // bajo que el otro. Durante los cinco segundos siguientes a terminar se comprueba que el balance
  // sigue donde estaba al empezar; después manda lo que ponga quien escucha.
  private func raise() {
    let now = ContinuousClock.now
    recent = recent.filter { $0.value.active(now) }
    for (uid, r) in recent where saved[uid] == nil {
      guard let s = audio.read(uid, microphone: nil) else { continue }
      let switched = s.rate != r.rate || s.inputRate != r.inputRate
      if r.left(s) {
        if s.muted, r.lowered == 0 { _ = audio.mute(false, on: s.id) }
        _ = audio.volume(r.original, on: s.id)
        if let b = r.balance { _ = audio.balance(b, on: s.id) }
      } else if let b = r.balance, now < r.steady {
        _ = audio.balance(b, on: s.id)
      }
      if switched { recent[uid] = nil }
    }
  }

  private func later(_ ms: Int = 15, _ action: @escaping @Sendable (Fondo) -> Void) {
    let version = revision
    schedule(ms) { [weak self] in
      guard let self else { return }
      self.queue.async {
        if self.revision == version { action(self) }
      }
    }
  }

  @discardableResult private func persist() -> Bool {
    do {
      if saved.isEmpty {
        if FileManager.default.fileExists(atPath: file.path) {
          try FileManager.default.removeItem(at: file)
        }
      } else {
        try JSONEncoder().encode(saved).write(to: file, options: .atomic)
      }
      return true
    } catch {
      report("output save", error)
      return false
    }
  }

  // CRÍTICO: un aparato puede desconectarse o seguir en llamada con el volumen bajado. Se vigilan
  // todos los pendientes hasta que vuelven a música.
  private func recover() {
    guard session == nil, !closed else { return }
    for (uid, record) in saved {
      if let now = audio.read(uid, microphone: record.microphone), !record.changed(now) {
        restoreNow(uid, recovery: true)
      }
    }
  }

  private func pendingKeys() -> Set<String> {
    let now = ContinuousClock.now
    return Set(saved.keys).union(recent.filter { $0.value.needsWatch(now) }.keys)
  }

  private func scheduleWatchExpiry() {
    watchExpiry?.cancel()
    watchExpiry = nil
    guard session == nil, !closed, saved.isEmpty else { return }
    let now = ContinuousClock.now
    var next: ContinuousClock.Instant?
    for r in recent.values where r.needsWatch(now) {
      let limit = r.unseen ? r.unseenUntil : r.steady
      if next == nil || limit < next! { next = limit }
    }
    guard let next else { return }
    let d = now.duration(to: next).components
    let ms = max(50, Int(d.seconds * 1000 + d.attoseconds / 1_000_000_000_000_000) + 50)
    let item = DispatchWorkItem { [weak self] in
      guard let self, self.session == nil, !self.closed else { return }
      self.recent = self.recent.filter { $0.value.active() }
      self.watch()
    }
    watchExpiry = item
    queue.asyncAfter(deadline: .now() + .milliseconds(ms), execute: item)
  }

  private func watch() {
    let pending = pendingKeys()
    guard session == nil, !closed, !pending.isEmpty else {
      watchExpiry?.cancel()
      watchExpiry = nil
      watchPending = false
      if observing || !watched.isEmpty || !watchedPending.isEmpty {
        observing = false
        watched = []
        watchedPending = []
        audio.observe(nil) {}
      }
      return
    }
    let present = pending.compactMap { audio.read($0, microphone: saved[$0]?.microphone) }
    let ids = present.map(\.id).sorted()
    if !observing || ids != watched || pending != watchedPending {
      watched = ids
      watchedPending = pending
      observing = true
      audio.observe(present) { [weak self] in
        guard let self else { return }
        self.queue.async {
          guard self.session == nil, !self.closed, !self.watchPending else { return }
          self.watchPending = true
          // CRÍTICO: la frecuencia puede volver antes que el volumen; se espera a que se asiente.
          self.later(150) { f in
            f.watchPending = false
            guard f.session == nil, !f.closed else { return }
            f.recover()
            f.raise()
            f.startSettle([500, 1500, 3000])
            f.watch()
          }
        }
      }
    }
    scheduleWatchExpiry()
  }

  private func listen(_ s: OutputState) {
    observing = false
    watched = []
    watchedPending = []
    watchExpiry?.cancel()
    watchExpiry = nil
    audio.observe([s]) { [weak self] in
      guard let self else { return }
      self.queue.async { self.changed() }
    }
  }

  private func select(_ s: OutputState) {
    revision += 1
    if let old = current, old.uid != s.uid { restoreNow(old.uid) }
    retrying = false
    current = s
    ignored = false
    gap = false
    busy = s.busy
    listen(s)
    if saved[s.uid] == nil {
      let known = recent[s.uid].flatMap { $0.left(s) ? $0.original : nil }
      let stereo = recent[s.uid].flatMap { $0.left(s) ? $0.balance : nil }
      guard !s.muted, s.volume != 0 || known != nil,
        (s.adjustable && s.volume != nil) || (mode == .mute && s.canMute)
      else {
        ignored = true
        gate?.finish()
        return
      }
      saved[s.uid] = SavedOutput(
        rate: s.rate, inputRate: s.inputRate,
        microphone: microphone, music: Level(s, original: known, balance: stereo))
    } else if !reconcile(s) {
      gate?.finish()
      return
    }
    lower(s, steps: s.running ? (s.bluetooth ? 13 : 16) : 1)
  }

  private func retry() {
    guard !retrying, retries < 100 else { return }
    retries += 1
    retrying = true
    later { f in
      f.retrying = false
      f.changed()
    }
  }

  private func changed() {
    guard session != nil, !closing else { return }
    guard let s = audio.read(nil, microphone: microphone) else {
      retry()
      return
    }
    guard s.uid == current?.uid else {
      select(s)
      return
    }
    guard !ignored, let old = saved[s.uid] else { return }
    guard reconcile(s) else { return }
    if old.inCall != saved[s.uid]?.inCall || old.level.muted != s.muted {
      revision += 1
      lower(s, steps: 1)
    }
  }

  private func reconcile(_ s: OutputState) -> Bool {
    guard var record = saved[s.uid] else { return false }
    if record.music.original != nil && (s.volume == nil || !s.adjustable) {
      gap = true
      if !closing { retry() }
      return false
    }
    // CRÍTICO: unos auriculares que ya venían de una llamada conservan su frecuencia. Si cambia al
    // terminar, esa es la de música.
    if closing, record.inferred, record.changed(s) {
      record.rate = s.rate
      record.inputRate = s.inputRate
      record.inferred = false
    }
    if s.rate > 0, record.rate > 0, s.rate != record.rate {
      record.callRate = s.rate
    }
    let switched = record.changed(s)
    if switched { record.inferred = false }
    let opening =
      s.own && s.bluetooth && !closing && !switched && !record.inCall
      && ContinuousClock.now < opened + .milliseconds(2500)
      && (!record.level.matches(s.volume) || s.muted != record.level.muted)
    if current?.id != s.id || current?.input != s.input { listen(s) }
    current = s
    retries = 0
    // CRÍTICO: al soltar el micro el volumen también desaparece un instante; no es otra llamada.
    if gap, closing, !switched, !record.inCall, record.call != nil {
      record.music.expected = s.volume
      record.music.muted = s.muted
    } else if (switched != record.inCall && !record.inferred) || (gap && s.bluetooth) || opening {
      record.inferred = !switched && !record.inCall
      if switched || (!record.inCall && (gap || opening)) {
        if record.call == nil { record.call = .call(s) }
        record.inCall = true
      } else {
        record.inCall = false
      }
      record.level.expected = s.volume
      record.level.muted = s.muted
      saved[s.uid] = record
      gap = false
      return persist()
    }
    gap = false
    saved[s.uid] = record
    if !record.level.matches(s.volume) || s.muted != record.level.muted {
      abandon(s)
      return false
    }
    return true
  }

  private func abandon(_ s: OutputState) {
    revision += 1
    ignored = true
    factor.store(1, ordering: .relaxed)
    if let level = saved[s.uid]?.level {
      if level.muted && s.muted { setMute(false, s) }
      if level.matches(s.volume), let v = level.original {
        _ = write(v, s)
      } else if let b = level.balance {
        _ = audio.balance(b, on: s.id)
      }
    }
    if saved[s.uid]?.inCall == true {
      saved[s.uid]?.call = .call(s)
    } else {
      saved[s.uid] = nil
    }
    persist()
    gate?.finish()
    waiters.forEach { $0.finish() }
    waiters.removeAll()
  }

  private func lower(_ s: OutputState, steps: Int) {
    guard let level = saved[s.uid]?.level else { return }
    let target = mode == .mute ? 0 : (level.original ?? 0) * Self.lowered
    saved[s.uid]?.level.floor = min(target, level.floor ?? target)
    guard persist() else {
      if saved[s.uid]?.inCall == false && level.expected == level.original { saved[s.uid] = nil }
      ignored = true
      gate?.finish()
      return
    }
    factor.store(mode == .mute ? 0 : Self.lowered, ordering: .relaxed)
    ramp(s, from: s.volume ?? 0, to: target, step: 1, count: steps)
  }

  private func setMute(_ value: Bool, _ s: OutputState) {
    guard s.canMute, saved[s.uid]?.level.muted != value else { return }
    saved[s.uid]?.level.muted = value
    if (!persist() && value) || !audio.mute(value, on: s.id) {
      saved[s.uid]?.level.muted = !value
      report("output mute", Store.failure)
    }
  }

  private func write(_ value: Float, _ s: OutputState) -> Bool {
    guard var level = saved[s.uid]?.level, level.original != nil else { return true }
    if level.expected == value { return true }
    let previous = level.expected
    level.expected = value
    saved[s.uid]?.level = level
    if !audio.volume(value, on: s.id) {
      saved[s.uid]?.level.expected = previous
      report("output volume", Store.failure)
      return false
    }
    if let b = level.balance { _ = audio.balance(b, on: s.id) }
    return true
  }

  private func ramp(_ s: OutputState, from: Float, to: Float, step: Int, count: Int) {
    if step == 1 { nextStep = .now }
    let t = Float(step) / Float(count)
    let value = step == count ? to : from + (to - from) * t * t * (3 - 2 * t)
    guard write(value, s) else {
      gate?.finish()
      if closing {
        restoreNow(s.uid)
        finish()
      }
      return
    }
    if step == count || from == to || saved[s.uid]?.level.original == nil {
      if closing {
        if saved[s.uid]?.level.muted == true || saved[s.uid]?.inCall == true {
          restoreNow(s.uid)
        } else {
          saved[s.uid] = nil
          persist()
        }
        finish()
      } else {
        // CRÍTICO: el paso a modo llamada cruje; se tapa con Mute y, si no llega, se quita solo.
        let hidden =
          mode == .lower && s.own && !busy && s.running && saved[s.uid]?.inCall == false
        setMute(mode == .mute || hidden, s)
        if hidden {
          later(700) { f in
            if let now = f.audio.read(s.uid, microphone: f.microphone), f.reconcile(now) {
              f.setMute(false, now)
            }
          }
        }
        gate?.finish()
      }
      return
    }
    nextStep += .milliseconds(15)
    let delay = ContinuousClock.now.duration(to: nextStep).components
    let ms = max(0, min(15, Int(delay.seconds * 1000 + delay.attoseconds / 1_000_000_000_000_000)))
    later(ms) { f in
      guard let next = f.audio.read(s.uid, microphone: f.microphone) else {
        if f.closing { f.checkReturn(0) } else { f.retry() }
        return
      }
      let before = f.saved[s.uid]?.inCall
      guard f.reconcile(next) else {
        if f.closing { f.checkReturn(100) }
        return
      }
      if before != f.saved[s.uid]?.inCall {
        if f.closing { f.checkReturn(0) } else { f.lower(next, steps: 1) }
      } else {
        f.ramp(next, from: from, to: to, step: step + 1, count: count)
      }
    }
  }

  private func checkReturn(_ remaining: Int) {
    guard let uid = current?.uid, let old = saved[uid] else {
      finish()
      return
    }
    let remaining = ContinuousClock.now >= deadline || current?.own == false ? 0 : remaining
    if let s = audio.read(uid, microphone: microphone), reconcile(s) {
      if saved[uid]?.inCall == true && remaining > 0 {
        if !ignored {
          setMute(true, s)
          if let v = saved[uid]?.call?.original { _ = write(v, s) }
        }
      } else {
        if ignored && saved[uid]?.inCall == true {
          finish()
          return
        }
        if old.inCall && saved[uid]?.inCall == false, let v = old.music.original {
          _ = write(mode == .mute ? 0 : v * Self.lowered, s)
        }
        setMute(false, s)
        let level = saved[uid]?.level
        ramp(s, from: level?.expected ?? 0, to: level?.original ?? 0, step: 1, count: 24)
        return
      }
    }
    guard remaining > 0, saved[uid] != nil else {
      restoreNow(uid)
      finish()
      return
    }
    later { $0.checkReturn(remaining - 1) }
  }

  private func restoreNow(_ uid: String, recovery: Bool = false) {
    guard let record = saved[uid], let s = audio.read(uid, microphone: record.microphone) else {
      return
    }
    let inCall = record.changed(s) && record.call != nil
    let level = inCall ? record.call ?? record.music : record.music
    if level.original != nil && (s.volume == nil || !s.adjustable) {
      return
    }
    if (level.muted || record.call?.muted == true || record.music.muted) && s.muted {
      guard audio.mute(false, on: s.id) else { return }
    }
    if let v = level.original, level.matches(s.volume) || (recovery && level.touched(s.volume)) {
      guard audio.volume(v, on: s.id) else { return }
      if let b = level.balance { _ = audio.balance(b, on: s.id) }
      if !inCall, recovery, s.bluetooth, record.music.balance != nil {
        recent[uid] = Recent(
          original: v, balance: record.music.balance, lowered: v * Self.lowered, rate: s.rate,
          inputRate: s.inputRate, unseen: false)
      }
    }
    if inCall {
      saved[uid]?.call?.muted = false
      saved[uid]?.call?.expected = level.original
    } else {
      saved[uid] = nil
    }
    persist()
  }
}
