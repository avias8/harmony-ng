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
  func make() -> NSPanel {
    let panel = NSPanel(
      contentRect: .zero, styleMask: [.titled, .closable, .fullSizeContentView, .nonactivatingPanel],
      backing: .buffered, defer: true)
    panel.title = "Compact Remote"
    panel.titleVisibility = .hidden
    panel.titlebarAppearsTransparent = true
    panel.backgroundColor = NSColor(ink)
    panel.appearance = NSAppearance(named: .darkAqua)
    panel.hidesOnDeactivate = false
    panel.isReleasedWhenClosed = false
    panel.isRestorable = false
    panel.isExcludedFromWindowsMenu = false
    panel.tabbingMode = .disallowed
    panel.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
    for button in [NSWindow.ButtonType.miniaturizeButton, .zoomButton] {
      panel.standardWindowButton(button)?.isHidden = true
    }
    let content = NSHostingController(
      rootView: Mini(openMain: openMain).environment(session).scaled(compact: true).fixedSize())
    content.sizingOptions = .preferredContentSize
    panel.contentViewController = content
    panel.setContentSize(content.view.fittingSize)
    panel.center()
    // The size follows the content. Only the place is worth keeping.
    let size = panel.frame.size
    if !session.ephemeral && panel.setFrameUsingName("mini") {
      let corner = NSPoint(x: panel.frame.minX, y: panel.frame.maxY)
      panel.setContentSize(panel.contentRect(forFrameRect: NSRect(origin: .zero, size: size)).size)
      panel.setFrameTopLeftPoint(corner)
    }
    if !session.ephemeral { panel.setFrameAutosaveName("mini") }
    return panel
  }
}
