import XCTest
@testable import VisionCore

private final class Fixture: URLProtocol {
    static let lock = NSLock()
    static var routes: [String] = []

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}

    override func startLoading() {
        let url = request.url!
        let route = request.httpMethod! + " " + url.path
        let (paired, off) = Self.lock.withLock {
            Self.routes.append(route)
            let lastSwitch = Self.routes.last { $0 == "POST /api/activity" || $0 == "POST /api/poweroff" }
            return (Self.routes.contains("POST /api/bt-bd-remote"), lastSwitch == "POST /api/poweroff")
        }
        var code = 200
        var body = "{}"
        switch route {
        case "GET /api/auth/me": body = #"{"auth_enabled":true,"authenticated":true}"#
        case "POST /api/auth/logout": body = #"{"ok":true}"#
        case "GET /api/status":
            if url.host == "locked.local" && request.value(forHTTPHeaderField: "Authorization") != "Bearer fixture" {
                code = 401
            } else { body = #"{"hub_name":"Cinema","role":"admin"}"# }
        case "POST /api/auth/token": body = #"{"access_token":"fixture"}"#
        case "GET /api/activities": body = #"{"activities":[{"id":1,"name":"Movie","deviceIds":[2]}]}"#
        case "GET /api/inventory": body = #"{"devices":[{"id":"2","name":"TV","commands":["OK"]}]}"#
        case "POST /api/activity", "POST /api/poweroff": break
        case "GET /api/activity": body = off ? #"{"activity":"-1","state":0}"# : #"{"activity":"1","state":2}"#
        case "GET /api/rf/status": body = #"{"slots":[{"slot":0,"model":"elite","active":true}]}"#
        case "GET /api/bt-status":
            body = paired ? #"{"bd_remote":{"addr":"11:22:33:44:55:66"}}"# : #"{"enabled":true}"#
        case "POST /api/bt-bd-remote", "POST /api/ir-send": break
        default: code = 404
        }
        if route == "POST /api/ir-send" {
            switch url.host {
            case "expired.invalid": code = 401
            case "operator.invalid": code = 403
            case "offline.invalid": code = 503
            default: break
            }
        }
        let response = HTTPURLResponse(url: url, statusCode: code, httpVersion: nil, headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data(body.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
}

@MainActor
final class SessionTests: XCTestCase {
    private func makeSession() -> Session {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [Fixture.self]
        return Session(defaults: UserDefaults(suiteName: UUID().uuidString)!, transport: URLSession(configuration: config))
    }

    private func waitUntil(_ condition: () -> Bool) async throws {
        for _ in 0..<300 {
            if condition() { return }
            try await Task.sleep(for: .milliseconds(10))
        }
        XCTFail("Timed out waiting for fixture")
    }

    func testSignInCommandPairAndLeave() async throws {
        Fixture.lock.withLock { Fixture.routes = [] }
        let hub = makeSession()
        hub.connect("locked.local")
        try await waitUntil { !hub.working }
        XCTAssertTrue(hub.needsLogin)
        XCTAssertTrue(hub.recent.isEmpty)
        hub.login("admin", "fixture")
        try await waitUntil { !hub.working }
        XCTAssertEqual(hub.recent, ["http://locked.local:8089"])
        XCTAssertEqual(hub.running?.name, "Movie")
        XCTAssertEqual(hub.targets.map(\.id), ["2"])
        XCTAssertEqual(hub.remotes.first?.model, "elite")
        hub.send("2", "OK")
        try await waitUntil { Fixture.lock.withLock { Fixture.routes.contains("POST /api/ir-send") } }
        XCTAssertEqual(hub.bluetooth?.paired, false)
        hub.pair()
        try await waitUntil { !hub.pairing }
        XCTAssertEqual(hub.bluetooth?.paired, true)
        hub.leave()
        try await waitUntil { Fixture.lock.withLock { Fixture.routes.contains("POST /api/auth/logout") } }
        XCTAssertNil(hub.status)
        XCTAssertTrue(hub.devices.isEmpty)
    }

    func testCommandFailuresKeepTheirDistinctRecoveryPaths() async throws {
        for (host, prompt) in [("expired.invalid", "Sign in again"), ("operator.invalid", "Administrator required"),
                               ("offline.invalid", "Hub unavailable")] {
            let hub = makeSession()
            hub.connect(host)
            try await waitUntil { !hub.working }
            hub.login("admin", "fixture")
            try await waitUntil { !hub.working }
            hub.send("2", "OK")
            try await waitUntil { hub.problem != nil }
            XCTAssertTrue(hub.problem?.hasPrefix(prompt) == true)
            XCTAssertEqual(hub.needsLogin, host == "expired.invalid")
            XCTAssertEqual(hub.offline, host == "offline.invalid")
            XCTAssertEqual(hub.status == nil, host == "expired.invalid")
            hub.leave()
        }
    }

    func testOpenHubAndForget() async throws {
        let hub = makeSession()
        hub.connect("open.local:8089")
        try await waitUntil { !hub.working }
        XCTAssertFalse(hub.needsLogin)
        XCTAssertEqual(hub.status?.name, "Cinema")
        hub.device = hub.devices.first
        hub.switchActivity(nil)
        try await waitUntil { !hub.working }
        XCTAssertNil(hub.running)
        XCTAssertNil(hub.device)
        hub.switchActivity(hub.activities.first)
        try await waitUntil { !hub.working }
        XCTAssertEqual(hub.running?.id, "1")
        hub.forget(hub.origin)
        XCTAssertTrue(hub.recent.isEmpty)
    }

    func testRejectsEmbeddedCredentials() {
        let hub = makeSession()
        hub.connect("http://u:p@host.local")
        XCTAssertNotNil(hub.problem)
        XCTAssertTrue(hub.recent.isEmpty)
    }
}
