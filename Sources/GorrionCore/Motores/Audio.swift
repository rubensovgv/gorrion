import AVFoundation
import FluidAudio
import Foundation

enum Audio {
  static func size(_ file: URL) throws -> Int {
    try FileManager.default.attributesOfItem(atPath: file.path)[.size] as? Int ?? 0
  }
  static func read(_ url: URL) throws -> [Float] {
    if url.pathExtension == "pcm" {
      return try Data(contentsOf: url).withUnsafeBytes { Array($0.bindMemory(to: Float.self)) }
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
    let samples = try read(file)
    try Task.checkCancellation()
    return try flac(samples)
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
      try f.write(from: buffer(samples))
      f.close()
    }
    return try Data(contentsOf: url)
  }
  struct Piece: Sendable {
    let samples: [Float]
    var voice: Double { Voice.analyze(samples).seconds }
  }
  static func chunks(_ x: [Float], seconds: Int, balanced: Bool = false) -> [Piece] {
    let energies = stride(from: 0, to: x.count, by: 320).map { start in
      x[start..<min(start + 320, x.count)].reduce(Float.zero) { $0 + $1 * $1 } / 320
    }
    guard !energies.isEmpty else { return [] }
    let nonzero = energies.filter { $0 > 0 }.sorted()
    guard !nonzero.isEmpty else { return [] }
    let floor = nonzero[nonzero.count / 10]
    let gate = max(0.00000001, min(0.000002, floor * 2))
    guard energies.contains(where: { $0 > gate }) else { return [] }
    var i = 0
    var result = [Piece]()
    let end = energies.count
    while i < end {
      var j = min(end, (balanced ? result.count * seconds * 50 : i) + seconds * 50)
      if j < end { j = (max(i + 1, j - 400)..<j).min { energies[$0] < energies[$1] }! }
      if j > i {
        result.append(Piece(samples: Array(x[i * 320..<min(j * 320, x.count)])))
      }
      i = j
    }
    return result
  }
}
