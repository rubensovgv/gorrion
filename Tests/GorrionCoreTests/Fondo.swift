import Foundation
import Synchronization
import Testing

@testable import GorrionCore

private final class FakeOutput: AudioOutput {
  struct State {
    var output = OutputState(
      uid: "pods", id: 108, rate: 48000, input: 114, inputRate: 24000,
      bluetooth: true, running: true, volume: 0.375, adjustable: true, muted: false, canMute: true)
    var old: OutputState?
    var change: (@Sendable () -> Void)?
    var levels = [Float]()
    var drift: Float?
    var reads = 0
    var observes = 0
  }
  let state = Mutex(State())
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  let blocked: DispatchSemaphore?
  init(blocked: DispatchSemaphore? = nil) throws {
    self.blocked = blocked
    try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
  }
  deinit { try? FileManager.default.removeItem(at: root) }
  var output: OutputState { state.withLock { $0.output } }
  var levels: [Float] { state.withLock { $0.levels } }
  var file: Bool {
    FileManager.default.fileExists(atPath: root.appendingPathComponent("output.json").path)
  }
  func read(_ uid: String?, microphone: String?) -> OutputState? {
    blocked?.wait()
    return state.withLock {
      $0.reads += 1
      return uid == nil || uid == $0.output.uid ? $0.output : $0.old.flatMap { $0.uid == uid ? $0 : nil }
    }
  }
  func volume(_ value: Float, on id: UInt32) -> Bool {
    state.withLock {
      if id == $0.output.id {
        guard $0.output.adjustable else { return false }
        $0.output.volume = value
        if let drift = $0.drift, $0.output.balance != nil { $0.output.balance = drift }
        $0.levels.append(value)
      } else {
        $0.old?.volume = value
        if let drift = $0.drift, $0.old?.balance != nil { $0.old?.balance = drift }
      }
      return true
    }
  }
  func balance(_ value: Float, on id: UInt32) -> Bool {
    state.withLock {
      if id == $0.output.id {
        if $0.output.balance != nil { $0.output.balance = value }
      } else if $0.old?.balance != nil {
        $0.old?.balance = value
      }
      return true
    }
  }
  func mute(_ value: Bool, on id: UInt32) -> Bool {
    state.withLock {
      if id == $0.output.id { $0.output.muted = value } else { $0.old?.muted = value }
    }
    return true
  }
  func observe(_ states: [OutputState]?, change: @escaping @Sendable () -> Void) {
    state.withLock {
      if states != nil { $0.observes += 1 }
      $0.change = states == nil ? nil : change
    }
  }
  func update(_ body: (inout OutputState) -> Void) {
    let notify = state.withLock { s in
      body(&s.output)
      return s.change
    }
    notify?()
  }
  func controller() -> Fondo { Fondo(root, self) { _, step in step() } }
}

private func eventually(_ condition: () -> Bool) async throws {
  for _ in 0..<500 {
    if condition() { return }
    try await Task.sleep(for: .milliseconds(2))
  }
  #expect(condition())
}

@Test(arguments: [true, false]) func fondoLegacy(_ enabled: Bool) throws {
  let data = Data(
    """
    {"duckSystemAudio":\(enabled),"userName":"Ana","historyLimit":50,"sounds":false,"language":"it"}
    """.utf8)
  let settings = try JSONDecoder().decode(AppSettings.self, from: Store.migrate(data))
  #expect(settings.backgroundAudio == .lower && settings.userName == "Ana")
  #expect(settings.historyLimit == 50 && !settings.sounds && settings.language == "it")
}

