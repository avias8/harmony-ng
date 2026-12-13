import Foundation
import Combine
import AppleHubKit

enum Panel: String, CaseIterable {
    case activities = "Activities", devices = "Devices", remotes = "Remotes"
}

@MainActor
final class Session: ObservableObject {
    @Published var panel = Panel.activities
    @Published var device: Device?
    @Published private(set) var status: HubStatus?
    @Published private(set) var needsLogin = false
    @Published private(set) var working = false
    @Published private(set) var recent: [String]
    @Published private(set) var activities: [Activity] = []
    @Published private(set) var devices: [Device] = []
    @Published private(set) var remotes: [Remote] = []
    @Published private(set) var bluetooth: BluetoothStatus?
    @Published private(set) var mapping: RemoteMapping?
    @Published private(set) var current: ActivityState?
    @Published private(set) var pairing = false
    @Published var problem: String?
    @Published var offline = false
    private var client: HubClient?
    private let defaults: UserDefaults
    private let transport: URLSession
    private var sending: Task<Void, Never>?
    private var revision = 0
    private var lastKey: (id: String, command: String, time: ContinuousClock.Instant)?

    init(defaults: UserDefaults = .standard, transport: URLSession = URLSession(configuration: .ephemeral)) {
        self.defaults = defaults
        self.transport = transport
        recent = defaults.stringArray(forKey: "recent") ?? []
    }

    var origin: String { client?.origin.absoluteString ?? "" }
    var running: Activity? {
        guard current?.state == 2 else { return nil }
        return activities.first { $0.id == current?.id }
    }
    var targets: [Device] {
        if let device { return [device] }
        return running?.deviceIDs.compactMap { id in devices.first { $0.id == id } } ?? []
    }

    func forget(_ address: String) {
        recent.removeAll { $0 == address }
        defaults.set(recent, forKey: "recent")
    }

    func connect(_ address: String) {
        guard !working else { return }
        do {
            client = try HubClient(address: address, session: transport)
            load()
        } catch { problem = HubError.message(for: error) }
    }

    func login(_ username: String, _ password: String) {
        load(credentials: (username, password))
    }

    // Optional capabilities can be missing, but a rejected grant ends the session.
    private func optionalRead<T>(_ read: () async throws -> T) async throws -> T? {
        do { return try await read() }
        catch HubError.unauthorized { throw HubError.unauthorized }
        catch { return nil }
    }

    func load(credentials: (String, String)? = nil) {
        guard let client, !working else { return }
        working = true
        revision += 1
        Task {
            defer { if self.client === client { working = false } }
            do {
                if let (name, password) = credentials {
                    try await client.login(username: name, password: password)
                }
                let info = try await client.status(includeLegacyRAM: true)
                let list = try await client.activities()
                let inventory = try await client.devices()
                let state = try await client.currentActivity()
                guard self.client === client else { return }
                activities = list
                devices = inventory
                device = inventory.first { $0.id == device?.id }
                current = state
                offline = false
                needsLogin = false
                status = info
                recent = [origin] + recent.filter { $0 != origin }.prefix(4)
                defaults.set(recent, forKey: "recent")
                let slots = try await optionalRead { try await client.remotes() }
                let bt = try await optionalRead { try await client.bluetooth() }
                var layout: RemoteMapping?
                if let slot = slots?.first(where: \.hasScreen) {
                    layout = try await optionalRead { try await client.mapping(slot: slot.id) }
                }
                guard self.client === client else { return }
                remotes = slots ?? []
                bluetooth = bt
                mapping = layout
            } catch {
                guard self.client === client else { return }
                if error as? HubError == .unauthorized {
                    if status != nil { fail(error, on: client); return }
                    needsLogin = true
                    status = nil
                    if credentials != nil { problem = "Check your Hub username and password." }
                } else { problem = HubError.message(for: error) }
            }
        }
    }

