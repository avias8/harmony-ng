import Foundation
import Testing
@testable import AppleHubKit

// The rows match fork PR 61: app/desktop/src/inputs.rs and equipment/switching_tests.rs.
private var commands: [Any] { ["Source", "DirectionDown", "DirectionUp", "Select", "PowerOn", "InputNext",
                               ["name": "InputHDMI1"], ["name": "InputTV"], "Twin", "twin"] }
private var list: [Object] { [["name": "TV"], ["name": "HDMI 1", "command": "InputHDMI1"]] }
private var walk: Object { ["mode": "cycle", "next": "InputNext"] }
private var oldMenu: Object { ["mode": "current", "inputs": ["TV", "HDMI 1"], "open": "Source", "next": "DirectionDown",
                               "previous": "DirectionUp", "confirm": "Select", "menuDelayMs": 600, "stepDelayMs": 250] }

private func television(_ fields: Object = [:]) throws -> Device {
    var row: Object = ["id": "1", "name": "TV", "type": "Television", "commands": commands]
    row.merge(fields) { $1 }
    return try #require(Device(row))
}
private func same(_ a: Object, _ b: Object) -> Bool { a as NSDictionary == b as NSDictionary }

@Test func capabilitiesChooseTheShape() {
    #expect(InputShape(["input_switching", "device_inputs", "input_switching_list"]) == .listed)
    // What released 4.1.9 reports.
    #expect(InputShape(["input_switching", "device_inputs", "device_power"]) == .inside)
    #expect(InputShape(["device_inputs"]) == nil)
    #expect(InputShape([]) == nil)
}