@Test func fondoBluetooth() async throws {
  let a = try FakeOutput()
  let f = a.controller()
  let input = Capture(fondo: f) { _, sink in
    #expect(abs((a.output.volume ?? -1) - 0.13125) < 0.00001)
    #expect(a.file)
    try sink.append(Data(count: 64))
  }
  try await input.start(a.root.appendingPathComponent("audio"), AppSettings()) { _ in }
  let down = a.levels
  #expect(down.count == 13 && down == down.sorted(by: >))
  await input.stop()
  await f.restored()
  let up = Array(a.levels.dropFirst(down.count))
  #expect(up.count == 24 && up == up.sorted())
  #expect(a.output.volume == 0.375 && !a.file)
}

@Test func fondoAirPods() async throws {
  let a = try FakeOutput()
  let f = Fondo(a.root, a)
  let id = UUID()
  a.update { $0.running = false }
  await f.begin(id, .lower, nil)
  try await eventually { a.output.volume == 0.375 * 0.35 }
  a.update {
    $0.volume = nil
    $0.adjustable = false
    $0.inputRate = 48000
  }
  try await Task.sleep(for: .milliseconds(20))
  a.update {
    $0.volume = 0.2667
    $0.adjustable = true
  }
  try await eventually { a.output.volume == 0.2667 * 0.35 }
  f.end(id)
  try await eventually { a.output.volume == 0.2667 && a.output.muted }
  a.update {
    $0.volume = nil
    $0.adjustable = false
    $0.inputRate = 24000
  }
  try await Task.sleep(for: .milliseconds(25))
  a.update {
    $0.volume = 0.375
    $0.adjustable = true
    $0.muted = false
  }
  await f.restored()
  #expect(a.output.volume == 0.375 && !a.output.muted && !a.file)
}

@Test func fondoEncadenado() async throws {
  let a = try FakeOutput()
  let f = Fondo(a.root, a)
  let id = UUID()
  await f.begin(id, .mute, nil)
  try await eventually { a.output.muted }
  f.end(id)
  try await eventually { (a.output.volume ?? 0) > 0 }
  let second = UUID()
  await f.begin(second, .lower, nil)
  try await eventually { a.output.volume == 0.375 * 0.35 }
  f.end(second)
  await f.restored()
  #expect(a.output.volume == 0.375 && !a.output.muted)
}

@Test func fondoUsuario() async throws {
  let a = try FakeOutput()
  let f = a.controller()
  let id = UUID()
  await f.begin(id, .lower, nil)
  a.update { $0.volume = 0.7 }
  f.end(id)
  await f.restored()
  #expect(a.output.volume == 0.7 && !a.file)
}

@Test func fondoCambio() async throws {
  let a = try FakeOutput()
  let f = a.controller()
  let id = UUID()
  await f.begin(id, .lower, nil)
  a.state.withLock { $0.old = $0.output }
  a.update { $0 = altavoz }
  try await eventually { a.output.volume == 0.8 * 0.35 }
  #expect(a.state.withLock { $0.old?.volume } == 0.375)
  f.end(id)
  await f.restored()
  #expect(a.output.volume == 0.8)
}

@Test func fondoLimites() async throws {
  let a = try FakeOutput()
  let f = a.controller()
  await f.begin(UUID(), .keep, nil)
  #expect(a.state.withLock { $0.reads } == 0)
  a.update { $0.muted = true }
  await f.begin(UUID(), .mute, nil)
  #expect(a.output.muted && a.levels.isEmpty)
  a.update {
    $0.muted = false
    $0.volume = 0
  }
  await f.begin(UUID(), .mute, nil)
  #expect(!a.output.muted && a.levels.isEmpty)
  a.update {
    $0.volume = nil
    $0.adjustable = false
    $0.canMute = false
  }
  await f.begin(UUID(), .mute, nil)
  #expect(!a.file)
  a.update { $0.canMute = true }
  await f.begin(UUID(), .mute, nil)
  #expect(a.output.muted && a.levels.isEmpty)
  f.shutdown()
  #expect(!a.output.muted && !a.file)
}

