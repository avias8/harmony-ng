import AppleHubKit
import XCTest
@testable import HarmonyTV

// Every request is intercepted, including logout and revocation. The mock
// session and device token are deliberately accepted by only one origin.
private final class HubStub: URLProtocol, @unchecked Sendable {
    static let token = "pat_" + String(repeating: "1", count: 32)
    static let origin = "http://living.invalid:8089"
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}
    override func startLoading() {
        let url = request.url!
        let auth = request.value(forHTTPHeaderField: "Authorization")
        let mode = request.value(forHTTPHeaderField: "Test-Mode")
        var status = 200
        var json = #"{"ok":true}"#
        let admin = mode != "operator"
        let role = admin ? "admin" : "user"
        if !url.absoluteString.hasPrefix(Self.origin + "/") {
            XCTAssertNil(auth)
            status = 401
        } else if mode == "offline" {
            status = 503
        } else if mode == "open" && url.path == "/api/status" {
            XCTAssertNil(auth)
            json = #"{"hub_name":"Living Room","auth_enabled":false}"#
        } else if url.path == "/api/auth/token" {
            XCTAssertEqual(request.httpMethod, "POST")
            XCTAssertNil(auth)
            json = #"{"access_token":"temporary"}"#
        } else if (auth == nil && mode != "open") || mode == "revoked" {
            status = 401
        } else {
            switch url.path {
            case "/api/auth/tokens" where request.httpMethod == "POST":
                XCTAssertEqual(auth, "Bearer temporary")
                if mode == "expiredAtIssue" { status = 401; break }
                if mode == "legacy" { status = 404; break }
                if mode == "limit" { status = 409; break }
                json = #"{"id":"tok_1234abcd","token":"\#(Self.token)","role":"\#(role)"}"#
            case "/api/auth/tokens" where request.httpMethod == "DELETE":
                XCTAssertEqual(auth, "Bearer " + Self.token)
                XCTAssertEqual(url.query, "id=tok_1234abcd")
                // A distinct failure makes the test observe a revocation attempt.
                if mode == "deleteFailed" { status = 503 }
            case "/api/auth/logout":
                XCTAssertEqual(auth, "Bearer temporary")
            case "/api/auth/me": json = #"{"auth_enabled":true,"authenticated":true}"#
            case "/api/status":
                if mode == "resume" { XCTAssertEqual(auth, "Bearer " + Self.token) }
                json = #"{"hub_name":"Living Room","role":"\#(role)"}"#
            case "/api/system-info":
                XCTAssertTrue(admin)
                json = #"{"mem_total_kb":29000}"#
            case "/api/activities": json = #"{"activities":[]}"#
            case "/api/inventory": json = #"{"devices":[]}"#
            default: XCTFail("Unexpected route")
            }
        }
        let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: nil, headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data(json.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
}

@MainActor
final class SessionTests: XCTestCase {
    private let suite = UUID().uuidString
    private lazy var defaults = UserDefaults(suiteName: suite)!
    private lazy var vault = HubKeychain(service: "HarmonyTV-tests-" + suite)

    private func session(_ mode: String = "normal") -> Session {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [HubStub.self]
        config.httpAdditionalHeaders = ["Test-Mode": mode]
        let transport = URLSession(configuration: config)
        return Session(defaults: defaults, keychain: vault) { try HubClient(address: $0, session: transport) }
    }

    private func login(_ mode: String = "normal", remember: Bool = true) async -> Session {
        let app = session(mode)
        await app.connect("living.invalid")
        XCTAssertTrue(app.needsLogin)
        await app.connect(app.address, username: "fixture", password: "dummy", remember: remember)
        XCTAssertNotNil(app.hub)
        return app
    }

    override func tearDown() async throws {
        try await MainActor.run {
            defaults.removePersistentDomain(forName: suite)
            try vault.remove(HubStub.origin)
        }
    }

    func testRelaunchSwitchAndSignOut() async throws {
        let first = await login()
        XCTAssertNil(first.message)
        XCTAssertEqual(try vault.read(HubStub.origin)?.token, HubStub.token)
        XCTAssertEqual(Set(defaults.persistentDomain(forName: suite)!.keys), ["hubs", "resumeHub"])
        let app = session("resume")
        await app.resumeLastHub()
        XCTAssertEqual(app.hub?.isAdmin, true)
        app.leave()
        await app.resumeLastHub()
        XCTAssertNil(app.hub)
        XCTAssertNil(defaults.string(forKey: "resumeHub"))
        await app.connect(HubStub.origin)
        XCTAssertNotNil(app.hub)
        await app.signOut()
        XCTAssertNil(app.hub)
        XCTAssertNil(app.message)
        XCTAssertNil(try vault.read(HubStub.origin))
        XCTAssertTrue(app.saved.contains(HubStub.origin))
        await app.connect(HubStub.origin)
        XCTAssertTrue(app.needsLogin)
    }

    func testRejectedWhileRememberingDoesNotOpenDashboard() async throws {
        let app = session("expiredAtIssue")
        await app.connect(HubStub.origin, username: "fixture", password: "dummy", remember: true)
        XCTAssertTrue(app.needsLogin)
        XCTAssertNil(app.hub)
        XCTAssertNil(try vault.read(HubStub.origin))
        XCTAssertEqual(app.message, HubError.unauthorized.localizedDescription)
    }

    func testAdministratorOnlyActionPreservesAccess() async throws {
        let app = await login("operator")
        let api = try XCTUnwrap(app.client)
        app.handle(HubError.http(403), from: api)
        XCTAssertEqual(app.message, HubError.http(403).localizedDescription)
        XCTAssertFalse(app.needsLogin)
        XCTAssertTrue(app.client === api)
        XCTAssertNotNil(try vault.read(HubStub.origin))
    }

    func testOneTimeLogin() async throws {
        let app = await login(remember: false)
        XCTAssertNil(try vault.read(HubStub.origin))
        XCTAssertNil(defaults.string(forKey: "resumeHub"))
        app.leave()
        await app.connect(HubStub.origin)
        XCTAssertTrue(app.needsLogin)
    }

    func testOpenHubDoesNotCreateAccess() async throws {
        let app = session("open")
        await app.connect(HubStub.origin)
        XCTAssertNotNil(app.hub)
        XCTAssertFalse(app.hasLogin)
        XCTAssertNil(try vault.read(HubStub.origin))
        XCTAssertNil(defaults.string(forKey: "resumeHub"))
    }

    func testRejectedDuringUseRemovesRememberedAccess() async throws {
        let app = await login()
        let api = try XCTUnwrap(app.client)
        app.handle(HubError.unauthorized, from: api)
        XCTAssertTrue(app.needsLogin)
        XCTAssertNil(app.hub)
        XCTAssertNil(try vault.read(HubStub.origin))
        XCTAssertNil(defaults.string(forKey: "resumeHub"))
    }

    func testAccessIsBoundToTheExactOrigin() async throws {
        let app = await login("operator")
        XCTAssertEqual(app.hub?.isAdmin, false)
        app.leave()
        for other in ["http://living.invalid:8090", "https://living.invalid:8089", "bedroom.invalid"] {
            await session().connect(other)
        }
        XCTAssertNotNil(try vault.read(HubStub.origin))
    }

    func testOfflinePreservesAccessButRevocationClearsIt() async throws {
        _ = await login()
        let offline = session("offline")
        await offline.resumeLastHub()
        XCTAssertEqual(offline.message, HubError.unavailable)
        XCTAssertFalse(offline.needsLogin)
        XCTAssertNotNil(try vault.read(HubStub.origin))
        let revoked = session("revoked")
        await revoked.resumeLastHub()
        XCTAssertEqual(revoked.message, HubError.unauthorized.localizedDescription)
        XCTAssertTrue(revoked.needsLogin)
        XCTAssertNil(try vault.read(HubStub.origin))
        XCTAssertNil(defaults.string(forKey: "resumeHub"))
    }

    func testForgetEvenIfRevokeFails() async throws {
        _ = await login()
        let app = session("deleteFailed")
        await app.forget(HubStub.origin)
        XCTAssertTrue(app.saved.isEmpty)
        XCTAssertNil(try vault.read(HubStub.origin))
        XCTAssertNil(defaults.string(forKey: "resumeHub"))
        XCTAssertTrue(app.message?.contains("Couldn’t confirm") == true)
    }

    func testLegacySessionAndTokenLimit() async throws {
        let legacy = await login("legacy")
        XCTAssertEqual(try vault.read(HubStub.origin)?.token, "temporary")
        XCTAssertNotNil(legacy.message)
        await legacy.signOut()
        let limited = await login("limit")
        XCTAssertNotNil(limited.message)
        XCTAssertNil(try vault.read(HubStub.origin))
        XCTAssertNil(defaults.string(forKey: "resumeHub"))
    }
}
