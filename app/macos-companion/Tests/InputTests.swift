import Foundation
import Testing

@testable import AppleHubKit
@testable import HarmonyMac

/// A loopback Hub that keeps inputs as `HNG_FIXTURE_INPUTS` says, and a session with it.
private struct Rig {
  let server: Process
  let host: String
  let session: Session
  @MainActor init(_ inputs: String) async throws {
    server = Process()
    let pipe = Pipe()
    server.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
    server.arguments = [
      "-B",
      URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("fixture.py").path,
      "0",
    ]
    server.environment = ProcessInfo.processInfo.environment.merging(["HNG_FIXTURE_INPUTS": inputs]) { $1 }
    server.standardOutput = pipe
    try server.run()
    let port = try #require(
      Int(
        String(decoding: pipe.fileHandleForReading.availableData, as: UTF8.self)
          .trimmingCharacters(in: .whitespacesAndNewlines)))
    host = "http://127.0.0.1:\(port)"
    session = Session(ephemeral: true, fixturePort: port)
    await session.connect(host)
    try #require(session.admin && session.online)
  }
  func get(_ path: String) async throws -> Any {
    let (data, _) = try await URLSession.shared.data(from: URL(string: host + "/api/" + path)!)
    return try JSONSerialization.jsonObject(with: data)
  }
  func log(_ route: String) async throws -> [NSDictionary] {
    let rows = try #require(try await get("log") as? [[Any]])
    return rows.filter { $0[0] as? String == route }.compactMap { $0[1] as? NSDictionary }
  }
  /// The status of a body the app itself would never send.
  func post(_ route: String, _ body: [String: Any]) async throws -> Int? {
    var request = URLRequest(url: URL(string: host + "/api/" + route)!)
    request.httpMethod = "POST"
    request.httpBody = try JSONSerialization.data(withJSONObject: body)
    return (try await URLSession.shared.data(for: request).1 as? HTTPURLResponse)?.statusCode
  }
}

