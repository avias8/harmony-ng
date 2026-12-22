import SwiftUI
import AppleHubKit

/// Shared look of the app. Sizes are for a 1920 × 1080 canvas seen from about three metres,
/// so nothing a person needs to read is set below 24 points.
enum Look {
    static let gutter: CGFloat = 32
    static let card: CGFloat = 32
    static let row: CGFloat = 22

    static let surface = Color.white.opacity(0.07)
    static let hairline = Color.white.opacity(0.10)
    static let quiet = Color.white.opacity(0.68)

    static let base = Color(red: 0.027, green: 0.035, blue: 0.055)
    static let settle = Animation.spring(response: 0.38, dampingFraction: 0.84)
    static let lift = Animation.spring(response: 0.26, dampingFraction: 0.78)
}

/// What an activity is about, guessed from its name and icon. It picks the symbol and the
/// colour that the tile, the remote and the room light behind them share.
enum Mood {
    case tv, movie, music, game, radio, sport, disc, apple

    init(_ text: String) {
        let text = text.lowercased()
        func has(_ words: String...) -> Bool { words.contains(where: text.contains) }
        if has("game", "xbox", "playstation", "nintendo") { self = .game }
        else if has("radio") { self = .radio }
        else if has("music", "listen", "spotify", "vinyl") { self = .music }
        else if has("blu-ray", "bluray", "dvd", "disc") { self = .disc }
        else if has("movie", "film", "cinema") { self = .movie }
        else if has("sport", "football", "soccer") { self = .sport }
        else if has("apple") { self = .apple }
        else { self = .tv }
    }

    init(_ activity: Activity) { self.init(activity.name + " " + activity.icon) }

    var symbol: String {
        switch self {
        case .tv: "tv.fill"
        case .movie: "film.fill"
        case .music: "music.note"
        case .game: "gamecontroller.fill"
        case .radio: "radio.fill"
        case .sport: "soccerball"
        case .disc: "opticaldisc.fill"
        case .apple: "appletv.fill"
        }
    }

    var tint: Color {
        switch self {
        case .tv: Color(red: 0.16, green: 0.56, blue: 0.93)
        case .movie: Color(red: 0.52, green: 0.36, blue: 0.94)
        case .music: Color(red: 0.93, green: 0.29, blue: 0.50)
        case .game: Color(red: 0.16, green: 0.68, blue: 0.44)
        case .radio: Color(red: 0.92, green: 0.51, blue: 0.17)
        case .sport: Color(red: 0.10, green: 0.64, blue: 0.66)
        case .disc: Color(red: 0.31, green: 0.42, blue: 0.92)
        case .apple: Color(red: 0.46, green: 0.52, blue: 0.62)
        }
    }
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

/// Room light. It takes the colour of whatever is running and stays dark at the bottom,
/// where the lists are.
struct Backdrop: View {
    var tint: Color = sky
    var strength = 0.30
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        ZStack {
            Look.base
            RadialGradient(colors: [tint.opacity(strength), tint.opacity(strength * 0.32), .clear],
                           center: .init(x: 0.16, y: -0.08), startRadius: 0, endRadius: 1500)
            RadialGradient(colors: [tint.opacity(strength * 0.36), .clear],
                           center: .init(x: 1.02, y: 0.30), startRadius: 0, endRadius: 1050)
        }
        .animation(still ? nil : .easeInOut(duration: 1.1), value: tint)
        .ignoresSafeArea()
    }
}

struct Panel: ViewModifier {
    var tint: Color?
    var radius = Look.card
    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        content
            .background(LinearGradient(colors: [(tint ?? .white).opacity(tint == nil ? 0.075 : 0.26), .white.opacity(0.04)],
                                       startPoint: .topLeading, endPoint: .bottomTrailing), in: shape)
            .overlay(shape.strokeBorder(Look.hairline, lineWidth: 1))
    }
}

extension View {
    func panel(tint: Color? = nil, radius: CGFloat = Look.card) -> some View {
        modifier(Panel(tint: tint, radius: radius))
    }
}

/// A list row or a tab. Focus is a solid white plate, so it can be found at a glance.
struct SetupButton: ButtonStyle {
    var selected = false
    var compact = false
    var tint = sky
    @Environment(\.isFocused) private var focused
    @Environment(\.isEnabled) private var enabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: compact ? 29 : 31, weight: selected || compact ? .semibold : .medium))
            .padding(.horizontal, compact ? 30 : 26).frame(height: compact ? 64 : 84)
            .foregroundStyle(focused ? Color.black : selected ? (compact ? .white : tint) : .white.opacity(compact ? 0.72 : 1))
            .background(focused ? Color.white : selected ? (compact ? Color.white.opacity(0.18) : tint.opacity(0.18))
                            : compact ? .clear : Look.surface,
                        in: RoundedRectangle(cornerRadius: compact ? 32 : Look.row, style: .continuous))
            .compositingGroup() // The plate casts the shadow, not the text on it.
            .shadow(color: .black.opacity(focused ? 0.45 : 0), radius: 22, y: 12)
            .opacity(enabled ? 1 : 0.38)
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
    @Environment(\.isFocused) private var focused
    @Environment(\.isEnabled) private var enabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 29, weight: .semibold)).lineLimit(1)
            .padding(.horizontal, 32).frame(minWidth: 66, maxWidth: wide ? .infinity : nil).frame(height: 66)
            .foregroundStyle(focused ? Color.black : .white)
            .background(focused ? Color.white : prominent ? tint.opacity(0.55) : .white.opacity(0.12), in: Capsule())
            .compositingGroup()
            .shadow(color: .black.opacity(focused ? 0.45 : 0), radius: 20, y: 10)
            .opacity(enabled ? 1 : 0.38)
            .scaleEffect(configuration.isPressed ? 0.96 : focused ? (wide ? 1.03 : 1.06) : 1)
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
            .font(.system(size: 36, weight: .semibold))
            .frame(width: size.width, height: size.height)
            .foregroundStyle(focused ? Color.black : .white.opacity(enabled ? 0.94 : 0.24))
            .background(focused ? Color.white : bare ? .clear : .white.opacity(enabled ? 0.11 : 0.045),
                        in: RoundedRectangle(cornerRadius: min(size.width, size.height) / 2, style: .continuous))
            .compositingGroup()
            .shadow(color: .black.opacity(focused ? 0.5 : 0), radius: 18, y: 10)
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
            .foregroundStyle(focused ? Color.black : .white.opacity(selected ? 1 : 0.76))
            .background(focused ? Color.white : selected ? tint.opacity(0.50) : .white.opacity(0.09), in: Capsule())
            .shadow(color: .black.opacity(focused ? 0.4 : 0), radius: 14, y: 8)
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
