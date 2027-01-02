import AVFoundation
import CoreAudio
import Foundation
import GorrionSeguro
import Synchronization
import Testing

@testable import GorrionCore

private final class Recogida: Sendable {
  let canales = Mutex([[Float]]())
  let trozos = Mutex([Int]())
  func toma(_ b: AVAudioPCMBuffer) {
    let n = Int(b.frameLength)
    trozos.withLock { $0.append(n) }
    canales.withLock { all in
      let count = Int(b.format.channelCount)
      if all.isEmpty { all = Array(repeating: [], count: count) }
      for c in 0..<count {
        all[c].append(contentsOf: UnsafeBufferPointer(start: b.floatChannelData![c], count: n))
      }
    }
  }
}
private func ciclo(_ e: Entrada, _ flujos: [[Float]], canales: [Int]) {
  let list = AudioBufferList.allocate(maximumBuffers: flujos.count)
  var memoria = [UnsafeMutablePointer<Float>]()
  defer {
    memoria.forEach { $0.deallocate() }
    free(list.unsafeMutablePointer)
  }
  for i in flujos.indices {
    let copia = UnsafeMutablePointer<Float>.allocate(capacity: max(1, flujos[i].count))
    copia.update(from: flujos[i], count: flujos[i].count)
    memoria.append(copia)
    list[i] = AudioBuffer(
      mNumberChannels: UInt32(canales[i]), mDataByteSize: UInt32(flujos[i].count * 4), mData: copia)
  }
  e.nucleo.simular(list.unsafePointer)
}
private func mono(_ e: Entrada, desde: Int, marcos: Int) {
  ciclo(e, [(desde..<desde + marcos).map(Float.init)], canales: [1])
}
private func mono(_ e: Entrada, _ muestras: [Float]) { ciclo(e, [muestras], canales: [1]) }

@Test func entradaEntregaTodoEnOrden() throws {
  let r = Recogida()
  let e = try Entrada(
    device: 0, forma: Forma(rate: 48000, canales: [1]), bloque: { r.toma($0) }, cambio: {})
  var enviados = 0
  while enviados < 100_000 {
    mono(e, desde: enviados, marcos: 512)
    enviados += 512
  }
  e.vaciar()
  let todo = r.canales.withLock { $0[0] }
  let trozos = r.trozos.withLock { $0 }
  #expect(todo.count == enviados && todo == (0..<enviados).map(Float.init))
  #expect(trozos.first.map { $0 <= 4800 } == true && trozos.dropFirst().dropLast().allSatisfy { $0 == 4800 })
  #expect(e.nucleo.perdidos == 0 && e.nucleo.raros == 0)
}

@Test func entradaDaVueltasAlAnillo() throws {
  let r = Recogida()
  let e = try Entrada(
    device: 0, forma: Forma(rate: 16000, canales: [1]), bloque: { r.toma($0) }, cambio: {})
  var enviados = 0
  for _ in 0..<40 {
    for _ in 0..<25 {
      mono(e, desde: enviados, marcos: 441)
      enviados += 441
    }
    e.vaciar()
  }
  let todo = r.canales.withLock { $0[0] }
  #expect(todo.count == enviados && todo == (0..<enviados).map(Float.init))
  #expect(e.nucleo.perdidos == 0)
}

@Test func entradaIntercalaVariosFlujos() throws {
  let r = Recogida()
  let e = try Entrada(
    device: 0, forma: Forma(rate: 48000, canales: [2, 1]), bloque: { r.toma($0) }, cambio: {})
  let marcos = 300
  var estereo = [Float]()
  var centro = [Float]()
  for f in 0..<marcos {
    estereo += [Float(f), Float(f) + 0.25]
    centro.append(Float(f) + 0.5)
  }
  for _ in 0..<3 { ciclo(e, [estereo, centro], canales: [2, 1]) }
  e.vaciar()
  let todo = r.canales.withLock { $0 }
  let izquierda = (0..<3).flatMap { _ in (0..<marcos).map(Float.init) }
  #expect(todo.count == 3 && todo[0] == izquierda)
  #expect(todo[1] == izquierda.map { $0 + 0.25 } && todo[2] == izquierda.map { $0 + 0.5 })
}

