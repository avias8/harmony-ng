import SwiftUI

/// The compact remote floats on its own. Showing it never activates the app, so it leaves the main
/// window, minimised or not, and the app in front as they are.
@MainActor final class CompactRemote {
  private var panel: NSPanel?
  private let session: Session
  private let openMain: () -> Void
  init(session: Session, openMain: @escaping () -> Void) {
    self.session = session
    self.openMain = openMain
  }
  func show() {
    let panel = self.panel ?? make()
    self.panel = panel
    panel.orderFrontRegardless()
    // The arrow keys work at once, as the pad takes the focus.
    panel.makeKey()
  }
  /// Resizes from the top left corner, where the title is.
  private static func fit(_ panel: NSPanel, to size: CGSize) {
    guard size.width > 0, size.height > 0, panel.contentView?.frame.size != size else { return }
    let corner = NSPoint(x: panel.frame.minX, y: panel.frame.maxY)
    panel.setContentSize(size)
    panel.setFrameTopLeftPoint(corner)
  }
  func make() -> NSPanel {
    let panel = NSPanel(
      contentRect: .zero, styleMask: [.titled, .closable, .fullSizeContentView, .nonactivatingPanel],
      backing: .buffered, defer: true)
    panel.title = "Compact Remote"
    panel.titleVisibility = .hidden
    panel.titlebarAppearsTransparent = true
    panel.hidesOnDeactivate = false
    panel.isReleasedWhenClosed = false
    panel.isRestorable = false
    panel.isExcludedFromWindowsMenu = false
    panel.tabbingMode = .disallowed
    panel.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
    for button in [NSWindow.ButtonType.miniaturizeButton, .zoomButton] {
      panel.standardWindowButton(button)?.isHidden = true
    }
    // The panel follows the content’s size by hand. As the panel’s own content view, SwiftUI would
    // tie its size to the title bar’s safe area, and the two change each other until AppKit gives up.
    let content = NSHostingView(
      rootView: Mini(openMain: openMain).environment(session).scaled(compact: true).fixedSize()
        .onGeometryChange(for: CGSize.self, of: \.size) { [weak panel] size in
          DispatchQueue.main.async { if let panel { Self.fit(panel, to: size) } }
        })
    content.safeAreaRegions = []
    let size = content.fittingSize
    content.sizingOptions = []
    let holder = NSView(frame: NSRect(origin: .zero, size: size))
    content.frame = holder.bounds
    content.autoresizingMask = [.width, .height]
    holder.addSubview(content)
    panel.contentView = holder
    panel.setContentSize(size)
    panel.center()
    // The size follows the content. Only the place is worth keeping.
    if !session.ephemeral && panel.setFrameUsingName("mini") {
      let corner = NSPoint(x: panel.frame.minX, y: panel.frame.maxY)
      panel.setContentSize(size)
      panel.setFrameTopLeftPoint(corner)
    }
    if !session.ephemeral { panel.setFrameAutosaveName("mini") }
    return panel
  }
}
