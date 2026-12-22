import SwiftUI
import AppleHubKit

/// Shared look of the app. Sizes are for a 1920 × 1080 canvas seen from about three metres,
/// so nothing a person needs to read is set below 24 points.
enum Look {
    static let gutter: CGFloat = 32
    static let card: CGFloat = 32
    static let row: CGFloat = 22

    /// Every colour has a day and a night value. The Apple TV's appearance setting picks.
    static func adapt(_ light: Color, _ dark: Color) -> Color {
        let light = UIColor(light), dark = UIColor(dark)
        return Color(uiColor: UIColor { $0.userInterfaceStyle == .dark ? dark : light })
    }

    /// Text and symbols.
    static let ink = adapt(Color(red: 0.08, green: 0.09, blue: 0.12), .white)
    static let quiet = adapt(Color(red: 0.08, green: 0.09, blue: 0.12).opacity(0.70), .white.opacity(0.70))
    static let faint = adapt(Color(red: 0.08, green: 0.09, blue: 0.12).opacity(0.60), .white.opacity(0.55))
    /// Focus: the strongest contrast on the page, white at night and near black by day.
    static let plate = ink
    static let onPlate = adapt(.white, .black)

    /// A pane of glass. By day it has to be whiter than the bright room behind it.
    static func glass(_ strength: Double) -> Color {
        adapt(.white.opacity(min(0.34 + strength * 2, 0.86)), .white.opacity(strength))
    }
    /// Quiets the picture where there are words on it.
    static func scrim(_ strength: Double) -> Color {
        adapt(Color(red: 0.97, green: 0.965, blue: 0.96).opacity(strength * 0.86), .black.opacity(strength))
    }
    /// The same by day only.
    static func veil(_ strength: Double) -> Color { adapt(Color(red: 0.97, green: 0.965, blue: 0.96).opacity(strength), .clear) }
    static func shadow(_ strength: Double) -> Color { adapt(.black.opacity(strength * 0.42), .black.opacity(strength)) }
    /// Behind words. Dark words need none.
    static func halo(_ strength: Double) -> Color { adapt(.clear, .black.opacity(strength)) }

    static let surface = glass(0.09)
    /// Something is on.
    static let live = adapt(Color(red: 0.05, green: 0.58, blue: 0.34), Color(red: 0.20, green: 0.84, blue: 0.56))
    static let base = adapt(Color(red: 0.925, green: 0.92, blue: 0.915), Color(red: 0.027, green: 0.035, blue: 0.055))
    static let settle = Animation.spring(response: 0.38, dampingFraction: 0.84)
    static let lift = Animation.spring(response: 0.26, dampingFraction: 0.78)
}

func deviceIcon(_ name: String) -> String {
    let text = name.lowercased()
    if ["audio","receiver","sound","speaker"].contains(where: text.contains) { return "hifispeaker.2.fill" }
    if text.contains("apple") { return "appletv.fill" }
    if text.contains("projector") { return "videoprojector.fill" }
    if ["game","console","xbox","playstation"].contains(where: text.contains) { return "gamecontroller.fill" }
    if text.contains("light") { return "lightbulb.fill" }
    if text.contains("tv") || text.contains("television") { return "tv.fill" }
    if ["blu-ray","bluray","dvd"].contains(where: text.contains) { return "opticaldisc.fill" }
    if text.contains("bluetooth") { return "dot.radiowaves.left.and.right" }
    return "cpu"
}

struct Panel: ViewModifier {
    var tint: Color?
    var radius = Look.card
    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        content
            .background(Look.glass(0.09), in: shape)
            .background((tint ?? .clear).opacity(0.10), in: shape)
            .glassEdge(radius, strength: 0.7)
    }
}

extension View {
    /// The shadow belongs to the plate alone. On the whole label it would also fall from the text.
    func plate(_ color: Color, radius: CGFloat, lifted: Bool) -> some View {
        background {
            RoundedRectangle(cornerRadius: radius, style: .continuous).fill(color)
                .shadow(color: Look.shadow(lifted ? 0.45 : 0), radius: 20, y: 11)
        }
    }

