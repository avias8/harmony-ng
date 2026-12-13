import Foundation

public struct Command: Sendable, Equatable {
    public let deviceID, name: String
    var commandID, transport, plugin: String?
    public init(deviceID: String, name: String) {
        self.deviceID = deviceID
        self.name = name
    }
}

public struct RemoteMapping: Sendable {
    private enum Binding: Sendable {
        case send(Command), unavailable
    }
    private var pages: [String: [String: Binding]] = [:]
    private var devicePages: [String: [String: Binding]] = [:]
    public init() {}
    init(_ json: Object) {
        pages = Self.parse(json["activities"] as? Object ?? json)
        devicePages = Self.parse(json["devices"] as? Object ?? [:])
    }
    private static func parse(_ entries: Object) -> [String: [String: Binding]] {
        var pages: [String: [String: Binding]] = [:]
        for (page, entry) in entries {
            guard let keys = entry as? Object else { continue }
            pages[page] = keys.mapValues { value in
                guard let item = value as? Object, (item["action"] as? String ?? "device_cmd") == "device_cmd",
                      let id = identifier(item["deviceId"]), let command = item["command"] as? String,
                      !command.isEmpty else { return .unavailable }
                var result = Command(deviceID: id, name: command)
                result.commandID = identifier(item["commandId"])
                result.transport = item["transport"] as? String
                result.plugin = item["plugin"] as? String
                return .send(result)
            }
        }
        return pages
    }

    public func deviceCommand(for key: String, device: Device) -> Command? {
        if let binding = devicePages[device.id]?[key] {
            if case .send(let command) = binding { return command }
            return nil
        }
        return command(for: key, activityID: nil, devices: [device])
    }

    /// Respect an explicit blank binding. Only guess keys absent from the map.
    public func command(for key: String, activityID: String?, devices: [Device]) -> Command? {
        if let activityID {
            for page in [activityID, "-1", "default"] {
                if let binding = pages[page]?[key] {
                    switch binding {
                    case .send(let value): return value
                    case .unavailable: return nil
                    }
                }
            }
        }
        let aliases = ["VolumeMute":["mute","mutetoggle"], "Select":["ok","enter","confirm"], "Back":["return","goBack","previous"],
                       "VolumeUp":["volup","volplus"], "VolumeDown":["voldown","volminus"],
                       "ChannelUp":["chup"], "ChannelDown":["chdown"], "FastForward":["ff","forward"],
                       "PlayPause":["playpausetoggle","pauseplay"], "Mute":["volumemute","mutetoggle"]]
        func normalize(_ name: String) -> String { name.lowercased().filter { $0.isLetter || $0.isNumber } }
        var names = [key] + (aliases[key] ?? [])
        if key.hasPrefix("Direction") {
            let direction = String(key.dropFirst(9))
            names += [direction, "Cursor"+direction, "Arrow"+direction, "Nav"+direction]
        }
        let volume = key.hasPrefix("Volume") || key == "Mute"
        func rank(_ device: Device) -> Int {
            let type = (device.type + " " + device.name).lowercased()
            if ["audio","receiver","soundbar","amplifier"].contains(where: type.contains) { return volume ? 0 : 2 }
            if type.contains("television") || device.type.lowercased() == "tv" { return 1 }
            return volume ? 2 : 0
        }
        for device in devices.sorted(by: { rank($0) < rank($1) }) {
            for name in names {
                if let match = device.commands.first(where: { normalize($0) == normalize(name) }) {
                    return Command(deviceID: device.id, name: match)
                }
            }
        }
        return nil
    }
}
