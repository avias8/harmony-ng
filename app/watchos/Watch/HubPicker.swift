import AppleHubKit
import SwiftUI
import WatchKit

struct HubPicker: View {
    @Environment(WatchSession.self) private var model
    @State private var removing: String?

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
                            }
                        }
                        .swipeActions {
                            Button("Forget", systemImage: "trash", role: .destructive) { removing = origin }
                        }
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

    var body: some View {
        ScrollView {
            VStack(spacing: 6) {
                Image("harmony-hub")
                    .resizable().scaledToFit().frame(height: WKInterfaceDevice.current().screenBounds.width < 180 ? 38 : 51)
                    .shadow(color: .sky.opacity(0.7), radius: 16, y: -5)
                    .accessibilityHidden(true)
                TextField("Hub IP or name", text: $address)
                    .textContentType(.URL)
                    .autocorrectionDisabled()
                    .accessibilityLabel("Hub address")
                Button("Connect") { Task { await model.connect(address) } }
                    .disabled(address.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    .buttonStyle(.borderedProminent)
                    .tint(Color.sky)
                    .foregroundStyle(.black)
                Text("Use your Hub’s address on trusted Wi-Fi. HTTP uses port 8089 and is unencrypted.")
                    .font(.footnote).foregroundStyle(.secondary)
            }
        }
        .navigationTitle("Harmony-NG")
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
