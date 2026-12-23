import SwiftUI

/// What has to work with no window open: the session, the compact remote and the Dock icon.
@MainActor final class AppDelegate: NSObject, NSApplicationDelegate {
  let session = Session()
  let options: Options
  /// Start with only the menu bar icon.
  let quiet: Bool
  /// SwiftUI alone can open its windows. The app fills this in.
  var openWindow: () -> Void = {}
  private(set) lazy var compact = CompactRemote(session: session) { [weak self] in self?.showMain() }
  private var observers = [NSObjectProtocol]()

  override init() {
    let options = Options(store: session.ephemeral ? nil : .standard)
    self.options = options
    // Without a Hub to connect to, a lone icon would look as if nothing had started.
    quiet = !options.openAtLaunch && !session.recent.isEmpty
    super.init()
  }
  private var main: NSWindow? {
    NSApp.windows.first { $0.identifier?.rawValue.hasPrefix("main") == true }
  }
  func showMain() {
    openWindow()
    if let main, main.isMiniaturized { main.deminiaturize(nil) }
    // Opening the app again while it runs without a Dock icon gives it one.
    applyDock()
    NSApp.activate(ignoringOtherApps: true)
  }
  func applicationWillFinishLaunching(_ notification: Notification) { applyDock() }
  func applicationDidFinishLaunching(_ notification: Notification) {
    if quiet {
      // macOS may have reopened the window from last time, and macOS 14 always opens it.
      main?.close()
    } else {
      // macOS 27 doesn’t always open it by itself.
      if main == nil { openWindow() }
      NSApp.activate(ignoringOtherApps: true)
    }
    options.dockChanged = { [weak self] in self?.applyDock() }
    options.readLogin()
    for name in [NSApplication.didBecomeActiveNotification, NSMenu.didBeginTrackingNotification] {
      observers.append(
        NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) {
          [weak self] _ in MainActor.assumeIsolated { self?.options.readLogin() }
        })
    }
    #if DEBUG
      if MenuCheck.wanted { MenuCheck.run(session, main: { [weak self] in self?.main }) }
      Shots.run(session, main: { [weak self] in self?.main }, compact: compact)
    #endif
    Task { [weak self] in
      await self?.session.keepConnected(
        when: { self?.options.autoConnect == true },
        // Connecting disables the form that someone may be filling in.
        formInUse: { NSApp.isActive && self?.main?.isVisible == true })
    }
  }
  func applicationShouldHandleReopen(_ app: NSApplication, hasVisibleWindows: Bool) -> Bool {
    showMain()
    return false
  }
  func applicationShouldTerminateAfterLastWindowClosed(_ app: NSApplication) -> Bool { false }

  private func applyDock() {
    let window = NSApp.keyWindow
    NSApp.setActivationPolicy(options.dockIcon ? .regular : .accessory)
    // Losing the Dock icon also puts the app behind the others.
    if let window, !(window is NSPanel) {
      DispatchQueue.main.async {
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
      }
    }
  }
}
extension Scene {
  /// macOS 14 has no way to ask for this. There the app delegate closes the window.
  func opensAtLaunch(_ open: Bool) -> some Scene {
    if #available(macOS 15, *) {
      return defaultLaunchBehavior(open ? .presented : .suppressed)
    } else {
      return self
    }
  }
}