@Test func entradaCuentaLoQueNoCabe() throws {
  let r = Recogida()
  let puerta = DispatchSemaphore(value: 0)
  let primera = Atomic<Bool>(true)
  let e = try Entrada(
    device: 0, forma: Forma(rate: 8000, canales: [1]),
    bloque: { b in
      if primera.exchange(false, ordering: .relaxed) { puerta.wait() }
      r.toma(b)
    }, cambio: {})
  var enviados = 0
  while enviados < 8000 * 6 {
    mono(e, desde: enviados, marcos: 400)
    enviados += 400
  }
  let perdidos = Int(e.nucleo.perdidos)
  puerta.signal()
  e.vaciar()
  let todo = r.canales.withLock { $0[0] }
  #expect(perdidos > 0 && todo.count == enviados - perdidos)
  #expect(todo == (0..<todo.count).map(Float.init))
}

@Test func entradaIgnoraCiclosConOtroFormato() throws {
  let r = Recogida()
  let e = try Entrada(
    device: 0, forma: Forma(rate: 48000, canales: [1]), bloque: { r.toma($0) }, cambio: {})
  ciclo(e, [[1, 2, 3, 4]], canales: [2])
  ciclo(e, [[1, 2], [3, 4]], canales: [1, 1])
  e.vaciar()
  #expect(e.nucleo.raros == 2 && r.trozos.withLock { $0.isEmpty })
  mono(e, desde: 7, marcos: 3)
  e.vaciar()
  #expect(r.canales.withLock { $0.first } == [7, 8, 9])
}

@Test func escuchaEsperaColchonYNoCruje() throws {
  let e = try Entrada(
    device: 0, forma: Forma(rate: 48000, canales: [1]), eco: true, bloque: { _ in }, cambio: {})
  var salida = [Float](repeating: 9, count: 256)
  mono(e, desde: 1, marcos: 512)
  #expect(GorrionEcoLeer(e.nucleo.nucleo, &salida, 256) == 0 && salida.allSatisfy { $0 == 0 })
  e.nucleo.escucharConColchon(1024, tope: 4096)
  mono(e, desde: 1, marcos: 512)
  #expect(GorrionEcoLeer(e.nucleo.nucleo, &salida, 256) == 0)
  mono(e, desde: 513, marcos: 512)
  mono(e, desde: 1025, marcos: 512)
  #expect(GorrionEcoLeer(e.nucleo.nucleo, &salida, 256) == 256 && salida[0] == 1 && salida[255] == 256)
  for _ in 0..<5 { _ = GorrionEcoLeer(e.nucleo.nucleo, &salida, 256) }
  #expect(GorrionEcoLeer(e.nucleo.nucleo, &salida, 256) == 0 && e.nucleo.cortes == 1)
  for i in 0..<20 { mono(e, desde: 10_000 + i * 512, marcos: 512) }
  #expect(GorrionEcoLeer(e.nucleo.nucleo, &salida, 256) == 256)
  let atraso = 10_000 + 20 * 512 - Int(salida[0])
  #expect(atraso == 1024 + 256)
}

private final class FuenteEnferma: Fuente {
  let device: UInt32 = 0
  let sana = false
  let stops = Atomic<Int>(0)
  func vaciar() {}
  func stop() { stops.add(1, ordering: .relaxed) }
}

private extension Capture {
  func poner(_ fuente: FuenteEnferma) { entrada = fuente }
}

@Test func capturaRehaceSoloLaConexionVigente() async throws {
  let c = Capture { _, _ in }
  let fuente = FuenteEnferma()
  await c.poner(fuente)
  await c.reconfigured(7)
  let ignorado = fuente.stops.load(ordering: .relaxed)
  await c.reconfigured(0)
  let rehecho = fuente.stops.load(ordering: .relaxed)
  #expect(ignorado == 0 && rehecho == 1)
}

@Test func nucleoRechazaFormatosImposibles() {
  let cola = DispatchQueue(label: "prueba")
  func crea(_ canales: [NSNumber], _ capacidad: UInt, _ eco: UInt = 0) -> Bool {
    (try? GorrionEntrada(
      dispositivo: 0, canales: canales, capacidad: capacidad, eco: eco, cola: cola, llegada: {}))
      != nil
  }
  #expect(crea([1], 4800, 4800))
  #expect(!crea([], 4800) && !crea([0], 4800) && !crea([65], 4800) && !crea([1], 0))
  #expect(!crea([1], UInt.max) && !crea([1], 4800, UInt.max))
  #expect(!crea(Array(repeating: 1, count: 33), 4800) && !crea(Array(repeating: 40, count: 2), 4800))
  #expect(throws: (any Error).self) {
    _ = try Entrada(
      device: 0, forma: Forma(rate: 48000, canales: []), bloque: { _ in }, cambio: {})
  }
}

