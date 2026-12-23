#if os(macOS)
import Foundation

/// The only requests plugin setup and plugin settings can make.
public enum PluginSetupRoute: String, Sendable {
    case plugins, inventory, pair, create, update
}

extension HubClient {
    /// Reads take no body. Before each write the signed-in account and the Hub's identity are
    /// checked again. A write is sent once: a lost reply is the caller's to report.
    public func pluginSetup(_ route: PluginSetupRoute, unit: String, body: Data? = nil) async throws -> Data {
        guard let session = sessionToken(), !session.isEmpty else { throw HubError.unauthorized }
        try Task.checkCancellation()
        let path: String
        var fields: Object?
        switch (route, body) {
        case (.plugins, nil), (.inventory, nil):
            path = route.rawValue
        case (.pair, let body?), (.create, let body?), (.update, let body?):
            guard let sent = try JSONSerialization.jsonObject(with: body) as? Object,
                  Self.allowed(route, sent) else { throw HubError.invalidAddress }
            fields = sent
            path = route == .pair ? "plugins/pair" : route == .create ? "ir/new-device" : "device-save"
            try await confirmAdmin(unit: unit, session: session)
        default: throw HubError.invalidAddress
        }
        return try JSONSerialization.data(withJSONObject: await request(path, fields))
    }

    private static func allowed(_ route: PluginSetupRoute, _ body: Object) -> Bool {
        let keys = Set(body.keys)
        func text(_ key: String) -> String { body[key] as? String ?? "" }
        switch route {
        case .pair:
            return keys.isSubset(of: ["id", "action", "host", "pin"]) && safeID(text("id"))
                && ["start", "pin", "status"].contains(text("action"))
        case .create:
            return keys == ["name", "manufacturer", "model", "type", "plugin", "config", "commands"]
                && safeID(text("plugin")) && text("type") == "plugin:" + text("plugin") && !text("name").isEmpty
        case .update:
            // Only single settings. A whole settings object could drop or overwrite others.
            let settings = keys.subtracting(["deviceId", "plugin", "expectedPairHost"])
            return !text("deviceId").isEmpty && safeID(text("plugin")) && !settings.isEmpty
                && settings.isDisjoint(with: ["id", "name", "type", "config", "plugins", "commands", "inputs", "transports"])
                && settings.allSatisfy { body[$0] is String || body[$0] is NSNumber }
        case .plugins, .inventory: return false
        }
    }

    private static func safeID(_ id: String) -> Bool {
        (1...63).contains(id.utf8.count) && id.utf8.allSatisfy {
            (48...57).contains($0) || (65...90).contains($0) || (97...122).contains($0) || $0 == 45 || $0 == 95
        }
    }

    private func confirmAdmin(unit: String, session: String) async throws {
        let status = try await request("status")
        guard sessionToken() == session else { throw CancellationError() }
        guard !unit.isEmpty, unit.lowercased() != "unknown", status["hub_id"] as? String == unit,
              status["auth_enabled"] as? Bool == true else {
            throw HubError.rejected("Hub changed. Select the Hub again before continuing.")
        }
        guard status["role"] as? String == "admin" else { throw HubError.http(403) }
        try Task.checkCancellation()
    }
}
#endif
