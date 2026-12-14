import AppleHubKit
import SwiftUI
import WatchKit

struct HubPicker: View {
    @Environment(WatchSession.self) private var model
    @State private var removing: String?
    @State private var checks = [String:String]()
    @State private var checking = false

    var body: some View {
        Group {
            if model.recent.isEmpty {
                AddHub()
            } else {
                List {
                    ForEach(model.recent, id: \.self) { origin in
                        Button {
                            Task { await model.connect(origin) }
                        } label: {
                            VStack(alignment: .leading) {
                                Text(model.access.name(for: origin) ?? "Harmony Hub").font(.headline)
                                Text(origin).font(.caption2).foregroundStyle(.secondary)
                                if let check = checks[origin] { Text(check).font(.caption).foregroundStyle(Color.sky) }
                            }
                        }
                        .swipeActions {
                            Button("Forget", systemImage: "trash", role: .destructive) { removing = origin }
                        }
                    }
                    Button(checking ? "Checking…" : "Check saved Hubs", systemImage: "wifi") {
                        checking = true
                        checks = [:]
                    }
                    .disabled(checking)
                    .task(id: checking) {
                        guard checking else { return }
                        await withTaskGroup(of: (String, String).self) { group in
                            for origin in model.recent {
                                group.addTask { (origin, await HubLookup.check(origin)) }
                            }
                            for await (origin, result) in group where !Task.isCancelled {
                                checks[origin] = result
                            }
                        }
                        checking = false
                    }
                    NavigationLink { AddHub() } label: {
                        Label("Add Hub", systemImage: "plus")
                            .foregroundStyle(Color.sky)
                    }
                }
                .navigationTitle("Hubs")
                .confirmationDialog("Forget this Hub?", isPresented: Binding(
                    get: { removing != nil }, set: { if !$0 { removing = nil } }
                ), presenting: removing) { address in
                    Button("Forget Hub", role: .destructive) {
                        Task { await model.remove(address, forget: true) }
                    }
                } message: { address in Text(address) }
            }
        }
    }
}

private struct AddHub: View {
    @Environment(WatchSession.self) private var model
    @State private var address = ""
    @State private var byID = false
    @State private var checking = false
    @State private var result: String?
    private var endpoint: String? { byID ? HubLookup.host(address) : address }

    var body: some View {
        ScrollView {
            VStack(spacing: 6) {
                Image("harmony-hub")
                    .resizable().scaledToFit().frame(height: WKInterfaceDevice.current().screenBounds.width < 180 ? 38 : 51)
                    .shadow(color: .sky.opacity(0.7), radius: 16, y: -5)
                    .accessibilityHidden(true)
                TextField(byID ? "Hub ID" : "Hub IP or name", text: $address)
                    .textContentType(.URL)
                    .autocorrectionDisabled()
                    .accessibilityLabel("Hub address")
                if byID, let endpoint { Text(endpoint).font(.caption2) }
                Button("Connect") {
                    if let endpoint { Task { await model.connect(endpoint) } }
                }
                    .disabled(checking || endpoint == nil || address.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    .buttonStyle(.borderedProminent)
                    .tint(Color.sky)
                    .foregroundStyle(.black)
                Toggle("Use Hub ID", isOn: $byID)
                Button(checking ? "Checking…" : "Check address") { checking = true }
                    .disabled(checking || endpoint == nil || address.isEmpty)
                    .task(id: checking) {
                        guard checking, let endpoint else { return }
                        let reply = await HubLookup.check(endpoint)
                        guard !Task.isCancelled, self.endpoint == endpoint else { return }
                        result = reply
                        checking = false
                    }
                if let result { Text(result).font(.footnote).foregroundStyle(Color.sky) }
                Text("Use your Hub’s address on trusted Wi-Fi. HTTP uses port 8089 and is unencrypted.")
                    .font(.footnote).foregroundStyle(.secondary)
            }
        }
        .navigationTitle("Harmony-NG")
        .onChange(of: address) { _, _ in checking = false; result = nil }
        .onChange(of: byID) { _, _ in checking = false; result = nil }
    }
}

struct SignInView: View {
    let origin: String
    @Environment(WatchSession.self) private var model
    @State private var login = HubLogin()
    @State private var reveal = false
    @State private var help = false
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 8) {
                if let name = model.access.name(for: origin) { Text(name).bold() }
                Text(origin).font(.footnote).foregroundStyle(Color.sky)
                if URL(string: origin)?.scheme?.lowercased() == "http" {
                    Text("Unencrypted HTTP. Use trusted Wi-Fi only.")
                        .font(.caption2).foregroundStyle(.orange)
                }
                HubPasswordButton(origin: origin, login: $login, onFill: { reveal = false }) { _ in
                    help = true
                }
                TextField("Username", text: $login.username)
                    .textContentType(.username)
                    .autocorrectionDisabled()
                    .accessibilityLabel("Username")
                if reveal {
                    TextField("Password", text: $login.password)
                        .textContentType(.password)
                        .autocorrectionDisabled()
                        .privacySensitive()
                } else {
                    SecureField("Password", text: $login.password)
                        .textContentType(.password)
                }
                Toggle("Show password", isOn: $reveal).font(.footnote)
                Button("Sign in & remember") { submit(remember: true) }
                    .buttonStyle(.borderedProminent)
                    .tint(Color.sky)
                    .foregroundStyle(.black)
                    .disabled(!login.isComplete)
                Button("Sign in once") { submit(remember: false) }
                    .disabled(!login.isComplete)
                Text("Remember saves access on this watch. Use a stable Hub address.")
                    .font(.caption2).foregroundStyle(.secondary)
                Button("Password help") { help = true }
                Button("Change Hub") { model.leave() }
            }
        }
        .navigationTitle("Sign in")
        .sheet(isPresented: $help) {
            ScrollView {
                VStack(alignment: .leading, spacing: 8) {
                    Text("Password manager").font(.headline)
                    Text("Save a separate login for each Hub. Add this URL to each entry.")
                    Text(verbatim: hubPasswordSite).foregroundStyle(Color.sky)
                    Text("Check that the login matches this Hub before signing in. You can also type your password.")
                }.font(.footnote)
            }
        }
        .onChange(of: scenePhase) { _, phase in
            if phase != .active { reveal = false }
            if phase == .background { login.password = "" }
        }
        .onDisappear { login = HubLogin(); reveal = false }
    }

    private func submit(remember: Bool) {
        guard login.isComplete, model.needsLogin, model.origin == origin else { return }
        let submitted = login
        login.password = ""
        reveal = false
        Task { await model.connect(origin, login: submitted, remember: remember) }
    }
}