@Test(arguments: [true, false]) func fondoRecuperar(_ user: Bool) async throws {
  let a = try FakeOutput()
  await a.controller().begin(UUID(), .mute, nil)
  #expect(a.output.muted && a.file)
  if user {
    a.update {
      $0.volume = 0.8
      $0.muted = false
    }
  }
  a.controller().shutdown()
  #expect(a.output.volume == (user ? 0.8 : 0.375))
  #expect(!a.output.muted && !a.file)
}

@Test func fondoBloqueado() async throws {
  let block = DispatchSemaphore(value: 0)
  let a = try FakeOutput(blocked: block)
  let f = a.controller()
  let c = Capture(fondo: f) { _, sink in try sink.append(Data(count: 128)) }
  let start = ContinuousClock.now
  let url = a.root.appendingPathComponent("audio")
  try await c.start(url, AppSettings()) { _ in }
  await c.stop()
  #expect(start.duration(to: .now) < .milliseconds(350))
  #expect(try Data(contentsOf: url).count == 128)
  for _ in 0..<100 { block.signal() }
  await f.restored()
  #expect(a.output.volume == 0.375)
}

@Test(arguments: [false, true]) func fondoCancelar(_ fail: Bool) async throws {
  let a = try FakeOutput()
  let f = a.controller()
  let c = Capture(fondo: f) { _, _ in if fail { throw Store.failure } }
  let task = Task {
    try await c.start(a.root.appendingPathComponent("audio"), AppSettings()) { _ in }
  }
  try await eventually { a.output.volume == 0.375 * 0.35 }
  task.cancel()
  await c.stop()
  _ = await task.result
  await f.restored()
  #expect(a.output.volume == 0.375 && !a.file)
}

@Test @MainActor func fondoReposo() async throws {
  let a = try FakeOutput()
  let source = Catalog(root: Catalog.standard).folder(.whisperTurbo)
  guard FileManager.default.fileExists(atPath: source.path) else { return }
  let dest = Catalog(root: a.root).folder(.whisperTurbo)
  try FileManager.default.createDirectory(
    at: dest.deletingLastPathComponent(), withIntermediateDirectories: true)
  try FileManager.default.createSymbolicLink(at: dest, withDestinationURL: source)
  let app = try LiveGorrion(directory: a.root)
  app.settings.engine = .whisperTurbo
  app.idleDelay = .milliseconds(40)
  app.phase = .starting
  app.preload()
  await app.preloading?.value
  try await Task.sleep(for: .milliseconds(70))
  #expect(await app.pipeline.local.loaded)
  #expect(getenv("GGML_METAL_NO_RESIDENCY").map { String(cString: $0) } == "1")
  app.phase = .idle
  app.activityChanged()
  await app.idleRelease?.value
  #expect(await !app.pipeline.local.loaded)
}

@Test func fondoSinEspera() async throws {
  let a = try FakeOutput()
  let f = Fondo(a.root, a) { _, _ in Issue.record("Rampa innecesaria") }
  a.update { $0.running = false }
  let start = ContinuousClock.now
  await f.begin(UUID(), .lower, nil)
  #expect(start.duration(to: .now) < .milliseconds(150))
  try await eventually { a.output.volume == 0.375 * 0.35 }
  f.shutdown()
  #expect(a.output.volume == 0.375)
}

@Test func fondoRecuperarLlamada() async throws {
  let a = try FakeOutput()
  var f: Fondo? = a.controller()
  await f?.begin(UUID(), .lower, nil)
  a.update {
    $0.inputRate = 48000
    $0.volume = 0.2667
  }
  try await eventually { a.output.volume == 0.2667 * 0.35 }
  f = nil
  let next = a.controller()
  try await eventually { a.output.volume == 0.2667 }
  a.update {
    $0.inputRate = 24000
    $0.volume = 0.375 * 0.35
  }
  try await eventually { a.output.volume == 0.375 && !a.file }
  next.shutdown()
}

