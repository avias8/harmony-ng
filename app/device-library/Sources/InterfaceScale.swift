import SwiftUI

/// How much larger than its standard size a Mac window draws its content. macOS has no
/// Dynamic Type, so the Mac app sets this and every other platform keeps the default of 1.
public struct InterfaceScale: Equatable {
  public var factor: CGFloat
  public var window: CGSize?
  public init(_ factor: CGFloat = 1, window: CGSize? = nil) {
    self.factor = factor
    self.window = window
  }
  /// Text grows more slowly than artwork and layout, so wide windows also gain room.
  public var text: CGFloat { 1 + (factor - 1) * 0.45 }
  public func callAsFunction(_ points: CGFloat) -> CGFloat { points * factor }
  /// Grows a sheet with the window, but never past its edges or below its standard size.
  public func sheet(_ width: CGFloat, _ height: CGFloat) -> CGSize {
    func side(_ base: CGFloat, _ room: CGFloat?) -> CGFloat {
      max(base, min(base * factor, (room ?? .infinity) - 60))
    }
    return CGSize(width: side(width, window?.width), height: side(height, window?.height))
  }
}
private struct InterfaceScaleKey: EnvironmentKey {
  static let defaultValue = InterfaceScale()
}
extension EnvironmentValues {
  public var interfaceScale: InterfaceScale {
    get { self[InterfaceScaleKey.self] }
    set { self[InterfaceScaleKey.self] = newValue }
  }
}

private struct InterfaceFont: ViewModifier {
  @Environment(\.interfaceScale) private var scale
  let style: Font.TextStyle
  let weight: Font.Weight?
  // The standard macOS sizes, used only once a window is scaled.
  private var size: CGFloat {
    switch style {
    case .largeTitle: return 26
    case .title: return 22
    case .title2: return 17
    case .title3: return 15
    case .callout: return 12
    case .subheadline: return 11
    case .footnote, .caption, .caption2: return 10
    default: return 13
    }
  }
  private var font: Font {
    let standard = Font.system(style)
    guard scale.factor != 1 else { return weight.map(standard.weight) ?? standard }
    return .system(size: size * scale.text, weight: weight ?? (style == .headline ? .bold : .regular))
  }
  func body(content: Content) -> some View { content.font(font) }
}
private struct InterfaceSheet: ViewModifier {
  @Environment(\.interfaceScale) private var scale
  let width, height: CGFloat
  func body(content: Content) -> some View {
    let size = scale.sheet(width, height)
    content.frame(width: size.width, height: size.height)
  }
}
extension View {
  /// A system text style that follows `interfaceScale`.
  public func interfaceFont(_ style: Font.TextStyle, _ weight: Font.Weight? = nil) -> some View {
    modifier(InterfaceFont(style: style, weight: weight))
  }
  /// The frame of a sheet that follows `interfaceScale`.
  public func interfaceSheet(width: CGFloat, height: CGFloat) -> some View {
    modifier(InterfaceSheet(width: width, height: height))
  }
}
