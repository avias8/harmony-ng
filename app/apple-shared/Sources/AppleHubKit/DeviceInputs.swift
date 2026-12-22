import Foundation

/// Where a Hub keeps the names of a device's inputs. Each kind of firmware refuses the other's.
public enum InputShape: Sendable {
    /// In the device's `inputs`, each with an optional command. `inputSwitching` holds no names.
    case listed
    /// Up to 4.1.9: inside `inputSwitching`, whose mode `direct` lists commands.
    case inside
}

extension HubStatus {
    /// Released 4.1.9 and later builds share a version, so only the capability tells them apart.
    public var inputShape: InputShape? { InputShape(capabilities) }
}
extension InputShape {
    init?(_ capabilities: Set<String>) {
        if capabilities.contains("input_switching_list") {
            self = .listed
        } else if capabilities.contains("input_switching") {
            self = .inside
        } else { return nil }
    }
}

/// An input that the device lists, in menu order. Without a command the source menu reaches it.
public struct DeviceInput: Hashable, Sendable {
    public var name: String
    public var command: String?
    public init(_ name: String, command: String? = nil) {
        self.name = name
        self.command = command
    }
    init?(_ raw: Any) {
        guard let row = raw as? Object, let name = row["name"] as? String,
              row.keys.allSatisfy({ ["name", "command"].contains($0) }) else { return nil }
        self.name = name
        switch row["command"] {
        case nil, is NSNull: command = nil
        case let text as String: command = text.isEmpty ? nil : text
        default: return nil
        }
    }
    var object: Object {
        var row: Object = ["name": name]
        row["command"] = command
        return row
    }
}

/// How the Hub changes an input: the device's `inputSwitching`.
public struct InputMenu: Hashable, Sendable {
    public enum Mode: String, Sendable, CaseIterable {
        case direct, current, fixed, cycle
        /// The Hub has to remember which input the device shows.
        public var tracks: Bool { self == .current || self == .cycle }
        public var opensMenu: Bool { self == .current || self == .fixed }
    }
    public static let delays = 100...5000
    public static let standardMenuDelay = 600
    public static let standardStepDelay = 250

    public private(set) var mode: Mode
    /// Only in the older shape.
    public var names: [String]?
    public var open, next, previous, confirm: String?
    /// Milliseconds. Nil uses the Hub's standard delay.
    public var menuDelay, stepDelay: Int?

    public init(_ mode: Mode, names: [String]? = nil) {
        self.mode = mode
        self.names = names
    }

    /// Nil unless the firmware of either shape would accept this exact row.
    init?(_ row: Object) {
        guard let mode = (row["mode"] as? String).flatMap(Mode.init) else { return nil }
        self.init(mode)
        for (key, value) in row {
            switch key {
            case "mode": break
            case "inputs":
                guard let list = value as? [String] else { return nil }
                names = list
            case "menuDelayMs", "stepDelayMs":
                guard let number = value as? NSNumber, CFGetTypeID(number) != CFBooleanGetTypeID(),
                      let ms = value as? Int else { return nil }
                if key == "menuDelayMs" { menuDelay = ms } else { stepDelay = ms }
            default:
                guard let command = value as? String else { return nil }
                switch key {
                case "open": open = command
                case "next": next = command
                case "previous": previous = command
                case "confirm": confirm = command
                default: return nil
                }
            }
        }
        if problem(for: names == nil ? .listed : .inside) != nil { return nil }
    }

    var object: Object {
        var row: Object = ["mode": mode.rawValue]
        row["inputs"] = names
        row["open"] = open
        row["next"] = next
        row["previous"] = previous
        row["confirm"] = confirm
        row["menuDelayMs"] = menuDelay
        row["stepDelayMs"] = stepDelay
        return row
    }

    /// Another mode without the commands it can't have. The Hub refuses those.
    public func changed(to mode: Mode) -> Self {
        var copy = self
        copy.mode = mode
        if mode == .direct { copy.next = nil }
        if !mode.opensMenu {
            copy.open = nil
            copy.confirm = nil
        }
        if mode != .current { copy.previous = nil }
        return copy
    }

