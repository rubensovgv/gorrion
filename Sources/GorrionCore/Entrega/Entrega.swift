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
  var board = NSPasteboard.general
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
    if outcome == .pegado {
      try? await Task.sleep(for: Self.pasteDelay)
      Self.giveBack(board)
    } else {
      Self.clearKept(board)
    }
    return outcome
  }
  // ARQUITECTURA: tras pegar, el portapapeles vuelve a tener lo que había antes de dictar. Si no se
  // pudo pegar, el texto se queda en él para pegarlo a mano.
  static var kept = [NSPasteboard.Name: (items: [NSPasteboardItem], change: Int)]()
  static var returning = [NSPasteboard.Name: Task<Void, Never>]()
  static let returnDelay: Duration = .milliseconds(450)
  private static let maxSnapshotBytes = 16 * 1024 * 1024
  static func snapshot(_ pb: NSPasteboard = .general) -> [NSPasteboardItem]? {
    var items = [NSPasteboardItem]()
    var total = 0
    for item in pb.pasteboardItems ?? [] {
      let copy = NSPasteboardItem()
      let hasPNG = item.types.contains(.png)
      for type in item.types {
        if hasPNG && type == .tiff { continue }
        guard let data = item.data(forType: type) else { return nil }
        total += data.count
        guard total <= maxSnapshotBytes else { return nil }
        guard copy.setData(data, forType: type) else { return nil }
      }
      items.append(copy)
    }
    return items
  }
  static func copy(_ text: String) -> Int? { copy(text, on: .general) }
  static func copyPlain(_ text: String, on pb: NSPasteboard = .general) -> Int? {
    clearKept(pb)
    pb.clearContents()
    return pb.setString(text, forType: .string) ? pb.changeCount : nil
  }
  static func copy(_ text: String, on pb: NSPasteboard) -> Int? {
    returning.removeValue(forKey: pb.name)?.cancel()
    let before = kept[pb.name].flatMap { $0.change == pb.changeCount ? $0.items : nil } ?? snapshot(pb)
    pb.clearContents()
    guard pb.setString(text, forType: .string) else {
      kept[pb.name] = nil
      return nil
    }
    kept[pb.name] = before.map { ($0, pb.changeCount) }
    return pb.changeCount
  }
  static func clearKept(_ pb: NSPasteboard? = nil) {
    if let pb {
      returning.removeValue(forKey: pb.name)?.cancel()
      kept[pb.name] = nil
    } else {
      returning.values.forEach { $0.cancel() }
      returning.removeAll()
      kept.removeAll()
    }
  }
  // CRÍTICO: la app de destino lee el portapapeles un instante después del ⌘V; devolverlo antes pegaría lo antiguo.
  static func giveBack(_ pb: NSPasteboard) {
    guard let saved = kept[pb.name] else { return }
    let name = pb.name
    returning[name]?.cancel()
    returning[name] = Task {
      try? await Task.sleep(for: returnDelay)
      guard !Task.isCancelled else { return }
      if pb.changeCount == saved.change {
        pb.clearContents()
        if !saved.items.isEmpty && !pb.writeObjects(saved.items) { report("clipboard", Store.failure) }
      }
      if kept[name]?.change == saved.change { kept[name] = nil }
      returning[name] = nil
    }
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
    guard let snapshot = snapshot(pb) else { return nil }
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
