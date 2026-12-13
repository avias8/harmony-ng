import SwiftUI
import AppleHubKit

@main
struct HarmonyTV: App {
    var body: some Scene {
        WindowGroup { Root().preferredColorScheme(.dark) }
    }
}

let sky = Color(red: 0.22, green: 0.74, blue: 0.97)

struct Root: View {
    @State private var session: Session = {
        #if DEBUG && targetEnvironment(simulator)
        if ProcessInfo.processInfo.arguments.contains("-loginFixture") {
            let suite = "HarmonyTV.loginFixture"
            let defaults = UserDefaults(suiteName: suite)!
            let keys = HubKeychain(service: suite)
            let origin = "http://127.0.0.1:18090"
            if ProcessInfo.processInfo.arguments.contains("-resetFixture") {
                defaults.removePersistentDomain(forName: suite)
                try? keys.remove(origin)
                defaults.set([origin], forKey: "hubs")
            }
            return Session(defaults: defaults, keychain: keys) { address in
                guard address == origin else { throw HubError.invalidAddress }
                return try HubClient(address: address)
            }
        }
        #endif
        return Session()
    }()
    var body: some View {
        ZStack {
            RadialGradient(colors: [Color(red: 0.075, green: 0.20, blue: 0.30),
                                    Color(red: 0.04, green: 0.055, blue: 0.09)],
                           center: .topLeading, startRadius: 0, endRadius: 1650).ignoresSafeArea()
            if let hub = session.hub {
                Dashboard(hub: hub)
            } else {
                PickerScreen()
            }
        }
        .environment(session)
        .alert("Harmony-NG", isPresented: Binding(get: { session.message != nil }, set: { if !$0 { session.message = nil } })) {
            Button("OK") {}
        } message: { Text(session.message ?? "") }
    }
}

struct PickerScreen: View {
    @Environment(Session.self) var model
    @StateObject private var discovery = Discovery()
    @State private var user = "admin"
    @State private var password = ""
    @State private var host = ""

    private func signIn(remember: Bool) {
        let secret = password
        password = ""
        Task { await model.connect(model.address, username: user, password: secret, remember: remember) }
    }

    var body: some View {
        HStack(spacing: 120) {
            VStack(spacing: 28) {
                Image("Mark").resizable().frame(width: 184, height: 184).clipShape(.circle)
                Text("Harmony-NG").font(.system(size: 74, weight: .bold, design: .rounded))
                Image("harmony-hub").resizable().scaledToFit().frame(width: 460, height: 240)
                Text("By iranl and contributors").font(.caption).foregroundStyle(.secondary)
            }.frame(width: 670)
            VStack(alignment: .leading, spacing: model.needsLogin ? 22 : 32) {
                Text(model.needsLogin ? "Sign in" : "Choose a Hub").font(.title)
                if model.needsLogin {
                    Text(model.address).foregroundStyle(sky)
                    if !model.address.lowercased().hasPrefix("https://") {
                        Text("This Hub uses unencrypted HTTP. Sign in only on a trusted network.").font(.callout)
                    }
                    TextField("Username", text: $user).textContentType(.username)
                    SecureField("Password", text: $password).textContentType(.password)
                    Text("Remembering this Hub lets anyone using this Apple TV reopen it with your permissions.")
                        .font(.caption).foregroundStyle(.secondary)
                    Button { signIn(remember: true) } label: {
                        Label("Sign in and remember", systemImage: "key.fill").frame(maxWidth: .infinity)
                    }
                    HStack(spacing: 28) {
                        Button("Sign in once") { signIn(remember: false) }
                        Button("Choose another Hub") { password = ""; model.needsLogin = false }
                    }.font(.system(size: 28, weight: .medium))
                } else {
                    let addresses = model.saved + Set(discovery.results.values).subtracting(model.saved).sorted()
                    if !addresses.isEmpty {
                        ScrollView {
                            VStack(spacing: 24) {
                                ForEach(addresses, id: \.self) { address in
                                    HStack(spacing: 24) {
                                        Button { Task { await model.connect(address) } } label: {
                                            Label(discovery.results.first { $0.value == address }?.key ?? address, systemImage: "network")
                                                .lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                                        }
                                        if model.saved.contains(address) {
                                            Button { Task { await model.forget(address) } } label: { Image(systemName: "minus.circle") }
                                                .accessibilityLabel("Forget " + address)
                                        }
                                    }
                                }
                            }.padding(22)
                        }.frame(maxHeight: 315)
                    }
                    Text("Enter the address of a Hub on your home network.").foregroundStyle(.secondary)
                    TextField("IP address or host name", text: $host).keyboardType(.URL).autocorrectionDisabled()
                    Button("Connect") { Task { await model.connect(host) } }.disabled(host.isEmpty)
                }
                if model.busy { ProgressView() }
            }.disabled(model.busy).frame(width: 790)
        }
        .onAppear {
            #if DEBUG && targetEnvironment(simulator)
            if ProcessInfo.processInfo.arguments.contains("-loginFixture") {
                Task { await model.resumeLastHub() }
                return
            }
            #endif
            #if DEBUG
            if ProcessInfo.processInfo.arguments.contains("-fixture") {
                if !ProcessInfo.processInfo.arguments.contains("Picker") {
                    Task { await model.connect("127.0.0.1:18089", fixture: true) }
                }
                return
            }
            if ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil { return }
            #endif
            discovery.start()
            Task { await model.resumeLastHub() }
        }
        .onDisappear { discovery.stop() }
    }
}
