import Foundation

/// Preserve complete steps, including plugin fields, hold durations and switch markers.
public struct SequenceStep: Hashable, Sendable {
    public let type, deviceID, command: String
    public let delay: Int?
    public let hold: Int
    public let commandID, transport, plugin: String?
    public var canHold: Bool { type == "Command" && !command.hasPrefix("BT:") && !command.hasPrefix("HID:") }
    private let encoded: Data

    init(_ json: Object) throws {
        type = json["type"] as? String ?? "Command"
        deviceID = identifier(json["deviceId"]) ?? ""
        command = json["command"] as? String ?? ""
        delay = identifier(json["delay"]).flatMap(Int.init)
        hold = identifier(json["hold"]).flatMap(Int.init) ?? 0
        commandID = identifier(json["commandId"])
        transport = json["transport"] as? String
        plugin = json["plugin"] as? String
        encoded = try JSONSerialization.data(withJSONObject: json, options: .sortedKeys)
    }
    public init(deviceID: String, command: String) throws {
        try self.init(["type": "Command", "deviceId": deviceID, "command": command])
    }
    public init(deviceID: String, command: DeviceCommand) throws {
        var row: Object = ["type": "Command", "deviceId": deviceID, "command": command.name]
        row["commandId"] = command.id
        row["transport"] = command.transport
        row["plugin"] = command.plugin
        try self.init(row)
    }

    public func timed(delay: Int, hold: Int) throws -> Self {
        guard type != "Switched", (0...120000).contains(delay), (0...10000).contains(hold),
              type != "Delay" || delay > 0, canHold || hold == 0,
              var row = try object() as? Object else { throw HubError.rejected("Invalid step timing.") }
        row["delay"] = delay == 0 ? nil : delay
        row["hold"] = hold == 0 ? nil : hold
        return try Self(row)
    }

    public init(delay: Int) throws {
        guard (1...120000).contains(delay) else { throw HubError.rejected("Invalid delay.") }
        try self.init(["type": "Delay", "delay": delay])
    }
    func object() throws -> Any { try JSONSerialization.jsonObject(with: encoded) }
}

private let stale = HubError.rejected("The configuration changed on the Hub. Discard your draft and refresh before editing again.")

private func checkName(_ name: String) throws {
    guard !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
          name.utf8.count <= 255, name.rangeOfCharacter(from: .controlCharacters) == nil else {
        throw HubError.rejected("Enter a shorter, non-empty name.")
    }
}

public struct ActivitySettings: Hashable, Sendable {
    public var name: String
    public var order: Int
    public var deviceIDs: [String]
    public var start, stop: [SequenceStep]
    /// The input each device switches to, by device ID.
    public var inputTargets: [String: String]
    let unreadTargets: UnreadInputs?

    public init(order: Int) {
        self.order = order
        name = ""
        deviceIDs = []
        start = []
        stop = []
        inputTargets = [:]
        unreadTargets = nil
    }

    init?(_ json: Object) {
        guard let title = json["name"] as? String, let ids = json["deviceIds"] as? [Any],
              let on = json["startSequence"] as? [Object], let off = json["stopSequence"] as? [Object],
              let first = try? on.map(SequenceStep.init), let last = try? off.map(SequenceStep.init) else { return nil }
        name = title
        order = json["order"] as? Int ?? 1
        deviceIDs = ids.compactMap(identifier)
        guard deviceIDs.count == ids.count else { return nil }
        start = first
        stop = last
        let stored = StoredTargets(json["inputTargets"])
        inputTargets = stored.targets
        unreadTargets = stored.unread
    }

    public func requiresDevice(_ id: String) -> Bool {
        start.contains { $0.deviceID == id } || stop.contains { $0.deviceID == id }
    }

    // Unlike device-save, activity-save replaces both sequences and the membership list.
    func body(original: Activity?, latest: [Object]) throws -> Object {
        try checkName(name)
        var result: Object = [:]
        if let original {
            let matches = latest.filter { identifier($0["id"]) == original.id }
            guard !original.id.isEmpty, original.id != "-1", matches.count == 1, let row = matches.first,
                  let prior = original.settings, ActivitySettings(row) == prior else { throw stale }
            guard !prior.deviceIDs.contains(where: { !deviceIDs.contains($0) && requiresDevice($0) }) else {
                throw HubError.rejected("Remove the device’s sequence steps first.")
            }
            result = row
            if order != prior.order { result["order"] = order }
        } else {
            guard !deviceIDs.isEmpty else { throw HubError.rejected("Include at least one device.") }
            result["order"] = order
        }
        if order != original?.settings?.order && !(1...99).contains(order) {
            throw HubError.rejected("Choose a display order from 1 to 99.")
        }
        result["name"] = name
        result["deviceIds"] = deviceIDs
        result["startSequence"] = try start.map { try $0.object() }
        result["stopSequence"] = try stop.map { try $0.object() }
        // Left out, the Hub keeps the targets of the devices that stay.
        result["inputTargets"] = nil
        if changedTargets(from: original?.settings) != nil {
            guard canEditTargets else { throw HubError.rejected(InputBlock.unreadable.message) }
            if let problem = targetProblem() { throw HubError.rejected(problem) }
            result["inputTargets"] = includedTargets
        }
        return result
    }
}

public struct DeviceSettings: Hashable, Sendable {
    public var name: String
    public var alwaysOn, hiddenOnRemote, hiddenOnWeb: Bool
    public var emitterMask: Int?
    public var warmup, betweenDevices, betweenKeys, repeatDelay: Int
    /// The device's own list, in menu order.
    public var inputs: [DeviceInput]
    public var inputSwitching: InputMenu?
    let unreadInputs: UnreadInputs?

