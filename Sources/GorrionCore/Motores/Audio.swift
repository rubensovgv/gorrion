import AVFoundation
import FluidAudio
import Foundation

enum Audio {
  static func size(_ file: URL) throws -> Int {
    try FileManager.default.attributesOfItem(atPath: file.path)[.size] as? Int ?? 0
  }
  static func read(_ url: URL) throws -> [Float] {
    if url.pathExtension == "pcm" {
      let fd = open(url.path, O_RDONLY)
      guard fd >= 0 else { throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno)) }
      defer { close(fd) }
      var st = stat()
      guard fstat(fd, &st) == 0 else {
        throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
      }
      let count = Int(st.st_size) / MemoryLayout<Float>.stride
      guard count > 0 else { return [] }
      return try [Float](unsafeUninitializedCapacity: count) { buf, initialized in
        guard let base = UnsafeMutableRawBufferPointer(buf).baseAddress else {
          initialized = 0
          return
        }
        let total = count * MemoryLayout<Float>.stride
        var done = 0
        while done < total {
          let n = Darwin.read(fd, base.advanced(by: done), total - done)
          if n < 0 {
            if errno == EINTR { continue }
            throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
          }
          if n == 0 { break }
          done += n
        }
        initialized = done / MemoryLayout<Float>.stride
      }
    }
    return try AudioConverter(sampleRate: 16000).resampleAudioFile(url)
  }
  static func buffer(_ samples: [Float]) throws -> AVAudioPCMBuffer {
    let format = AVAudioFormat(standardFormatWithSampleRate: 16000, channels: 1)!
    guard
      let b = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(samples.count))
    else { throw Failure(t("Audio vacío", "Empty audio")) }
    b.frameLength = b.frameCapacity
    b.floatChannelData![0].update(from: samples, count: samples.count)
    return b
  }
  @concurrent static func playbackData(_ file: URL) async throws -> Data {
    try Task.checkCancellation()
    if file.pathExtension == "pcm" {
      let fd = open(file.path, O_RDONLY)
      guard fd >= 0 else {
        throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
      }
      defer { close(fd) }
      var st = stat()
      guard fstat(fd, &st) == 0 else {
        throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
      }
      let pcmBytes = Int(st.st_size) & ~3
      guard pcmBytes > 0 else { throw Failure(t("Audio vacío", "Empty audio")) }
      try Task.checkCancellation()
      if pcmBytes <= Int(UInt32.max) - 36 {
        var wav = Data(count: 44 + pcmBytes)
        var done = 0
        try wav.withUnsafeMutableBytes { raw in
          guard let base = raw.baseAddress else { return }
          while done < pcmBytes {
            let n = Darwin.read(fd, base.advanced(by: 44 + done), pcmBytes - done)
            if n < 0 {
              if errno == EINTR { continue }
              throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
            }
            if n == 0 { break }
            done += n
          }
          let actual = done & ~3
          writeWavHeader(into: base, pcmBytes: UInt32(actual))
        }
        let actual = done & ~3
        guard actual > 0 else { throw Failure(t("Audio vacío", "Empty audio")) }
        if actual < pcmBytes { wav.count = 44 + actual }
        try Task.checkCancellation()
        return wav
      }
    }
    let samples = try read(file)
    try Task.checkCancellation()
    return try flac(samples)
  }
  private static func writeWavHeader(into base: UnsafeMutableRawPointer, pcmBytes: UInt32) {
    func put<T: FixedWidthInteger>(_ offset: Int, _ v: T) {
      var le = v.littleEndian
      withUnsafeBytes(of: &le) { src in
        base.advanced(by: offset).copyMemory(from: src.baseAddress!, byteCount: src.count)
      }
    }
    "RIFF".utf8.enumerated().forEach { base.storeBytes(of: $1, toByteOffset: $0, as: UInt8.self) }
    put(4, UInt32(36) &+ pcmBytes)
    "WAVEfmt ".utf8.enumerated().forEach {
      base.storeBytes(of: $1, toByteOffset: 8 + $0, as: UInt8.self)
    }
    put(16, UInt32(16))
    put(20, UInt16(3))
    put(22, UInt16(1))
    put(24, UInt32(16000))
    put(28, UInt32(64000))
    put(32, UInt16(4))
    put(34, UInt16(32))
    "data".utf8.enumerated().forEach {
      base.storeBytes(of: $1, toByteOffset: 36 + $0, as: UInt8.self)
    }
    put(40, pcmBytes)
  }
  static func flac(_ samples: [Float]) throws -> Data {
    let url = FileManager.default.temporaryDirectory.appendingPathComponent(
      UUID().uuidString + ".flac")
    defer { try? FileManager.default.removeItem(at: url) }
    do {
      let f = try AVAudioFile(
        forWriting: url,
        settings: [
          AVFormatIDKey: kAudioFormatFLAC, AVSampleRateKey: 16000, AVNumberOfChannelsKey: 1,
          AVEncoderBitDepthHintKey: 16,
        ])
      let format = AVAudioFormat(standardFormatWithSampleRate: 16000, channels: 1)!
      let step = min(65_536, max(1, samples.count))
      guard let buf = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(step)),
        let dst = buf.floatChannelData?[0]
      else { throw Failure(t("Audio vacío", "Empty audio")) }
      try samples.withUnsafeBufferPointer { src in
        guard let base = src.baseAddress else { return }
        var offset = 0
        while offset < samples.count {
          let n = min(step, samples.count - offset)
          dst.update(from: base + offset, count: n)
          buf.frameLength = AVAudioFrameCount(n)
          try f.write(from: buf)
          offset += n
        }
      }
      f.close()
    }
    return try Data(contentsOf: url)
  }
  struct Piece: Sendable {
    let samples: [Float]
    var voice: Double { Voice.analyze(samples).seconds }
  }
  static func chunkRanges(_ x: [Float], seconds: Int, balanced: Bool = false) -> [Range<Int>] {
    guard !x.isEmpty else { return [] }
    let energies = stride(from: 0, to: x.count, by: 320).map { start in
      x[start..<min(start + 320, x.count)].reduce(Float.zero) { $0 + $1 * $1 } / 320
    }
    let nonzero = energies.filter { $0 > 0 }.sorted()
    guard !nonzero.isEmpty else { return [] }
    let floor = nonzero[nonzero.count / 10]
    let gate = max(0.00000001, min(0.000002, floor * 2))
    guard energies.contains(where: { $0 > gate }) else { return [] }
    var i = 0
    var result = [Range<Int>]()
    let end = energies.count
    while i < end {
      var j = min(end, (balanced ? result.count * seconds * 50 : i) + seconds * 50)
      if j < end { j = (max(i + 1, j - 400)..<j).min { energies[$0] < energies[$1] }! }
      if j > i { result.append(i * 320..<min(j * 320, x.count)) }
      i = j
    }
    return result
  }
  static func chunks(_ x: [Float], seconds: Int, balanced: Bool = false) -> [Piece] {
    let ranges = chunkRanges(x, seconds: seconds, balanced: balanced)
    if ranges.count == 1, ranges[0] == 0..<x.count { return [Piece(samples: x)] }
    return ranges.map { Piece(samples: Array(x[$0])) }
  }
}
