import DeviceLibrary
import SwiftUI

enum DisplaySize: String, CaseIterable {
  case fit = "Fit"
  case small = "Small"
  case medium = "Medium"
  case large = "Large"

  /// The window size that shows everything at its standard size.
  static let standard = CGSize(width: 1090, height: 680)

  func scale(in window: CGSize) -> InterfaceScale {
    var factor: CGFloat
    switch self {
    case .fit:
      factor = min(
        2, window.width / Self.standard.width, window.height / Self.standard.height)
    case .small: factor = 1
    // A narrow window cannot hold the remote and its details side by side at a larger size.
    case .medium: factor = min(1.35, window.width / 800)
    case .large: factor = min(1.7, window.width / 800)
    }
    // Small steps keep a live resize from laying out every view for each point.
    factor = max(1, (factor * 20).rounded(.down) / 20)
    return InterfaceScale(factor, window: window)
  }
}
struct SizePicker: View {
  @AppStorage("displaySize") private var size = DisplaySize.fit
  var body: some View {
    Picker("Size", selection: $size) {
      ForEach(DisplaySize.allCases, id: \.self) {
        Text($0 == .fit ? "Fit to Window" : $0.rawValue)
      }
    }
  }
}
extension InterfaceScale {
  var control: ControlSize { text >= 1.3 ? .extraLarge : text >= 1.1 ? .large : .regular }
  /// How much taller a button is than at its standard size.
  var controlGrowth: CGFloat { text >= 1.3 ? 16 : text >= 1.1 ? 8 : 0 }
}
/// Scales a window's content, including the sheets it presents.
private struct Scaled: ViewModifier {
  @AppStorage("displaySize") private var size = DisplaySize.fit
  @State private var window = DisplaySize.standard
  /// The compact window sizes itself to its content, so Fit follows the screen instead.
  let compact: Bool
  func body(content: Content) -> some View {
    let screen = NSScreen.main?.visibleFrame.height ?? 0
    let scale =
      compact
      ? size == .fit
        ? InterfaceScale(min(1.5, max(1, screen / 1000)))
        : InterfaceScale(size.scale(in: CGSize(width: 2000, height: 2000)).factor)
      : size.scale(in: window)
    content
      .environment(\.interfaceScale, scale)
      .environment(\.font, scale.factor == 1 ? nil : .system(size: 13 * scale.text))
      .controlSize(scale.control)
      .onGeometryChange(for: CGSize.self, of: \.size) { if !compact { window = $0 } }
  }
}
extension View {
  func scaled(compact: Bool = false) -> some View { modifier(Scaled(compact: compact)) }
}