    init(_ json: Object) {
        name = json["name"] as? String ?? identifier(json["id"]) ?? ""
        alwaysOn = json["isPowerAlwaysOn"] as? Bool ?? false
        hiddenOnRemote = json["hideOnRemote"] as? Bool ?? false
        hiddenOnWeb = json["hideInDevicesTab"] as? Bool ?? false
        if let mask = json["controlPort"] as? Int, (0...0x7f).contains(mask) { emitterMask = mask }
        warmup = json["powerOnDelay"] as? Int ?? 1500
        betweenDevices = json["interDeviceDelay"] as? Int ?? 500
        betweenKeys = json["interKeyDelay"] as? Int ?? 100
        repeatDelay = json["holdInterKeyDelay"] as? Int ?? 200
        let stored = StoredInputs(json)
        inputs = stored.list
        inputSwitching = stored.menu
        unreadInputs = stored.unread
    }

    func patch(original: Device, latest: [Device], shape: InputShape? = nil) throws -> Object {
        let matches = latest.filter { $0.id == original.id }
        guard !original.id.isEmpty, matches.count == 1, let current = matches.first,
              current.type == original.type else { throw stale }
        var result: Object = ["deviceId": original.id]
        func add<T: Equatable>(_ key: String, _ path: KeyPath<Self, T>) throws {
            let old = original.settings[keyPath: path]
            guard self[keyPath: path] != old else { return }
            guard current.settings[keyPath: path] == old else { throw stale }
            result[key] = self[keyPath: path]
        }
        if emitterMask != original.settings.emitterMask {
            guard let mask = emitterMask, (0...0x7f).contains(mask), original.settings.emitterMask != nil,
                  current.settings.emitterMask == original.settings.emitterMask else { throw stale }
            result["controlPort"] = mask
        }
        try add("name", \.name)
        try add("hideOnRemote", \.hiddenOnRemote)
        try add("hideInDevicesTab", \.hiddenOnWeb)
        try add("isPowerAlwaysOn", \.alwaysOn)
        try add("powerOnDelay", \.warmup)
        try add("interDeviceDelay", \.betweenDevices)
        try add("interKeyDelay", \.betweenKeys)
        try add("holdInterKeyDelay", \.repeatDelay)
        if !inputsMatch(original.settings) {
            if let block = original.inputBlock(on: shape) { throw HubError.rejected(block.message) }
            // The menu walks the list, so the two only change together.
            guard let shape, current.settings.inputsMatch(original.settings) else { throw stale }
            if let problem = inputProblem(for: shape, commands: current.commands) { throw HubError.rejected(problem) }
            if inputs != original.settings.inputs {
                guard shape == .listed else { throw HubError.rejected(InputBlock.otherShape(shape).message) }
                result["inputs"] = inputs.map(\.object)
            }
            if inputSwitching != original.settings.inputSwitching {
                result["inputSwitching"] = inputSwitching.map { $0.object as Any } ?? NSNull()
            }
        }
        if result["name"] != nil { try checkName(name) }
        guard (0...120000).contains(warmup),
              [betweenDevices, betweenKeys, repeatDelay].allSatisfy({ (0...10000).contains($0) }) else {
            throw HubError.rejected("Check the device delays.")
        }
        return result
    }

    public static func emitterLabels(count: Int) -> [(bit: Int, label: String)] {
        let outputs = count >= 7 ? 7 : 3
        return (0..<outputs).map { idx in
            let bit = 1 << idx
            return (bit, idx == 0 ? "Hub" : "Blaster \(idx)")
        }
    }

    public static func emitterSummary(mask: Int, count: Int) -> String {
        let outputs = count >= 7 ? 7 : 3
        let allMask = (1 << outputs) - 1
        let masked = mask & allMask
        if masked == 0 { return "None" }
        if masked == allMask { return outputs >= 7 ? "All 7 outputs" : "All outputs" }
        return emitterLabels(count: outputs)
            .filter { masked & $0.bit != 0 }
            .map(\.label)
            .joined(separator: ", ")
    }
}

extension HubClient {
    public func saveActivity(_ draft: ActivitySettings, original: Activity?) async throws {
        if let targets = draft.changedTargets(from: original?.settings) { try await checkTargets(targets) }
        guard let rows = try await request("activities")["activities"] as? [Object] else { throw HubError.invalidResponse }
        let body = try draft.body(original: original, latest: rows)
        _ = try await request("activity-save", body)
    }

    public func saveDevice(_ draft: DeviceSettings, original: Device) async throws {
        let inputs = !draft.inputsMatch(original.settings)
        let shape = inputs ? try await inputShape() : nil
        let latest = try await devices()
        let body = try draft.patch(original: original, latest: latest, shape: shape)
        guard body.count > 1 else { return }
        do { _ = try await request("device-save", body) } catch HubError.http(400) where inputs {
            throw HubError.rejected("The Hub didn’t accept these input settings. Nothing was changed.")
        }
    }

    /// Updates a single command's hold behavior (`auto`, `repeatable`, or `fire_once`).
    public func saveCommandClass(deviceID: String, command: DeviceCommand, commandClass: String) async throws {
        guard ["auto", "repeatable", "fire_once"].contains(commandClass) else {
            throw HubError.invalidResponse
        }
        var body: Object = [
            "deviceId": deviceID,
            "name": command.name,
            "commandClass": commandClass,
        ]
        if let id = command.id { body["commandId"] = id }
        if let transport = command.transport { body["transport"] = transport }
        if let plugin = command.plugin { body["plugin"] = plugin }
        _ = try await request("command-save", body)
    }
}
