import SwiftUI

/// One symbol and accent per kind of activity, so a room looks the same on every Apple device.
public enum ActivityLook: String, CaseIterable, Sendable {
    case music, game, movie, appleTV, streaming, tv

    /// Match whole ideas in the Hub's icon and name. Order settles names such as "Apple Music".
    public init(icon: String, name: String) {
        let value = (icon + " " + name).lowercased()
        func has(_ words: String...) -> Bool { words.contains(where: value.contains) }
        if has("music", "listen", "radio", "spotify", "vinyl") { self = .music }
        else if has("game", "xbox", "playstation", "nintendo") { self = .game }
        else if has("movie", "cinema", "blu-ray", "bluray", "film", "disc") { self = .movie }
        else if has("apple") { self = .appleTV }
        else if has("stream", "roku", "netflix", "chromecast", "shield", "fire tv") { self = .streaming }
        else { self = .tv }
    }

    public var symbol: String {
        switch self {
        case .music: "music.note"
        case .game: "gamecontroller.fill"
        case .movie: "film.fill"
        case .appleTV: "appletv.fill"
        case .streaming: "play.rectangle.fill"
        case .tv: "tv.fill"
        }
    }

    /// Light enough for black text on a filled control.
    public var color: Color {
        switch self {
        case .music: Color(red: 1, green: 0.50, blue: 0.64)
        case .game: Color(red: 0.38, green: 0.92, blue: 0.70)
        case .movie: Color(red: 0.76, green: 0.60, blue: 1)
        case .appleTV: Color(red: 0.84, green: 0.89, blue: 0.96)
        case .streaming: Color(red: 1, green: 0.66, blue: 0.42)
        case .tv: Color(red: 0.28, green: 0.79, blue: 1)
        }
    }
}

extension Activity {
    public var look: ActivityLook { ActivityLook(icon: icon, name: name) }
}

extension Device {
    public var symbol: String {
        let value = (type + " " + name).lowercased()
        func has(_ words: String...) -> Bool { words.contains(where: value.contains) }
        if has("audio", "receiver", "soundbar", "amplifier", "speaker") { return "hifispeaker.fill" }
        if has("projector") { return "videoprojector.fill" }
        if has("game", "xbox", "playstation") { return "gamecontroller.fill" }
        if has("light", "lamp") { return "lightbulb.fill" }
        if has("apple tv") { return "appletv.fill" }
        if has("disc", "blu-ray", "bluray", "dvd") { return "opticaldisc.fill" }
        if has("media", "stream", "roku", "cable", "set-top", "settop") { return "play.rectangle.fill" }
        if has("tv", "television", "display") { return "tv.fill" }
        return "av.remote.fill"
    }
}

extension DeviceCommand {
    /// The Hub's label, or its command name with spaces, such as "Input HDMI 1".
    /// Display only. Commands are always sent under their original name.
    public var title: String {
        if let label, !label.isEmpty { return label }
        return Self.spaced(name)
    }

    static func spaced(_ raw: String) -> String {
        let text = Array(raw.replacingOccurrences(of: "_", with: " "))
        var result = ""
        var run = 0 // Letters since the last break. A lone letter stays attached, as in "F1".
        for (index, character) in text.enumerated() {
            if index > 0, run > 1 {
                let previous = text[index - 1]
                let next = index + 1 < text.count ? text[index + 1] : nil
                let word = character.isUppercase && previous.isLowercase
                let acronym = character.isUppercase && previous.isUppercase && next?.isLowercase == true
                if word || acronym || (character.isNumber && previous.isLetter) {
                    result.append(" ")
                    run = 0
                }
            }
            result.append(character)
            run = character.isLetter ? run + 1 : 0
        }
        return result
    }
}
