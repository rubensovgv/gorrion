import AVFoundation
import CoreAudio
import Foundation
import Synchronization
import Testing

@testable import GorrionCore

private let hardware = ProcessInfo.processInfo.environment["GORRION_HARDWARE"]
private func now() -> Double { ProcessInfo.processInfo.systemUptime }
private func line(_ s: String) { FileHandle.standardError.write(Data(("HW " + s + "\n").utf8)) }
private final class Count: Sendable {
  let blocks = Atomic<Int>(0)
  let frames = Atomic<Int>(0)
  let first = Atomic<Double>(0)
  let peak = Mutex<Float>(0)
}
private func rates() -> String {
  let i = Devices.get(1, kAudioHardwarePropertyDefaultInputDevice, UInt32(0))
  let o = Devices.get(1, kAudioHardwarePropertyDefaultOutputDevice, UInt32(0))
  return "in=\(Devices.get(i, kAudioDevicePropertyNominalSampleRate, 0.0)) out=\(Devices.get(o, kAudioDevicePropertyNominalSampleRate, 0.0))"
}

@Suite(.serialized) struct Hardware {
@Test(.enabled(if: hardware?.contains("entrada") == true)) func hwEntrada() async throws {
  let skip = ProcessInfo.processInfo.environment["GORRION_HW_SKIP"] ?? "iPhone"
  for d in Devices.inputs where !d.name.contains(skip) {
    guard let id = Devices.id(d.id) else { continue }
    line("--- \(d.name) id=\(id) forma=\(String(describing: Devices.forma(id))) espera=\(Devices.standby(d.id)) | \(rates())")
    let c = Count()
    let t0 = now()
    do {
      let e = try Entrada(device: id, bloque: { b in
        if c.first.load(ordering: .relaxed) == 0 { c.first.store(now(), ordering: .relaxed) }
        c.blocks.add(1, ordering: .relaxed)
        c.frames.add(Int(b.frameLength), ordering: .relaxed)
        if let p = b.floatChannelData?[0] {
          var sum: Float = 0
          for i in 0..<Int(b.frameLength) { sum += p[i] * p[i] }
          let rms = (sum / Float(max(1, b.frameLength))).squareRoot()
          c.peak.withLock { $0 = max($0, rms) }
        }
      }, cambio: { line("    >> cambio") })
      try e.start()
      let started = now()
      try await Task.sleep(for: .seconds(2))
      let before = c.frames.load(ordering: .relaxed)
      let s0 = now()
      e.stop()
      let s1 = now()
      line(String(format: "    start=%.0f ms  primerBloque=%.0f ms  primerCiclo=%.0f ms  bloques=%d  marcos=%d (%.3f s) cola=%d marcos  parar=%.0f ms  pico=%.5f perdidos=%d raros=%d ciclos=%d | %@",
        (started - t0) * 1000, (c.first.load(ordering: .relaxed) - t0) * 1000, (e.primero - t0) * 1000,
        c.blocks.load(ordering: .relaxed), c.frames.load(ordering: .relaxed),
        Double(c.frames.load(ordering: .relaxed)) / e.forma.rate, c.frames.load(ordering: .relaxed) - before,
        (s1 - s0) * 1000, c.peak.withLock { $0 }, e.nucleo.perdidos, e.nucleo.raros, e.nucleo.ciclos, rates()))
    } catch { line("    ERROR \(error)") }
    try await Task.sleep(for: .seconds(2))
  }
}

@Test(.enabled(if: hardware?.contains("captura") == true)) func hwCaptura() async throws {
  let dir = FileManager.default.temporaryDirectory.appendingPathComponent("gorrion-hw-\(UUID().uuidString)")
  try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
  defer { try? FileManager.default.removeItem(at: dir) }
  let mic = ProcessInfo.processInfo.environment["GORRION_HW_MIC"]
  var settings = AppSettings()
  settings.microphoneID = mic
  settings.backgroundAudio = .keep
  for hot in [false, true, true, false] {
    let c = Capture()
    if hot {
      await c.prepare(mic, hot: true)
      try await Task.sleep(for: .milliseconds(700))
    }
    let url = dir.appendingPathComponent("\(UUID().uuidString).pcm")
    let t0 = now()
    try await c.start(url, settings) { e in line("    fallo \(e)") }
    let opened = now()
    var beat = 0.0
    while beat == 0, now() - t0 < 5 {
      beat = c.heartbeat.load(ordering: .acquiring)
      if beat == 0 { try await Task.sleep(for: .milliseconds(1)) }
    }
    try await Task.sleep(for: .seconds(2))
    let size0 = (try? FileManager.default.attributesOfItem(atPath: url.path)[.size] as? Int) ?? 0
    let s0 = now()
    c.stopped.store(true, ordering: .relaxed)
    await c.stop()
    let s1 = now()
    let size1 = (try? FileManager.default.attributesOfItem(atPath: url.path)[.size] as? Int) ?? 0
    line(String(format: "captura mic=%@ espera=%@  start=%.0f ms  latido=%.0f ms  audio=%.3f s (esperado ≈ %.3f s)  cola al parar=%.0f ms  parar=%.0f ms | %@",
      mic ?? "sistema", hot ? "sí" : "no", (opened - t0) * 1000, (beat - t0) * 1000, Double(size1) / 4 / 16000,
      s0 - t0 + (hot ? 0.3 : 0), Double(size1 - size0) / 4 / 16, (s1 - s0) * 1000, rates()))
    try await Task.sleep(for: .seconds(1))
  }
}

@Test(.enabled(if: hardware?.contains("prueba") == true)) func hwPrueba() async throws {
  let mic = ProcessInfo.processInfo.environment["GORRION_HW_MIC"]
  let rounds = Int(ProcessInfo.processInfo.environment["GORRION_HW_ROUNDS"] ?? "3") ?? 3
  for round in 0..<rounds {
    let hot = Capture()
    if round % 2 == 1 { await hot.prepare(mic, hot: true) }
    let meter = Meter()
    let trial = MicrophoneTrial()
    let t0 = now()
    try await trial.start(mic, meter: meter) { line("    ended") }
    let started = now()
    var first = 0.0
    while first == 0, now() - t0 < 8 {
      first = trial.marks.first.load(ordering: .relaxed)
      if first == 0 { try await Task.sleep(for: .milliseconds(2)) }
    }
    try await Task.sleep(for: .seconds(3))
    let info = await trial.estado()
    let s0 = now()
    await trial.stop()
    hot.stopped.store(true, ordering: .relaxed)
    await hot.stop()
    line(String(format: "prueba %d mic=%@ otraCapturaEnEspera=%@ escuchaDirecta=%@  start=%.0f ms  primerBloque=%.0f ms  señal=%@  %@  parar=%.0f ms | %@",
      round, mic ?? "sistema", round % 2 == 1 ? "sí" : "no", MicrophoneTrial.listens() ? "sí" : "no", (started - t0) * 1000, (first - t0) * 1000,
      meter.signal.load(ordering: .relaxed) ? "sí" : "NO", info, (now() - s0) * 1000, rates()))
    try await Task.sleep(for: .seconds(1))
  }
}

private func porDefecto(_ id: AudioDeviceID) {
  var a = AudioObjectPropertyAddress(
    mSelector: kAudioHardwarePropertyDefaultInputDevice, mScope: kAudioObjectPropertyScopeGlobal,
    mElement: 0)
  var v = id
  AudioObjectSetPropertyData(1, &a, 0, nil, 4, &v)
}
private func enMarcha(_ id: AudioDeviceID) -> Bool {
  Devices.get(id, kAudioDevicePropertyDeviceIsRunningSomewhere, UInt32(0)) != 0
}

@Test(.enabled(if: hardware?.contains("cambio") == true)) func hwCambio() async throws {
  let original = Devices.get(1, kAudioHardwarePropertyDefaultInputDevice, UInt32(0))
  guard
    let interno = Devices.ids.first(where: {
      Devices.transport($0) == kAudioDeviceTransportTypeBuiltIn
    }), let sinCable = Devices.ids.first(where: { Devices.wireless($0) })
  else {
    line("cambio: hace falta un micro interno y otro Bluetooth")
    return
  }
  defer { porDefecto(original) }
  porDefecto(interno)
  try await Task.sleep(for: .milliseconds(800))
  let sistema = Capture()
  await sistema.prepare(nil, hot: true)
  try await Task.sleep(for: .milliseconds(700))
  let abierta = await sistema.entrada.map { ObjectIdentifier($0) }
  line("cambio: «El del sistema» con micro interno por defecto → en espera=\(abierta != nil) | \(rates())")
  porDefecto(sinCable)
  try await Task.sleep(for: .milliseconds(2000))
  let tras = await sistema.entrada.map { ObjectIdentifier($0) }
  line("cambio: el Bluetooth pasa a ser el del sistema → en espera=\(tras != nil) micro Bluetooth en marcha=\(enMarcha(sinCable)) | \(rates())")
  sistema.stopped.store(true, ordering: .relaxed)
  await sistema.stop()

  let elegido = Capture()
  let uid = Devices.uid(interno)
  await elegido.prepare(uid, hot: true)
  try await Task.sleep(for: .milliseconds(700))
  let primera = await elegido.entrada.map { ObjectIdentifier($0) }
  porDefecto(interno)
  try await Task.sleep(for: .milliseconds(1200))
  porDefecto(sinCable)
  try await Task.sleep(for: .milliseconds(1200))
  let segunda = await elegido.entrada.map { ObjectIdentifier($0) }
  line("cambio: micro interno elegido y el del sistema va y viene → misma conexión=\(primera != nil && primera == segunda) micro Bluetooth en marcha=\(enMarcha(sinCable)) | \(rates())")
  let dir = FileManager.default.temporaryDirectory.appendingPathComponent("gorrion-hw-\(UUID().uuidString)")
  try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
  defer { try? FileManager.default.removeItem(at: dir) }
  var settings = AppSettings()
  settings.microphoneID = uid
  settings.backgroundAudio = .keep
  let url = dir.appendingPathComponent("toma.pcm")
  let t0 = now()
  try await elegido.start(url, settings) { e in line("    fallo \(e)") }
  let abierto = now()
  let tercera = await elegido.entrada.map { ObjectIdentifier($0) }
  try await Task.sleep(for: .milliseconds(500))
  elegido.stopped.store(true, ordering: .relaxed)
  await elegido.stop()
  let bytes = (try? Audio.size(url)) ?? 0
  line(String(format: "cambio: dictado justo después → start=%.0f ms  misma conexión=%@  audio=%.3f s (0,5 s + anillo previo) | %@",
    (abierto - t0) * 1000, tercera == segunda ? "sí" : "NO", Double(bytes) / 64000, rates()))
}

@Test(.enabled(if: hardware?.contains("largo") == true)) func hwLargo() async throws {
  let mic = ProcessInfo.processInfo.environment["GORRION_HW_MIC"]
  guard let id = Devices.resolve(mic) else { return }
  let t0 = now()
  let seen = Mutex<(first: Double, voice: Double, blocks: Int, zeros: Int)>((0, 0, 0, 0))
  let e = try Entrada(device: id, bloque: { b in
    var sum: Float = 0
    if let p = b.floatChannelData?[0] { for i in 0..<Int(b.frameLength) { sum += p[i] * p[i] } }
    let rms = (sum / Float(max(1, b.frameLength))).squareRoot()
    seen.withLock {
      if $0.first == 0 { $0.first = now() }
      $0.blocks += 1
      if rms == 0 { $0.zeros += 1 } else if $0.voice == 0 { $0.voice = now() }
    }
  }, cambio: { line("    >> cambio (\(rates()))") })
  try e.start()
  line(String(format: "largo: %@ start=%.0f ms forma=%@", Devices.inputs.first { Devices.id($0.id) == id }?.name ?? "?", (now() - t0) * 1000, String(describing: e.forma)))
  for _ in 0..<6 {
    try await Task.sleep(for: .seconds(1))
    let s = seen.withLock { $0 }
    line(String(format: "    t=%.1f s bloques=%d ceros=%d primerBloque=%.0f ms primeraSeñal=%@ sana=%@ | %@", now() - t0, s.blocks, s.zeros, (s.first - t0) * 1000, s.voice > 0 ? String(format: "%.0f ms", (s.voice - t0) * 1000) : "todavía no", e.sana ? "sí" : "NO", rates()))
  }
  e.stop()
  for _ in 0..<4 {
    try await Task.sleep(for: .seconds(1))
    line("    tras soltar: \(rates())")
  }
}

@Test(.enabled(if: hardware?.contains("app") == true)) @MainActor func hwApp() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent("gorrion-hw-\(UUID().uuidString)")
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.permissions = { .granted }
  app.readKey = { _ in nil }
  app.configureKeys = { _, _ in [:] }
  app.settings.microphoneID = ProcessInfo.processInfo.environment["GORRION_HW_MIC"]
  app.settings.alwaysReady = ProcessInfo.processInfo.environment["GORRION_HW_COLD"] == nil
  app.start()
  defer { app.shutdown() }
  try await Task.sleep(for: .seconds(1))
  func grabando() -> Bool { if case .recording = app.phase { return true } else { return false } }
  func dictado(_ nombre: String, segundos: Double) async throws {
    let t0 = now()
    app.startOrStop()
    var listo = 0.0
    var avisos = [String]()
    while now() - t0 < 8, listo == 0 {
      if grabando() { listo = now() }
      if let n = app.notice, !avisos.contains("\(n)") { avisos.append("\(n)") }
      try await Task.sleep(for: .milliseconds(2))
    }
    try await Task.sleep(for: .seconds(segundos))
    if let n = app.notice, !avisos.contains("\(n)") { avisos.append("\(n)") }
    let fin = now()
    app.cancel()
    try await Task.sleep(for: .milliseconds(900))
    let entrada = app.history.first
    line(String(format: "app %@: tecla→grabando=%.0f ms  grabado=%.3f s (pulsado %.3f s)  avisos=%@ | %@", nombre,
      (listo - t0) * 1000, entrada?.duration ?? -1, fin - t0, avisos.description, rates()))
  }
  func prueba(_ nombre: String, segundos: Double, cortar: Bool) async throws {
    let t0 = now()
    app.toggleMicrophoneTest()
    var senal = 0.0
    var avisos = [String]()
    while now() - t0 < segundos {
      if senal == 0, app.trialMeter.signal.load(ordering: .relaxed) { senal = now() }
      if let n = app.notice, !avisos.contains("\(n)") { avisos.append("\(n)") }
      try await Task.sleep(for: .milliseconds(5))
    }
    line(String(format: "app %@: Test→señal=%@  probando=%@  avisos=%@ | %@", nombre,
      senal > 0 ? String(format: "%.0f ms", (senal - t0) * 1000) : "NUNCA", app.testingMicrophone ? "sí" : "no", avisos.description, rates()))
    if cortar { app.toggleMicrophoneTest() }
  }
  if !Devices.standby(app.settings.microphoneID) {
    try await dictado("dictado único con micro lento", segundos: 8)
    try await Task.sleep(for: .seconds(5))
    line("app tras soltar: \(rates())")
    return
  }
  try await dictado("dictado 1", segundos: 2)
  try await Task.sleep(for: .seconds(1))
  try await prueba("prueba 1", segundos: 3.5, cortar: true)
  try await Task.sleep(for: .seconds(1))
  try await prueba("prueba 2 (y dictar encima)", segundos: 0.6, cortar: false)
  try await dictado("dictado tras prueba", segundos: 1.5)
  try await Task.sleep(for: .seconds(1))
  try await dictado("dictado 3", segundos: 1)
  for _ in 0..<5 {
    try await prueba("prueba rápida", segundos: 0.5, cortar: true)
    try await Task.sleep(for: .milliseconds(300))
  }
  try await Task.sleep(for: .seconds(1))
}

