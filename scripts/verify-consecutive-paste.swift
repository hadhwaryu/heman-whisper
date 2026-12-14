// Run with the installed app open, Left Option set to push-to-talk and speakers audible.
// This exercises normal microphone capture, including the user's history policy.
import AVFoundation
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
// The app's normal local history is used for raw/processed comparison.
// Limit output to this new document. Never read any other editor.
func targetIsCurrent() -> Bool {
    guard let current = attribute(app, "AXFocusedUIElement"),
          let front = NSWorkspace.shared.frontmostApplication,
          front.processIdentifier == editor.processIdentifier,
          !IsSecureEventInputEnabled() else { return false }
    return CFEqual(current, field)
}

let rate = CommandLine.arguments.dropFirst().first ?? "155"
requireCheck(["155", "175"].contains(rate), "Use 155 or 175 words per minute.")
let voice = CommandLine.arguments.dropFirst(2).first { $0 != "--contrast" }
let voiceArgs = voice.map { ["-v", $0] } ?? []
print("Speech rate", rate, "voice", voice ?? "system")

func dictate(_ phrase: String, after previous: String) throws -> String {
    let clip = FileManager.default.temporaryDirectory.appendingPathComponent("Speech-\(UUID()).aiff")
    defer { try? FileManager.default.removeItem(at: clip) }
    try run("/usr/bin/say", voiceArgs + ["-r", rate, "-o", clip.path, phrase])
    // Decode and reserve audio resources before starting microphone capture.
    let player = try AVAudioPlayer(data: Data(contentsOf: clip))
    requireCheck(player.prepareToPlay(), "Unable to prepare test speech.")
    requireCheck(targetIsCurrent() && attribute(field, "AXValue") as? String == previous,
                 "Test document changed or lost focus.")
    do {
        option(true)
        defer { option(false) }
        Thread.sleep(forTimeInterval: 1.6)
        guard targetIsCurrent(), player.play() else { throw CocoaError(.fileReadUnknown) }
        defer { player.stop() }
        let deadline = Date().addingTimeInterval(player.duration + 3)
        while player.isPlaying && Date() < deadline {
            Thread.sleep(forTimeInterval: 0.02)
        }
        guard !player.isPlaying else { throw CocoaError(.fileReadUnknown) }
        Thread.sleep(forTimeInterval: 0.6)
    }
    for _ in 0..<100 {
        Thread.sleep(forTimeInterval: 0.2)
        // A transient AX lookup failure can occur during a paste. Only read
        // the original field and never send another event without checking it.
        guard targetIsCurrent() else { continue }
        if let value = attribute(field, "AXValue") as? String, value != previous {
            requireCheck(value.hasPrefix(previous), "Earlier text changed.")
            Thread.sleep(forTimeInterval: 0.6)
            return value
        }
    }
    print("No paste received in the original TextEdit field.")
    exit(1)
}

// Contrast the same utterance with only the noun ending changed.
// This catches unconditional singular/plural substitutions at either stage.
if CommandLine.arguments.contains("--contrast") {
    let one = try dictate("The test was slow. Didn't finish. Didn't see.", after: "")
    let both = try dictate("The tests was slow. Didn't finish. Didn't see.", after: one)
    let many = String(both.dropFirst(one.count))
    print("Singular paste", one.debugDescription)
    print("Plural paste", many.debugDescription)
    print("TextEdit", both.debugDescription)
    func words(_ text: String) -> [String] {
        text.lowercased().split { !$0.isLetter }.map(String.init)
    }
    requireCheck(words(one) == words("The test was slow. Didn't finish. Didn't see.") &&
                 words(many) == words("The tests were slow. Didn't finish. Didn't see."),
                 "Singular or plural meaning changed.")
    requireCheck(one.hasSuffix(" ") && !one.hasSuffix("  ") && many.first?.isWhitespace == false &&
                 attribute(field, "AXValue") as? String == both, "Paste boundary mismatch.")
    print("PASS: singular and plural preserved.")
    exit(0)
}

let first = try dictate("We wasn't ready, so we didn't went to the meeting.", after: "")
let both = try dictate("The tests was slow. Didn't finish. Didn't see.", after: first)
let second = String(both.dropFirst(first.count))
print("First paste",first.debugDescription)
print("Second paste",second.debugDescription)
print("TextEdit",both.debugDescription)
requireCheck(first.hasSuffix(" ") && !first.hasSuffix("  ") && second.first?.isWhitespace == false,
             "Expected exactly one space at the paste boundary.")
requireCheck(attribute(field, "AXValue") as? String == both, "Unexpected additional insertion.")
print("PASS: two separate Left Option pastes with one separating space.")

requireCheck(first.lowercased().contains("we weren't ready") && first.lowercased().contains("didn't go to the meeting"),
             "Meeting intent or grammar changed.")
let result = second.lowercased()
requireCheck(result.contains("the tests were slow") && result.contains("didn't finish") && result.contains("didn't see"),
             "Lost the plural, the speed description, or a negative clause.")
print("PASS: grammar, speed description and negatives preserved.")
