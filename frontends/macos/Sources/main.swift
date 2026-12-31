// SPDX-License-Identifier: MIT OR Apache-2.0
// KinaMoci macOS entry point: runs as InputMethodKit server when installed in Input Methods,
// or shows the graphical Installer / Manager window when launched directly.

import AppKit
import InputMethodKit

private final class InstallerAppDelegate: NSObject, NSApplicationDelegate {
    private var controller: InstallerWindowController?

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        let wc = InstallerWindowController()
        controller = wc
        wc.showWindow(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }
}

private func isRunningAsInstalledInputMethod() -> Bool {
    if CommandLine.arguments.contains("--ime-server") {
        return true
    }
    if CommandLine.arguments.contains("--installer") {
        return false
    }
    let path = (Bundle.main.bundlePath as NSString).standardizingPath
    return path.contains("/Library/Input Methods/")
}

let app = NSApplication.shared

if isRunningAsInstalledInputMethod() {
    // Start bundled kinamoci-server asynchronously so InputMethodKit registration never blocks.
    DispatchQueue.global(qos: .userInitiated).async {
        ServerLauncher.shared.ensureServerStarted(waitForSocket: false)
    }

    let connectionName = Bundle.main.object(forInfoDictionaryKey: "InputMethodConnectionName") as? String
        ?? "KinaMoci_Connection"
    let bundleId = Bundle.main.bundleIdentifier ?? "com.kinamoci.inputmethod.KinaMoci"
    let server = IMKServer(name: connectionName, bundleIdentifier: bundleId)
    withExtendedLifetime(server) {
        app.run()
    }
} else {
    let delegate = InstallerAppDelegate()
    app.delegate = delegate
    withExtendedLifetime(delegate) {
        app.run()
    }
}
