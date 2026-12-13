import AppleHubKit
import Foundation
import Testing

@testable import HarmonyMac

@MainActor @Test func loopbackWorkflows() async throws {
  let server = Process()
  let pipe = Pipe()
  server.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
  server.arguments = [
    URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("fixture.py")
      .path, "0",
  ]
  server.standardOutput = pipe
  try server.run()
  defer { server.terminate() }
  let port = try #require(
    Int(
      String(decoding: pipe.fileHandleForReading.availableData, as: UTF8.self).trimmingCharacters(
        in: .whitespacesAndNewlines)))
  let host = "http://127.0.0.1:\(port)"
  @discardableResult func get(_ path: String) async throws -> [[Any]] {
    let (data, response) = try await URLSession.shared.data(
      from: URL(string: host + "/api/" + path)!)
    try #require((response as? HTTPURLResponse)?.statusCode == 200)
    return try JSONSerialization.jsonObject(with: data) as? [[Any]] ?? []
  }
  try await get("test/reset")
  let s = Session(ephemeral: true, fixturePort: port)
  await s.connect(host)
  try #require(s.admin && s.online)
  for _ in 0..<50 where !s.listening { try await Task.sleep(for: .milliseconds(50)) }
  #expect(s.listening && s.lastButton[1] != nil)
  let a = try #require(s.activities.first)
  let d = try #require(s.devices.first)
  let entry = try #require(s.devices[2].catalog.first)
  let running = try #require(s.active)
  await s.perform(.start(running.id))
  s.selection = .activity(a.id)
  s.selection = .device(d.id)
  s.draft = .activity(a)
  var draft = try #require(a.settings)
  draft.start[0] = try draft.start[0].timed(delay: 550, hold: 600)
  await s.perform(.start(a.id))
  await s.perform(.direct("3", entry))
  await s.perform(.off)
  await s.perform(.pair)
  s.draft = nil
  try #require(try await get("log").isEmpty)
  let mapped = try #require(s.map.command(for: "DirectionUp", activityID: "2", devices: s.devices))
  #expect(mapped.name == "Up")
  await s.perform(.key(mapped))
  await s.perform(.direct("3", entry))
  await s.perform(.off)
  #expect(s.active == nil)
  await s.perform(.off)
  await s.perform(.start(a.id))
  #expect(s.active?.id == a.id)
  await s.perform(.start(a.id))
  await s.perform(.pair)
  #expect(s.bluetooth?.paired == true)
  s.draft = .activity(a)
  await s.save { try await $0.saveActivity(draft, original: a) }
  #expect(s.draft == nil)
  s.draft = .device(d)
  var settings = d.settings
  settings.hiddenOnRemote = true
  settings.emitterMask = 3
  await s.save { try await $0.saveDevice(settings, original: d) }
  #expect(s.devices.first?.settings == settings)
  s.draft = .activity(nil)
  var new = ActivitySettings(order: 9)
  new.name = "Studio"
  new.deviceIDs = ["3"]
  new.start = [try SequenceStep(deviceID: "3", command: entry)]
  await s.save { try await $0.saveActivity(new, original: nil) }
  #expect(s.activities.last?.settings?.start.first?.commandID == entry.id)
  let stale = try #require(s.activities.first)
  s.draft = .activity(stale)
  try await get("test/stale")
  await s.save { try await $0.saveActivity(draft, original: stale) }
  #expect(s.draft != nil && s.message?.contains("changed") == true)
  s.draft = nil
  s.online = false
  await s.perform(.off)
  try await get("test/operator")
  await s.refresh()
  #expect(s.online && !s.admin && s.remotes.isEmpty)
  await s.perform(.pair)
  s.draft = .device(d)
  await s.save { _ in Issue.record("Operator write") }
  let log = try await get("log")
  try #require(
    log.compactMap { $0[0] as? String } == [
      "ir-send", "ir-send", "poweroff", "activity", "bt-bd-remote", "activity-save", "device-save",
      "activity-save",
    ])
  let direct = try #require(log[1][1] as? [String: Any])
  #expect(direct["commandId"] as? String == entry.id && direct["plugin"] as? String == "player")
  let body = try #require(log[5][1] as? [String: Any])
  #expect((body["bindings"] as? [String: String])?["extra"] == "keep")
  let steps = try #require(body["startSequence"] as? [[String: Any]])
  #expect(steps.first?["custom"] as? Int == 42)
  #expect(steps.first?["hold"] as? Int == 600)
  #expect(steps.first?["delay"] as? Int == 550)
  #expect((log[6][1] as? [String: Any])?.count == 3)
  s.draft = nil
  s.message = "Saved to Hub."
  s.leave()
  #expect(s.message == nil && s.devices.isEmpty && s.current == nil)
  try await get("test/auth")
  await s.connect(host)
  #expect(s.login && s.hub == nil)
  await s.connect(host, user: "alex", password: "bad")
  #expect(s.login && s.message != nil)
  await s.connect(host, user: "alex", password: "demo")
  try #require(s.online && !s.login)
  let token = try #require(await s.api?.sessionToken())
  let resumed = try HubClient(address: host)
  await resumed.resumeSession(token: token)
  #expect(try await resumed.status().name == "Living Room")
  // The device library uses the same authenticated session and a fixed set of routes.
  let profile = Data(#"{"name":"CD","type":"Generic","controlPort":7,"commands":[{"name":"Play","raw":"0000 006D 0001 0000 0015 00AD"}]}"#.utf8)
  let created = try await resumed.libraryRequest("device-save", payload: profile)
  let saved = try #require(try JSONSerialization.jsonObject(with: created) as? [String: Any])
  let newID = try #require(saved["deviceId"] as? String)
  let imported = try await resumed.devices().first { $0.id == newID }
  #expect(imported?.catalog.first?.name == "Play")
  do {
    _ = try await resumed.libraryRequest("poweroff", payload: Data("{}".utf8))
    Issue.record("Unexpected library request allowed")
  } catch { #expect(error as? HubError == .invalidAddress) }
  try await get("test/expire")
  await s.refresh()
  #expect(s.login && !s.online && s.hub == nil)
}
@MainActor @Test func handsetEvents() async throws {
  let s = Session(ephemeral: true)
  for k in ["Ha1", "Ha2", "Ha3", "Ha4", "RockerUp", "RockerDown"] {
    s.event(["type": "button", "button": k, "slot": 1, "action": "press"])
    #expect(s.pressed[1] == k)
  }
  s.event(["type": "button", "button": "RockerDown", "slot": 1, "action": "release"])
  for _ in 0..<50 where !s.pressed.isEmpty { try await Task.sleep(for: .milliseconds(50)) }
  #expect(s.pressed.isEmpty)
  s.event(["type": "device_state", "devices": [["device": "1", "power": "on", "input": "HDMI"]]])
  #expect(s.reported["1"] == "on • HDMI")
}
