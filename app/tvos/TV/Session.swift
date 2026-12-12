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
    var current: ActivityState?
    var mapping = RemoteMapping()
    var remotes: [Remote] = []
    var bluetooth: BluetoothStatus?
    var rfError: String?
    var btError: String?
    var message: String?
    var busy = false
    var needsLogin = false
    var address = ""
    var saved = UserDefaults.standard.stringArray(forKey: "hubs") ?? []
    var feedback = ""
    var playing = false
    private var queue: Task<Void, Never>?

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
                current = try await api.currentActivity()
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
        current = nil
        mapping = RemoteMapping()
        remotes = []
        bluetooth = nil
        rfError = nil
        btError = nil
        feedback = ""
        playing = false
        queue?.cancel()
        queue = nil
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

    func monitor() async {
        guard let api = client else { return }
        if hub?.isAdmin == true {
            Task {
                await loadRemotes(api)
                guard api === client else { return }
                let slot = remotes.first(where: \.hasScreen)?.id ?? remotes.first?.id ?? 1
                if let map = try? await api.mapping(slot: slot), api === client { mapping = map }
            }
        }
        while !Task.isCancelled && api === client {
            do {
                let state = try await api.currentActivity()
                guard api === client, !Task.isCancelled else { return }
                if !busy { current = state }
            } catch {
                handle(error, from: api)
                return
            }
            try? await Task.sleep(for: .seconds(current?.transitioning == true ? 1 : 3))
        }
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

    func change(_ activity: Activity?) async {
        guard let api = client, !busy else { return }
        busy = true
        defer { busy = false }
        do {
            if let activity { try await api.start(activityID: activity.id) }
            else { try await api.powerOff() }
            let state = try await api.currentActivity()
            if client === api { current = state }
        } catch { handle(error, from: api) }
    }

    func send(_ command: Command) {
        guard let api = client else { return }
        let previous = queue
        queue = Task {
            await previous?.value
            guard client === api, !Task.isCancelled else { return }
            do {
                try await api.send(deviceID: command.deviceID, command: command.name)
                if client === api { feedback = command.name }
            } catch { handle(error, from: api) }
        }
    }
}
