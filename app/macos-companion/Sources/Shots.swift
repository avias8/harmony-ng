#if DEBUG
  import AppKit
  import DeviceLibrary
  import SwiftUI

  /// Saves pictures of every screen for review. Only with the loopback fixture: set HNG_SHOTS to a
  /// folder and start the app with -fixture. It captures its own windows, so it needs no permission.
  @MainActor enum Shots {
    static var folder: URL? {
      guard ProcessInfo.processInfo.arguments.contains("-fixture"),
        let path = ProcessInfo.processInfo.environment["HNG_SHOTS"]
      else { return nil }
      return URL(fileURLWithPath: path, isDirectory: true)
    }
    /// The section an editor opens with.
    static var editorTab = 0
    /// The remote key that is drawn as if it had the keyboard focus.
    @Observable @MainActor final class Focus { var key: String? }
    static let focus = Focus()
    static let contrast = ProcessInfo.processInfo.environment["HNG_SHOTS_CONTRAST"] == "1"
    private static func scrollToEnd(_ view: NSView?) {
      if let scroll = view as? NSScrollView, let content = scroll.documentView {
        let end = content.isFlipped ? content.bounds.height - scroll.contentView.bounds.height : 0
        content.scroll(NSPoint(x: 0, y: max(0, end)))
      }
      view?.subviews.forEach { scrollToEnd($0) }
    }
    /// Windows in the background draw without colour. This gives the pictures the look of a window in
    /// use, without taking the keyboard from the app in front.
    private static func drawActive() {
      always(NSWindow.self, [
        "hasKeyAppearance", "hasMainAppearance", "_hasActiveAppearance", "_hasActiveControls", "_hasKeyAppearance",
      ])
    }
    /// Makes these questions about a window or the app answer yes in this process.
    private static func always(_ type: AnyClass, _ names: [String]) {
      let yes = imp_implementationWithBlock({ _ in true } as @convention(block) (AnyObject) -> Bool)
      for name in names {
        if let method = class_getInstanceMethod(type, NSSelectorFromString(name)) {
          method_setImplementation(method, yes)
        }
      }
    }
    private typealias WindowImage = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
    /// The compositor’s picture has the materials and the title bar. It can be unavailable, for
    /// example while the screen is locked. The view’s own drawing is then used, and named so.
    private static func save(_ window: NSWindow, _ name: String) {
      guard let folder else { return }
      var image: CGImage?
      var kind = ""
      if let symbol = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage") {
        let take = unsafeBitCast(symbol, to: WindowImage.self)
        image = take(.null, 1 << 3, UInt32(window.windowNumber), 1 << 0)?.takeRetainedValue()
      }
      if image.map({ $0.width < 50 || blank($0) }) ?? true, let view = window.contentView?.superview {
        kind = "-offscreen"
        if let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
          view.cacheDisplay(in: view.bounds, to: rep)
          image = rep.cgImage
        }
      }
      guard let image,
        let data = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
      else { return }
      try? data.write(to: folder.appendingPathComponent(name + kind + ".png"))
    }
    private static func blank(_ image: CGImage) -> Bool {
      guard let small = CGContext(
        data: nil, width: 8, height: 8, bitsPerComponent: 8, bytesPerRow: 32,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
      else { return true }
      small.draw(image, in: CGRect(x: 0, y: 0, width: 8, height: 8))
      guard let data = small.data else { return true }
      let bytes = data.bindMemory(to: UInt8.self, capacity: 256)
      return (0..<64).allSatisfy { bytes[$0 * 4] == bytes[0] && bytes[$0 * 4 + 1] == bytes[1] }
    }
    private static func wait(_ seconds: Double = 0.9) async {
      try? await Task.sleep(for: .seconds(seconds))
    }
    #if HNG_INPUT
      /// Plugin sheets, opened without a click. They need a signed-in fixture.
      private static func plugins(_ s: Session, _ tone: String, _ only: [String]?, _ main: NSWindow?) async {
        let names = [
          "plugins", "plugin-controls", "plugin-setup", "plugin-code", "plugin-accept", "plugin-paired",
          "plugin-settings", "device-plugin", "apple-tv",
        ]
        guard only.map({ !$0.filter(names.contains).isEmpty }) ?? true else { return }
        s.leave()
        s.login = true
        await s.connect("127.0.0.1:\(s.fixturePort)", user: "alex", password: "demo")
        guard let api = s.api, let unit = s.hub?.identity else { return }
        let exchange = pluginExchange(s, api, unit: unit)
        func show(_ name: String, _ view: some View) async {
          guard only?.contains(name) ?? true else { return }
          let window = NSWindow(contentViewController: NSHostingController(rootView: view.environment(s)))
          window.isReleasedWhenClosed = false
          main?.beginSheet(window, completionHandler: nil)
          await wait(1.8)
          save(window, name + "-" + tone)
          main?.endSheet(window)
          await wait(0.5)
        }
        await show("plugins", PluginShelf(api: api, shelf: .devices))
        await show("plugin-controls", PluginShelf(api: api, shelf: .devices, expanded: "roku-ecp"))
        for (name, id) in [
          ("plugin-setup", "android-tv"), ("plugin-code", "android-tv"), ("plugin-accept", "lg-webos"),
          ("plugin-paired", "android-tv"),
        ] {
          let setup = PluginSetup(id: id, interval: name == "plugin-accept" ? .seconds(8) : .seconds(1), exchange: exchange)
          await setup.load()
          var waiting: Task<Void, Never>?
          if name != "plugin-setup" {
            setup.values["host"] = "192.168.1.61"
            waiting = Task { await setup.pair() }
            if name != "plugin-accept" { await waiting?.value }
          }
          if name == "plugin-paired" {
            setup.code = "12AB34"
            await setup.pair()
          }
          await show(name, PluginSetupSheet(
            title: id == "lg-webos" ? "LG webOS TV" : "Android TV", hubName: s.hub?.name ?? "", setup: setup))
          waiting?.cancel()
        }
        let settings = PluginSettings(deviceID: "5", exchange: exchange)
        await settings.load()
        await show("plugin-settings", PluginSettingsSheet(title: "Shield", hubName: s.hub?.name ?? "", settings: settings))
        await show("apple-tv", AppleTVSetup(hubName: s.hub?.name ?? "", exchange: television))
      }
      private static func television(_ operation: String, _: Data?) async throws -> Data {
        // The fixture has no Apple TV plugin, so its first step gets one here.
        let device: [String: Any] = [
          "id": "8", "name": "Bedroom Apple TV", "plugin": "apple-tv", "type": "plugin:apple-tv",
          "config": ["host": "192.168.1.70", "port": 49153],
        ]
        let plugin: [String: Any] = [
          "id": "apple-tv", "name": "Apple TV", "version": "1.1.0", "enabled": true, "running": true,
          "manifest": [
            "homepage": "https://github.com/iranl/harmony-ng-plugins/tree/main/apple-tv",
            "pairing": ["type": "pin_display", "pin_length": 4],
          ],
          "device_definition": [
            "config_fields": [["key": "host"], ["key": "port", "type": "number"]],
            "default_commands": [["name": "Home", "keyCode": "PLUGIN:apple-tv:Home"]],
          ],
        ]
        var reply: [String: Any] = ["devices": [device]]
        if operation == "plugins" { reply = ["platform": "v4", "plugins": [plugin]] }
        return try JSONSerialization.data(withJSONObject: reply)
      }
    #endif
    #if HNG_INPUT
      /// Sheets from the shared device library package.
      private static func library(_ s: Session, _ tone: String, _ only: [String]?, _ main: NSWindow?) async {
        guard let api = s.api else { return }
        func show(_ name: String, _ width: CGFloat, _ height: CGFloat, _ view: some View) async {
          guard only?.contains(name) ?? true else { return }
          let window = NSWindow(contentViewController: NSHostingController(
            rootView: view.interfaceSheet(width: width, height: height)))
          window.isReleasedWhenClosed = false
          main?.beginSheet(window, completionHandler: nil)
          await wait(1.8)
          save(window, name + "-" + tone)
          main?.endSheet(window)
          await wait(0.5)
        }
        let shelf = DeviceLibraryView(
          request: { try await api.libraryRequest($0, payload: $1) },
          readyWare: DeviceLibraryView.sampleCatalog, close: {})
        await show("library", 560, 590, shelf)
        await show("library-finder", 560, 590, shelf.showing(.finder("")))
        await show("library-devices", 560, 590, shelf.showing(.devices))
        await show("library-review", 560, 590, shelf.showing(.review("TV")))
        let file = URL(filePath: #filePath).appending(path: "../../../input-editor/fixture.json").standardized
        if let data = try? Data(contentsOf: file),
          let values = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
          await show("mapper", 840, 665, InputMapper(
            slot: 0,
            request: { route, body in
              if route == "input-preview", let body {
                return try await Task.detached { try renderInput(body) }.value
              }
              let reply: Any? =
                switch route {
                case "activities": ["activities": values["activities"]]
                case "inventory": ["devices": values["devices"]]
                default: values[["bt-status": "remote", "remote-mapping": "map"][route] ?? route]
                }
              guard let reply else { throw URLError(.fileDoesNotExist) }
              return try JSONSerialization.data(withJSONObject: reply)
            }, close: {}))
        }
        await show("mapper-error", 840, 665, InputMapper(
          slot: 2, request: { _, _ in throw URLError(.notConnectedToInternet) }, close: {}))
        if only?.contains("settings") ?? true {
          let window = NSWindow(contentViewController: NSHostingController(rootView: OptionsForm(options: Options(store: nil))))
          window.title = "Settings"
          window.styleMask = [.titled, .closable]
          window.isReleasedWhenClosed = false
          window.orderFrontRegardless()
          await wait(1.2)
          save(window, "settings-" + tone)
          window.close()
        }
        await show("matter", 560, 590, MatterGuide(
          request: { route, _ in
            Data((route == "status"
              ? #"{"hub_id":"1","role":"admin","auth_enabled":true}"#
              : #"{"plugins":[{"id":"harmony-matter","version":"0.3.1","running":true,"enabled":true}]}"#).utf8)
          }, close: {}))
      }
    #endif
    /// The main window at its smallest and at a large size.
    private static func sizes(_ s: Session, _ tone: String, _ only: [String]?, _ main: NSWindow?) async {
      guard let main, tone == "light" else { return }
      let old = main.frame
      for (name, size) in [("small", NSSize(width: 920, height: 620)), ("large", NSSize(width: 1660, height: 1010))]
      where only?.contains(name) ?? true {
        main.setFrame(NSRect(origin: old.origin, size: size), display: true)
        for (page, label) in [(Page.live, "live"), (.device("1"), "device"), (.handsets, "handsets")] {
          s.selection = page
          await wait()
          save(main, name + "-" + label)
        }
      }
      main.setFrame(old, display: true)
      await wait()
    }
    static func run(_ s: Session, main: @escaping () -> NSWindow?, compact: CompactRemote) {
      guard folder != nil, !MenuCheck.wanted else { return }
      // Windows behind others would otherwise be slowed down by App Nap.
      drawActive()
      let awake = ProcessInfo.processInfo.beginActivity(options: .userInitiated, reason: "Pictures")
      Task {
        defer { ProcessInfo.processInfo.endActivity(awake) }
        let only = ProcessInfo.processInfo.environment["HNG_SHOTS_ONLY"].flatMap { $0.isEmpty ? nil : $0 }?.split(separator: ",").map(String.init)
        for _ in 0..<200 where s.hub == nil || main() == nil { await wait(0.1) }
        guard let window = main() else {
          print("No main window. Open:", NSApp.windows.map { "\($0.identifier?.rawValue ?? "-") \($0.title) \($0.frame) \($0.isVisible)" })
          exit(1)
        }
        guard s.hub != nil else {
          print("The fixture did not answer.")
          exit(1)
        }
        // Behind other windows, a window that never came to the front may not draw.
        window.orderFrontRegardless()
        await wait(1.5)
        for look in contrast
          ? [NSAppearance.Name.accessibilityHighContrastAqua, .accessibilityHighContrastDarkAqua] : [.aqua, .darkAqua] {
          NSApp.appearance = NSAppearance(named: look)
          let tone = look == .aqua || look == .accessibilityHighContrastAqua ? "light" : "dark"
          @MainActor func shot(_ name: String, sheet: Bool = false, end: Bool = false, _ prepare: @MainActor () -> Void) async {
            guard only?.contains(name) ?? true else { return }
            prepare()
            await wait()
            guard let window = main() else { return }
            if sheet {
              for _ in 0..<30 where window.attachedSheet == nil { await wait(0.1) }
              await wait(0.6)
              if end {
                scrollToEnd(window.attachedSheet?.contentView)
                await wait(0.6)
              }
            }
            save(sheet ? window.attachedSheet ?? window : window, name + "-" + tone)
          }
          await shot("live") { s.selection = .live }
          await shot("activity") { s.selection = .activity("3") }
          #if HNG_INPUT
            await plugins(s, tone, only, main())
            await library(s, tone, only, main())
          #endif
          await shot("device-plugin") { s.selection = .device("5") }
          await shot("device") { s.selection = .device("1") }
          await shot("handsets") { s.selection = .handsets }
          await sizes(s, tone, only, main())
          await shot("editor-activity", sheet: true) { s.draft = .activity(s.activities.first) }
          s.closeDraft()
          await wait()
          await shot("editor-new", sheet: true) { s.draft = .activity(nil) }
          s.closeDraft()
          await wait()
          await shot("editor-error", sheet: true) {
            s.draft = .activity(s.activities.first)
            Task {
              await wait(0.3)
              s.message = "This activity changed on the Hub. Discard your draft and refresh before editing it."
            }
          }
          s.closeDraft()
          await wait()
          await shot("saved") {
            s.selection = .live
            s.confirm("Saved to Hub.")
          }
          s.message = nil
          await shot("editor-device", sheet: true) { s.draft = .device(s.devices[0]) }
          s.closeDraft()
          await wait()
          await shot("activity-inputs", sheet: true, end: true) {
            s.draft = .activity(s.activities.first { $0.settings?.inputTargets.isEmpty == false } ?? s.activities.first)
          }
          s.closeDraft()
          await wait()
          editorTab = 1
          await shot("steps", sheet: true) { s.draft = .activity(s.activities.first) }
          s.closeDraft()
          await wait()
          await shot("help", sheet: true) { s.help = s.active.map { ActivityHelp(activity: $0) } }
          s.help = nil
          await wait()
          await shot("inputs", sheet: true) { s.draft = .device(s.devices[0]) }
          s.closeDraft()
          await wait()
          await shot("inputs-menu", sheet: true, end: true) { s.draft = .device(s.devices[0]) }
          s.closeDraft()
          await wait()
          editorTab = 0
          let running = s.current
          await shot("idle") {
            s.selection = .live
            s.liveTask?.cancel()
            s.current = ActivityStates.off
          }
          s.current = running
          await shot("offline") {
            s.online = false
            s.message = nil
          }
          s.online = true
          if only?.contains("focus") == true {
            // Behind the lock screen no window takes the Tab key, so this shows only how the rings look.
            compact.show()
            await wait()
            if let panel = NSApp.windows.first(where: { $0.title == "Compact Remote" }) {
              for key in ["Home", "Select", "DirectionUp", "VolumeUp", "Exit", "Play"] {
                focus.key = key
                await wait()
                save(panel, "focus-\(key)-\(tone)")
              }
              focus.key = nil
              panel.orderOut(nil)
            }
          }
          if only?.contains("compact") ?? true {
            compact.show()
            await wait()
            if let panel = NSApp.windows.first(where: { $0.title == "Compact Remote" }) {
              save(panel, "compact-" + tone)
              s.liveTask?.cancel()
              s.current = ActivityStates.off
              await wait()
              save(panel, "compact-idle-" + tone)
              s.current = running
              s.online = false
              await wait()
              save(panel, "compact-offline-" + tone)
              s.online = true
              panel.orderOut(nil)
            }
          }
          s.leave()
          await shot("connect") { s.recent = ["http://living-room.local:8089", "http://192.168.1.40:8089"] }
          await shot("sign-in") {
            s.address = "http://living-room.local:8089"
            s.login = true
          }
          await shot("sign-in-error") { s.message = "Sign-in failed. Check your username and password." }
          s.message = nil
          s.login = false
          await s.connect("127.0.0.1:\(s.fixturePort)")
          await wait()
        }
        NSApp.terminate(nil)
      }
    }
  }
  import AppleHubKit
  private enum ActivityStates {
    static let off = ActivityState(payload: ["activity": "-1", "state": 0])
  }
#endif
