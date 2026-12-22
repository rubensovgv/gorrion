import Foundation
import Testing

@testable import GorrionCore

@Test @MainActor func pruebaMicro() {
  let d = DemoGorrion()
  let n = d.history.count
  d.toggleMicrophoneTest()
  #expect(d.testingMicrophone)
  d.toggleMicrophoneTest()
  #expect(!d.testingMicrophone)
  d.toggleMicrophoneTest()
  d.startOrStop()
  #expect(!d.testingMicrophone)
  #expect(d.history.count == n)
}
