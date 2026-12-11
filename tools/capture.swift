import Foundation
import AppKit
import ScreenCaptureKit
import CoreGraphics
import ImageIO

@main struct Capture {
    @MainActor static func main() async throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)
        _ = NSScreen.screens

        let args = Array(CommandLine.arguments.dropFirst())
        guard let pidStr = args.first, let pid = Int32(pidStr) else {
            fputs("Usage: capture <pid> <output.png|--list> [--small] [--scale <1|2>] [--window-id <id>]\n", stderr)
            exit(1)
        }

        guard CGPreflightScreenCaptureAccess() else {
            fputs("Screen Capture permission unavailable\n", stderr)
            exit(2)
        }

        let content = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: false)
        let owned = content.windows.filter {
            $0.owningApplication?.processID == pid && $0.frame.width >= 50 && $0.frame.height >= 50
        }

        if args.contains("--list") {
            let list: [[String: Any]] = owned.map { w in
                [
                    "window_id": w.windowID,
                    "title": w.title ?? "",
                    "width": w.frame.width,
                    "height": w.frame.height,
                    "x": w.frame.origin.x,
                    "y": w.frame.origin.y,
                ]
            }
            let data = try JSONSerialization.data(withJSONObject: list, options: [.prettyPrinted])
            FileHandle.standardOutput.write(data)
            FileHandle.standardOutput.write(Data([0x0A]))
            return
        }

        guard args.count >= 2 else {
            fputs("Missing output path\n", stderr)
            exit(1)
        }
        let path = args[1]

        var scale = 1
        if let idx = args.firstIndex(of: "--scale"), idx + 1 < args.count, let parsed = Int(args[idx + 1]), parsed > 0 {
            scale = min(parsed, 2)
        }

        var explicitWindowId: CGWindowID? = nil
        if let idx = args.firstIndex(of: "--window-id"), idx + 1 < args.count, let parsed = UInt32(args[idx + 1]) {
            explicitWindowId = CGWindowID(parsed)
        }

        let pickSmall = args.contains("--small")
        let selected: SCWindow?
        if let wid = explicitWindowId {
            selected = owned.first { $0.windowID == wid }
        } else if pickSmall {
            selected = owned
                .filter { $0.frame.width < 900 }
                .min { ($0.frame.width * $0.frame.height) < ($1.frame.width * $1.frame.height) }
                ?? owned.min { ($0.frame.width * $0.frame.height) < ($1.frame.width * $1.frame.height) }
        } else {
            selected = owned.max { ($0.frame.width * $0.frame.height) < ($1.frame.width * $1.frame.height) }
        }

        guard let window = selected else {
            fputs("No matching window found for PID \(pid)\n", stderr)
            exit(3)
        }

        let config = SCStreamConfiguration()
        config.width = Int(window.frame.width) * scale
        config.height = Int(window.frame.height) * scale
        config.showsCursor = false

        let image = try await SCScreenshotManager.captureImage(
            contentFilter: SCContentFilter(desktopIndependentWindow: window),
            configuration: config
        )

        let url = URL(fileURLWithPath: path) as CFURL
        guard let dest = CGImageDestinationCreateWithURL(url, "public.png" as CFString, 1, nil) else {
            fputs("Failed to create image destination at \(path)\n", stderr)
            exit(4)
        }
        CGImageDestinationAddImage(dest, image, nil)
        guard CGImageDestinationFinalize(dest) else {
            fputs("Failed to write PNG to \(path)\n", stderr)
            exit(4)
        }
        print("Captured \(image.width)x\(image.height) (window \(window.windowID))")
    }
}
