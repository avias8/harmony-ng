#if HNG_INPUT
import Foundation
import Testing
@testable import HarmonyMac

/// Exercise the native C boundary with the same snapshots used by the sheet.
@MainActor @Test func smartHomeIsSeparateFromInputsAndDevicePlugins() throws {
  let inventory: [String: Any] = [
    "platform": "v4", "ipv6_available": true,
    "plugins": [
      ["id":"harmony-matter", "name":"Bridge", "version":"0.3.1", "enabled":true,
       "running":true, "manifest":["fork_source":true]],
      ["id":"ps3-bd-remote", "name":"Blu-ray", "version":"1.0.0", "enabled":true, "running":true]
    ]
  ]
  let wire = try JSONSerialization.data(withJSONObject: ["catalog":["hub":inventory]])
  let response = try renderInput(wire)
  typealias Row = [String:Any]
  let root = try #require(try JSONSerialization.jsonObject(with: response) as? Row)
  let bridge = try #require(root["bridge"] as? Row)
  let rows = try #require(root["rows"] as? [Row])
  #expect(bridge["id"] as? String == "harmony-matter")
  #expect(bridge["setupReady"] as? Bool == true)
  #expect(root["officialCatalog"] as? Bool == false)
  #expect(!rows.contains { $0["id"] as? String == "harmony-matter" })
  #expect(rows.contains { $0["id"] as? String == "ps3-bd-remote" && $0["input"] as? Bool == true })
  #expect(!rows.contains { $0["id"] as? String == "apple-tv" })

  let officialMarket: [String: Any] = [
    "marketplace": [[
      "id": "apple-tv", "name": "Apple TV", "version": "1.1.4", "kind": "device",
      "compatible": true, "verified": true,
      "repository": "https://raw.githubusercontent.com/Harmony-NG/harmony-ng-plugins/main/repository.json",
      "homepage": "https://github.com/Harmony-NG/harmony-ng-plugins/tree/main/apple-tv",
      "download_url": "https://github.com/Harmony-NG/harmony-ng-plugins/releases/download/apple-tv-v1.1.4/apple-tv-plugin-v4-time64.tar.gz",
      "sha256": "e69db89d27fc6499e74eb55d914e705d41a2ef3cd30854068bf9c44e11eaed2d",
    ]]
  ]
  let onlineWire = try JSONSerialization.data(
    withJSONObject: ["catalog": ["hub": inventory, "market": officialMarket]])
  let onlineRoot = try #require(try JSONSerialization.jsonObject(with: renderInput(onlineWire)) as? Row)
  let onlineRows = try #require(onlineRoot["rows"] as? [Row])
  #expect(onlineRoot["officialCatalog"] as? Bool == true)
  #expect(onlineRows.contains { $0["id"] as? String == "apple-tv" && $0["input"] as? Bool == false })
}

/// The plan a row offers, sent as it is and checked against the Hub's own list.
@MainActor @Test func stopAndStartAreConfirmedByTheHub() async throws {
  typealias JSON = [String: Any]
  let hub = try await PluginFixture()
  func catalog(_ check: JSON? = nil) async throws -> JSON {
    var request: JSON = [
      "hub": try JSONSerialization.jsonObject(with: await hub.api.equipmentPlugins("plugins")), "market": JSON(),
    ]
    if let check { request["check"] = check }
    let reply = try renderInput(JSONSerialization.data(withJSONObject: ["catalog": request]))
    var result = try #require(try JSONSerialization.jsonObject(with: reply) as? JSON)
    result["request"] = request
    return result
  }
  for (title, id, state) in [
    ("Stop", "roku-ecp", "Stopped"), ("Start", "roku-ecp", "Running"), ("Restart", "android-tv", "Running"),
    ("Turn off", "ps3-bd-remote", "Disabled"),
  ] {
    let before = try await catalog()
    let row = try #require((before["rows"] as? [JSON])?.first { $0["id"] as? String == id })
    let plan = try #require((row["controls"] as? [JSON])?.first { $0["title"] as? String == title })
    var check: JSON = ["id": id, "phase": "readback", "before": before["request"]!, "plan": plan, "receipt": ["ok": true]]
    #expect(try await catalog(check)["rows"] == nil, "Not confirmed before it was sent")
    let receipt = try await hub.api.writeEquipmentPlugin(
      try #require(plan["route"] as? String), unit: "12345678901234-123456",
      payload: Data(try #require(plan["body"] as? String).utf8))
    check["receipt"] = try JSONSerialization.jsonObject(with: receipt)
    let after = try #require((try await catalog(check)["rows"] as? [JSON])?.first { $0["id"] as? String == id })
    #expect((after["state"] as? String)?.hasSuffix(state) == true)
  }
}
#endif