    /// Why a Hub that uses this shape would refuse these settings.
    public func problem(for shape: InputShape) -> String? {
        switch shape {
        case .listed:
            guard names == nil, mode != .direct else { return InputBlock.otherShape(shape).message }
        case .inside:
            guard let names else { return InputBlock.otherShape(shape).message }
            if names.contains("") { return "Enter a name for each input." }
            if let bad = names.first(where: { !plainInputText($0) }) {
                return "“\(bad)” can’t be an input name. " + plainRule
            }
            if Set(names).count < names.count { return "Give each input a different name." }
            if names.count > DeviceSettings.maximumInputs { return tooManyInputs }
            if names.count < (mode == .direct ? 1 : 2) {
                return mode == .direct ? "Add at least one input command." : "Add at least two inputs."
            }
        }
        if mode != .direct, next == nil {
            return mode == .cycle ? "Choose the button that changes the input." : "Choose the button that moves through the menu."
        }
        if mode.opensMenu, open == nil { return "Choose the button that opens the source menu." }
        guard mode != .direct || next == nil, mode.opensMenu || (open == nil && confirm == nil),
              mode == .current || previous == nil else {
            return "These buttons don’t fit this way of changing the input."
        }
        if let bad = buttons.first(where: { !plainInputText($0) }) {
            return "“\(bad)” can’t be used to change the input. " + plainRule
        }
        guard [menuDelay, stepDelay].allSatisfy({ $0.map(Self.delays.contains) ?? true }) else {
            return "Enter input delays from 100 to 5000 ms."
        }
        return nil
    }
    var buttons: [String] { [open, next, previous, confirm].compactMap { $0 } }
}

private let plainRule = "Use 1 to 63 bytes without < or >, and no space at either end."
private let tooManyInputs = "A device can have up to 32 inputs."

/// The firmware's `input_text`: names inside `inputSwitching`, button names and device IDs.
private func plainInputText(_ text: String) -> Bool {
    listedInputName(text, controls: 0..<0) && !text.contains { $0 == "<" || $0 == ">" }
}
/// The firmware's rule for a listed name. It allows < and >, and refuses C1 controls as well.
private func listedInputName(_ text: String, controls: Range<UInt32> = 0x80..<0xa0) -> Bool {
    (1...63).contains(text.utf8.count) && text.utf8.first != 32 && text.utf8.last != 32
        && text.unicodeScalars.allSatisfy { $0.value >= 32 && $0.value != 127 && !controls.contains($0.value) }
}
/// The Hub ignores the case of ASCII letters only.
func foldedInputName(_ text: String) -> [UInt8] {
    text.utf8.map { (65...90).contains($0) ? $0 + 32 : $0 }
}
private func sameCommand(_ a: String, _ b: String) -> Bool {
    func key(_ s: String) -> [UInt8] { foldedInputName(s).filter { $0 >= 32 && ![60, 62, 127].contains($0) } }
    return !key(a).isEmpty && key(a) == key(b)
}

/// Why input settings can only be looked at.
public enum InputBlock: Hashable, Sendable {
    case unsupported, homeAssistant, unreadable
    /// The stored settings don't match what this Hub's firmware uses.
    case otherShape(InputShape)
    public var message: String {
        switch self {
        case .unsupported:
            "This Hub’s firmware doesn’t support input switching yet. Update Harmony-NG on the Hub, then come back here."
        case .homeAssistant:
            "Home Assistant sets the inputs of this device. Change them there."
        case .unreadable:
            "This device has input settings that this app doesn’t recognise. They’re left as they are, so they can’t be edited here."
        case .otherShape(.listed):
            "These inputs are saved in the form that older firmware used. This Hub’s firmware doesn’t read it, so they can’t be edited here. Nothing was changed."
        case .otherShape(.inside):
            "These inputs are saved in a newer form than this Hub says it supports, so they can’t be edited here. Update Harmony-NG on the Hub, then try again."
        }
    }
}

/// Stored fields this app can't read exactly. Kept to notice changes, never to write them.
struct UnreadInputs: Hashable, Sendable {
    let encoded: Data
    let names: [String]
    init?(_ value: Any?, names: [String] = []) {
        guard let value, let data = try? JSONSerialization.data(withJSONObject: [value], options: .sortedKeys)
        else { return nil }
        encoded = data
        self.names = names
    }
}

