import AppKit
import Carbon

@MainActor final class Hotkeys {
  nonisolated(unsafe) var handler: EventHandlerRef?
  nonisolated(unsafe) var refs = [ShortcutAction: EventHotKeyRef]()
  nonisolated(unsafe) var monitors = [Any]()
  var fire: ((ShortcutAction, Bool, TimeInterval) -> Void)?
  var modifier: UInt16?
  var held = false
  deinit {
    for ref in refs.values { UnregisterEventHotKey(ref) }
    if let handler { RemoveEventHandler(handler) }
    for m in monitors { NSEvent.removeMonitor(m) }
  }
  func stop() {
    for ref in refs.values { UnregisterEventHotKey(ref) }
    refs.removeAll()
    if let handler {
      RemoveEventHandler(handler)
      self.handler = nil
    }
    for m in monitors { NSEvent.removeMonitor(m) }
    monitors = []
    modifier = nil
    held = false
  }
  func configure(_ values: [ShortcutAction: Shortcut], recording: Bool) -> [ShortcutAction:
    ShortcutProblem]
  {
    stop()
    var problems = [ShortcutAction: ShortcutProblem]()
    var types = [kEventHotKeyPressed, kEventHotKeyReleased].map {
      EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32($0))
    }
    let status = InstallEventHandler(
      GetApplicationEventTarget(),
      { _, event, ptr in
        guard let event, let ptr else { return OSStatus(eventNotHandledErr) }
        var id = EventHotKeyID()
        guard
          GetEventParameter(
            event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID), nil,
            MemoryLayout<EventHotKeyID>.size, nil, &id) == noErr, id.signature == 0x4752_524e,
          Int(id.id) < ShortcutAction.allCases.count
        else { return OSStatus(eventNotHandledErr) }
        let owner = Unmanaged<Hotkeys>.fromOpaque(ptr).takeUnretainedValue()
        let action = ShortcutAction.allCases[Int(id.id)]
        let down = GetEventKind(event) == kEventHotKeyPressed
        MainActor.assumeIsolated { owner.fire?(action, down, GetEventTime(event)) }
        return noErr
      }, 2, &types, Unmanaged.passUnretained(self).toOpaque(), &handler)
    var list: Unmanaged<CFArray>?
    CopySymbolicHotKeys(&list)
    let system = list?.takeRetainedValue() as? [[String: Any]] ?? []
    var seen = [Shortcut: ShortcutAction]()
    for (i, a) in ShortcutAction.allCases.enumerated() {
      guard let s = values[a] else { continue }
      if let other = seen[s] {
        if a == .hold && other == .toggle {
          problems[a] = problems[other]
          continue
        }
        problems[a] = .duplicated(with: other)
        continue
      }
      seen[s] = a

      guard let code = s.keyCode else { continue }
      if a == .hold && [54, 61, 63].contains(code) {
        modifier = code
        if let m = NSEvent.addGlobalMonitorForEvents(
          matching: .flagsChanged, handler: { [weak self] e in self?.flags(e) })
        {
          monitors.append(m)
        }
        if let m = NSEvent.addLocalMonitorForEvents(
          matching: .flagsChanged,
          handler: { [weak self] e in
            self?.flags(e)
            return e
          })
        {
          monitors.append(m)
        }
        continue
      }
      let flags = NSEvent.ModifierFlags(rawValue: s.modifiers)
      var mods: UInt32 = 0
      for (flag, mask) in [
        (NSEvent.ModifierFlags.control, controlKey), (.command, cmdKey), (.shift, shiftKey),
        (.option, optionKey),
      ] where flags.contains(flag) { mods |= UInt32(mask) }
      if mods == UInt32(cmdKey) && [Delivery.code("v"), Delivery.code("c")].contains(code) {
        problems[a] = .usedBySystem
        continue
      }
      if system.contains(where: {
        ($0[kHISymbolicHotKeyEnabled as String] as? Bool) == true
          && ($0[kHISymbolicHotKeyCode as String] as? UInt16) == code
          && ($0[kHISymbolicHotKeyModifiers as String] as? UInt32) == mods
      }) {
        problems[a] = .usedBySystem
        continue
      }
      if a == .cancel && !recording { continue }
      var ref: EventHotKeyRef?
      if status != noErr
        || RegisterEventHotKey(
          UInt32(code), mods, EventHotKeyID(signature: 0x4752_524e, id: UInt32(i)),
          GetApplicationEventTarget(), 0, &ref) != noErr
      {
        problems[a] = .usedByOtherApp
      } else {
        refs[a] = ref
      }
    }
    return problems
  }
  func flags(_ e: NSEvent) {
    guard let code = modifier, e.keyCode == code else { return }
    let down = CGEventSource.keyState(.combinedSessionState, key: code)
    if down != held {
      held = down
      fire?(.hold, down, e.timestamp)
    }
  }
}
extension Hotkeys {
  @discardableResult func cancelKey(_ shortcut: Shortcut?) -> Bool {
    if let ref = refs.removeValue(forKey: .cancel) { UnregisterEventHotKey(ref) }
    guard let shortcut, let key = shortcut.keyCode,
      let index = ShortcutAction.allCases.firstIndex(of: .cancel)
    else { return true }
    var ref: EventHotKeyRef?
    var mods: UInt32 = 0
    let flags = NSEvent.ModifierFlags(rawValue: shortcut.modifiers)
    for (flag, mask) in [
      (NSEvent.ModifierFlags.control, controlKey), (.command, cmdKey), (.shift, shiftKey),
      (.option, optionKey),
    ] where flags.contains(flag) { mods |= UInt32(mask) }
    if RegisterEventHotKey(
      UInt32(key), mods, EventHotKeyID(signature: 0x4752_524e, id: UInt32(index)),
      GetApplicationEventTarget(), 0, &ref) == noErr
    {
      refs[.cancel] = ref
      return true
    }
    return false
  }
}