    func leave() {
        let old = client
        client = nil
        sending?.cancel()
        sending = nil
        lastKey = nil
        status = nil
        device = nil
        current = nil
        mapping = nil
        activities = []
        devices = []
        bluetooth = nil
        remotes = []
        working = false
        pairing = false
        needsLogin = false
        offline = false
        panel = .activities
        revision += 1
        let stamp = revision
        Task {
            do { try await old?.logout() }
            catch {
                if client == nil && stamp == revision {
                    problem = "Signed out here. The Hub didn’t confirm sign-out."
                }
            }
        }
    }

    private func fail(_ error: Error, on source: HubClient) {
        guard client === source else { return }
        if error as? HubError == .unauthorized {
            let address = origin
            leave()
            client = try? HubClient(address: address, session: transport)
            needsLogin = true
        }
        if HubError.isUnavailable(error) { markOffline() }
        problem = HubError.message(for: error)
    }

    private func markOffline() {
        revision += 1
        sending?.cancel()
        sending = nil
        lastKey = nil
        offline = true
    }

    func monitor() async {
        guard let client else { return }
        while !Task.isCancelled, self.client === client {
            let stamp = revision
            if !working {
                do {
                    let state = try await client.currentActivity()
                    guard self.client === client, !Task.isCancelled else { return }
                    if stamp == revision {
                        current = state
                        offline = false
                    }
                    if panel == .remotes && !pairing {
                        let bt = try await optionalRead { try await client.bluetooth() }
                        if self.client === client && !pairing && !Task.isCancelled { bluetooth = bt }
                    }
                } catch {
                    guard !Task.isCancelled, self.client === client else { return }
                    if error as? HubError == .unauthorized { fail(error, on: client); return }
                    if error as? HubError == .http(403) { fail(error, on: client); return }
                    markOffline()
                }
            }
            try? await Task.sleep(for: .milliseconds(current?.transitioning == true ? 550 : 2500))
        }
    }

    func switchActivity(_ activity: Activity?) {
        guard let client, !offline, !working, current?.transitioning != true else { return }
        working = true
        revision += 1
        Task {
            defer { if self.client === client { working = false } }
            do {
                if let activity { try await client.start(activityID: activity.id) }
                else { try await client.powerOff() }
                guard self.client === client else { return }
                device = nil
                let state = try await client.currentActivity()
                if self.client === client { current = state }
            } catch { fail(error, on: client) }
        }
    }

    func send(_ id: String, _ command: String) {
        guard let client, !offline, !needsLogin else { return }
        let previous = sending
        let stamp = revision
        let selection = device?.id
        let state = current
        let deadline = ContinuousClock.now.advanced(by: .seconds(1))
        sending = Task {
            await previous?.value
            // Leave room for the Hub's duplicate filter on double taps.
            if let lastKey, lastKey.id == id, lastKey.command == command {
                try? await Task.sleep(until: lastKey.time.advanced(by: .milliseconds(130)), clock: .continuous)
            }
            guard !Task.isCancelled, self.client === client, revision == stamp,
                  device?.id == selection, current == state, .now < deadline else { return }
            lastKey = (id, command, .now)
            do { try await client.send(deviceID: id, command: command) }
            catch { fail(error, on: client) }
        }
    }

    func pair() {
        guard let client, !offline, !pairing, status?.isAdmin == true, bluetooth?.enabled == true,
              bluetooth?.paired == false, bluetooth?.pairing == false else { return }
        pairing = true
        Task {
            defer { if self.client === client { pairing = false } }
            do {
                try await client.pairPS3()
                for _ in 0..<16 {
                    try await Task.sleep(for: .seconds(1))
                    guard self.client === client else { return }
                    let bt = try await client.bluetooth()
                    guard self.client === client else { return }
                    bluetooth = bt
                    if bt.paired { return }
                }
                problem = "No registration received. Hold START and ENTER and try again."
            } catch HubError.http(404) {
                if self.client === client { problem = "This Hub firmware lacks the PS3 BD input bridge." }
            } catch { fail(error, on: client) }
        }
    }
}