struct StoredInputs {
    var list = [DeviceInput]()
    var menu: InputMenu?
    var unread: UnreadInputs?
    init(_ json: Object) {
        let rows = json["inputs"].flatMap { $0 is NSNull ? nil : $0 }
        let profile = json["inputSwitching"].flatMap { $0 is NSNull ? nil : $0 }
        let entries = rows as? [Any] ?? []
        list = entries.compactMap(DeviceInput.init)
        menu = (profile as? Object).flatMap(InputMenu.init)
        if (rows != nil && rows as? [Any] == nil) || list.count != entries.count
            || (profile != nil && menu == nil) {
            let named = entries.compactMap { ($0 as? Object)?["name"] as? String }
            let inside = ((profile as? Object)?["inputs"] as? [Any] ?? []).compactMap { $0 as? String }
            unread = UnreadInputs([rows ?? NSNull(), profile ?? NSNull()], names: named.isEmpty ? inside : named)
        }
    }
}

extension DeviceSettings {
    public static let maximumInputs = 32

    func inputsMatch(_ other: Self) -> Bool {
        inputs == other.inputs && inputSwitching == other.inputSwitching && unreadInputs == other.unreadInputs
    }
    /// Why the Hub would refuse these input settings. The same rules as its `device-save`.
    public func inputProblem(for shape: InputShape, commands: [String]) -> String? {
        if let problem = inputSwitching?.problem(for: shape) { return problem }
        guard shape == .listed else { return nil }
        if inputs.count > Self.maximumInputs { return tooManyInputs }
        var seen = Set<[UInt8]>()
        for input in inputs {
            guard !input.name.isEmpty else { return "Enter a name for each input." }
            guard listedInputName(input.name) else {
                return "“\(input.name)” can’t be an input name. Use 1 to 63 bytes, and no space at either end."
            }
            guard seen.insert(foldedInputName(input.name)).inserted else {
                return "Two inputs are called “\(input.name)”. Give each a different name."
            }
            guard let command = input.command else {
                if inputSwitching == nil { return "Choose a command for “\(input.name)”, or set up the source menu." }
                continue
            }
            guard commands.contains(where: { sameCommand($0, command) }) else {
                return "“\(command)” isn’t one of this device’s commands. Choose another for “\(input.name)”."
            }
        }
        return nil
    }
    /// Commands the Hub stores but won't send for an input: power, ambiguous or missing ones.
    public func inputCommandProblems(commands: [String]) -> [String] {
        let direct = inputSwitching?.mode == .direct ? inputSwitching?.names ?? [] : []
        // The older shape doesn't use the device's own list to switch.
        let listed = inputSwitching?.names == nil ? inputs.compactMap(\.command) : []
        var seen = Set<String>()
        return ((inputSwitching?.buttons ?? []) + direct + listed)
            .filter { !$0.isEmpty && seen.insert($0).inserted }
            .compactMap { Self.inputCommandProblem($0, commands: commands) }
    }
    public static func inputCommandProblem(_ command: String, commands: [String]) -> String? {
        let key = foldedInputName(command)
        if ["powertoggle", "power", "poweron", "poweroff"].contains(where: { Array($0.utf8) == key }) {
            return "“\(command)” is a power command. The Hub won’t send it to change the input."
        }
        switch commands.count(where: { foldedInputName($0) == key }) {
        case 0: return "“\(command)” isn’t one of this device’s commands. Choose another."
        case 1: return plainInputText(command) ? nil : "“\(command)” can’t be used to change the input. " + plainRule
        default: return "This device has more than one “\(command)” command. Rename or remove the extra one first."
        }
    }
}

