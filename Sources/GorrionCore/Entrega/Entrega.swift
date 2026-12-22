import AppKit
import Carbon
import OSLog

@MainActor struct Delivery {
  enum Outcome: String {
    case pegado, ajuste, propia, seguro, permiso, modificadores, portapapeles, copia
  }
  static let pasteDelay: Duration = .milliseconds(120)
  static let logger = Logger(subsystem: "com.sovgv.gorrion", category: "entrega")
  var front: () -> pid_t? = { NSWorkspace.shared.frontmostApplication?.processIdentifier }
  var trusted = { AXIsProcessTrusted() }
  var secure = { IsSecureEventInputEnabled() }
  var change = { NSPasteboard.general.changeCount }
  var held = {
    !CGEventSource.flagsState(.combinedSessionState).intersection([
      .maskCommand, .maskShift, .maskControl, .maskAlternate, .maskSecondaryFn,
    ]).isEmpty
  }
  var wait: Duration = .seconds(3)
  var maximumWait: Duration = .seconds(180)
  var post: (String) -> Outcome = { letter in
    let key = code(letter)
    guard let source = CGEventSource(stateID: .privateState),
      let down = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: true),
      let up = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: false)
    else { return .portapapeles }
    down.flags = .maskCommand
    up.flags = .maskCommand
    guard let active = NSWorkspace.shared.frontmostApplication,
      letter != "v" || active.processIdentifier != getpid()
    else { return .propia }
    down.post(tap: .cghidEventTap)
    up.post(tap: .cghidEventTap)
    return .pegado
  }
  var identifier: String {
    guard let pid = front() else { return "desconocida" }
    return NSRunningApplication(processIdentifier: pid)?.bundleIdentifier ?? String(pid)
  }

  static func code(_ letter: String) -> CGKeyCode {
    let source = TISCopyCurrentKeyboardLayoutInputSource().takeRetainedValue()
    if let ptr = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) {
      let data = Unmanaged<CFData>.fromOpaque(ptr).takeUnretainedValue()
      let layout = UnsafeRawPointer(CFDataGetBytePtr(data)!).assumingMemoryBound(
        to: UCKeyboardLayout.self)
      for key in UInt16(0)..<128 {
        var state: UInt32 = 0
        var length = 0
        var chars = [UniChar](repeating: 0, count: 8)
        if UCKeyTranslate(
          layout, key, UInt16(kUCKeyActionDisplay), 0, UInt32(LMGetKbdType()),
          OptionBits(kUCKeyTranslateNoDeadKeysMask), &state, 8, &length, &chars) == noErr
          && String(utf16CodeUnits: chars, count: length).lowercased() == letter
        {
          return key
        }
      }
    }
    return letter == "v" ? 9 : 8
  }
  func command(_ letter: String, unchanged: Int, recordingHeld: () -> Bool = { false }) async
    -> Outcome
  {
    let limit = ContinuousClock.now + maximumWait
    var deadline = ContinuousClock.now + wait
    while true {
      guard trusted() else { return .permiso }
      guard !secure() else { return .seguro }
      guard !Task.isCancelled, change() == unchanged else { return .portapapeles }
      let recording = recordingHeld()
      if !recording && !held() { break }
      let now = ContinuousClock.now
      if recording { deadline = now + wait }
      guard now < limit, recording || now < deadline else { return .modificadores }
      try? await Task.sleep(for: .milliseconds(recording ? 50 : 15))
    }
    guard let pid = front(), letter != "v" || pid != getpid() else { return .propia }
    return post(letter)
  }
  func deliver(_ count: Int?, enabled: Bool, origin: String?, recordingHeld: () -> Bool = { false })
    async -> Outcome
  {
    let outcome: Outcome
    if let count {
      outcome =
        enabled ? await command("v", unchanged: count, recordingHeld: recordingHeld) : .ajuste
    } else {
      outcome = .copia
    }
    let destination = identifier
    Self.logger.notice(
      "origen=\(origin ?? "desconocida", privacy: .public) destino=\(destination, privacy: .public) pegado=\(outcome == .pegado, privacy: .public) motivo=\(outcome.rawValue, privacy: .public)"
    )
    if outcome == .pegado { try? await Task.sleep(for: Self.pasteDelay) }
    return outcome
  }
  static func copy(_ text: String) -> Int? {
    let pb = NSPasteboard.general
    pb.clearContents()
    return pb.setString(text, forType: .string) ? pb.changeCount : nil
  }
  static func selected() async -> String? {
    guard AXIsProcessTrusted(), !IsSecureEventInputEnabled() else { return nil }
    var focus: CFTypeRef?
    var value: CFTypeRef?
    if AXUIElementCopyAttributeValue(
      AXUIElementCreateSystemWide(), kAXFocusedUIElementAttribute as CFString, &focus) == .success,
      let focus, CFGetTypeID(focus) == AXUIElementGetTypeID(),
      AXUIElementCopyAttributeValue(
        focus as! AXUIElement, kAXSelectedTextAttribute as CFString, &value) == .success,
      let s = value as? String, !s.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    {
      return s
    }
    let pb = NSPasteboard.general
    let original = pb.changeCount
    var snapshot = [NSPasteboardItem]()
    for item in pb.pasteboardItems ?? [] {
      let copy = NSPasteboardItem()
      for type in item.types {
        guard let data = item.data(forType: type), copy.setData(data, forType: type) else {
          return nil
        }
      }
      snapshot.append(copy)
    }
    guard await Delivery().command("c", unchanged: original) == .pegado else { return nil }
    for _ in 0..<35 {
      try? await Task.sleep(for: .milliseconds(15))
      if pb.changeCount != original {
        let text = pb.string(forType: .string)
        pb.clearContents()
        if !snapshot.isEmpty && !pb.writeObjects(snapshot) { report("clipboard", Store.failure) }
        return text
      }
    }
    return nil
  }
}