@Test(.enabled(if: hardware?.contains("repetir") == true)) @MainActor func hwRepetir() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent("gorrion-hw-\(UUID().uuidString)")
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.permissions = { .granted }
  app.readKey = { _ in nil }
  app.configureKeys = { _, _ in [:] }
  app.settings.microphoneID = ProcessInfo.processInfo.environment["GORRION_HW_MIC"]
  app.start()
  defer { app.shutdown() }
  try await Task.sleep(for: .milliseconds(500))
  for ronda in 0..<2 {
    app.toggleMicrophoneTest()
    try await Task.sleep(for: .milliseconds(2000))
    await app.trial?.sinEscucha()
    let muestras = await app.trial?.storage.samples.withLock { $0.count } ?? 0
    let t0 = now()
    app.toggleMicrophoneTest()
    var pico: Float = 0
    while app.testingMicrophone, now() - t0 < 12 {
      pico = max(pico, app.trialMeter.level)
      try await Task.sleep(for: .milliseconds(20))
    }
    line(String(format: "repetir %d: grabado=%.2f s  la prueba termina sola a los %.2f s de parar  nivel al reproducir=%.3f  avisos=%@ | %@",
      ronda, Double(muestras) / 16000, now() - t0, pico, app.notice.map { "\($0)" } ?? "ninguno", rates()))
    try await Task.sleep(for: .milliseconds(600))
  }
}

