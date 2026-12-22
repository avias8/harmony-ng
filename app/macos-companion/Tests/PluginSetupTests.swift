#if HNG_INPUT
import AppleHubKit
import Foundation
import Testing
@testable import HarmonyMac

/// The real client and planner against the loopback fixture.
@MainActor final class PluginFixture {
  typealias JSON = [String: Any]
  let server = Process()
  let host: String
  let api: HubClient
  init() async throws {
    let pipe = Pipe()
    server.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
    server.arguments = [
      URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("fixture.py").path, "0",
    ]
    server.standardOutput = pipe
    try server.run()
    let port = String(decoding: pipe.fileHandleForReading.availableData, as: UTF8.self)
    host = "http://127.0.0.1:" + port.trimmingCharacters(in: .whitespacesAndNewlines)
    api = try HubClient(address: host)
    try await api.login(username: "alex", password: "demo")
  }
  deinit { server.terminate() }
  func exchange(_ route: PluginSetupRoute, _ body: Data?) async throws -> Data {
    try await api.pluginSetup(route, unit: "12345678901234-123456", body: body)
  }
  func setup(_ id: String) async -> PluginSetup {
    let setup = PluginSetup(id: id, interval: .milliseconds(20), exchange: exchange)
    await setup.load()
    return setup
  }
  func settings(_ id: String = "5") async -> PluginSettings {
    let settings = PluginSettings(deviceID: id, exchange: exchange)
    await settings.load()
    return settings
  }
  func get(_ path: String) async throws -> Any {
    let (data, _) = try await URLSession.shared.data(from: URL(string: host + "/api/" + path)!)
    return try JSONSerialization.jsonObject(with: data)
  }
  func log() async throws -> [(route: String, body: NSDictionary)] {
    (try await get("log") as? [[Any]] ?? []).map { ($0[0] as! String, $0[1] as! NSDictionary) }
  }
  func device(_ name: String) async throws -> JSON {
    let list = try #require((try await get("inventory") as? JSON)?["devices"] as? [JSON])
    return try #require(list.first { $0["name"] as? String == name })
  }
}

@MainActor @Test func setUpAPluginWithACode() async throws {
  let hub = try await PluginFixture()
  let setup = await hub.setup("android-tv")
  #expect(setup.stage == .fields && setup.name == "Android TV")
  #expect(setup.fields.filter(\.essential).map(\.key) == ["host"])
  #expect(setup.values["port"] == "6466" && setup.values["wake"] == "true")
  #expect(!setup.canPair && !setup.canSave)
  setup.values["host"] = "tv.local"
  setup.values["port"] = "99999"
  await setup.pair()
  #expect(setup.stage == .fields && setup.error?.contains("port") == true)
  setup.values["port"] = "6467"
  await setup.pair()
  try #require(setup.stage == .code)
  setup.code = "123"
  #expect(!setup.canSubmitCode)
  setup.code = "000000"
  await setup.pair()
  #expect(setup.stage == .fields && setup.error?.contains("code") == true && setup.code.isEmpty)
  await setup.pair()
  setup.code = "12ab34"
  await setup.pair()
  try #require(setup.stage == .ready)
  setup.name = "shield"
  await setup.save()
  #expect(setup.stage == .ready && setup.error?.contains("name") == true)
  setup.name = "Bedroom TV"
  await setup.save()
  #expect(setup.stage == .done && setup.values["cert_token"] == "")
  let log = try await hub.log()
  #expect(log.map(\.route) == Array(repeating: "plugins/pair", count: 4) + ["ir/new-device"])
  #expect(log[0].body == ["id": "android-tv", "action": "start", "host": "tv.local"])
  #expect(log[3].body == ["id": "android-tv", "action": "pin", "host": "tv.local", "pin": "12AB34"])
  #expect(log[4].body["type"] as? String == "plugin:android-tv")
  let sent = try #require(log[4].body["config"] as? String)
  #expect(try JSONSerialization.jsonObject(with: Data(sent.utf8)) as? NSDictionary
    == ["host": "tv.local", "port": 6467, "cert_token": "fixture-key", "wake": true])
}

@MainActor @Test func settingsStayPutWhilePairingStarts() async throws {
  let hub = try await PluginFixture()
  var lockedDuringStart: [Bool] = []
  // Weak, or the two would keep the fixture running after the test.
  weak var pending: PluginSetup?
  let setup = PluginSetup(id: "android-tv", interval: .milliseconds(20)) { route, body in
    if route == .pair { lockedDuringStart.append(pending?.stage == .fields && pending?.locked == true) }
    return try await hub.exchange(route, body)
  }
  pending = setup
  await setup.load()
  #expect(!setup.locked)
  setup.values["host"] = "tv.local"
  await setup.pair()
  #expect(lockedDuringStart == [true] && setup.stage == .code && setup.locked)
  setup.startOver()
  #expect(!setup.locked)
}

