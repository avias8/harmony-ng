import SwiftUI
import AppleHubKit

/// The pictures an activity can have. They are drawn for the app (app/tvos/Scenes) and show a
/// place, not a product: no logos and no real films.
enum Place: String, CaseIterable {
    case cinema, living, evening, game, speaker, record, lamp, desk, morning

    /// What fits a kind of activity, the best first.
    private static func fitting(_ kind: Kind) -> [Place] {
        switch kind {
        case .stream: [.living, .evening]
        case .movie: [.cinema, .evening]
        case .game: [.game, .desk]
        case .computer: [.desk]
        case .music: [.speaker, .record]
        case .vinyl: [.record, .speaker]
        case .night: [.lamp]
        case .morning: [.morning]
        case .tv: [.evening, .living]
        }
    }

    private enum Kind { case stream, movie, game, computer, music, vinyl, night, morning, tv }

    /// The words the iPhone app and the Hub's own pages use, in the order they try them.
    /// `=` asks for a whole word: "ps" is in "PS5" and not in "apps".
    private static let words: [(Kind, [String])] = [
        (.music, ["soundbar", "sound bar"]), (.vinyl, ["hifi", "hi-fi", "vinyl", "turntable", "record player"]),
        (.music, ["music", "audio", "radio", "spotify"]), (.movie, ["netflix"]), (.stream, ["apple", "roku"]),
        (.night, ["fireplace"]), (.stream, ["firetv", "amazon", "=fire", "shield"]), (.game, ["xbox"]),
        (.tv, ["smarttv", "smart tv"]), (.movie, ["projector", "beamer"]), (.tv, ["satellite", "freesat", "=sat", "=dvb"]),
        (.tv, ["watchtv", "television", "=tv"]), (.movie, ["movie", "cinema", "film", "stream", "plex", "dvd", "blu", "=disc"]),
        (.game, ["game", "console", "playstation", "=ps", "nintendo"]), (.computer, ["computer", "laptop", "=pc"]),
        (.music, ["sonos", "receiver", "heos", "denon", "=avr", "=amp"]),
        (.night, ["light", "lamp", "bulb", "power", "=off", "night", "sleep", "bedtime", "moon", "=fan"]),
        (.morning, ["sunrise", "morning", "=wake"]),
    ]

    private static func kind(_ text: String) -> Kind? {
        let text = text.lowercased()
        if text.range(of: "^switch(?![a-z])", options: .regularExpression) != nil { return .game }
        return words.first { _, list in
            list.contains { word in
                guard word.hasPrefix("=") else { return text.contains(word) }
                return text.range(of: "(?<![a-z])\(word.dropFirst())(?![a-z])", options: .regularExpression) != nil
            }
        }?.0
    }

    /// What decides the picture of an activity.
    struct Subject {
        let id, name, icon: String
        /// Picked by a person on this Apple TV.
        var chosen: Place?
    }

    /// One picture for each activity. A second one of a kind gets another that fits, if one is free.
    static func all(for activities: [Subject]) -> [String: Place] {
        let wanted = activities.map { $0.chosen.map { [$0] } ?? fitting(kind($0.name) ?? kind($0.icon) ?? .tv) }
        var used = Set(wanted.map { $0[0] })
        var seen = Set(activities.compactMap(\.chosen))
        var out: [String: Place] = [:]
        for (item, places) in zip(activities, wanted) {
            if item.chosen != nil {
                out[item.id] = places[0]
            } else if seen.insert(places[0]).inserted {
                out[item.id] = places[0]
            } else {
                let free = places.first { !used.contains($0) }
                if let free { used.insert(free) }
                out[item.id] = free ?? places[0]
            }
        }
        return out
    }

    var title: String {
        switch self {
        case .cinema: "Cinema"
        case .living: "Living room"
        case .evening: "Evening"
        case .game: "Games"
        case .speaker: "Speaker"
        case .record: "Record player"
        case .lamp: "Night lamp"
        case .desk: "Desk"
        case .morning: "Morning"
        }
    }

    /// The colour of its light, for small parts that need one.
    var glow: Color {
        switch self {
        case .cinema: Color(red: 0.88, green: 0.54, blue: 0.24)
        case .living: Color(red: 0.48, green: 0.38, blue: 0.94)
        case .evening: Color(red: 0.31, green: 0.60, blue: 0.55)
        case .game: Color(red: 0.79, green: 0.23, blue: 0.60)
        case .speaker: Color(red: 0.88, green: 0.31, blue: 0.42)
        case .record: Color(red: 0.88, green: 0.38, blue: 0.17)
        case .lamp: Color(red: 0.85, green: 0.58, blue: 0.35)
        case .desk: Color(red: 0.25, green: 0.49, blue: 0.94)
        case .morning: Color(red: 0.91, green: 0.66, blue: 0.48)
        }
    }
}

/// Which place the app is in. Every page is lit by it.
@MainActor @Observable final class Room {
    private(set) var place = Place.living
    /// Stays underneath while the new place fades in, so the change never passes through black.
    private(set) var before = Place.living
    /// While one place gives way to another. The old one is only needed then.
    private(set) var changing = false
    @ObservationIgnored private var pictures: [String: UIImage] = [:]

