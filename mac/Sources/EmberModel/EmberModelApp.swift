import AppKit
import SwiftUI

@main
struct EmberModelApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate

    var body: some Scene {
        Window("Ember Model", id: "main") {
            MainWindow(model: delegate.model, shortcuts: delegate.model.shortcuts)
        }
        .defaultSize(width: 1500, height: 900)
        .commands {
            AppMenus(model: delegate.model, shortcuts: delegate.model.shortcuts)
        }
        Settings {
            ShortcutsWindow(shortcuts: delegate.model.shortcuts)
        }
    }
}

/// Owns the model, so it can check for unsaved changes before the app quits.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let model = AppModel()

    func applicationDidFinishLaunching(_ notification: Notification) {
        for window in NSApp.windows where window.canBecomeMain {
            // The app has one window, so closing it quits. Quitting asks about
            // unsaved changes first, while the window is still there.
            let closeButton = window.standardWindowButton(.closeButton)
            closeButton?.target = NSApp
            closeButton?.action = #selector(NSApplication.terminate(_:))
        }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        return model.mayLoseChanges() ? .terminateNow : .terminateCancel
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        return true
    }
}