@MainActor @Test func setUpAPluginAcceptedOnTheDevice() async throws {
  let hub = try await PluginFixture()
  let setup = await hub.setup("lg-webos")
  setup.values["host"] = "lg.local"
  await setup.pair()
  #expect(setup.stage == .ready)
  _ = try await hub.get("test/pair-wait")
  setup.startOver()
  let waiting = Task { await setup.pair() }
  for _ in 0..<200 where setup.stage != .waiting { try await Task.sleep(for: .milliseconds(10)) }
  #expect(setup.stage == .waiting)
  for _ in 0..<200 {
    if try await hub.log().filter({ $0.body["action"] as? String == "start" }).count == 2 { break }
    try await Task.sleep(for: .milliseconds(10))
  }
  waiting.cancel()
  await waiting.value
  #expect(setup.stage == .fields && setup.error != nil && !setup.canSave)
  let log = try await hub.log()
  #expect(log.allSatisfy { $0.route == "plugins/pair" })
  #expect(log.filter { $0.body["action"] as? String == "start" }.count == 2)
  #expect(log[1].body == ["id": "lg-webos", "action": "status"])
}

@MainActor @Test func aLostSaveIsNeverSentAgain() async throws {
  let hub = try await PluginFixture()
  let setup = await hub.setup("roku-ecp")
  #expect(setup.pairing == nil && !setup.canSave)
  setup.values["ip_address"] = "192.0.2.8"
  _ = try await hub.get("test/lose-reply")
  await setup.save()
  await setup.save()
  #expect(setup.stage == .interrupted && setup.error?.contains("unconfirmed") == true)
  #expect(try await hub.log().map(\.route) == ["ir/new-device"])
  await setup.load()
  #expect(setup.stage == .fields && setup.values["ip_address"] == "192.0.2.8")
  await setup.save()
  #expect(setup.stage == .fields, "The first one was added, so its name is taken")
  setup.name = "Roku 2"
  await setup.save()
  #expect(setup.stage == .done)
}

@MainActor @Test func setupStopsWhenThePluginOrHubChanges() async throws {
  let hub = try await PluginFixture()
  let setup = await hub.setup("roku-ecp")
  setup.values["ip_address"] = "192.0.2.8"
  _ = try await hub.api.writeEquipmentPlugin(
    "plugins/action", unit: "12345678901234-123456", payload: Data(#"{"id":"roku-ecp","action":"stop"}"#.utf8))
  await setup.save()
  #expect(setup.stage == .fields && setup.error != nil)
  let input = await hub.setup("ps3-bd-remote")
  #expect(input.stage == .interrupted)
  let settings = await hub.settings()
  settings.values["port"] = "6500"
  _ = try await hub.get("test/operator")
  await settings.save()
  #expect(settings.stage == .interrupted)
  #expect(try await hub.log().map(\.route) == ["plugins/action"])
}

@MainActor @Test(arguments: [false, true])
func changeOnlyWhatWasEdited(masked: Bool) async throws {
  let hub = try await PluginFixture()
  if masked { _ = try await hub.get("test/masked") }
  let settings = await hub.settings()
  let part = try #require(settings.main)
  let secret = try #require(part.fields.first { $0.key == "cert_token" })
  #expect(secret.saved && secret.value.isEmpty && !settings.changed)
  settings.values["port"] = "6500"
  settings.values["wake"] = "false"
  await settings.save()
  #expect(settings.saved && !settings.changed && settings.values["port"] == "6500")
  let log = try await hub.log()
  #expect(log.map(\.route) == ["device-save"])
  #expect(log[0].body == [
    "deviceId": "5", "plugin": "android-tv", "expectedPairHost": "192.168.1.60", "port": 6500, "wake": false,
  ])
  let config = try #require(try await hub.device("Shield")["config"] as? NSDictionary)
  #expect(config == [
    "host": "192.168.1.60", "port": 6500, "cert_token": masked ? "********" : "fixture-secret",
    "wake": false, "mac": "", "paired_at": 1_734_800_000,
  ])
}

@MainActor @Test func staleAndLostChanges() async throws {
  let hub = try await PluginFixture()
  let settings = await hub.settings()
  settings.values["wake"] = "false"
  _ = try await hub.get("test/stale-device")
  await settings.save()
  #expect(settings.error?.contains("changed") == true && settings.values["wake"] == "false")
  #expect(try await hub.log().isEmpty)
  await settings.load()
  #expect(settings.values["port"] == "7000")
  settings.values["cert_token"] = "new-secret"
  _ = try await hub.get("test/lose-reply")
  await settings.save()
  await settings.save()
  #expect(settings.stage == .interrupted && settings.error?.contains("unconfirmed") == true)
  #expect(settings.values.isEmpty)
  #expect(try await hub.log().count == 1)
  let plain = await hub.settings("1")
  #expect(plain.stage == .ready && plain.parts.isEmpty)
}
#endif