    /// The system draws a text field as a dark tint, which on a bright room is too dim to read.
    /// The field it draws for focus is white too, so by day a ring says where the person is.
    func paper(focused: Bool) -> some View {
        background(Look.adapt(.white, .clear), in: Capsule())
            .overlay(Capsule().inset(by: -7).strokeBorder(Look.adapt(Color(red: 0.08, green: 0.09, blue: 0.12), .clear), lineWidth: 5)
                .opacity(focused ? 1 : 0).animation(Look.lift, value: focused))
    }

    func panel(tint: Color? = nil, radius: CGFloat = Look.card) -> some View {
        modifier(Panel(tint: tint, radius: radius))
    }
}

/// A list row or a tab. Focus is a solid white plate, so it can be found at a glance.
struct SetupButton: ButtonStyle {
    var selected = false
    var compact = false
    var tint = sky
    /// Can't be changed here, but has to stay readable because it explains why.
    var locked = false
    @Environment(\.isFocused) private var focused
    @Environment(\.isEnabled) private var enabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: compact ? 29 : 31, weight: selected || compact ? .semibold : .medium))
            .padding(.horizontal, compact ? 30 : 26).frame(height: compact ? 64 : 84)
            .foregroundStyle(focused ? Look.onPlate : selected ? (compact ? Look.ink : tint) : compact ? Look.quiet : Look.ink)
            .plate(focused ? Look.plate : selected ? (compact ? Look.ink.opacity(0.18) : tint.opacity(0.18)) : compact ? .clear : Look.surface,
                   radius: compact ? 32 : Look.row, lifted: focused)
            .opacity(enabled ? 1 : locked ? 0.82 : 0.5)
            .scaleEffect(configuration.isPressed ? 0.97 : focused ? (compact ? 1.05 : 1.025) : 1)
            .animation(Look.lift, value: focused)
            .animation(Look.lift, value: configuration.isPressed)
    }
}

/// Stand-alone actions. `prominent` is for the one thing a page is for.
struct ActionButton: ButtonStyle {
    var prominent = false
    var tint = sky
    var wide = false
    /// For the few actions of a full-screen page.
    var large = false
    @Environment(\.isFocused) private var focused
    @Environment(\.isEnabled) private var enabled
    func makeBody(configuration: Configuration) -> some View {
        let height: CGFloat = large ? 78 : 66
        configuration.label
            .font(.system(size: large ? 31 : 29, weight: .semibold)).lineLimit(1)
            .padding(.horizontal, large ? 38 : 32).frame(minWidth: height, maxWidth: wide ? .infinity : nil).frame(height: height)
            .foregroundStyle(focused ? Look.onPlate : Look.ink)
            .plate(focused ? Look.plate : Look.glass(prominent ? 0.26 : 0.15), radius: height / 2, lifted: focused)
            .glassEdge(height / 2, strength: focused ? 0 : prominent ? 1 : 0.6)
            .opacity(enabled ? 1 : 0.55)
            .scaleEffect(configuration.isPressed ? 0.96 : focused ? (wide ? 1.03 : 1.06) : 1)
            .animation(Look.lift, value: focused)
            .animation(Look.lift, value: configuration.isPressed)
    }
}

/// A line of text that turns into a row under the thumb.
struct QuietButton: ButtonStyle {
    @Environment(\.isFocused) private var focused
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 31, weight: .medium))
            .padding(.horizontal, 22).frame(height: 64)
            .foregroundStyle(focused ? Look.onPlate : Look.quiet)
            .plate(focused ? Look.plate : .clear, radius: 20, lifted: focused)
            .scaleEffect(configuration.isPressed ? 0.97 : focused ? 1.04 : 1)
            .animation(Look.lift, value: focused)
    }
}

/// A large pane of glass that opens something.
struct PaneButton: ButtonStyle {
    @Environment(\.isFocused) private var focused
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(focused ? Look.onPlate : Look.ink)
            .plate(focused ? Look.plate : Look.glass(0.11), radius: 42, lifted: focused)
            .glassEdge(42, strength: focused ? 0 : 0.9)
            .scaleEffect(configuration.isPressed ? 0.99 : focused ? 1.045 : 1)
            .animation(Look.lift, value: focused)
            .animation(Look.lift, value: configuration.isPressed)
    }
}

