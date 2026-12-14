// Run with the installed app open, Left Option set to push-to-talk and speakers audible.
// This exercises normal microphone capture, including the user's history policy.
import Cocoa
import Carbon

func requireCheck(_ condition: Bool, _ message: String) {
    if !condition {
        print(message)
        exit(1)
    }
}

func attribute(_ element: AXUIElement, _ key: String) -> CFTypeRef? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, key as CFString, &value) == .success else {
        return nil
    }
    return value
}

func run(_ path: String, _ arguments: [String]) throws {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: path)
    process.arguments = arguments
    try process.run()
    process.waitUntilExit()
    if process.terminationStatus != 0 { throw CocoaError(.executableRuntimeMismatch) }
}

func option(_ pressed: Bool) {
    let event = CGEvent(keyboardEventSource: nil, virtualKey: 58, keyDown: pressed)!
    event.type = .flagsChanged
    event.flags = pressed ? [.maskAlternate, CGEventFlags(rawValue: 0x20)] : []
    event.post(tap: .cghidEventTap)
}

let installed = FileManager.default.homeDirectoryForCurrentUser
    .appendingPathComponent("Applications/Heman Whisper.app")
let apps = NSRunningApplication.runningApplications(withBundleIdentifier: "com.hadhwaryu.hemanwhisper")
requireCheck(apps.count == 1 && apps.first?.bundleURL?.path == installed.path,
             "Launch the installed app from Finder first.")
requireCheck(AXIsProcessTrusted() && !IsSecureEventInputEnabled(), "Test input unavailable.")
let document = FileManager.default.temporaryDirectory.appendingPathComponent("Whisper-\(UUID()).txt")
try "".write(to: document, atomically: true, encoding: .utf8)
try run("/usr/bin/open", ["-a", "TextEdit", document.path])
Thread.sleep(forTimeInterval: 2)
NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.TextEdit").first?.activate(options: [])
Thread.sleep(forTimeInterval: 0.5)
guard let editor = NSWorkspace.shared.frontmostApplication, editor.bundleIdentifier == "com.apple.TextEdit" else {
    print("TextEdit is not focused.")
    exit(1)
}
let app = AXUIElementCreateApplication(editor.processIdentifier)
guard let window = attribute(app, "AXFocusedWindow"),
      (attribute(window as! AXUIElement, "AXTitle") as? String)?.contains(document.deletingPathExtension().lastPathComponent) == true,
      let target = attribute(app, "AXFocusedUIElement") else { exit(1) }
let field = target as! AXUIElement
requireCheck(attribute(field, "AXValue") as? String == "", "Expected an empty test document.")
let phrase = "The purple bicycle is waiting outside the library."
do {
    option(true)
    defer { option(false) }
    Thread.sleep(forTimeInterval: 2)
    try run("/usr/bin/say", [phrase])
    Thread.sleep(forTimeInterval: 0.45)
}
Thread.sleep(forTimeInterval: 6)
let value = attribute(field, "AXValue") as? String ?? ""
requireCheck(value.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() == phrase.lowercased(),
             "The test sentence was missing, changed or repeated.")
print("PASS: TextEdit received the sentence exactly once.")
