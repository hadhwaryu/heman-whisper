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

// Use isolated, local documents. Probe mode checks the destinations without
// recording. The real run makes one attempt per app and never restarts Whisper.
let probe = CommandLine.arguments.contains("--probe")
let whisperID = "com.hadhwaryu.hemanwhisper"
let installed = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Applications/Heman Whisper.app")
func whisperPID() -> pid_t? {
    let apps = NSRunningApplication.runningApplications(withBundleIdentifier: whisperID)
    guard apps.count == 1, let app = apps.first, app.bundleURL?.path == installed.path else { return nil }
    return app.processIdentifier
}
guard let pid = whisperPID(), AXIsProcessTrusted(), !IsSecureEventInputEnabled() else { exit(1) }
let phrase = "The purple bicycle is waiting outside the library."
let chromeOnly = CommandLine.arguments.contains("--chrome-only")
let destinations = chromeOnly ? [("Chrome", "com.google.Chrome")] : [("TextEdit", "com.apple.TextEdit"), ("Safari", "com.apple.Safari"), ("Brave Browser", "com.brave.Browser")]
func check(_ name: String, _ id: String) throws -> Bool {
    let supplied = chromeOnly ? ProcessInfo.processInfo.environment["WHISPER_TEST_PAGE_ID"] : nil
    let token = "Whisper-\((supplied.flatMap(UUID.init(uuidString:)) ?? UUID()).uuidString)"
    if supplied == nil {
        let browser = id != "com.apple.TextEdit"
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(token + (browser ? ".html" : ".txt"))
        let html = "<!doctype html><title>\(token)</title><textarea autofocus aria-label='Dictation test' style='width:90vw;height:70vh;font:24px system-ui'></textarea>"
        try (browser ? html : "").write(to: url, atomically: true, encoding: .utf8)
        if chromeOnly {
            // A temporary profile prevents a prior accessibility probe or a profile
            // chooser in another Chrome window from making this test pass or fail.
            let profile = FileManager.default.temporaryDirectory.appendingPathComponent(token)
            try run("/usr/bin/open", ["-na", "Google Chrome", "--args",
                "--user-data-dir=\(profile.path)", "--no-first-run", "--no-default-browser-check", url.absoluteString])
        } else {
            try run("/usr/bin/open", ["-b",id,url.path])
        }
        Thread.sleep(forTimeInterval: 1)
        if !chromeOnly {
            NSRunningApplication.runningApplications(withBundleIdentifier: id).first?.activate(options: [])
        }
    }
    if chromeOnly {
        // Select only the disposable test window, even with a profile chooser open.
        for chrome in NSRunningApplication.runningApplications(withBundleIdentifier: id) {
            let app = AXUIElementCreateApplication(chrome.processIdentifier)
            for win in attribute(app,"AXWindows") as? [AXUIElement] ?? []
                where (attribute(win,"AXTitle") as? String ?? "").contains(token) {
                chrome.activate(options: [])
                AXUIElementPerformAction(win, "AXRaise" as CFString)
            }
        }
    }
    for _ in 0..<60 {
        Thread.sleep(forTimeInterval: 0.2)
        guard let editor = NSWorkspace.shared.frontmostApplication, editor.bundleIdentifier == id else { continue }
        let app = AXUIElementCreateApplication(editor.processIdentifier)
        if chromeOnly && (attribute(app, "AXEnhancedUserInterface") as? Bool) != true { continue }
        guard let window = attribute(app,"AXFocusedWindow"),
              (attribute(window as! AXUIElement,"AXTitle") as? String)?.contains(token) == true,
              let target = attribute(app,"AXFocusedUIElement") else { continue }
        let field = target as! AXUIElement
        guard attribute(field,"AXRole") as? String == "AXTextArea",
              attribute(field,"AXValue") as? String == "" else { continue }
        func unchanged() -> Bool {
            guard whisperPID() == pid, editor.isActive, !IsSecureEventInputEnabled(),
                  let current = attribute(app,"AXFocusedUIElement") else { return false }
            return CFEqual(current,field)
        }
        guard unchanged() else {continue}
        print(name,"ready, Whisper PID",pid)
        if probe {return true}
        do {
            option(true)
            defer { option(false) }
            Thread.sleep(forTimeInterval: 2)
            guard unchanged() else { print(name,"focus changed before speech"); return false }
            try run("/usr/bin/say",[phrase])
            Thread.sleep(forTimeInterval: 0.45)
        }
        for _ in 0..<60 {
            Thread.sleep(forTimeInterval: 0.2)
            guard unchanged() else { print(name,"lost focus or process changed"); return false }
            if let text = attribute(field,"AXValue") as? String, !text.isEmpty {
                Thread.sleep(forTimeInterval: 1)
                let exact = text.trimmingCharacters(in:.whitespacesAndNewlines) == phrase
                let stable = unchanged() && attribute(field,"AXValue") as? String == text
                print(name,"exact sentence:",exact,"stable:",stable,"characters:",text.count)
                return exact && stable
            }
        }
        print(name,"no text")
        return false
    }
    print(name,"test field unavailable")
    return false
}
var success = true
for (name,id) in destinations {
    if try !check(name,id) { success = false }
}
requireCheck(success && whisperPID() == pid, "Failed first-attempt checks")
