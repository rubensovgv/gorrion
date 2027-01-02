import AudioToolbox
import CoreAudio
import Foundation
import GorrionSeguro

struct OutputState: Sendable {
  var uid: String
  var id: UInt32
  var rate: Double
  var input: UInt32
  var inputRate: Double
  var bluetooth: Bool
  var running: Bool
  var volume: Float?
  var adjustable: Bool
  var balance: Float? = nil
  var muted: Bool
  var canMute: Bool
  var own = true
  var busy = false
}

protocol AudioOutput: Sendable {
  func read(_ uid: String?, microphone: String?) -> OutputState?
  func volume(_ value: Float, on id: UInt32) -> Bool
  func balance(_ value: Float, on id: UInt32) -> Bool
  func mute(_ value: Bool, on id: UInt32) -> Bool
  func observe(_ states: [OutputState]?, change: @escaping @Sendable () -> Void)
}

// ARQUITECTURA: Fondo serializa todas las operaciones, incluido el alta y baja de listeners.
final class MacOutput: AudioOutput, @unchecked Sendable {
  private let level = kAudioHardwareServiceDeviceProperty_VirtualMainVolume
  private let stereo = kAudioHardwareServiceDeviceProperty_VirtualMainBalance
  private let silence = kAudioDevicePropertyMute
  private let scope = kAudioDevicePropertyScopeOutput
  private var listeners = [GorrionOyente]()
  private let callbacks = DispatchQueue(label: "Gorrion.output.events")
  deinit {
    listeners.forEach { $0.quitar() }
    listeners.removeAll()
  }
  private func address(_ key: UInt32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress(
      mSelector: key,
      mScope: key == level || key == stereo || key == silence
        ? scope : kAudioObjectPropertyScopeGlobal, mElement: 0)
  }
  private func writable(_ id: UInt32, _ key: UInt32) -> Bool {
    var a = address(key)
    var ok = DarwinBoolean(false)
    return AudioObjectIsPropertySettable(id, &a, &ok) == noErr && ok.boolValue
  }
  private func bluetooth(_ id: UInt32) -> Bool {
    [kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE].contains(
      Devices.get(id, kAudioDevicePropertyTransportType, UInt32(0)))
  }
  private func resolve(_ uid: String) -> UInt32 {
    var a = address(kAudioHardwarePropertyTranslateUIDToDevice)
    var key = uid as CFString
    var id: UInt32 = 0
    var size: UInt32 = 4
    return withUnsafePointer(to: &key) {
      AudioObjectGetPropertyData(1, &a, UInt32(MemoryLayout<CFString>.size), $0, &size, &id)
        == noErr ? id : 0
    }
  }
  func read(_ uid: String?, microphone: String?) -> OutputState? {
    let id =
      uid.map(resolve) ?? Devices.get(1, kAudioHardwarePropertyDefaultOutputDevice, UInt32(0))
    guard id != 0, let name = Devices.uid(id) else { return nil }
    var input: UInt32 = 0
    var own = false
    if bluetooth(id) {
      let selected = microphone.map { UInt32($0) ?? resolve($0) } ?? 0
      let candidate =
        selected == 0
        ? Devices.get(1, kAudioHardwarePropertyDefaultInputDevice, UInt32(0)) : selected
      if name.hasSuffix(":output") { input = resolve(name.dropLast(7) + ":input") }
      if input == 0, bluetooth(candidate) { input = candidate }
      own = input != 0 && input == candidate
    }
    let v = Devices.get(id, level, Float(-1), scope: scope)
    let b = Devices.get(id, stereo, Float(-1), scope: scope)
    let m = Devices.get(id, silence, UInt32.max, scope: scope)
    return OutputState(
      uid: name, id: id, rate: Devices.get(id, kAudioDevicePropertyNominalSampleRate, 0.0),
      input: input,
      inputRate: input == 0 ? 0 : Devices.get(input, kAudioDevicePropertyNominalSampleRate, 0.0),
      bluetooth: input != 0,
      running: Devices.get(id, kAudioDevicePropertyDeviceIsRunningSomewhere, UInt32(0)) != 0,
      volume: (0...1).contains(v) ? v : nil, adjustable: writable(id, level),
      balance: (0...1).contains(b) && writable(id, stereo) ? b : nil,
      muted: m == 1, canMute: m != .max && writable(id, silence), own: own,
      busy: input != 0
        && Devices.get(input, kAudioDevicePropertyDeviceIsRunningSomewhere, UInt32(0)) != 0)
  }
  func volume(_ value: Float, on id: UInt32) -> Bool {
    var a = address(level)
    var v = value
    return AudioObjectSetPropertyData(id, &a, 0, nil, 4, &v) == noErr
  }
  // CRÍTICO: escribir VirtualMainVolume en rampa sobre Bluetooth puede desviar el balance L/R en CoreAudio.
  func balance(_ value: Float, on id: UInt32) -> Bool {
    let current = Devices.get(id, stereo, Float(-1), scope: scope)
    guard (0...1).contains(current), writable(id, stereo) else { return true }
    if abs(current - value) <= 0.001 { return true }
    var a = address(stereo)
    var v = value
    return AudioObjectSetPropertyData(id, &a, 0, nil, 4, &v) == noErr
  }
  func mute(_ value: Bool, on id: UInt32) -> Bool {
    var a = address(silence)
    var v: UInt32 = value ? 1 : 0
    return AudioObjectSetPropertyData(id, &a, 0, nil, 4, &v) == noErr
  }
  func observe(_ states: [OutputState]?, change: @escaping @Sendable () -> Void) {
    listeners.forEach { $0.quitar() }
    listeners.removeAll()
    guard let states else { return }
    var seen = Set<UInt64>()
    func listen(_ id: UInt32, _ key: UInt32) {
      let a = address(key)
      let tag = (UInt64(id) << 32) | UInt64(a.mSelector)
      guard seen.insert(tag).inserted else { return }
      if let oyente = GorrionOyente(
        objeto: id, selector: a.mSelector, ambito: a.mScope, cola: callbacks, accion: change)
      {
        listeners.append(oyente)
      }
    }
    listen(1, kAudioHardwarePropertyDefaultOutputDevice)
    listen(1, kAudioHardwarePropertyDefaultInputDevice)
    listen(1, kAudioHardwarePropertyDevices)
    for state in states {
      listen(state.id, level)
      listen(state.id, stereo)
      listen(state.id, silence)
      listen(state.id, kAudioDevicePropertyNominalSampleRate)
      if state.input != 0 { listen(state.input, kAudioDevicePropertyNominalSampleRate) }
    }
  }
}
