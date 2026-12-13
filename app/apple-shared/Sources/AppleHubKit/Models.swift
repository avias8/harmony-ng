import Foundation

typealias Object = [String: Any]
func identifier(_ value: Any?) -> String? {
    value as? String ?? (value as? Int).map(String.init)
}

public struct HubStatus: Sendable {
    public let name: String
    public let isAdmin: Bool
}
public struct ActivityState: Sendable, Equatable {
    public let id: String
    public let state: Int
    public var transitioning: Bool { state == 1 || state == 3 }
}
public struct Activity: Identifiable, Sendable, Hashable {
    public let id, name, icon: String
    public let deviceIDs: [String]
    public let settings: ActivitySettings?
    init?(_ json: Object) {
        guard let key = identifier(json["id"]) else { return nil }
        id = key
        name = json["name"] as? String ?? key
        icon = json["icon"] as? String ?? ""
        deviceIDs = (json["deviceIds"] as? [Any] ?? []).compactMap(identifier)
        settings = ActivitySettings(json)
    }
}
/// A command name alone can be ambiguous on a combined device.
public struct DeviceCommand: Sendable, Hashable {
    public let name: String
    public let id, transport, plugin: String?

    init?(_ raw: Any) {
        let command = raw as? Object
        guard let name = command?["name"] as? String ?? raw as? String, !name.isEmpty else { return nil }
        self.name = name
        id = identifier(command?["id"])
        transport = command?["transport"] as? String
        plugin = command?["plugin"] as? String
    }
}

public struct Device: Identifiable, Sendable, Hashable {
    public let id, name, type: String
    public let catalog: [DeviceCommand]
    public let manufacturer, model: String
    public let commands: [String]
    public let settings: DeviceSettings
    init?(_ json: Object) {
        guard let key = identifier(json["id"]) else { return nil }
        id = key
        name = json["name"] as? String ?? key
        settings = DeviceSettings(json)
        type = json["type"] as? String ?? ""
        manufacturer = json["manufacturer"] as? String ?? ""
        model = json["model"] as? String ?? ""
        catalog = (json["commands"] as? [Any] ?? []).compactMap(DeviceCommand.init)
        commands = catalog.map(\.name)
    }
}
public struct Remote: Identifiable, Sendable {
    public let id: Int
    public let name, model: String
    public let hasScreen: Bool
    public let battery: Int?
    init?(_ json: Object) {
        guard let slot = json["slot"] as? Int, json["active"] as? Bool == true || !(json["remote_id"] as? String ?? "").isEmpty else { return nil }
        id = slot
        model = json["model"] as? String ?? "Harmony"
        name = json["name"] as? String ?? model
        hasScreen = json["has_screen"] as? Bool == true
        battery = (json["battery"] as? Object)?["percent"] as? Int
    }
}
public struct BluetoothStatus: Sendable {
    public let paired, pairing, connected, enabled: Bool
    public let hasHandset, handsetConnected: Bool
    init(_ json: Object) {
        func realAddress(_ value: Any?) -> Bool {
            (value as? String ?? "").contains { $0.isHexDigit && $0 != "0" }
        }
        let remote = json["remote"] as? Object
        hasHandset = realAddress(json["target"]) || realAddress(remote?["addr"])
        handsetConnected = remote?["connected"] as? Bool == true
        let bd = json["bd_remote"] as? Object
        paired = realAddress(bd?["addr"])
        pairing = bd?["pairing"] as? Bool == true
        connected = bd?["connected"] as? Bool == true
        enabled = json["running"] as? Bool != false && json["enabled"] as? Bool != false
    }
}
