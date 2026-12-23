import Foundation
import Testing

@testable import HarmonyMac

private let service = "org.harmony-ng.MacCompanion.tests"

/// Preferences of their own, so that no saved Hub of this Mac is read or changed.
private func withStore(_ body: (UserDefaults) async throws -> Void) async throws {
  let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
  defer { try? FileManager.default.removeItem(at: folder) }
  // A path keeps the file out of ~/Library/Preferences.
  let store = try #require(UserDefaults(suiteName: folder.appendingPathComponent("tests").path))
  try await body(store)
}

@MainActor @Test func optionsAreRemembered() async throws {
  try await withStore { store in
    let options = Options(store: store)
    #expect(options.autoConnect && options.dockIcon && options.openAtLaunch)
    var changes = 0
    options.dockChanged = { changes += 1 }
    options.autoConnect = false
    options.dockIcon = false
    options.openAtLaunch = false
    let again = Options(store: store)
    #expect(!again.autoConnect && !again.dockIcon && !again.openAtLaunch && changes == 1)
  }
  let fixture = Options(store: nil)
  fixture.startAtLogin = true
  #expect(!fixture.canStartAtLogin && !fixture.startAtLogin)
}

@MainActor @Test func hubNamesLeaveWithTheHub() async throws {
  try await withStore { store in
    let a = "http://den.local:8089"
    let b = "http://attic.local:8089"
    let c = "http://10.0.0.9:8089"
    store.set([a, b, c], forKey: "recent")
    store.set([a: "Home", b: "Home"], forKey: "hubNames")
    let s = Session(ephemeral: false, store: store, service: service)
    #expect(s.label(for: a) == "Home (den.local)" && s.label(for: b) == "Home (attic.local)")
    #expect(s.label(for: c) == "10.0.0.9")
    s.forget(a)
    #expect(s.label(for: b) == "Home" && s.names == [b: "Home"])
    let again = Session(ephemeral: false, store: store, service: service)
    #expect(again.recent == [b, c] && again.names == [b: "Home"])
  }
}

@MainActor @Test func reconnectConditions() async throws {
  try await withStore { store in
    let a = "http://den.local:8089"
    let b = "http://attic.local:8089"
    store.set([a, b], forKey: "recent")
    let s = Session(ephemeral: false, store: store, service: service)
    #expect(s.canReconnect && s.reconnectAddress == a)
    s.address = b
    #expect(s.reconnectAddress == b)
    s.address = "half typed"
    #expect(s.reconnectAddress == a)
    s.busy = true
    #expect(!s.canReconnect)
    s.busy = false
    s.login = true
    #expect(!s.canReconnect)
    s.login = false
    s.leave()
    #expect(!s.canReconnect)
  }
  #expect(Session(ephemeral: true, fixturePort: 7).reconnectAddress == "127.0.0.1:7")
}

@MainActor @Test func switchBetweenRememberedHubs() async throws {
  let (one, p) = try startFixture("--plain")
  defer { one.terminate() }
  let (two, q) = try startFixture("--lifecycle")
  defer { two.terminate() }
  let first = "http://127.0.0.1:\(p)"
  let second = "http://127.0.0.1:\(q)"
  try await withStore { store in
    let s = Session(ephemeral: false, store: store, service: service)
    defer {
      s.closeDraft()
      s.leave()
    }
    await s.connect(first)
    try #require(s.online && s.names == [first: "Living Room"])
    s.recent.append(second)
    // Nothing happens to the Hub in use, or while a draft is open.
    let client = try #require(s.api)
    await s.change(to: first)
    s.draft = .activity(s.active)
    await s.change(to: second)
    #expect(s.api === client && s.address == first)
    s.draft = nil
    // This one has no saved sign-in here.
    await s.change(to: second)
    #expect(s.login && s.hub == nil && s.address == second && !s.canReconnect)
    await s.change(to: first)
    #expect(s.online && !s.login && s.address == first && s.canControl)
  }
}

@MainActor @Test func keepsTryingAnAbsentHub() async throws {
  let (server, port) = try startFixture("--lifecycle")
  defer { server.terminate() }
  let host = "http://127.0.0.1:\(port)"
  func mode(_ name: String) async throws {
    _ = try await URLSession.shared.data(from: URL(string: host + "/api/test/" + name)!)
  }
  try await mode("offline")
  let s = Session(ephemeral: true, fixturePort: port)
  defer { s.leave() }
  var wanted = false
  var formInUse = true
  let loop = Task {
    await s.keepConnected(
      when: { wanted }, formInUse: { formInUse }, delays: [.milliseconds(100)],
      every: .milliseconds(20))
  }
  defer { loop.cancel() }
  try await Task.sleep(for: .milliseconds(200))
  #expect(s.message == nil && !s.busy)
  // The first attempt also happens in front of the form. Later ones wait until it is left alone.
  s.address = "half typed"
  wanted = true
  for _ in 0..<100 where s.message == nil || s.busy { try await Task.sleep(for: .milliseconds(20)) }
  #expect(s.message != nil && s.hub == nil && s.address == "half typed")
  s.message = nil
  try await Task.sleep(for: .milliseconds(400))
  #expect(s.message == nil)
  try await mode("online")
  formInUse = false
  for _ in 0..<100 where !s.login { try await Task.sleep(for: .milliseconds(20)) }
  // The Hub answers again and wants a sign-in, which only a person can give.
  #expect(s.login && !s.canReconnect && s.address == host)
}