@Test func fondoFalloAlAbrir() async throws {
  let a = try FakeOutput()
  let f = a.controller()
  let input = Capture(fondo: f) { _, _ in Issue.record("No debería abrirse el micrófono") }
  let url = a.root.appendingPathComponent("audio")
  try Data([1]).write(to: url)
  await #expect(throws: (any Error).self) {
    try await input.start(url, AppSettings()) { _ in }
  }
  await f.restored()
  #expect(a.output.volume == 0.375 && !a.file)
  #expect(try Data(contentsOf: url) == Data([1]))
}

@Test func fondoSinBluetooth() async throws {
  let a = try FakeOutput()
  a.update { $0.bluetooth = false }
  let steps = Mutex([@Sendable () -> Void]())
  let f = Fondo(a.root, a) { _, step in steps.withLock { $0.append(step) } }
  await f.begin(UUID(), .lower, nil)
  try await eventually { steps.withLock { !$0.isEmpty } }
  #expect(a.levels.count == 1)
  f.shutdown()
  #expect(a.output.volume == 0.375 && !a.file)
}

@Test func fondoEscalones() async throws {
  let a = try FakeOutput()
  let f = Fondo(a.root, a)
  let id = UUID()
  await f.begin(id, .lower, nil)
  try await eventually { a.output.muted }
  a.update {
    $0.inputRate = 48000
    $0.volume = 4 / 15
  }
  try await eventually { abs((a.output.volume ?? 1) - 4 / 15 * 0.35) < 0.001 && !a.output.muted }
  a.update { $0.volume = 1 / 15 }
  #expect(f.factor.load(ordering: .relaxed) == 0.35)
  f.end(id)
  try await eventually { a.output.volume == 4 / 15 && a.output.muted }
  a.update {
    $0.inputRate = 24000
    $0.volume = 0.375 * 0.35
  }
  await f.restored()
  #expect(a.output.volume == 0.375 && !a.output.muted && !a.file)
  #expect(f.factor.load(ordering: .relaxed) == 1)
}

@Test func fondoSalirGrabando() async throws {
  let a = try FakeOutput()
  let f = Fondo(a.root, a)
  await f.begin(UUID(), .lower, nil)
  try await eventually { a.output.muted }
  a.update {
    $0.inputRate = 48000
    $0.volume = 0.2667
  }
  try await eventually { a.output.volume == 0.2667 * 0.35 }
  DispatchQueue.global().asyncAfter(deadline: .now() + 0.2) {
    a.update {
      $0.inputRate = 24000
      $0.volume = 0.375 * 0.35
    }
  }
  f.shutdown()
  #expect(a.output.volume == 0.375 && !a.output.muted && !a.file)
}

private let altavoz = OutputState(
  uid: "speaker", id: 42, rate: 48000, input: 0, inputRate: 0, bluetooth: false, running: true,
  volume: 0.8, adjustable: true, muted: false, canMute: true, own: false)

private func enLlamada(_ a: FakeOutput, _ f: Fondo, _ id: UUID = UUID()) async throws {
  await f.begin(id, .lower, nil)
  try await eventually { a.output.muted }
  a.update {
    $0.inputRate = 48000
    $0.volume = 0.2667
  }
  try await eventually { a.output.volume == 0.2667 * 0.35 }
}

@Test(arguments: [false, true]) func fondoDesconectar(_ reopen: Bool) async throws {
  let a = try FakeOutput()
  var f: Fondo? = Fondo(a.root, a)
  let id = UUID()
  try await enLlamada(a, f!, id)
  a.update { $0 = altavoz }
  try await eventually { a.output.volume == 0.8 * 0.35 }
  f?.end(id)
  await f?.restored()
  #expect(a.output.volume == 0.8 && a.file)
  if reopen {
    f = nil
    f = Fondo(a.root, a)
    try await eventually { a.state.withLock { $0.change != nil } }
  }
  let notify = a.state.withLock {
    $0.old = OutputState(
      uid: "pods", id: 230, rate: 48000, input: 231, inputRate: 24000, bluetooth: true,
      running: false, volume: 0.375 * 0.35, adjustable: true, muted: false, canMute: true)
    return $0.change
  }
  notify?()
  try await eventually { a.state.withLock { $0.old?.volume } == 0.375 && !a.file }
  f?.shutdown()
}

