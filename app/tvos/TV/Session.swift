import SwiftUI
import AppleHubKit

final class Discovery: NSObject, ObservableObject, NetServiceBrowserDelegate, NetServiceDelegate {
    @Published var results = [String: String]()
    private let browser = NetServiceBrowser()
    private var services = [NetService]()

    func start() {
        browser.delegate = self
        browser.searchForServices(ofType: "_harmony-ng._tcp.", inDomain: "local.")
    }
    func stop() {
        browser.stop()
        services.forEach { $0.stop() }
        services.removeAll()
        results.removeAll()
    }
    func netServiceBrowser(_ browser: NetServiceBrowser, didFind service: NetService, moreComing: Bool) {
        services.append(service)
        service.delegate = self
        service.resolve(withTimeout: 6)
    }
    func netServiceBrowser(_ browser: NetServiceBrowser, didRemove service: NetService, moreComing: Bool) {
        services.removeAll { $0 == service }
        results[service.name] = nil
    }
    func netServiceDidResolveAddress(_ sender: NetService) {
        if let host = sender.hostName, services.contains(sender) {
            results[sender.name] = "http://" + host.trimmingCharacters(in: CharacterSet(charactersIn: ".")) + ":\(sender.port)"
        }
    }
}

@MainActor @Observable
final class Session {
    var client: HubClient?
    var hub: HubStatus?
    var activities: [Activity] = []
    var devices: [Device] = []
    var remotes: [Remote] = []
    var bluetooth: BluetoothStatus?
    var rfError: String?
    var btError: String?
    var message: String?
    var busy = false
    var needsLogin = false
    var address = ""
    var saved: [String]
    private(set) var hasLogin = false
    private var remembered = false
    private var attemptedResume = false
    private let defaults: UserDefaults
    private let keychain: HubKeychain
    private let makeClient: (String) throws -> HubClient

    init(defaults: UserDefaults = .standard,
         keychain: HubKeychain = HubKeychain(service: "com.avias8.harmonyng.tv.hub"),
         makeClient: @escaping (String) throws -> HubClient = { try HubClient(address: $0) }) {
        self.defaults = defaults
        self.keychain = keychain
        self.makeClient = makeClient
        saved = defaults.stringArray(forKey: "hubs") ?? []
    }

    // Only try the explicitly remembered Hub once. Returning to the picker
    // after Switch Hub must not bounce straight back to the dashboard.
    func resumeLastHub() async {
        guard !attemptedResume, !busy, hub == nil, !needsLogin else { return }
        attemptedResume = true
        guard let origin = defaults.string(forKey: "resumeHub"), saved.contains(origin) else { return }
        await connect(origin, automatic: true)
    }

    private var accessGeneration = 0
    func connect(_ input: String, username: String? = nil, password: String = "",
                 remember: Bool = false, automatic: Bool = false, fixture: Bool = false) async {
        guard !busy, client == nil else { return }
        accessGeneration += 1
        busy = true
        defer { busy = false }
        var restoring = false
        do {
            let api = try makeClient(input)
            let origin = api.origin.absoluteString
            address = origin
            if let username {
                try await api.login(username: username, password: password)
            } else if !fixture, let access = try keychain.read(origin) {
                restoring = true
                await api.resumeSession(token: access.token)
            } else if automatic {
                defaults.removeObject(forKey: "resumeHub")
                return
            }

            let info: HubStatus
            do {
                info = try await api.status()
                let rows = try await api.activities()
                let inventory = try await api.devices()
                activities = rows
                devices = inventory
            } catch {
                // A network outage must not sign out a remembered Hub.
                if username != nil { try? await api.logout() }
                throw error
            }

            remembered = restoring
            if username != nil && remember && !fixture {
                remembered = await rememberAccess(api, isAdmin: info.isAdmin)
                // A rejected temporary grant cannot be used even for this launch.
                if await api.sessionToken() == nil {
                    activities = []
                    devices = []
                    message = HubError.unauthorized.localizedDescription
                    needsLogin = true
                    return
                }
            }
            hasLogin = restoring || username != nil
            client = api
            hub = info
            needsLogin = false
            guard !fixture else { return }
            let recent = [origin] + saved.filter { $0 != origin }
            // Keep remembered Hubs reachable for explicit removal.
            saved = Array(recent.prefix(8)) + recent.dropFirst(8).filter {
                (try? keychain.read($0) != nil) ?? true
            }
            defaults.set(saved, forKey: "hubs")
            defaults.set(remembered ? origin : nil, forKey: "resumeHub")
        } catch HubError.unauthorized {
            if restoring {
                message = HubError.unauthorized.localizedDescription
                clearRejectedAccess()
            }
            if username != nil { message = "Sign-in failed. Check your username and password." }
            needsLogin = true
        } catch { message = HubError.message(for: error) }
    }

