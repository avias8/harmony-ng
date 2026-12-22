import AppleHubKit
import DeviceLibrary
import SwiftUI

/// Symbols and colours for activities. These follow the shared Apple appearance rules, so an
/// activity looks alike on every device. Use the shared file here once it is on this branch.
struct ActivityLook: Equatable {
  let symbol: String
  let tint: Color
  init(_ name: String) {
    let text = name.lowercased()
    func has(_ words: String...) -> Bool { words.contains(where: text.contains) }
    if has("music", "listen", "radio", "spotify", "vinyl") {
      (symbol, tint) = ("music.note", .pink)
    } else if has("game", "xbox", "playstation", "nintendo") {
      (symbol, tint) = ("gamecontroller.fill", .green)
    } else if has("movie", "cinema", "blu-ray", "film", "disc") {
      (symbol, tint) = ("film.fill", .purple)
    } else if has("apple") {
      (symbol, tint) = ("appletv.fill", .gray)
    } else if has("stream", "roku", "netflix", "chromecast", "shield", "fire tv") {
      (symbol, tint) = ("play.rectangle.fill", .orange)
    } else {
      (symbol, tint) = ("tv.fill", .blue)
    }
  }
}
func activityIcon(_ name: String) -> String { ActivityLook(name).symbol }

func deviceIcon(_ device: Device) -> String {
  let text = "\(device.name) \(device.type)".lowercased()
  func has(_ words: String...) -> Bool { words.contains(where: text.contains) }
  if has("audio", "receiver", "sound", "speaker", "amplifier") { return "hifispeaker.fill" }
  if has("projector") { return "videoprojector.fill" }
  if has("game", "console", "xbox", "playstation", "nintendo") { return "gamecontroller.fill" }
  if has("light", "lamp") { return "lightbulb.fill" }
  if has("apple tv") { return "appletv.fill" }
  if has("disc", "blu-ray", "dvd") { return "opticaldisc.fill" }
  if has("media", "stream", "cable") { return "play.rectangle.fill" }
  if has("tv", "television") { return "tv.fill" }
  return "av.remote.fill"
}

/// Hub command names in words: "InputHDMI1" reads "Input HDMI 1". For display only.
func words(_ name: String) -> String {
  guard !name.contains(where: { $0 == " " || $0 == "_" }) else {
    return name.replacingOccurrences(of: "_", with: " ")
  }
  let letters = Array(name)
  var out = ""
  for (i, c) in letters.enumerated() {
    if i > 0 {
      let before = letters[i - 1]
      let next = i + 1 < letters.count ? letters[i + 1] : nil
      let word = c.isUppercase && (before.isLowercase || (before.isUppercase && next?.isLowercase == true))
      let number = c.isNumber && before.isLetter
      if word || number { out.append(" ") }
    }
    out.append(c)
  }
  return out.hasPrefix("Direction ") ? String(out.dropFirst(10)) : out
}
extension DeviceCommand {
  var displayName: String { label.flatMap { $0.isEmpty ? nil : $0 } ?? words(name) }
}

/// A coloured tile with a symbol, like the ones in System Settings.
struct Tile: View {
  @Environment(\.interfaceScale) private var scale
  let symbol: String
  let tint: Color
  var size: CGFloat = 26
  var body: some View {
    Image(systemName: symbol).font(.system(size: size * 0.48 * scale.text, weight: .medium))
      .foregroundStyle(.white).frame(width: size * scale.text, height: size * scale.text)
      .background(tint.gradient, in: RoundedRectangle(cornerRadius: size * 0.25 * scale.text, style: .continuous))
      .accessibilityHidden(true)
  }
}

/// The outline of a surface. Increase Contrast makes it plain to see.
private struct Edge<S: InsettableShape>: ViewModifier {
  @Environment(\.colorSchemeContrast) private var contrast
  let shape: S
  let rest: Double
  func body(content: Content) -> some View {
    content.overlay {
      shape.strokeBorder(.primary.opacity(contrast == .increased ? 0.55 : rest)).allowsHitTesting(false)
    }
  }
}
extension View {
  func edge(_ shape: some InsettableShape, _ rest: Double = 0) -> some View {
    modifier(Edge(shape: shape, rest: rest))
  }
}

/// Marks what a page shows in its own sheet, so menus and shortcuts leave that page alone.
private struct Occupies: ViewModifier {
  let session: Session
  @State private var id = UUID()
  func body(content: Content) -> some View {
    content.onAppear { session.pageSheets.insert(id) }.onDisappear { session.pageSheets.remove(id) }
  }
}
extension View {
  func occupies(_ session: Session) -> some View { modifier(Occupies(session: session)) }
}

/// One surface for grouped content, the same in every screen.
struct Card: ViewModifier {
  @Environment(\.colorScheme) private var scheme
  var radius: CGFloat = 12
  var lifted = false
  func body(content: Content) -> some View {
    let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
    let fill =
      scheme == .dark ? Color.white.opacity(lifted ? 0.085 : 0.05) : Color.black.opacity(lifted ? 0.06 : 0.032)
    content.background(fill, in: shape)
      .edge(shape, 0.06)
  }
}
extension View {
  func card(_ radius: CGFloat = 12, lifted: Bool = false) -> some View {
    modifier(Card(radius: radius, lifted: lifted))
  }
}

/// Rows on one card, with hairlines between them.
struct RowGroup<Item, Row: View>: View {
  @Environment(\.interfaceScale) private var scale
  let items: [Item]
  @ViewBuilder let row: (Item) -> Row
  init(_ items: [Item], @ViewBuilder row: @escaping (Item) -> Row) {
    self.items = items
    self.row = row
  }
  var body: some View {
    VStack(spacing: 0) {
      ForEach(Array(items.enumerated()), id: \.offset) { index, item in
        if index > 0 { Divider().padding(.leading, 50 * scale.text) }
        row(item)
      }
    }.card()
  }
}

/// A row that opens something. It answers the pointer.
struct RowStyle: ButtonStyle {
  func makeBody(configuration: Configuration) -> some View { Face(configuration: configuration) }
  private struct Face: View {
    let configuration: Configuration
    @State private var hovered = false
    var body: some View {
      configuration.label.contentShape(Rectangle())
        .background(
          .primary.opacity(configuration.isPressed ? 0.09 : hovered ? 0.045 : 0),
          in: RoundedRectangle(cornerRadius: 10)
        ).contentShape(.focusEffect, RoundedRectangle(cornerRadius: 10))
        .onHover { hovered = $0 }
    }
  }
}

/// A card that is a button.
struct CardStyle: ButtonStyle {
  var radius: CGFloat = 12
  func makeBody(configuration: Configuration) -> some View { Face(configuration: configuration, radius: radius) }
  private struct Face: View {
    @Environment(\.isEnabled) private var enabled
    let configuration: Configuration
    let radius: CGFloat
    @State private var hovered = false
    var body: some View {
      let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
      configuration.label.contentShape(shape).card(radius, lifted: hovered && enabled)
        .overlay { if configuration.isPressed { shape.fill(.primary.opacity(0.07)) } }
        .contentShape(.focusEffect, shape).opacity(enabled ? 1 : 0.5).onHover { hovered = $0 }
        .animation(.easeOut(duration: 0.12), value: hovered)
    }
  }
}