private final class FuenteTardia: Fuente {
  let device: UInt32 = 0
  let sana = true
  let sink = Mutex<RecorderSink?>(nil)
  let bytes: Int
  init(_ bytes: Int) { self.bytes = bytes }
  func vaciar() { try? sink.withLock { $0 }?.append(Data(count: bytes)) }
  func stop() {}
}

private extension Capture {
  func poner(_ fuente: FuenteTardia) { entrada = fuente }
}

@Test(arguments: [6400, 0]) @MainActor func tomaConAudioAlCerrar(_ bytes: Int) async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let app = try LiveGorrion(directory: root)
  app.permissions = { .granted }
  app.readKey = { _ in nil }
  app.configureKeys = { _, _ in [:] }
  app.warmInput = {}
  let fuente = FuenteTardia(bytes)
  let input = Capture(meter: app.voiceMeter) { _, sink in fuente.sink.withLock { $0 = sink } }
  app.capture = input
  app.start()
  defer { app.shutdown() }
  app.startOrStop()
  for _ in 0..<500 where fuente.sink.withLock({ $0 == nil }) {
    try await Task.sleep(for: .milliseconds(2))
  }
  await input.poner(fuente)
  let file = try #require(app.active.map { app.store.audio($0.id) })
  app.cancel()
  #expect(app.history.isEmpty)
  for _ in 0..<500 where app.history.isEmpty && FileManager.default.fileExists(atPath: file.path) {
    try await Task.sleep(for: .milliseconds(2))
  }
  if bytes > 0 {
    #expect(app.history.first?.duration == Double(bytes) / 64000)
    #expect(app.history.first?.status == .cancelled && app.history.first?.hasAudio == true)
    #expect(FileManager.default.fileExists(atPath: file.path))
  } else {
    #expect(app.history.isEmpty && !FileManager.default.fileExists(atPath: file.path))
  }
}

final class Disco: Sendable {
  let roto: Atomic<Bool>
  init(_ roto: Bool = true) { self.roto = Atomic(roto) }
}

extension Capture {
  func averiar(_ disco: Disco) { fault = { disco.roto.load(ordering: .relaxed) } }
  func intentos(_ n: Int) { rescueTries = n }
}

private extension Capture {
  func ponerLenta(_ fuente: FuenteLenta) { entrada = fuente }
}

private final class FuenteLenta: Fuente {
  let device: UInt32 = 0
  let sana = true
  let sink = Mutex<RecorderSink?>(nil)
  let suelta = Atomic<Bool>(false)
  func vaciar() { try? sink.withLock { $0 }?.append(Data(repeating: 3, count: 1600)) }
  func stop() {
    usleep(2_500_000)
    suelta.store(true, ordering: .relaxed)
  }
}

private func toma() throws -> URL {
  let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
  return dir.appendingPathComponent("toma.pcm")
}

@Test func capturaGuardaLaColaCuandoElDiscoVuelve() async throws {
  let url = try toma()
  defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
  let disco = Disco()
  let c = Capture { _, sink in try sink.append(Data(repeating: 7, count: 3200)) }
  await c.averiar(disco)
  var settings = AppSettings()
  settings.backgroundAudio = .keep
  try await c.start(url, settings) { _ in }
  c.stopped.store(true, ordering: .relaxed)
  await c.stop()
  let pendiente = c.unsettled.load(ordering: .relaxed)
  let vacio = try Audio.size(url)
  #expect(pendiente && vacio == 0)
  disco.roto.store(false, ordering: .relaxed)
  for _ in 0..<400 where c.unsettled.load(ordering: .relaxed) {
    try await Task.sleep(for: .milliseconds(10))
  }
  let escrito = try Audio.size(url)
  let perdido = c.unsaved.load(ordering: .relaxed)
  let abierto = c.unsettled.load(ordering: .relaxed)
  #expect(escrito == 3200 && !perdido && !abierto)
  #expect(try Data(contentsOf: url) == Data(repeating: 7, count: 3200))
}