    private func rememberAccess(_ api: HubClient, isAdmin: Bool) async -> Bool {
        let origin = api.origin.absoluteString
        do {
            let issued = try await api.createDeviceToken(name: "Harmony-NG · Apple TV", isAdmin: isAdmin)
            do {
                try keychain.add(HubAccess(token: issued.token, id: issued.id), for: origin)
            } catch {
                do {
                    try await api.revokeDeviceToken(id: issued.id)
                    message = "Signed in once. Keychain couldn’t save access on this Apple TV."
                } catch {
                    message = "Signed in once. Remove the unused Harmony-NG · Apple TV token in the Hub settings."
                }
                return false
            }
            try? await api.logout()
            await api.resumeSession(token: issued.token)
            return true
        } catch HubError.http(let code) where [404, 405, 501].contains(code) {
            if let token = await api.sessionToken() {
                do {
                    try keychain.add(HubAccess(token: token, id: nil), for: origin)
                    message = "This Hub supports temporary sessions only. Sign in again when the session expires."
                    return true
                } catch {
                    message = "Signed in once. Keychain couldn’t save access on this Apple TV."
                    return false
                }
            }
        } catch HubError.http(409) {
            message = "Signed in once. Check that Hub authentication is enabled and a free access token slot is available."
            return false
        } catch {
            // Creation may have succeeded on the Hub. Do not retry automatically.
        }
        message = "Signed in once. Couldn’t remember this Apple TV. Check your Hub’s access token settings."
        return false
    }

    private func clearRejectedAccess() {
        if defaults.string(forKey: "resumeHub") == address { defaults.removeObject(forKey: "resumeHub") }
        do { try keychain.remove(address) }
        catch { message = HubError.message(for: error) }
    }

    func forget(_ origin: String) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        do {
            let access = try keychain.read(origin)
            try keychain.remove(origin)
            saved.removeAll { $0 == origin }
            defaults.set(saved, forKey: "hubs")
            if defaults.string(forKey: "resumeHub") == origin { defaults.removeObject(forKey: "resumeHub") }
            if let access { await revoke(access, at: origin) }
        } catch { message = HubError.message(for: error) }
    }

    private func revoke(_ access: HubAccess, at origin: String) async {
        do {
            let api = try makeClient(origin)
            await api.resumeSession(token: access.token)
            if let id = access.id {
                try await api.revokeDeviceToken(id: id)
            } else {
                try await api.logout()
            }
        } catch {
            message = "Sign-in removed from this Apple TV. Couldn’t confirm removal on the Hub. Check its access tokens."
        }
    }

    func signOut() async {
        guard !busy else { return }
        let origin = address
        do {
            let stored = try keychain.read(origin)
            try keychain.remove(origin)
            leave()
            if let stored {
                busy = true
                defer { busy = false }
                await revoke(stored, at: origin)
            }
        } catch { message = HubError.message(for: error) }
    }

    func leave() {
        let old = client
        accessGeneration += 1
        let stamp = accessGeneration
        if !remembered {
            Task {
                do { try await old?.logout() }
                catch {
                    if stamp == accessGeneration && client == nil && !needsLogin {
                        message = "Signed out here. The Hub didn’t confirm sign-out."
                    }
                }
            }
        }
        defaults.removeObject(forKey: "resumeHub")
        hasLogin = false
        remembered = false
        client = nil
        hub = nil
        activities = []
        devices = []
        savedMessage = nil
        remotes = []
        bluetooth = nil
        rfError = nil
        btError = nil
    }

    func handle(_ error: Error, from api: HubClient) {
        guard client === api, !Task.isCancelled else { return }
        if error as? HubError == .unauthorized {
            if remembered { clearRejectedAccess() }
            leave()
            needsLogin = true
        }
        message = HubError.message(for: error)
    }

    var savedMessage: String?

    private func reload(_ api: HubClient) async throws {
        let updatedActivities = try await api.activities()
        let updatedDevices = try await api.devices()
        guard api === client else { return }
        activities = updatedActivities
        devices = updatedDevices
    }

    func refresh() async {
        guard let api = client, !busy else { return }
        busy = true
        defer { busy = false }
        savedMessage = nil
        do { try await reload(api) }
        catch { handle(error, from: api) }
    }

    func save(_ write: (HubClient) async throws -> Void) async -> Bool {
        guard let api = client, hub?.isAdmin == true, !busy else { return false }
        busy = true
        defer { busy = false }
        savedMessage = nil
        do {
            try await write(api)
        } catch {
            handle(error, from: api)
            return false
        }
        // A failed refresh must not offer a second POST for a new activity.
        do {
            try await reload(api)
            savedMessage = "Saved to Hub"
        } catch HubError.unauthorized {
            handle(HubError.unauthorized, from: api)
        } catch {
            message = "Saved to Hub. Refresh to see the latest settings."
        }
        return true
    }

    func loadRemotes(_ api: HubClient) async {
        do {
            let slots = try await api.remotes()
            guard client === api else { return }
            remotes = slots
            rfError = nil
        } catch HubError.unauthorized { handle(HubError.unauthorized, from: api); return }
        catch { if client === api { rfError = HubError.message(for: error) } }
        do {
            let state = try await api.bluetooth()
            guard client === api else { return }
            bluetooth = state
            btError = nil
        } catch HubError.unauthorized { handle(HubError.unauthorized, from: api) }
        catch { if client === api { btError = HubError.message(for: error) } }
    }
}