/// One key of the on-screen remote.
struct KeyButton: ButtonStyle {
    var size = CGSize(width: 100, height: 100)
    var bare = false
    @Environment(\.isFocused) private var focused
    @Environment(\.isEnabled) private var enabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 38, weight: .semibold))
            .frame(width: size.width, height: size.height)
            .foregroundStyle(focused ? Look.onPlate : Look.ink.opacity(enabled ? 0.94 : 0.24))
            .plate(focused ? Look.plate : bare ? .clear : Look.glass(enabled ? 0.13 : 0.02),
                   radius: min(size.width, size.height) / 2, lifted: focused)
            .scaleEffect(configuration.isPressed ? 0.90 : focused ? 1.12 : 1)
            .animation(Look.lift, value: focused)
            .animation(.easeOut(duration: 0.10), value: configuration.isPressed)
    }
}

/// Symbol on a soft coloured plate, used by rows, tiles and page titles.
struct Glyph: View {
    let symbol: String
    var tint = sky
    var size: CGFloat = 60
    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.46, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(LinearGradient(colors: [tint.opacity(0.95), tint.opacity(0.62)], startPoint: .top, endPoint: .bottom),
                        in: RoundedRectangle(cornerRadius: size * 0.28, style: .continuous))
            .accessibilityHidden(true)
    }
}

/// The same calm layout for "nothing here", "can't reach it" and "still loading".
struct Notice<Actions: View>: View {
    let symbol: String
    let title: String
    let detail: String
    var tint = Look.quiet
    var working = false
    @ViewBuilder var actions: () -> Actions

    var body: some View {
        VStack(spacing: 18) {
            if working { ProgressView().scaleEffect(1.3).frame(height: 76) }
            else { Image(systemName: symbol).font(.system(size: 62, weight: .medium)).foregroundStyle(tint).frame(height: 76) }
            Text(title).font(.system(size: 42, weight: .bold))
            Text(detail).font(.system(size: 28)).foregroundStyle(Look.quiet)
                .multilineTextAlignment(.center).frame(maxWidth: 860)
            HStack(spacing: 24) { actions() }.padding(.top, 14)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

extension Notice where Actions == EmptyView {
    init(symbol: String, title: String, detail: String, tint: Color = Look.quiet, working: Bool = false) {
        self.init(symbol: symbol, title: title, detail: detail, tint: tint, working: working) { EmptyView() }
    }
}

/// Command names come from the Hub as single words such as `InputHDMI1`.
func spoken(_ command: String) -> String {
    var out = ""
    let all = Array(command.replacingOccurrences(of: "_", with: " "))
    for (i, c) in all.enumerated() {
        if i > 0, c != " ", all[i - 1] != " " {
            let before = all[i - 1]
            let starts = c.isUppercase && (before.isLowercase || before.isNumber
                || (before.isUppercase && i + 1 < all.count && all[i + 1].isLowercase))
            let number = c.isNumber && before.isLetter
            if starts || number { out.append(" ") }
        }
        out.append(c)
    }
    return out.trimmingCharacters(in: .whitespaces)
}

/// Small choices in a row: scopes, filters, press stages.
struct ChipButton: ButtonStyle {
    var selected = false
    var tint = sky
    @Environment(\.isFocused) private var focused
    @Environment(\.isEnabled) private var enabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 25, weight: .semibold)).lineLimit(1)
            .padding(.horizontal, 20).frame(minWidth: 54).frame(height: 52)
            .foregroundStyle(focused ? Look.onPlate : Look.ink.opacity(selected ? 1 : 0.76))
            .plate(focused ? Look.plate : selected ? tint.opacity(0.50) : Look.glass(0.09), radius: 26, lifted: focused)
            .opacity(enabled ? 1 : 0.36)
            .scaleEffect(configuration.isPressed ? 0.96 : focused ? 1.06 : 1)
            .animation(Look.lift, value: focused)
    }
}

/// Focus is drawn by the label itself.
struct BareButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.scaleEffect(configuration.isPressed ? 0.85 : 1)
            .animation(.easeOut(duration: 0.1), value: configuration.isPressed)
    }
}
