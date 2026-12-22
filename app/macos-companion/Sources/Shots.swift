#if DEBUG
  import AppKit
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
    private static func scrollToEnd(_ view: NSView?) {
      if let scroll = view as? NSScrollView, let content = scroll.documentView {
        let end = content.isFlipped ? content.bounds.height - scroll.contentView.bounds.height : 0
        content.scroll(NSPoint(x: 0, y: max(0, end)))
      }
      view?.subviews.forEach { scrollToEnd($0) }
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
    static func run(_ s: Session, main: @escaping () -> NSWindow?, compact: CompactRemote) {
      guard folder != nil else { return }
      // Windows behind others would otherwise be slowed down by App Nap.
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
        for look in [NSAppearance.Name.aqua, .darkAqua] {
          NSApp.appearance = NSAppearance(named: look)
          let tone = look == .aqua ? "light" : "dark"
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
          await shot("device") { s.selection = .device("1") }
          await shot("handsets") { s.selection = .handsets }
          await shot("editor-activity", sheet: true) { s.draft = .activity(s.activities.first) }
          s.closeDraft()
          await wait()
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
          if only?.contains("compact") ?? true {
            compact.show()
            await wait()
            if let panel = NSApp.windows.first(where: { $0.title == "Compact Remote" }) {
              save(panel, "compact-" + tone)
              panel.orderOut(nil)
            }
          }
          s.leave()
          await shot("connect") { s.recent = ["http://living-room.local:8089", "http://192.168.1.40:8089"] }
          await shot("sign-in") {
            s.address = "http://living-room.local:8089"
            s.login = true
          }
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
