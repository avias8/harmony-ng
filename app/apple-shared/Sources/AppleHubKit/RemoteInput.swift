import Foundation

/// A remote input plugin's buttons, as the Hub reports its installed manifest.
public struct RemoteInput: Sendable, Equatable {
    /// Button centres, from the top left of a width by height photo.
    public struct Layout: Sendable, Equatable {
        public let width, height: Int
        public let spots: [String: [Int]]
    }

    public let buttons: [String]
    /// Human-friendly display labels supplied by `remote_definition.mapper.labels`.
    public let labels: [String: String]
    /// Ordered Harmony command candidates per button from `remote_definition.default_bindings`.
    public let defaultBindings: [String: [String]]
    /// The SHA-256 of the photo the layout was measured on.
    public let image: String?
    /// nil for plugins that have none, or one that misses a button or leaves the photo.
    public let layout: Layout?

    init?(_ response: Object, id: String) {
        guard let row = (response["plugins"] as? [Object])?.first(where: { $0["id"] as? String == id }),
              let definition = (row["manifest"] as? Object)?["remote_definition"] as? Object,
              let names = (definition["buttons"] as? [String: String])?.values, !names.isEmpty
        else { return nil }
        let validButtons = Set(names)
        buttons = validButtons.sorted()
        let mapper = definition["mapper"] as? Object
        image = mapper?["image"] as? String
        if let rawLabels = mapper?["labels"] as? [String: String] {
            labels = rawLabels.filter { validButtons.contains($0.key) && !$0.value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        } else {
            labels = [:]
        }
        var parsedDefaults: [String: [String]] = [:]
        if let rawDefaults = definition["default_bindings"] as? [String: [String]] {
            for (btn, candidates) in rawDefaults where validButtons.contains(btn) {
                let cleaned = candidates
                    .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                    .filter { !$0.isEmpty && $0.count <= 48 }
                if !cleaned.isEmpty && cleaned.count <= 8 {
                    parsedDefaults[btn] = cleaned
                }
            }
        }
        defaultBindings = parsedDefaults
        if let raw = mapper?["layout"] as? Object, let w = raw["width"] as? Int, let h = raw["height"] as? Int,
           w > 0, h > 0, let spots = raw["hotspots"] as? [String: [Int]], Set(spots.keys) == validButtons,
           spots.values.allSatisfy({ $0.count == 2 && (0..<w).contains($0[0]) && (0..<h).contains($0[1]) }) {
            layout = Layout(width: w, height: h, spots: spots)
        } else { layout = nil }
    }

    public func displayName(for button: String) -> String {
        if let label = labels[button], !label.isEmpty { return label }
        return button
            .replacingOccurrences(of: "_", with: " ")
            .replacingOccurrences(of: "-", with: " ")
            .capitalized
    }

    /// Returns the first matching command on `device` for `button`'s declared default candidates.
    public func defaultCommand(for button: String, on device: Device) -> Command? {
        guard let candidates = defaultBindings[button] else { return nil }
        for candidate in candidates {
            if let match = device.catalog.first(where: { $0.name.caseInsensitiveCompare(candidate) == .orderedSame }) {
                var cmd = Command(deviceID: device.id, name: match.name)
                cmd.commandID = match.id
                cmd.transport = match.transport
                cmd.plugin = match.plugin
                return cmd
            }
        }
        return nil
    }
}

extension HubClient {
    /// nil when the Hub has no such plugin.
    public func remoteInput(_ id: String) async throws -> RemoteInput? {
        RemoteInput(try await request("plugins"), id: id)
    }
}
