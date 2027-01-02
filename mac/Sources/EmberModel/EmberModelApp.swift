import AppKit
import SwiftUI

/// Starts the app. To import some files, the app starts a second copy of itself
/// that only reads the file. If the file makes that copy crash, no work is lost.
@main
enum Start {
    @MainActor
    static func main() {
        let arguments = CommandLine.arguments
        if arguments.count == 3 && arguments[1] == "--read-model" {
            endQuietlyAfterCrash()
            exit(Engine.readModelForOtherCopy(path: arguments[2]))
        }
        EmberModelApp.main()
    }

    /// Without this, macOS would say that Ember Model quit unexpectedly.
    private static func endQuietlyAfterCrash() {
        for crash in [SIGSEGV, SIGBUS, SIGABRT, SIGILL, SIGFPE, SIGTRAP] {
            signal(crash) { _ in _exit(2) }
        }
    }
}

struct EmberModelApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate

    var body: some Scene {
        Window("Ember Model", id: "main") {
            MainWindow(model: delegate.model, shortcuts: delegate.model.shortcuts)
        }
        // The top bar of MainWindow takes the place of the title bar.
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1500, height: 900)
        .commands {
            AppMenus(model: delegate.model, shortcuts: delegate.model.shortcuts)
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
            makeTitleBarAsTallAsTopBar(window)
        }
    }

    /// macOS has no setting for this. With an empty toolbar, it puts the window
    /// buttons halfway down the 52 points that MainWindow's top bar also takes.
    private func makeTitleBarAsTallAsTopBar(_ window: NSWindow) {
        window.toolbar = NSToolbar()
        window.toolbarStyle = .unified
        window.titlebarSeparatorStyle = .none
        // A full screen window has no buttons, so there the toolbar would only
        // show as an empty strip.
        let center = NotificationCenter.default
        center.addObserver(forName: NSWindow.willEnterFullScreenNotification, object: window, queue: .main) { _ in
            MainActor.assumeIsolated { window.toolbar?.isVisible = false }
        }
        center.addObserver(forName: NSWindow.didExitFullScreenNotification, object: window, queue: .main) { _ in
            MainActor.assumeIsolated { window.toolbar?.isVisible = true }
        }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        if !model.hasUnsavedChanges {
            return .terminateNow
        }
        // macOS waits until it gets the answer.
        Task {
            let mayQuit = await model.mayLoseChanges()
            sender.reply(toApplicationShouldTerminate: mayQuit)
        }
        return .terminateLater
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        return true
    }
}
