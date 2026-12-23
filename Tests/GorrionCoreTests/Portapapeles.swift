import AppKit
import Testing

@testable import GorrionCore

@Suite(.serialized) @MainActor struct Portapapeles {
  @Test func vuelveTrasPegar() async throws {
    let pb = NSPasteboard.withUniqueName()
    defer { pb.releaseGlobally() }
    pb.clearContents()
    pb.setString("lo que tenía", forType: .string)
    let change = try #require(Delivery.copy("dictado uno", on: pb))
    #expect(pb.string(forType: .string) == "dictado uno")
    var d = Delivery.simulated(front: { getpid() + 1 })
    d.change = { pb.changeCount }
    d.board = pb
    #expect(await d.deliver(change, enabled: true, origin: nil) == .pegado)
    #expect(pb.string(forType: .string) == "dictado uno")
    try await Task.sleep(for: Delivery.returnDelay + .milliseconds(150))
    #expect(pb.string(forType: .string) == "lo que tenía")
  }
  @Test func seQuedaSiNoSePega() async throws {
    let pb = NSPasteboard.withUniqueName()
    defer { pb.releaseGlobally() }
    pb.clearContents()
    pb.setString("lo que tenía", forType: .string)
    let change = try #require(Delivery.copy("dictado", on: pb))
    var d = Delivery.simulated(front: { getpid() + 1 })
    d.change = { pb.changeCount }
    d.board = pb
    #expect(await d.deliver(change, enabled: false, origin: nil) == .ajuste)
    try await Task.sleep(for: Delivery.returnDelay + .milliseconds(150))
    #expect(pb.string(forType: .string) == "dictado")
  }
  @Test func dosSeguidosConservanElOriginal() async throws {
    let pb = NSPasteboard.withUniqueName()
    defer { pb.releaseGlobally() }
    pb.clearContents()
    pb.setString("lo que tenía", forType: .string)
    var d = Delivery.simulated(front: { getpid() + 1 })
    d.change = { pb.changeCount }
    d.board = pb
    let first = try #require(Delivery.copy("uno", on: pb))
    #expect(await d.deliver(first, enabled: true, origin: nil) == .pegado)
    let second = try #require(Delivery.copy("dos", on: pb))
    #expect(await d.deliver(second, enabled: true, origin: nil) == .pegado)
    try await Task.sleep(for: Delivery.returnDelay + .milliseconds(150))
    #expect(pb.string(forType: .string) == "lo que tenía")
  }
  @Test func noPisaLoCopiadoDespues() async throws {
    let pb = NSPasteboard.withUniqueName()
    defer { pb.releaseGlobally() }
    pb.clearContents()
    pb.setString("lo que tenía", forType: .string)
    var d = Delivery.simulated(front: { getpid() + 1 })
    d.change = { pb.changeCount }
    d.board = pb
    let change = try #require(Delivery.copy("dictado", on: pb))
    #expect(await d.deliver(change, enabled: true, origin: nil) == .pegado)
    pb.clearContents()
    pb.setString("copiado por el usuario", forType: .string)
    try await Task.sleep(for: Delivery.returnDelay + .milliseconds(150))
    #expect(pb.string(forType: .string) == "copiado por el usuario")
  }
}