struct HubSettings: View {
    @Environment(WatchSession.self) private var model
    @State private var confirm = false
    var body: some View {
        List {
            VStack(alignment: .leading, spacing: 4) {
                if let policy = model.hub?.policy { Text(policy.detail).font(.footnote) }
                Text(model.hub?.name ?? "Hub").font(.headline)
                Text(model.offline ? "Offline" : model.checking ? "Checking…" : "Connected")
                    .foregroundStyle(model.offline ? Color.orange : Color.sky)
                Text("Firmware " + (model.hub?.firmware ?? "Unknown")).font(.caption)
                Text(model.hub?.ramLabel ?? "RAM unknown").font(.caption).foregroundStyle(.secondary)
                Text(model.origin).font(.footnote).foregroundStyle(.secondary)
                if model.signedIn {
                    Label(model.remembered ? "Remembered" : "Signed in once", systemImage: "key.fill")
                        .font(.caption2).foregroundStyle(Color.sky)
                }
            }
            Button("Refresh", systemImage: "arrow.clockwise") { Task { await model.refresh() } }
            Button("Switch Hub", systemImage: "arrow.left.arrow.right") { model.leave() }
            if model.signedIn {
                Button("Sign out", systemImage: "rectangle.portrait.and.arrow.right", role: .destructive) {
                    confirm = true
                }
                .tint(.red)
            }
        }
        .disabled(model.busy)
        .navigationTitle("Hub")
        .confirmationDialog("Sign out of this Hub?", isPresented: $confirm, titleVisibility: .visible) {
            Button("Sign out", role: .destructive) {
                Task { await model.remove(model.origin, forget: false) }
            }
        }
    }
}

// Standalone watchOS cannot browse Bonjour services. Resolve only a user-supplied
// Hub ID through the firmware's hostname convention, or check known origins.
enum HubLookup {
    static func host(_ raw: String) -> String? {
        let id = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard (1...52).contains(id.utf8.count), id != "unknown", !id.hasPrefix("-"), !id.hasSuffix("-"),
              id.allSatisfy({ $0.isASCII && ($0.isNumber || $0.isLetter || $0 == "-") }) else { return nil }
        return "harmony-ng-\(id).local"
    }

    static func check(_ address: String) async -> String {
        do {
            // No Keychain lookup, saved grant, automatic login or configuration write.
            let api = try HubClient(address: address)
            let info = try await api.status()
            return [info.name, info.ramLabel, info.firmware].joined(separator: " · ")
        } catch HubError.unauthorized { return "Reachable · Sign-in required" }
        catch HubError.http(403) { return "Reachable · Restricted" }
        catch { return HubError.message(for: error) }
    }
}