extension Device {
    /// Nil when the input settings can be edited on a Hub that uses `shape`.
    public func inputBlock(on shape: InputShape?) -> InputBlock? {
        if type == "HomeAssistant" { return .homeAssistant }
        guard let shape else { return .unsupported }
        if settings.unreadInputs != nil { return .unreadable }
        guard let menu = settings.inputSwitching else { return nil }
        return (menu.names != nil) == (shape == .inside) ? nil : .otherShape(shape)
    }
    /// The inputs an activity can ask for on this Hub.
    public func inputNames(on shape: InputShape?) -> [String] {
        guard inputBlock(on: shape) == nil else { return [] }
        return shape == .inside ? settings.inputSwitching?.names ?? [] : settings.inputs.map(\.name)
    }
    /// Everything stored, to show when it can't be edited.
    public var storedInputs: [DeviceInput] {
        if let names = settings.inputSwitching?.names {
            return names.map { DeviceInput($0, command: settings.inputSwitching?.mode == .direct ? $0 : nil) }
        }
        return settings.unreadInputs?.names.map { DeviceInput($0) } ?? settings.inputs
    }
}

extension ActivitySettings {
    public static let maximumTargets = 8

    /// False when the Hub stores input choices that this app can't read. A save then keeps them.
    public var canEditTargets: Bool { unreadTargets == nil }
    var includedTargets: [String: String] { inputTargets.filter { deviceIDs.contains($0.key) } }

    /// Targets that differ from the stored ones, or nil when a save can leave them out.
    /// The Hub itself removes the target of a device that leaves the activity.
    func changedTargets(from prior: Self?) -> [String: String]? {
        let before = (prior?.inputTargets ?? [:]).filter { deviceIDs.contains($0.key) }
        return includedTargets == before ? nil : includedTargets.filter { before[$0.key] != $0.value }
    }
    public func targetProblem() -> String? {
        let targets = includedTargets
        if targets.count > Self.maximumTargets { return "An activity can set the input of up to eight devices." }
        guard targets.allSatisfy({ plainInputText($0.key) && $0.key.utf8.count < 32 && listedInputName($0.value) })
        else { return "The input of a device can’t be used in an activity. Choose another input." }
        return nil
    }
}

struct StoredTargets {
    var targets = [String: String]()
    var unread: UnreadInputs?
    init(_ raw: Any?) {
        guard let raw, !(raw is NSNull) else { return }
        guard let map = raw as? [String: String], map.count <= ActivitySettings.maximumTargets,
              map.allSatisfy({ plainInputText($0.key) && $0.key.utf8.count < 32 && listedInputName($0.value) }) else {
            unread = UnreadInputs(raw)
            return
        }
        targets = map
    }
}

extension HubClient {
    func inputShape() async throws -> InputShape? {
        let list = try await request("status")["capabilities"] as? [Any] ?? []
        return InputShape(Set(list.compactMap { $0 as? String }))
    }
    /// Another app can change a device's inputs while an activity is being edited.
    func checkTargets(_ targets: [String: String]) async throws {
        guard let shape = try await inputShape() else { throw HubError.rejected(InputBlock.unsupported.message) }
        guard !targets.isEmpty else { return }
        let devices = try await devices()
        for (id, name) in targets
        where devices.first(where: { $0.id == id })?.inputNames(on: shape).contains(name) != true {
            throw HubError.rejected("The inputs of a device changed on the Hub. Discard your draft and refresh before choosing an input.")
        }
    }

    /// The input the Hub thinks a device shows, or nil when it doesn't know. Sends no button.
    public func inputPosition(deviceID: String) async throws -> String? {
        try await position(["deviceId": deviceID])
    }
    /// Correct what the Hub thinks a device shows. Nil forgets it. Sends no button.
    public func setInputPosition(deviceID: String, input: String?) async throws -> String? {
        let result = try await position(["deviceId": deviceID, "input": input ?? ""])
        guard result == input else { throw HubError.invalidResponse }
        return result
    }
    private func position(_ body: Object) async throws -> String? {
        do {
            guard let name = try await request("input-position", body)["input"] as? String else { throw HubError.invalidResponse }
            return name.isEmpty ? nil : name
        } catch HubError.http(409) {
            throw HubError.rejected("Wait for the activity to finish, then try again.")
        } catch HubError.http(400) {
            throw HubError.rejected("The Hub doesn’t have this input. Refresh and try again.")
        }
    }
}