@Test func fondoCambioEnLlamada() async throws {
  let a = try FakeOutput()
  let f = Fondo(a.root, a)
  let id = UUID()
  try await enLlamada(a, f, id)
  a.state.withLock { $0.old = $0.output }
  a.update { $0 = altavoz }
  try await eventually { a.output.volume == 0.8 * 0.35 }
  f.end(id)
  await f.restored()
  #expect(a.output.volume == 0.8 && a.file)
  let notify = a.state.withLock {
    $0.old?.inputRate = 24000
    $0.old?.volume = 0.375 * 0.35
    return $0.change
  }
  notify?()
  try await eventually { a.state.withLock { $0.old?.volume } == 0.375 && !a.file }
}

@Test func fondoYaEnLlamada() async throws {
  let a = try FakeOutput()
  let f = Fondo(a.root, a)
  a.update {
    $0.busy = true
    $0.inputRate = 48000
    $0.volume = 0.2667
  }
  let id = UUID()
  await f.begin(id, .lower, nil)
  try await eventually { a.output.volume == 0.2667 * 0.35 }
  #expect(!a.output.muted)
  f.end(id)
  await f.restored()
  #expect(a.output.volume == 0.2667 && !a.file)
}

@Test func fondoHuecoAlVolver() async throws {
  let a = try FakeOutput()
  let f = Fondo(a.root, a)
  let id = UUID()
  try await enLlamada(a, f, id)
  f.end(id)
  try await eventually { a.output.volume == 0.2667 && a.output.muted }
  a.update { $0.inputRate = 24000 }
  try await Task.sleep(for: .milliseconds(30))
  a.update {
    $0.volume = nil
    $0.adjustable = false
  }
  try await Task.sleep(for: .milliseconds(20))
  a.update {
    $0.volume = 0.375 * 0.35
    $0.adjustable = true
    $0.muted = false
  }
  await f.restored()
  #expect(a.output.volume == 0.375 && !a.output.muted && !a.file)
}

@Test func fondoOtroMicro() async throws {
  let a = try FakeOutput()
  let f = Fondo(a.root, a)
  a.update { $0.own = false }
  let id = UUID()
  await f.begin(id, .lower, "BuiltIn")
  try await eventually { a.output.volume == 0.375 * 0.35 }
  #expect(!a.output.muted)
  a.update {
    $0.volume = nil
    $0.adjustable = false
  }
  try await Task.sleep(for: .milliseconds(20))
  a.update {
    $0.inputRate = 48000
    $0.volume = 0.2667
    $0.adjustable = true
  }
  try await eventually { a.output.volume == 0.2667 * 0.35 }
  f.end(id)
  let start = ContinuousClock.now
  while a.output.volume != 0.2667, start.duration(to: .now) < .seconds(3) {
    #expect(!a.output.muted)
    try await Task.sleep(for: .milliseconds(5))
  }
  await f.restored()
  #expect(start.duration(to: .now) < .milliseconds(900))
  #expect(a.output.volume == 0.2667 && a.file)
  a.update { $0.inputRate = 24000 }
  try await Task.sleep(for: .milliseconds(30))
  a.update { $0.volume = 0.375 * 0.35 }
  try await eventually { a.output.volume == 0.375 && !a.file }
}