@MainActor @Test func listedInputsRoundTrip() async throws {
  let rig = try await Rig("list")
  defer { rig.server.terminate() }
  let s = rig.session
  let tv = try #require(s.devices.first)
  let shape = try #require(s.hub?.inputShape)
  #expect(shape == .listed && tv.inputNames(on: shape) == ["TV", "HDMI 1", "HDMI 2", "HDMI 3"])
  let api = try #require(s.api)
  #expect(try await api.inputPosition(deviceID: "1") == "HDMI 1")
  #expect(try await api.setInputPosition(deviceID: "1", input: "TV") == "TV")
  #expect(try await api.setInputPosition(deviceID: "1", input: nil) == nil)
  await #expect(throws: HubError.self) { try await api.setInputPosition(deviceID: "1", input: "SCART") }

  var edit = tv.settings
  edit.inputs[1].name = "Player "
  edit.inputs.remove(at: 3)
  #expect(edit.inputProblem(editing: tv, shape) == nil)
  let lost = edit.lostInputs(tv, shape, s.activities)
  #expect(lost.count == 1 && lost[0].contains("HDMI 1") && lost[0].contains("Apple TV"))
  s.draft = .device(tv)
  let trimmed = edit.trimmingInputs(shape)
  await s.save { try await $0.saveDevice(trimmed, original: tv) }
  try #require(s.draft == nil)
  let wanted: NSDictionary = [
    "deviceId": "1",
    "inputs": [["name": "TV"], ["name": "Player", "command": "InputHDMI1"], ["name": "HDMI 2"]],
  ]
  #expect(try await rig.log("device-save") == [wanted])
  #expect(s.devices.first?.settings == trimmed)

  let activity = try #require(s.activities.first { $0.id == "2" })
  var plan = try #require(activity.settings)
  #expect(plan.inputTargets == ["1": "HDMI 1"])
  plan.inputTargets["1"] = "Player"
  s.draft = .activity(activity)
  await s.save { try await $0.saveActivity(plan, original: activity) }
  try #require(s.draft == nil)
  #expect(try await rig.log("activity-save").last?["inputTargets"] as? [String: String] == ["1": "Player"])
  // Left out keeps it, and {} clears it.
  let kept = try #require(s.activities.first { $0.id == "2" })
  plan.name = "Cinema"
  s.draft = .activity(kept)
  await s.save { try await $0.saveActivity(plan, original: kept) }
  #expect(try await rig.log("activity-save").last?["inputTargets"] == nil)
  let named = try #require(s.activities.first { $0.id == "2" })
  #expect(named.name == "Cinema" && named.settings?.inputTargets == ["1": "Player"])
  plan.inputTargets = [:]
  s.draft = .activity(named)
  await s.save { try await $0.saveActivity(plan, original: named) }
  #expect(try await rig.log("activity-save").last?["inputTargets"] as? [String: String] == [:])
  #expect(s.activities.first { $0.id == "2" }?.settings?.inputTargets == [:])

  // An input another app removed can’t be chosen, and changed inputs aren’t overwritten.
  let cleared = try #require(s.activities.first { $0.id == "2" })
  plan.inputTargets["1"] = "HDMI 3"
  s.draft = .activity(cleared)
  await s.save { try await $0.saveActivity(plan, original: cleared) }
  #expect(s.draft != nil && s.message?.contains("changed") == true)
  let current = try #require(s.devices.first)
  edit = current.settings
  edit.inputs[0].name = "Tuner"
  _ = try await rig.get("test/stale-inputs")
  s.draft = .device(current)
  await s.save { try await $0.saveDevice(edit, original: current) }
  #expect(s.draft != nil && s.message?.contains("changed") == true)
  #expect(try await rig.log("device-save").count == 1)
  #expect(try await rig.log("activity-save").count == 3)

  // The fixture refuses what the firmware refuses.
  let old: [String: Any] = ["mode": "cycle", "inputs": ["TV", "HDMI 1"], "next": "Source"]
  #expect(try await rig.post("device-save", ["deviceId": "1", "inputSwitching": old]) == 400)
  #expect(try await rig.post("device-save", ["deviceId": "1", "inputSwitching": NSNull()]) == 400)
  #expect(try await rig.post("device-save", ["deviceId": "1", "inputs": [["name": "a"], ["name": "A"]]]) == 400)
  #expect(try await rig.post("activity-save", ["id": "1", "inputTargets": ["1": "TV "]]) == 400)
  s.draft = nil
  s.leave()
}

@MainActor @Test func inputsOfReleased419() async throws {
  let rig = try await Rig("inside")
  defer { rig.server.terminate() }
  let s = rig.session
  let tv = try #require(s.devices.first)
  let shape = try #require(s.hub?.inputShape)
  #expect(shape == .inside && tv.inputBlock(on: shape) == nil)
  var edit = tv.settings
  edit.setInputRows(edit.inputRows(shape) + [.init(" USB ")], shape)
  let trimmed = edit.trimmingInputs(shape)
  s.draft = .device(tv)
  await s.save { try await $0.saveDevice(trimmed, original: tv) }
  try #require(s.draft == nil)
  let menu: [String: Any] = [
    "mode": "current", "inputs": ["TV", "HDMI 1", "HDMI 2", "HDMI 3", "USB"], "open": "Source",
    "next": "DirectionDown", "previous": "DirectionUp", "confirm": "Select", "menuDelayMs": 600,
    "stepDelayMs": 250,
  ]
  let wanted: NSDictionary = ["deviceId": "1", "inputSwitching": menu]
  #expect(try await rig.log("device-save") == [wanted])
  let play = try #require(s.activities.first { $0.id == "4" })
  var plan = try #require(play.settings)
  plan.inputTargets["1"] = "USB"
  s.draft = .activity(play)
  await s.save { try await $0.saveActivity(plan, original: play) }
  #expect(s.draft == nil && s.activities.first { $0.id == "4" }?.settings?.inputTargets == ["1": "USB"])
  // Direct commands are the names themselves.
  let now = try #require(s.devices.first)
  edit = now.settings
  edit.inputSwitching = InputMenu(.direct, names: ["InputHDMI1", "InputHDMI2"])
  s.draft = .device(now)
  await s.save { try await $0.saveDevice(edit, original: now) }
  #expect(try await rig.log("device-save").last == [
    "deviceId": "1", "inputSwitching": ["mode": "direct", "inputs": ["InputHDMI1", "InputHDMI2"]],
  ] as NSDictionary)
  let new: [String: Any] = ["mode": "cycle", "next": "Source"]
  #expect(try await rig.post("device-save", ["deviceId": "1", "inputSwitching": new]) == 400)
  s.leave()
}