@Test func capturaDiceQueNoPudoGuardarLaCola() async throws {
  let url = try toma()
  defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
  let c = Capture { _, sink in try sink.append(Data(repeating: 7, count: 3200)) }
  await c.averiar(Disco())
  await c.intentos(2)
  var settings = AppSettings()
  settings.backgroundAudio = .keep
  try await c.start(url, settings) { _ in }
  c.stopped.store(true, ordering: .relaxed)
  await c.stop()
  let pendiente = c.unsettled.load(ordering: .relaxed)
  let antes = c.unsaved.load(ordering: .relaxed)
  #expect(pendiente && !antes)
  for _ in 0..<400 where c.unsettled.load(ordering: .relaxed) {
    try await Task.sleep(for: .milliseconds(10))
  }
  let perdido = c.unsaved.load(ordering: .relaxed)
  let abierto = c.unsettled.load(ordering: .relaxed)
  #expect(perdido && !abierto)
}

@Test func elArchivoSeCierraAntesDeSoltarElMicro() async throws {
  let url = try toma()
  defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
  let fuente = FuenteLenta()
  let c = Capture { _, sink in
    fuente.sink.withLock { $0 = sink }
    try sink.append(Data(repeating: 1, count: 3200))
  }
  var settings = AppSettings()
  settings.backgroundAudio = .keep
  try await c.start(url, settings) { _ in }
  await c.ponerLenta(fuente)
  c.stopped.store(true, ordering: .relaxed)
  let parada = Task { await c.stop() }
  for _ in 0..<200 where (try? Audio.size(url)) != 4800 {
    try await Task.sleep(for: .milliseconds(5))
  }
  let escrito = try Audio.size(url)
  let suelto = fuente.suelta.load(ordering: .relaxed)
  let abierto = c.unsettled.load(ordering: .relaxed)
  #expect(escrito == 4800 && !suelto && !abierto)
  await parada.value
  let alFinal = fuente.suelta.load(ordering: .relaxed)
  let total = try Audio.size(url)
  #expect(alFinal && total == 4800)
}

@Test func entradaAguantaHorasDeEntregas() throws {
  let trozos = Atomic<Int>(0)
  let e = try Entrada(
    device: 0, forma: Forma(rate: 8000, canales: [1]),
    bloque: { _ in trozos.add(1, ordering: .relaxed) }, cambio: {})
  let ciclo = [Float](repeating: 0.5, count: 800)
  let total = 120_000
  for n in 1...total {
    mono(e, ciclo)
    var vueltas = 0
    while trozos.load(ordering: .relaxed) < n, vueltas < 2_000_000 { vueltas += 1 }
    if trozos.load(ordering: .relaxed) < n { e.vaciar() }
  }
  e.vaciar()
  let entregados = trozos.load(ordering: .relaxed)
  #expect(entregados >= total && e.nucleo.perdidos == 0)
}

@Test func entradaEnEsperaNoDespiertaHastaActivar() throws {
  let r = Recogida()
  let e = try Entrada(
    device: 0, forma: Forma(rate: 16000, canales: [1]), espera: true,
    bloque: { r.toma($0) }, cambio: {})
  var enviados = 0
  for _ in 0..<300 {
    mono(e, desde: enviados, marcos: 512)
    enviados += 512
  }
  #expect(r.trozos.withLock { $0.isEmpty } && e.nucleo.perdidos == 0)
  #expect(e.activar(ventana: 5))
  #expect(r.trozos.withLock { $0.isEmpty })
  mono(e, desde: enviados, marcos: 512)
  enviados += 512
  e.vaciar()
  let todo = r.canales.withLock { $0[0] }
  let esperadoInicio = enviados - 512 - 4800
  #expect(todo.count == 4800 + 512)
  #expect(todo == (esperadoInicio..<enviados).map(Float.init))
  #expect(e.nucleo.perdidos == 0)
}

@Test func oyenteCoreAudioSeRetiraSinFugas() throws {
  let cola = DispatchQueue(label: "Gorrion.test.oyente")
  func ronda(_ n: Int) -> Double {
    let t0 = CFAbsoluteTimeGetCurrent()
    for _ in 0..<n {
      let oyente = GorrionOyente(
        objeto: 1, selector: kAudioHardwarePropertyDefaultOutputDevice,
        ambito: kAudioObjectPropertyScopeGlobal, cola: cola, accion: {})
      #expect(oyente != nil)
      oyente?.quitar()
    }
    return CFAbsoluteTimeGetCurrent() - t0
  }
  _ = ronda(200)
  let primera = ronda(500)
  for _ in 0..<6 { _ = ronda(500) }
  let ultima = ronda(500)
  #expect(ultima < max(0.05, primera * 3))
}
