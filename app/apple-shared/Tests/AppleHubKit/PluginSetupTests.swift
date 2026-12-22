#if os(macOS)
import Foundation
import Testing
@testable import AppleHubKit

/// The host name picks the Hub's status. A write answers with the path it was sent to.
private final class SetupFixture: URLProtocol, @unchecked Sendable {
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}
    override func startLoading() {
        let url = request.url!
        var reply: [String: Any] = ["route": url.path, "method": request.httpMethod ?? ""]
        if url.path == "/api/status" {
            reply = ["hub_id": url.host == "moved.invalid" ? "other" : "unit",
                     "auth_enabled": url.host != "open.invalid",
                     "role": url.host == "user.invalid" ? "user" : "admin"]
        } else if request.httpMethod == "POST" {
            #expect(url.host == "admin.invalid", "A write went to a Hub that failed its check")
        }
        client?.urlProtocol(self, didReceive: HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: nil)!,
                            cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: try! JSONSerialization.data(withJSONObject: reply))
        client?.urlProtocolDidFinishLoading(self)
    }
}
private func hub(_ host: String, token: String? = "token") async throws -> HubClient {
    let config = URLSessionConfiguration.ephemeral
    config.protocolClasses = [SetupFixture.self]
    let client = try HubClient(address: "http://" + host, session: URLSession(configuration: config))
    if let token { await client.resumeSession(token: token) }
    return client
}
private let start = #"{"id":"lg-webos","action":"start","host":"tv.invalid"}"#
private let create = #"{"name":"TV","manufacturer":"","model":"Plugin","type":"plugin:roku-ecp","plugin":"roku-ecp","config":"{}","commands":"[]"}"#

@Test func pluginSetupUsesFixedRoutes() async throws {
    let client = try await hub("admin.invalid")
    let calls: [(PluginSetupRoute, String?, String)] = [
        (.plugins, nil, "/api/plugins"), (.inventory, nil, "/api/inventory"),
        (.pair, start, "/api/plugins/pair"), (.create, create, "/ir/new-device"),
        (.update, #"{"deviceId":"5","plugin":"roku-ecp","port":8060}"#, "/api/device-save"),
    ]
    for (route, body, path) in calls {
        let data = try await client.pluginSetup(route, unit: "unit", body: body.map { Data($0.utf8) })
        let reply = try JSONDecoder().decode([String: String].self, from: data)
        #expect(reply == ["route": path, "method": body == nil ? "GET" : "POST"])
    }
}

@Test func pluginSetupRefusesOtherBodies() async throws {
    let client = try await hub("admin.invalid")
    let calls: [(PluginSetupRoute, String?)] = [
        (.plugins, "{}"), (.pair, nil), (.pair, #"{"id":"../x","action":"start"}"#),
        (.pair, #"{"id":"x","action":"forget"}"#), (.pair, #"{"id":"x","action":"start","url":"y"}"#),
        (.create, create.replacingOccurrences(of: "plugin:roku-ecp", with: "plugin:other")),
        (.create, #"{"deviceId":"1","plugin":"x","type":"plugin:x","name":"y"}"#),
        (.update, #"{"deviceId":"5","plugin":"x"}"#), (.update, #"{"plugin":"x","port":1}"#),
        (.update, #"{"deviceId":"5","plugin":"x","config":{"port":1}}"#),
        (.update, #"{"deviceId":"5","plugin":"x","port":{"a":1}}"#),
        (.update, #"{"deviceId":"5","plugin":"x","commands":"[]"}"#),
    ]
    for (route, body) in calls {
        await #expect(throws: HubError.invalidAddress) {
            try await client.pluginSetup(route, unit: "unit", body: body.map { Data($0.utf8) })
        }
    }
}

@Test func pluginSetupChecksTheHubBeforeEachWrite() async throws {
    let moved = HubError.rejected("Hub changed. Select the Hub again before continuing.")
    for (host, expected) in [("moved.invalid", moved), ("open.invalid", moved), ("user.invalid", .http(403))] {
        let client = try await hub(host)
        await #expect(throws: expected) {
            try await client.pluginSetup(.pair, unit: "unit", body: Data(start.utf8))
        }
    }
    let signedOut = try await hub("admin.invalid", token: nil)
    await #expect(throws: HubError.unauthorized) {
        try await signedOut.pluginSetup(.inventory, unit: "unit")
    }
}
#endif