@MainActor @Test(arguments: ["none", "list-mismatch", "inside-mismatch"]) func readOnlyInputs(mode: String)
  async throws
{
  let rig = try await Rig(mode)
  defer { rig.server.terminate() }
  let s = rig.session
  let tv = try #require(s.devices.first)
  let expected: InputBlock =
    mode == "none" ? .unsupported : .otherShape(mode == "list-mismatch" ? .listed : .inside)
  #expect(tv.inputBlock(on: s.hub?.inputShape) == expected)
  #expect(tv.storedInputs.count == (mode == "none" ? 0 : 4))
  var edit = tv.settings
  edit.inputs = [DeviceInput("TV", command: "InputHDMI1")]
  edit.inputSwitching = nil
  s.draft = .device(tv)
  await s.save { try await $0.saveDevice(edit, original: tv) }
  #expect(s.draft != nil && s.message == expected.message)
  let activity = try #require(s.activities.first)
  var plan = try #require(activity.settings)
  plan.inputTargets["1"] = "TV"
  s.draft = .activity(activity)
  await s.save { try await $0.saveActivity(plan, original: activity) }
  #expect(s.draft != nil && s.message != nil)
  let writes = try await rig.log("device-save") + rig.log("activity-save")
  #expect(writes.isEmpty)
  // The rest of the device can still be edited.
  edit = tv.settings
  edit.name = "Den TV"
  s.draft = .device(tv)
  await s.save { try await $0.saveDevice(edit, original: tv) }
  #expect(try await rig.log("device-save") == [["deviceId": "1", "name": "Den TV"]])
  #expect(s.devices.first?.settings == edit)
  s.leave()
}

@Test func inputHints() throws {
  for name in ["HDMI1", "InputHDMI1", "InputTV", "TV", "Input HDMI 3", "AV1", "Source_DVI", "InputMedia", "DisplayPort"] {
    #expect(InputHints.isDirect(name), "\(name)")
  }
  for name in [
    "Input", "Source", "InputNext", "InputScrollDown", "InputSelect", "SourceMenu", "HdmiCecOn",
    "VolumeUp", "Select", "TVGuide", "AVMode", "Auxiliary", "InputUp",
  ] { #expect(!InputHints.isDirect(name), "\(name)") }
  for (command, name) in [
    ("InputHDMI1", "HDMI 1"), ("InputHdmi2", "HDMI 2"), ("HDMI4", "HDMI 4"), ("InputTV", "TV"),
    ("InputBluRay", "Blu Ray"),
  ] { #expect(InputHints.friendly(command) == name) }
  let usable = ["Source", "DirectionDown", "DirectionUp", "Select", "InputHDMI1"]
  #expect(InputHints.suggestion(.open, usable) == "Source" && InputHints.suggestion(.cycle, usable) == "Source")
  #expect(InputHints.suggestion(.next, usable) == "DirectionDown" && InputHints.suggestion(.open, ["Play"]) == nil)
  let tv = try #require(Device([
    "id": "1", "name": "TV", "commands": usable, "inputs": [["name": "TV"]],
    "inputSwitching": ["mode": "current", "open": "Source", "next": "DirectionDown"],
  ]))
  let steps = try [
    SequenceStep(deviceID: "1", command: "PowerOn"), SequenceStep(delay: 10),
    SequenceStep(deviceID: "1", command: "InputHDMI1"), SequenceStep(deviceID: "2", command: "InputTV"),
    SequenceStep(deviceID: "1", command: "DirectionDown"), SequenceStep(deviceID: "1", command: "Source"),
  ]
  #expect(InputHints.conflicts(steps, tv, .listed)?.contains("3 (Input HDMI 1), 6 (Source)") == true)
  #expect(InputHints.conflicts([steps[0]], tv, .listed) == nil)
}
