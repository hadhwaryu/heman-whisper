import AppKit

// Run from the repository root with swift scripts/tests/menu-bar-logo.swift.
for state in ["tray_idle", "tray_idle_warning"] {
    var masks = [[Bool]]()
    for suffix in ["", "_dark"] {
        let path = "src-tauri/resources/\(state)\(suffix).png"
        let image = NSBitmapImageRep(data: try Data(contentsOf: URL(fileURLWithPath: path)))!
        precondition(image.pixelsWide == 64 && image.pixelsHigh == 64)
        let mask = (0..<4096).map { image.colorAt(x: $0 % 64, y: $0 / 64)!.alphaComponent > 0.5 }
        masks.append(mask)
        let bars = (0..<64).split { !mask[32 * 64 + $0] }
        let heights = bars.prefix(5).map { bar in
            let x = bar[bar.startIndex + bar.count / 2]
            return (0..<64).split { !mask[$0 * 64 + x] }.first { $0.contains(32) }!.count
        }
        guard bars.count == 5, heights == heights.reversed(),
              heights[0] < heights[1], heights[1] < heights[2] else {
            print("Expected five symmetric waveform bars in", path, "got", heights)
            exit(1)
        }
        let badge = (0..<17).contains { y in (48..<64).contains { x in mask[y * 64 + x] } }
        precondition(badge == state.hasSuffix("warning"))
    }
    precondition(masks[0] == masks[1])
}
print("Menu bar logo checks passed")
