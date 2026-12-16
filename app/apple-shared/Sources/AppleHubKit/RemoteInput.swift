import Foundation

/// A remote input plugin's buttons, as the Hub reports its installed manifest.
public struct RemoteInput: Sendable, Equatable {
    /// Button centres, from the top left of a width by height photo.
    public struct Layout: Sendable, Equatable {
        public let width, height: Int
        public let spots: [String: [Int]]
    }

    public let buttons: [String]
    /// The SHA-256 of the photo the layout was measured on.
    public let image: String?
    /// nil for plugins that have none, or one that misses a button or leaves the photo.
    public let layout: Layout?

    init?(_ response: Object, id: String) {
        guard let row = (response["plugins"] as? [Object])?.first(where: { $0["id"] as? String == id }),
              let definition = (row["manifest"] as? Object)?["remote_definition"] as? Object,
              let names = (definition["buttons"] as? [String: String])?.values, !names.isEmpty
        else { return nil }
        buttons = Set(names).sorted()
        let mapper = definition["mapper"] as? Object
        image = mapper?["image"] as? String
        if let raw = mapper?["layout"] as? Object, let w = raw["width"] as? Int, let h = raw["height"] as? Int,
           w > 0, h > 0, let spots = raw["hotspots"] as? [String: [Int]], Set(spots.keys) == Set(names),
           spots.values.allSatisfy({ $0.count == 2 && (0..<w).contains($0[0]) && (0..<h).contains($0[1]) }) {
            layout = Layout(width: w, height: h, spots: spots)
        } else { layout = nil }
    }
}

extension HubClient {
    /// nil when the Hub has no such plugin.
    public func remoteInput(_ id: String) async throws -> RemoteInput? {
        RemoteInput(try await request("plugins"), id: id)
    }
}
