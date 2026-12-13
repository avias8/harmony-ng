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
    var saved = UserDefaults.standard.stringArray(forKey: "hubs") ?? []

    func connect(_ input: String, username: String = "", password: String = "") async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        address = input
        do {
            let api = try HubClient(address: input)
            if needsLogin { try await api.login(username: username, password: password) }
            do {
                let info = try await api.status()
                activities = try await api.activities()
                devices = try await api.devices()
                client = api
                hub = info
                needsLogin = false
                address = api.origin.absoluteString
                #if DEBUG
                if ProcessInfo.processInfo.arguments.contains("-fixture") { return }
                #endif
                saved = Array(([address] + saved.filter { $0 != address }).prefix(8))
                UserDefaults.standard.set(saved, forKey: "hubs")
            } catch {
                try? await api.logout()
                throw error
            }
        } catch HubError.unauthorized {
            if needsLogin { message = "Sign-in failed. Check your username and password." }
            needsLogin = true
        } catch { message = error.localizedDescription }
    }

    func forget(_ address: String) {
        saved.removeAll { $0 == address }
        UserDefaults.standard.set(saved, forKey: "hubs")
    }

    func leave() {
        let old = client
        client = nil
        hub = nil
        savedMessage = nil
        remotes = []
        bluetooth = nil
        rfError = nil
        btError = nil
        Task { try? await old?.logout() }
    }

    func handle(_ error: Error, from api: HubClient) {
        guard client === api, !Task.isCancelled else { return }
        if error as? HubError == .unauthorized {
            leave()
            needsLogin = true
        }
        message = error.localizedDescription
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
        } catch { if client === api { rfError = error.localizedDescription } }
        do {
            let state = try await api.bluetooth()
            guard client === api else { return }
            bluetooth = state
            btError = nil
        } catch { if client === api { btError = error.localizedDescription } }
    }
}