    /// Unpacks the picture first. Doing that while it fades in would make the fade stutter.
    func show(_ next: Place, _ scheme: ColorScheme) async {
        guard next != place else { return }
        let key = key(next, scheme)
        if pictures[key] == nil {
            let look = UITraitCollection(userInterfaceStyle: scheme == .dark ? .dark : .light)
            pictures[key] = await UIImage(named: next.rawValue, in: nil, compatibleWith: look)?.byPreparingForDisplay()
        }
        guard !Task.isCancelled, next != place else { return }
        before = place
        place = next
        changing = true
        Task {
            try? await Task.sleep(for: .milliseconds(650))
            if place == next { changing = false }
        }
    }

    private func key(_ place: Place, _ scheme: ColorScheme) -> String { place.rawValue + (scheme == .dark ? "-night" : "-day") }

    func picture(_ place: Place, _ scheme: ColorScheme) -> Image {
        pictures[key(place, scheme)].map { Image(uiImage: $0) } ?? Image(decorative: place.rawValue)
    }
}

/// The place behind a page: sharp on the home screen, out of focus where there is something to read.
struct Backdrop: View {
    var sharp = false
    /// Sheets and settings pages have more text, so they are darker.
    var dim = 0.0
    @Environment(Room.self) private var room
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        ZStack {
            Look.base
            // Drawn out of focus beforehand, so that nothing is blurred while the page moves.
            // The one underneath changes at once. If it faded too, the place before it would show again.
            Image(decorative: room.before.rawValue + "-soft").resizable().scaledToFill()
                .transaction(value: room.before) { $0.animation = nil }
            Image(decorative: room.place.rawValue + "-soft").resizable().scaledToFill()
                .id(room.place).transition(.opacity)
            if sharp {
                ZStack {
                    if room.changing {
                        room.picture(room.before, scheme).resizable().scaledToFill()
                            .transaction(value: room.before) { $0.animation = nil }
                            .transition(.identity)
                    }
                    room.picture(room.place, scheme).resizable().scaledToFill()
                        .id(room.place)
                        .transition(still ? .opacity : .asymmetric(insertion: .opacity.combined(with: .scale(scale: 1.045)), removal: .opacity))
                    // Darker where the words and the cards are.
                    LinearGradient(stops: [.init(color: Look.scrim(0.70), location: 0), .init(color: Look.scrim(0.32), location: 0.36),
                                           .init(color: Look.scrim(0), location: 0.62)], startPoint: .leading, endPoint: .trailing)
                    LinearGradient(stops: [.init(color: Look.scrim(0.34), location: 0), .init(color: Look.scrim(0), location: 0.2),
                                           .init(color: Look.scrim(0), location: 0.46), .init(color: Look.scrim(0.58), location: 0.74),
                                           .init(color: Look.scrim(0.90), location: 1)], startPoint: .top, endPoint: .bottom)
                }
                .transition(.opacity)
                // A layer that is leaving goes to the back unless it says where it is, and the soft picture would cover it.
                .zIndex(1)
            }
            Look.scrim(dim).zIndex(2)
        }
        .animation(.easeInOut(duration: 0.5), value: room.place)
        .animation(.easeInOut(duration: 0.45), value: sharp)
        .frame(maxWidth: .infinity, maxHeight: .infinity).clipped()
        .ignoresSafeArea()
        .accessibilityHidden(true)
    }
}

/// Light on the edge of a pane of glass, brightest at the top left.
struct GlassEdge: ViewModifier {
    var radius: CGFloat
    var strength = 1.0
    @Environment(\.colorScheme) private var scheme
    func body(content: Content) -> some View {
        let strength = scheme == .dark ? strength : strength * 1.7
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        content.overlay(
            shape
                .strokeBorder(LinearGradient(stops: [.init(color: .white.opacity(0.52 * strength), location: 0),
                                                     .init(color: .white.opacity(0.12 * strength), location: 0.42),
                                                     .init(color: .white.opacity(0.08 * strength), location: 0.72),
                                                     .init(color: .white.opacity(0.30 * strength), location: 1)],
                                             startPoint: .topLeading, endPoint: .bottomTrailing), lineWidth: 1.5))
        // White on a bright room needs a line around it.
        .overlay(shape.inset(by: -1).strokeBorder(.black.opacity(scheme == .dark ? 0 : 0.07 * min(strength, 1)), lineWidth: 1))
    }
}

extension View {
    func glassEdge(_ radius: CGFloat, strength: Double = 1) -> some View { modifier(GlassEdge(radius: radius, strength: strength)) }
}

/// A place as a small picture beside a name.
struct SceneTile: View {
    let place: Place
    var size: CGFloat = 56
    var body: some View {
        // The subject of every picture stands right of the middle.
        Image(decorative: place.rawValue + "-card").resizable().scaledToFill()
            .frame(width: size * 1.7, height: size)
            .frame(width: size, height: size, alignment: .trailing)
            .clipShape(RoundedRectangle(cornerRadius: size * 0.28, style: .continuous))
    }
}
