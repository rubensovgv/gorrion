import Foundation
import Synchronization
import Testing

@testable import GorrionCore

@Test func anilloEnEspera() throws {
  let written = Mutex([Float]())
  let sink = RecorderSink { data, _ in
    written.withLock { all in
      data.withUnsafeBytes { all.append(contentsOf: $0.bindMemory(to: Float.self)) }
    }
  }
  let feed = Feed()
  let first = feed.epoch
  #expect(try !feed.push([Float](repeating: 1, count: Feed.keep), epoch: first))
  #expect(try !feed.push([2, 2], epoch: first))
  #expect(feed.attach(sink, window: 1))
  #expect(written.withLock { $0 }.isEmpty)
  #expect(try feed.push([3], epoch: first))
  let all = written.withLock { $0 }
  #expect(all.count == Feed.keep + 1)
  #expect(all.suffix(3) == [2, 2, 3])
  #expect(all.first == 1)
}

@Test func anilloNoMezclaConexiones() throws {
  let written = Mutex([Float]())
  let sink = RecorderSink { data, _ in
    written.withLock { all in
      data.withUnsafeBytes { all.append(contentsOf: $0.bindMemory(to: Float.self)) }
    }
  }
  let feed = Feed()
  let old = feed.epoch
  _ = try feed.push([1, 1, 1], epoch: old)
  feed.renew()
  #expect(feed.alive == 0)
  #expect(try !feed.push([9], epoch: old))
  _ = try feed.push([5], epoch: feed.epoch)
  feed.attach(sink, window: 1)
  #expect(try !feed.push([9], epoch: old))
  #expect(written.withLock { $0 }.isEmpty)
  #expect(try feed.push([6], epoch: feed.epoch))
  #expect(written.withLock { $0 } == [5, 6])
}

@Test func anilloSinVolcar() throws {
  let written = Mutex(0)
  let sink = RecorderSink { data, _ in written.withLock { $0 += data.count } }
  let feed = Feed()
  _ = try feed.push([1, 1, 1], epoch: feed.epoch)
  #expect(!feed.attach(sink, window: 0))
  #expect(try feed.push([7], epoch: feed.epoch))
  #expect(written.withLock { $0 } == 4)
}

@Test func anilloNoLlegaADiscoSinBloqueNuevo() throws {
  let written = Mutex(0)
  let sink = RecorderSink { data, _ in written.withLock { $0 += data.count } }
  let feed = Feed()
  _ = try feed.push([1, 1, 1], epoch: feed.epoch)
  #expect(feed.attach(sink, window: 1))
  feed.renew()
  #expect(try feed.push([7], epoch: feed.epoch))
  #expect(written.withLock { $0 } == 4)
}