@Test(arguments: [false, true]) func fondoSinAviso(_ chained: Bool) async throws {
  let a = try FakeOutput()
  let f = Fondo(a.root, a)
  a.update { $0.inputRate = 48000 }
  let id = UUID()
  await f.begin(id, .lower, nil)
  try await eventually { a.output.volume == 0.375 * 0.35 }
  f.end(id)
  await f.restored()
  #expect(a.output.volume == 0.375 && !a.file)
  a.state.withLock {
    $0.output.inputRate = 24000
    $0.output.volume = 0.375 * 0.35
  }
  if chained {
    let next = UUID()
    await f.begin(next, .lower, nil)
    f.end(next)
    await f.restored()
  }
  try await eventually { a.output.volume == 0.375 && !a.file }
}

@Test(arguments: [BackgroundAudio.lower, .mute]) func fondoVeniaDeLlamada(_ mode: BackgroundAudio)
  async throws
{
  let a = try FakeOutput()
  let f = Fondo(a.root, a)
  a.update { $0.inputRate = 48000 }
  let id = UUID()
  await f.begin(id, mode, nil)
  try await eventually { a.output.muted }
  a.update {
    $0.volume = 0.2667
    $0.muted = false
  }
  try await eventually { a.output.volume == (mode == .mute ? 0 : 0.2667 * 0.35) }
  f.end(id)
  try await eventually { a.output.volume == 0.2667 && a.output.muted }
  a.update {
    $0.inputRate = 24000
    $0.volume = nil
    $0.adjustable = false
  }
  try await Task.sleep(for: .milliseconds(20))
  a.update {
    $0.volume = mode == .mute ? 0 : 0.375 * 0.35
    $0.adjustable = true
    $0.muted = false
  }
  await f.restored()
  #expect(a.output.volume == 0.375 && !a.output.muted && !a.file)
}

@Test(arguments: [false, true]) func fondoSalidaVuelveConEntradaFija(_ tarde: Bool) async throws {
  let a = try FakeOutput()
  a.update {
    $0.rate = 48000
    $0.inputRate = 48000
    $0.volume = 0.25
    $0.balance = 0.5
  }
  let f = Fondo(a.root, a)
  let id = UUID()
  await f.begin(id, .lower, nil)
  try await eventually { a.output.muted }
  a.update {
    $0.rate = 24000
    $0.inputRate = 24000
    $0.volume = 0.13
    $0.balance = nil
    $0.muted = false
  }
  try await eventually { abs((a.output.volume ?? 1) - 0.13 * 0.35) < 0.001 }
  f.end(id)
  if tarde {
    await f.restored()
    #expect(a.file)
    a.update {
      $0.rate = 48000
      $0.inputRate = 24000
      $0.volume = 0.25 * 0.35
      $0.balance = 0.1
      $0.muted = false
    }
    try await eventually { a.output.volume == 0.25 && a.output.balance == 0.5 && !a.file }
  } else {
    try await eventually { abs((a.output.volume ?? 0) - 0.13) < 0.001 && a.output.muted }
    a.update {
      $0.rate = 48000
      $0.inputRate = 24000
      $0.volume = 0.25 * 0.35
      $0.balance = 0.5
      $0.muted = false
    }
    await f.restored()
    #expect(a.output.volume == 0.25 && a.output.balance == 0.5 && !a.output.muted && !a.file)
  }
  f.shutdown()
}

@Test(arguments: [Float(0.5), Float(0.65)]) func fondoConservaBalance(_ inicial: Float) async throws
{
  let a = try FakeOutput()
  a.state.withLock {
    $0.output.balance = inicial
    $0.drift = 0.1
  }
  let f = a.controller()
  let id = UUID()
  await f.begin(id, .lower, nil)
  #expect(a.output.balance == inicial)
  f.end(id)
  await f.restored()
  #expect(a.output.volume == 0.375 && a.output.balance == inicial && !a.file)
}

private final class FuenteFalsa: Fuente {
  let device: UInt32 = 0
  let sana = true
  let stops = Atomic<Int>(0)
  let drains = Atomic<Int>(0)
  func vaciar() { drains.add(1, ordering: .relaxed) }
  func stop() { stops.add(1, ordering: .relaxed) }
}

