import AppleHubKit
import Foundation
import Testing

@testable import HarmonyMac

@MainActor private func fixture(_ run: (Session, (String) async throws -> [[Any]]) async throws -> Void)
  async throws
{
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
  let s = Session(ephemeral: true, fixturePort: port)
  await s.connect(host)
  try #require(s.admin && s.online)
  try await run(s) { path in
    let (data, _) = try await URLSession.shared.data(from: URL(string: host + "/api/" + path)!)
    return try JSONSerialization.jsonObject(with: data) as? [[Any]] ?? []
  }
  s.leave()
}

@MainActor @Test func helpAsksOnceAboutToggles() async throws {
  try await fixture { s, get in
    s.help = ActivityHelp(activity: try #require(s.active))
    #expect(try await get("log").isEmpty)
    await s.sendAgain()
    guard case .ask(let questions) = s.help?.stage, let question = questions.first else {
      Issue.record("No question")
      return
    }
    #expect(questions.map(\.name) == ["Game console"])
    await s.answerHelp(question, isOn: false)
    #expect(s.help?.stage == .done)
    await s.answerHelp(question, isOn: false)
    let log = try await get("log")
    #expect(log.compactMap { $0[0] as? String } == ["activity/help", "activity/help/answer"])
    #expect((log[1][1] as? [String: Any])?["on"] as? Bool == false)
  }
}

@MainActor @Test func helpNeverRepeatsALostToggle() async throws {
  try await fixture { s, get in
    s.help = ActivityHelp(activity: try #require(s.active))
    await s.sendAgain()
    guard case .ask(let questions) = s.help?.stage, let question = questions.first else {
      Issue.record("No question")
      return
    }
    _ = try await get("test/lost")
    await s.answerHelp(question, isOn: false)
    #expect(s.help?.stage == .unsure)
    await s.answerHelp(question, isOn: false)
    #expect(try await get("log").filter { $0[0] as? String == "activity/help/answer" }.count == 1)
  }
}

@MainActor @Test func helpTellsARefusalFromAnExpiredQuestion() async throws {
  try await fixture { s, get in
    s.help = ActivityHelp(activity: try #require(s.active))
    await s.sendAgain()
    guard case .ask(let questions) = s.help?.stage, let question = questions.first else {
      Issue.record("No question")
      return
    }
    _ = try await get("test/nocode")
    await s.answerHelp(question, isOn: false)
    #expect(s.help?.stage == .ask(questions))
    #expect(s.help?.problem?.contains("no infrared code") == true && s.online)
    _ = try await get("test/expired")
    await s.answerHelp(question, isOn: false)
    #expect(s.help?.stage == .review && s.help?.problem?.contains("expired") == true)
  }
}

@MainActor @Test func helpDoesNotOfferToRepeatALostSendAgain() async throws {
  try await fixture { s, get in
    s.help = ActivityHelp(activity: try #require(s.active))
    _ = try await get("test/lost")
    await s.sendAgain()
    #expect(s.help?.stage == .unsure && s.help?.resent == true)
    await s.sendAgain()
    #expect(try await get("log").filter { $0[0] as? String == "activity/help" }.count == 1)
  }
}

@MainActor @Test func anOpenSheetKeepsItsPageAndLeavingClosesIt() async throws {
  try await fixture { s, get in
    let sheet = UUID()
    s.selection = .device("1")
    s.pageSheets.insert(sheet)
    #expect(s.occupied && !s.canOpenLibrary && s.editable == nil)
    await s.perform(.start("1"))
    #expect(s.selection == .device("1"))
    s.pageSheets.remove(sheet)
    while s.current?.transitioning == true {
      try await Task.sleep(for: .milliseconds(50))
      await s.refresh()
    }
    #expect(s.editable != nil)
    s.openLibrary()
    #expect(s.library && s.busy && s.occupied)
    // The Hub ended the sign-in while the library was open.
    s.failure(HubError.unauthorized)
    #expect(!s.library && !s.busy && !s.occupied && s.hub == nil)
  }
}

@MainActor @Test func goodNewsLeavesByItselfAndTroubleStays() async throws {
  let s = Session(ephemeral: true)
  s.confirm("Saved to Hub.")
  #expect(s.succeeded)
  s.message = "The Hub is busy."
  #expect(!s.succeeded)
  try await Task.sleep(for: .seconds(4.3))
  #expect(s.message == "The Hub is busy.")
  s.confirm("Saved to Hub.")
  try await Task.sleep(for: .seconds(4.3))
  #expect(s.message == nil && !s.succeeded)
}

@MainActor @Test func helpEndsWithItsActivity() async throws {
  try await fixture { s, get in
    s.help = ActivityHelp(activity: try #require(s.active))
    await s.perform(.off)
    #expect(s.help == nil)
    await s.sendAgain()
    #expect(try await get("log").compactMap { $0[0] as? String } == ["poweroff"])
  }
}

@MainActor @Test func devicesInUseStay() async throws {
  try await fixture { s, get in
    let television = try #require(s.devices.first { $0.id == "1" })
    #expect(!s.uses(of: television).isEmpty)
    await s.remove(television)
    #expect(try await get("log").isEmpty)
    // The Hub refuses as well, whatever the app believes.
    let api = try #require(s.api)
    await #expect(throws: HubError.self) { try await api.deleteDevice(television) }
    #expect(try await api.devices().contains { $0.id == "1" })
  }
}

@MainActor @Test func unusedDevicesCanBeRemoved() async throws {
  try await fixture { s, get in
    var request = URLRequest(url: try #require(URL(string: s.address + "/api/device-save")))
    request.httpMethod = "POST"
    request.httpBody = Data(#"{"name":"Old player","commands":[]}"#.utf8)
    _ = try await URLSession.shared.data(for: request)
    await s.refresh()
    let spare = try #require(s.devices.first { s.uses(of: $0).isEmpty })
    s.selection = .device(spare.id)
    await s.remove(spare)
    #expect(!s.devices.contains { $0.id == spare.id } && s.selection == .live)
    #expect(s.message == "\(spare.name) was removed.")
    #expect(try await get("log").compactMap { $0[0] as? String } == ["device-save", "device-delete"])
  }
}
