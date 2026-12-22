import SwiftUI

/// The surface of a field or a single row. Phones get a taller one for touch.
struct Box: ViewModifier {
  @Environment(\.colorSchemeContrast) private var contrast
  let card: Color
  let radius: CGFloat
  func body(content: Content) -> some View {
    #if os(macOS)
      content.padding(.horizontal, 10).padding(.vertical, 7)
        .background(card, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        .overlay {
          RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(.primary.opacity(contrast == .increased ? 0.55 : 0.07))
            .allowsHitTesting(false)
        }
    #else
      content.padding().background(card, in: RoundedRectangle(cornerRadius: radius))
    #endif
  }
}
/// Trouble to read about. Only the symbol is orange, as orange text is hard to read.
struct Warning: View {
  let text: String
  var body: some View {
    Label {
      Text(text)
    } icon: {
      Image(systemName: "exclamationmark.triangle.fill").foregroundColor(.orange)
    }
  }
}
/// On the Mac, one card for rows that belong together. Elsewhere each row has its own.
struct RowCard: ViewModifier {
  @Environment(\.colorSchemeContrast) private var contrast
  func body(content: Content) -> some View {
    #if os(macOS)
      let shape = RoundedRectangle(cornerRadius: 12, style: .continuous)
      content.background(.primary.opacity(0.035), in: shape).clipShape(shape)
        .overlay { shape.strokeBorder(.primary.opacity(contrast == .increased ? 0.55 : 0.06)).allowsHitTesting(false) }
    #else
      content
    #endif
  }
}

#if os(macOS)
  struct LibraryTile: View {
    @Environment(\.interfaceScale) private var scale
    let symbol: String
    let tint: Color
    var size: CGFloat = 26
    /// The GPUI app builds this file for macOS 12.
    private var fill: AnyShapeStyle {
      if #available(macOS 13, *) { return AnyShapeStyle(tint.gradient) }
      return AnyShapeStyle(tint)
    }
    var body: some View {
      let side = size * scale.text
      Image(systemName: symbol).font(.system(size: side * 0.48, weight: .medium)).foregroundStyle(.white)
        .frame(width: side, height: side)
        .background(fill, in: RoundedRectangle(cornerRadius: side * 0.25, style: .continuous))
        .accessibilityHidden(true)
    }
  }
  /// The top of a sheet, like the ones of the editors.
  struct LibraryHeader: View {
    let title: String
    var info = ""
    let symbol: String
    var body: some View {
      HStack(spacing: 12) {
        LibraryTile(symbol: symbol, tint: .gray, size: 36)
        VStack(alignment: .leading, spacing: 1) {
          Text(title).interfaceFont(.title3, .semibold).accessibilityAddTraits(.isHeader)
          if !info.isEmpty { Text(info).interfaceFont(.callout).foregroundStyle(.secondary) }
        }
        Spacer(minLength: 0)
      }
    }
  }
  struct LibraryRow: View {
    @Environment(\.interfaceScale) private var scale
    let title: String
    var info = ""
    let symbol: String
    let tint: Color
    var opens = true
    var body: some View {
      HStack(spacing: 12) {
        LibraryTile(symbol: symbol, tint: tint)
        VStack(alignment: .leading, spacing: 1) {
          Text(title)
          if !info.isEmpty { Text(info).interfaceFont(.callout).foregroundStyle(.secondary) }
        }.multilineTextAlignment(.leading)
        Spacer(minLength: 8)
        if opens {
          Image(systemName: "chevron.right").interfaceFont(.callout, .semibold).foregroundStyle(.tertiary)
            .accessibilityHidden(true)
        }
      }.padding(.horizontal, 12).padding(.vertical, 8)
        // Above every row, so the card’s edge hides the first one.
        .overlay(alignment: .top) { Divider().padding(.leading, 24 + 26 * scale.text).offset(y: -1) }
    }
  }
  struct LibraryRowStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { Face(configuration: configuration) }
    private struct Face: View {
      @Environment(\.isEnabled) private var enabled
      let configuration: Configuration
      @State private var hovered = false
      var body: some View {
        configuration.label.contentShape(Rectangle())
          .background(.primary.opacity(configuration.isPressed ? 0.09 : hovered && enabled ? 0.045 : 0))
          .opacity(enabled ? 1 : 0.5).onHover { hovered = $0 }
      }
    }
  }
#endif