private extension Capture {
  func activarBluetoothPrueba(_ delay: Duration, _ fuente: FuenteFalsa) {
    bluetooth = true
    entrada = fuente
    bluetoothDelay = delay
  }
}

@Test func capturaSueltaMicroBluetooth() async throws {
  let c = Capture { _, _ in }
  let fuente = FuenteFalsa()
  await c.activarBluetoothPrueba(.milliseconds(25), fuente)
  await c.stop()
  let drained = fuente.drains.load(ordering: .relaxed)
  let held = fuente.stops.load(ordering: .relaxed)
  let shut = c.closed.load(ordering: .relaxed)
  #expect(drained == 1 && held == 0 && shut)
  try await eventually { fuente.stops.load(ordering: .relaxed) == 1 }
  let early = Capture { _, _ in }
  let otra = FuenteFalsa()
  await early.activarBluetoothPrueba(.seconds(5), otra)
  await early.stop()
  await early.detach()
  let released = otra.stops.load(ordering: .relaxed)
  #expect(released == 1)
  let cable = Capture { _, _ in }
  let fija = FuenteFalsa()
  await cable.activarBluetoothPrueba(.seconds(5), fija)
  await cable.desactivarBluetoothPrueba()
  await cable.stop()
  let direct = fija.stops.load(ordering: .relaxed)
  let done = cable.closed.load(ordering: .relaxed)
  #expect(direct == 1 && done)
}

private extension Capture {
  func desactivarBluetoothPrueba() { bluetooth = false }
}

@Test func fondoVigilaElBalanceAlTerminar() async throws {
  let a = try FakeOutput()
  a.state.withLock { $0.output.balance = 0.5 }
  let f = a.controller()
  let id = UUID()
  await f.begin(id, .lower, nil)
  f.end(id)
  await f.restored()
  #expect(a.output.volume == 0.375 && a.output.balance == 0.5 && !a.file)
  a.update { $0.balance = 0.1 }
  try await eventually { a.output.balance == 0.5 }
  f.shutdown()
}

@Test func fondoNoDevuelveUnBalanceDeLlamada() async throws {
  let a = try FakeOutput()
  a.state.withLock {
    $0.output.balance = 0.5
    $0.output.volume = 0.375
  }
  try Data(
    #"{"pods":{"inferred":false,"call":{"balance":0.1,"muted":false,"original":0.375,"expected":0.375},"callRate":48000,"music":{"floor":0.109375,"muted":false,"original":0.3125,"expected":0.17640533},"inCall":true,"inputRate":24000,"rate":24000}}"#
      .utf8
  ).write(to: a.root.appendingPathComponent("output.json"))
  let f = a.controller()
  await f.restored()
  try await Task.sleep(for: .milliseconds(50))
  #expect(a.output.balance == 0.5)
  a.update {
    $0.rate = 24000
    $0.balance = nil
  }
  a.update {
    $0.rate = 48000
    $0.balance = 0.5
  }
  try await Task.sleep(for: .milliseconds(50))
  #expect(a.output.balance == 0.5)
  f.shutdown()
}

@Test func fondoNoReobservaEnBucleTrasBluetooth() async throws {
  let a = try FakeOutput()
  a.update { $0.inputRate = 48000 }
  let f = a.controller()
  let id = UUID()
  await f.begin(id, .lower, nil)
  f.end(id)
  await f.restored()
  #expect(!a.file)
  let antes = a.state.withLock { $0.observes }
  for i in 0..<40 {
    a.update { $0.volume = 0.375 + Float(i % 2) * 0.001 }
  }
  try await Task.sleep(for: .milliseconds(80))
  let despues = a.state.withLock { $0.observes }
  #expect(despues == antes)
  a.update { $0.inputRate = 24000 }
  try await eventually { a.state.withLock { $0.change == nil } }
  f.shutdown()
}