@Test(.enabled(if: hardware?.contains("aguante") == true)) @MainActor func hwAguante() async throws {
  func residente() -> Double {
    var info = mach_task_basic_info()
    var count = mach_msg_type_number_t(MemoryLayout<mach_task_basic_info>.size / MemoryLayout<natural_t>.size)
    let ok = withUnsafeMutablePointer(to: &info) {
      $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
        task_info(mach_task_self_, task_flavor_t(MACH_TASK_BASIC_INFO), $0, &count)
      }
    }
    return ok == KERN_SUCCESS ? Double(info.resident_size) / 1_048_576 : -1
  }
  func hilos() -> Int {
    var list: thread_act_array_t?
    var n = mach_msg_type_number_t(0)
    guard task_threads(mach_task_self_, &list, &n) == KERN_SUCCESS, let list else { return -1 }
    vm_deallocate(mach_task_self_, vm_address_t(UInt(bitPattern: list)), vm_size_t(Int(n) * MemoryLayout<thread_t>.stride))
    return Int(n)
  }
  let root = FileManager.default.temporaryDirectory.appendingPathComponent("gorrion-hw-\(UUID().uuidString)")
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.permissions = { .granted }
  app.readKey = { _ in nil }
  app.configureKeys = { _, _ in [:] }
  app.settings.microphoneID = ProcessInfo.processInfo.environment["GORRION_HW_MIC"]
  app.settings.alwaysReady = true
  guard Devices.standby(app.settings.microphoneID) else {
    line("aguante: solo con un micro que admita espera (no Bluetooth)")
    return
  }
  app.start()
  defer { app.shutdown() }
  try await Task.sleep(for: .seconds(1))
  let vueltas = Int(ProcessInfo.processInfo.environment["GORRION_HW_ROUNDS"] ?? "60") ?? 60
  var tiempos = [Double]()
  var fallos = 0
  let memoria = residente()
  let alEmpezar = hilos()
  for n in 0..<vueltas {
    let t0 = now()
    app.startOrStop()
    var listo = 0.0
    while now() - t0 < 5, listo == 0 {
      if case .recording = app.phase { listo = now() }
      try await Task.sleep(for: .milliseconds(1))
    }
    if listo == 0 { fallos += 1 } else { tiempos.append((listo - t0) * 1000) }
    try await Task.sleep(for: .milliseconds(250))
    app.cancel()
    try await Task.sleep(for: .milliseconds(350))
    if n % 8 == 7 {
      app.toggleMicrophoneTest()
      try await Task.sleep(for: .milliseconds(500))
      app.toggleMicrophoneTest()
      try await Task.sleep(for: .milliseconds(400))
    }
    if n % 20 == 19 {
      line(String(format: "aguante %d/%d: residente=%.0f MB hilos=%d", n + 1, vueltas, residente(), hilos()))
    }
  }
  try await Task.sleep(for: .seconds(2))
  let primeros = tiempos.prefix(10).reduce(0, +) / Double(max(1, min(10, tiempos.count)))
  let ultimos = tiempos.suffix(10).reduce(0, +) / Double(max(1, min(10, tiempos.count)))
  line(String(format: "aguante: %d dictados, %d sin arrancar | tecla→grabando primeros 10=%.0f ms, últimos 10=%.0f ms, máximo=%.0f ms | residente %.0f → %.0f MB | hilos %d → %d | %@",
    vueltas, fallos, primeros, ultimos, tiempos.max() ?? -1, memoria, residente(), alEmpezar, hilos(), rates()))
}
}

private extension MicrophoneTrial {
  func sinEscucha() { direct = false }
}
