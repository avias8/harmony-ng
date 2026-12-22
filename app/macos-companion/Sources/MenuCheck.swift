#if DEBUG
  import AppleHubKit
  import SwiftUI

  /// Opens the real menu bar menu and chooses items in it, against the loopback fixture.
  /// Run by Tests/menu-bar.sh, which also drops the Hub and brings it back.
  @MainActor enum MenuCheck {
    static var wanted: Bool { ProcessInfo.processInfo.environment["HNG_MENU_CHECK"] == "1" }
    private static var failed = false
    private static func note(_ ok: Bool, _ text: String) {
      if !ok { failed = true }
      print(ok ? "PASS" : "FAIL", text)
      fflush(stdout)
    }
    private static func until(_ seconds: Double = 8, _ done: () -> Bool) async -> Bool {
      for _ in 0..<Int(seconds * 10) {
        if done() { return true }
        try? await Task.sleep(for: .milliseconds(100))
      }
      return done()
    }
    private static func button(in view: NSView?) -> NSStatusBarButton? {
      guard let view else { return nil }
      return view as? NSStatusBarButton ?? view.subviews.lazy.compactMap { button(in: $0) }.first
    }
    /// Opens the menu, and chooses the item at this path if there is one. Returns every title.
    private static func menu(_ path: [String] = []) async -> [String] {
      guard let button = NSApp.windows.lazy.compactMap({ button(in: $0.contentView?.superview ?? $0.contentView) }).first
      else { return [] }
      var titles = [String]()
      var chosen: (NSMenu, Int)?
      var open: NSMenu?
      let token = NotificationCenter.default.addObserver(
        forName: NSMenu.didBeginTrackingNotification, object: nil, queue: nil
      ) { note in MainActor.assumeIsolated { if open == nil { open = note.object as? NSMenu } } }
      let timer = Timer(timeInterval: 0.7, repeats: false) { _ in
        MainActor.assumeIsolated {
          guard var menu = open else { return }
          titles = menu.items.map { ($0.isEnabled ? "" : "(off) ") + ($0.isSeparatorItem ? "—" : $0.title) }
          Shots.picture(of: menu)
          for (depth, title) in path.enumerated() {
            menu.update()
            guard let index = menu.items.firstIndex(where: { $0.title == title && $0.isEnabled }) else { break }
            if depth == path.count - 1 {
              chosen = (menu, index)
            } else if let next = menu.items[index].submenu {
              next.delegate?.menuNeedsUpdate?(next)
              menu = next
            }
          }
          open?.cancelTracking()
        }
      }
      RunLoop.main.add(timer, forMode: .common)
      button.performClick(nil)
      NotificationCenter.default.removeObserver(token)
      if !path.isEmpty {
        if let (menu, index) = chosen { menu.performActionForItem(at: index) } else { note(false, "no item \(path)") }
      }
      try? await Task.sleep(for: .milliseconds(300))
      return titles
    }

    static func run(_ s: Session, main: @escaping () -> NSWindow?) {
      Task {
        guard await until(20, { s.hub != nil && main() != nil }) else { note(false, "connected"); exit(1) }
        let name = s.hub?.name ?? ""
        print(await menu().joined(separator: "\n"))
        main()?.close()
        _ = await until { main()?.isVisible != true }
        _ = await menu(["Open Harmony-NG"])
        note(await until { main()?.isVisible == true }, "Open Harmony-NG opens the closed window")
        main()?.miniaturize(nil)
        _ = await until { main()?.isMiniaturized == true }
        _ = await menu(["Compact Remote"])
        note(
          await until { NSApp.windows.contains { $0.title == "Compact Remote" && $0.isVisible } },
          "Compact Remote opens")
        note(main()?.isMiniaturized == true, "and leaves the main window minimised")
        _ = await menu(["Start “Movie night”"])
        note(await until { s.active?.name == "Movie night" }, "Start switches the activity")
        _ = await menu(["All Off"])
        note(await until { s.active == nil }, "All Off")
        print("DROP")
        fflush(stdout)
        note(await until(40) { !s.online }, "notices that the Hub is gone")
        let away = await menu()
        note(away.contains { $0.contains("Offline") } && away.contains("(off) All Off"), "the menu says so and pauses its controls")
        print("RESTORE")
        fflush(stdout)
        note(await until(90) { s.online }, "reconnects by itself")
        let address = s.address
        s.leave()
        _ = await until { s.hub == nil }
        s.recent = [address]
        _ = await menu(["Hubs", s.label(for: address)])
        note(await until(15) { s.hub?.name == name }, "Hubs connects to a remembered Hub")
        exit(failed ? 1 : 0)
      }
    }
  }
#endif