@Test func acceptsExactlyTheProfilesEachFirmwareAccepts() {
    func change(_ base: Object, _ key: String, _ value: Any?) -> Object {
        var row = base
        row[key] = value
        return row
    }
    let fixed: Object = ["mode": "fixed", "inputs": ["TV", "HDMI 1"], "open": "Source", "next": "Down"]
    let cycle: Object = ["mode": "cycle", "inputs": ["TV", "HDMI 1"], "next": "Input", "menuDelayMs": 100]
    let direct: Object = ["mode": "direct", "inputs": ["HDMI1"]]
    let old = [direct, fixed, cycle, oldMenu, change(oldMenu, "inputs", ["tv", "TV", String(repeating: "é", count: 31)])]
    for row in old {
        #expect(InputMenu(row)?.names != nil)
        #expect(InputMenu(row).map { same($0.object, row) } == true)
        guard row["mode"] as? String != "direct" else { continue }
        let new = change(row, "inputs", nil)
        #expect(InputMenu(new)?.names == nil && InputMenu(new).map { same($0.object, new) } == true)
    }
    let bad: [Object] = [
        [:], change(direct, "inputs", [String]()), change(direct, "inputs", nil), change(direct, "next", "Down"),
        change(direct, "mode", "Direct"), change(fixed, "previous", "Up"), change(fixed, "inputs", ["TV"]),
        change(fixed, "inputs", ["TV", "TV"]), change(fixed, "open", ""), change(fixed, "open", nil),
        change(cycle, "open", "Source"), change(cycle, "next", nil), change(oldMenu, "inputs", ["TV", " HDMI"]),
        change(oldMenu, "inputs", ["TV", "a<b"]), change(oldMenu, "inputs", ["TV", String(repeating: "é", count: 32)]),
        change(oldMenu, "inputs", (0..<33).map(String.init)), change(oldMenu, "inputs", list),
        change(oldMenu, "menuDelayMs", 99), change(oldMenu, "stepDelayMs", 5001), change(oldMenu, "stepDelayMs", "250"),
        change(oldMenu, "stepDelayMs", 250.5), change(oldMenu, "stepDelayMs", true), change(oldMenu, "unknown", 1),
    ]
    for row in bad { #expect(InputMenu(row) == nil, "\(row)") }
}

@Test func checksTheDevicesOwnList() throws {
    let names = try television().commands
    func problem(_ inputs: [DeviceInput], menu: InputMenu? = nil) throws -> String? {
        var draft = try television().settings
        draft.inputs = inputs
        draft.inputSwitching = menu
        return draft.inputProblem(for: .listed, commands: names)
    }
    var cycle = InputMenu(.cycle)
    #expect(try problem([DeviceInput("TV")], menu: cycle)?.contains("button") == true)
    cycle.next = "InputNext"
    #expect(try problem([DeviceInput("TV")], menu: cycle) == nil)
    #expect(try problem([DeviceInput("TV")])?.contains("Choose a command") == true)
    #expect(try problem([DeviceInput("Télé <1>", command: "inputhdmi1")]) == nil)
    #expect(try problem([DeviceInput("TV", command: "InputHDMI9")])?.contains("isn’t one") == true)
    #expect(try problem([DeviceInput("tv", command: "InputTV"), DeviceInput("TV", command: "InputTV")])?.contains("different") == true)
    for name in ["", " TV", "TV ", "a\u{7}", "a\u{85}", String(repeating: "é", count: 32)] {
        #expect(try problem([DeviceInput(name, command: "InputTV")]) != nil)
    }
    let full = (0..<32).map { DeviceInput("\($0)", command: "InputTV") }
    #expect(try problem(full) == nil)
    #expect(try problem(full + [DeviceInput("x", command: "InputTV")])?.contains("32") == true)
    // Stored without an error, but never sent.
    var draft = try television().settings
    draft.inputs = [DeviceInput("A", command: "PowerOn"), DeviceInput("B", command: "Twin"), DeviceInput("C", command: "InputTV")]
    #expect(draft.inputCommandProblems(commands: names).count == 2)
}

@Test func savesOnlyTheShapeOfTheHub() throws {
    let new = try television(["inputs": list, "inputSwitching": walk])
    #expect(new.inputBlock(on: .listed) == nil && new.inputNames(on: .listed) == ["TV", "HDMI 1"])
    var draft = new.settings
    draft.inputs[0].name = "Tuner"
    draft.inputs.append(DeviceInput("USB"))
    var body = try draft.patch(original: new, latest: [new], shape: .listed)
    #expect(same(body, ["deviceId": "1", "inputs": [["name": "Tuner"], ["name": "HDMI 1", "command": "InputHDMI1"], ["name": "USB"]]]))
    draft = new.settings
    draft.inputs = [DeviceInput("HDMI 1", command: "InputHDMI1")]
    draft.inputSwitching = nil
    body = try draft.patch(original: new, latest: [new], shape: .listed)
    #expect(same(body, ["deviceId": "1", "inputs": [["name": "HDMI 1", "command": "InputHDMI1"]], "inputSwitching": NSNull()]))

    let old = try television(["inputSwitching": oldMenu])
    #expect(old.inputBlock(on: .inside) == nil && old.inputNames(on: .inside) == ["TV", "HDMI 1"])
    draft = old.settings
    draft.inputSwitching?.names?.append("USB")
    body = try draft.patch(original: old, latest: [old], shape: .inside)
    var wanted = oldMenu
    wanted["inputs"] = ["TV", "HDMI 1", "USB"]
    #expect(same(body, ["deviceId": "1", "inputSwitching": wanted]))
    draft.inputSwitching = InputMenu(.direct, names: ["InputHDMI1", "InputTV"])
    body = try draft.patch(original: old, latest: [old], shape: .inside)
    #expect(same(body, ["deviceId": "1", "inputSwitching": ["mode": "direct", "inputs": ["InputHDMI1", "InputTV"]]]))
}

@Test func neverConvertsOrGuesses() throws {
    let new = try television(["inputs": list, "inputSwitching": walk])
    let old = try television(["inputSwitching": oldMenu])
    let direct = try television(["inputSwitching": ["mode": "direct", "inputs": ["InputTV"]]])
    #expect(new.inputBlock(on: .inside) == .otherShape(.inside) && new.inputNames(on: .inside).isEmpty)
    #expect(old.inputBlock(on: .listed) == .otherShape(.listed) && direct.inputBlock(on: .listed) == .otherShape(.listed))
    #expect(old.storedInputs.map(\.name) == ["TV", "HDMI 1"] && direct.storedInputs == [DeviceInput("InputTV", command: "InputTV")])
    for (device, shape) in [(new, InputShape.inside), (old, .listed), (direct, .listed), (new, nil), (old, nil)] as [(Device, InputShape?)] {
        var draft = device.settings
        draft.inputs = []
        draft.inputSwitching = nil
        #expect(throws: HubError.self) { try draft.patch(original: device, latest: [device], shape: shape) }
        // Other settings can still be saved, without touching the inputs.
        draft = device.settings
        draft.name = "Den"
        #expect(try same(draft.patch(original: device, latest: [device]), ["deviceId": "1", "name": "Den"]))
    }
    // An empty device can't take the other shape either.
    let empty = try television()
    var draft = empty.settings
    draft.inputSwitching = InputMenu(.direct, names: ["InputTV"])
    #expect(throws: HubError.self) { try draft.patch(original: empty, latest: [empty], shape: .listed) }
    draft.inputSwitching = nil
    draft.inputs = [DeviceInput("TV", command: "InputTV")]
    #expect(throws: HubError.self) { try draft.patch(original: empty, latest: [empty], shape: .inside) }

    var extra = list
    extra[0]["icon"] = "tv"
    var strange = walk
    strange["wrap"] = true
    for fields in [["inputs": extra], ["inputs": "TV"], ["inputs": list, "inputSwitching": strange]] as [Object] {
        let device = try television(fields)
        #expect(device.inputBlock(on: .listed) == .unreadable && device.inputNames(on: .listed).isEmpty)
    }
    let assistant = try television(["type": "HomeAssistant", "inputs": list])
    #expect(assistant.inputBlock(on: .listed) == .homeAssistant && assistant.storedInputs.count == 2)
}

@Test func refusesInputsThatChangedOnTheHub() throws {
    let original = try television(["inputs": list, "inputSwitching": walk])
    var draft = original.settings
    draft.inputs[0].name = "Tuner"
    for fields in [["inputs": [list[1]], "inputSwitching": walk], ["inputs": list, "inputSwitching": ["mode": "cycle", "next": "Source"]],
                   ["inputs": list, "inputSwitching": ["mode": "later"]]] as [Object] {
        let latest = try television(fields)
        #expect(throws: HubError.self) { try draft.patch(original: original, latest: [latest], shape: .listed) }
    }
    // The command an input uses can go away while the editor is open.
    let latest = try television(["inputs": list, "inputSwitching": walk, "commands": ["InputNext"]])
    #expect(throws: HubError.self) { try draft.patch(original: original, latest: [latest], shape: .listed) }
}

@Test func activityTargets() throws {
    var row: Object = ["id": "2", "name": "Watch", "deviceIds": ["1", "2"], "startSequence": [Object](),
                       "stopSequence": [Object](), "inputTargets": ["1": "TV", "2": "Game"]]
    let original = try #require(Activity(row))
    var draft = try #require(original.settings)
    draft.name = "Cinema"
    #expect(try draft.body(original: original, latest: [row])["inputTargets"] == nil)
    draft.deviceIDs = ["1"]
    #expect(try draft.body(original: original, latest: [row])["inputTargets"] == nil)
    draft.inputTargets["1"] = "HDMI 1"
    #expect(try draft.body(original: original, latest: [row])["inputTargets"] as? [String: String] == ["1": "HDMI 1"])
    #expect(draft.changedTargets(from: original.settings) == ["1": "HDMI 1"])
    draft.inputTargets = [:]
    #expect(try draft.body(original: original, latest: [row])["inputTargets"] as? [String: String] == [:])
    draft.inputTargets["1"] = "TV "
    #expect(throws: HubError.self) { try draft.body(original: original, latest: [row]) }
    draft.deviceIDs = (0..<9).map(String.init)
    draft.inputTargets = Dictionary(uniqueKeysWithValues: draft.deviceIDs.map { ($0, "TV") })
    #expect(draft.targetProblem()?.contains("eight") == true)

    draft = try #require(original.settings)
    draft.name = "Cinema"
    var changed = row
    changed["inputTargets"] = ["1": "HDMI 1"]
    #expect(throws: HubError.self) { try draft.body(original: original, latest: [changed]) }

    row["inputTargets"] = ["1": 7]
    let unread = try #require(Activity(row))
    draft = try #require(unread.settings)
    #expect(!draft.canEditTargets)
    draft.name = "Cinema"
    #expect(try draft.body(original: unread, latest: [row])["inputTargets"] == nil)
    draft.inputTargets["1"] = "TV"
    #expect(throws: HubError.self) { try draft.body(original: unread, latest: [row]) }
}
