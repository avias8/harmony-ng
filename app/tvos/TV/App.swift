import SwiftUI
import AppleHubKit

@main
struct HarmonyTV: App {
    var body: some Scene {
        WindowGroup {
            Root()
            #if DEBUG
                .task { force() }
            #endif
        }
    }

    #if DEBUG
    /// Nothing in the app chooses: the Apple TV's appearance setting does. Tests ask for one.
    private func force() {
        let args = ProcessInfo.processInfo.arguments
        let style: UIUserInterfaceStyle = args.contains("-day") ? .light : args.contains("-night") ? .dark : .unspecified
        // On the window, so that pages on top of others get it too.
        for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
            scene.windows.forEach { $0.overrideUserInterfaceStyle = style }
        }
    }
    #endif
}

let sky = Look.adapt(Color(red: 0.00, green: 0.43, blue: 0.70), Color(red: 0.22, green: 0.74, blue: 0.97))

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
    @State private var room = Room()
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        ZStack {
            Look.base.ignoresSafeArea()
            if let hub = session.hub {
                Dashboard(hub: hub).transition(.opacity)
            } else {
                PickerScreen().task { await room.show(.living, scheme) }.transition(.opacity.combined(with: .scale(scale: 1.02)))
            }
        }
        .animation(.easeInOut(duration: 0.35), value: session.hub == nil)
        .environment(session)
        .environment(room)
        .alert("Harmony-NG", isPresented: Binding(get: { session.message != nil }, set: { if !$0 { session.message = nil } })) {
            Button("OK") {}
        } message: { Text(session.message ?? "") }
    }
}

struct PickerScreen: View {
    @Environment(Session.self) var model
    @StateObject private var discovery = HubDiscovery()
    @State private var login = HubLogin()
    private enum Field { case username, password, signIn }
    @FocusState private var focus: Field?
    @FocusState private var typing: Bool
    @Namespace private var loginScope
    @Environment(\.resetFocus) private var resetFocus
    @State private var host = ""

    private func signIn(remember: Bool) {
        guard login.isComplete, !model.busy else { return }
        let submitted = login
        let address = model.address
        login.password = ""
        Task { await model.connect(address, username: submitted.username, password: submitted.password, remember: remember) }
    }

    private var addresses: [String] {
        model.saved + Set(discovery.results.values).subtracting(model.saved).sorted()
    }

    private var connecting: some View {
        VStack(spacing: 22) {
            ProgressView().scaleEffect(1.3)
            Text("Connecting…").font(.system(size: 30, weight: .semibold))
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Look.base.opacity(0.82), in: RoundedRectangle(cornerRadius: Look.card, style: .continuous))
        .transition(.opacity)
    }

    private var hubList: some View {
        VStack(alignment: .leading, spacing: 24) {
            HStack(spacing: 18) {
                Text("Choose a Hub").font(.system(size: 44, weight: .bold))
                Spacer()
                ProgressView()
                Text("Looking on your network").font(.system(size: 24)).foregroundStyle(Look.quiet)
            }
            if addresses.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    Text("No Hub found yet").font(.system(size: 31, weight: .semibold))
                    Text("Check that the Hub has power and is on the same network as this Apple TV, or enter its address.")
                        .font(.system(size: 26)).foregroundStyle(Look.quiet)
                }.padding(.vertical, 16)
            } else {
                ScrollView {
                    VStack(spacing: 14) { ForEach(addresses, id: \.self) { hubRow($0) } }
                        .padding(.vertical, 12).padding(.horizontal, 18)
                }
                .scrollIndicators(.hidden)
                .frame(height: min(CGFloat(addresses.count) * 118 + 10, 380))
                .padding(.horizontal, -18)
            }
            Divider()
            HStack(spacing: 22) {
                TextField("IP address or host name", text: $host, prompt: hint("IP address or host name")).keyboardType(.URL).autocorrectionDisabled()
                    .focused($typing).paper(focused: typing)
                Button("Connect") { Task { await model.connect(host) } }
                    .buttonStyle(ActionButton(prominent: true)).disabled(host.isEmpty)
            }.focusSection()
        }
    }

    /// A grey that reads on the field and on the white one it becomes with focus.
    private func hint(_ text: String) -> Text { Text(text).foregroundStyle(Look.adapt(Color(white: 0.22), Color(white: 0.50))) }

    /// The system draws the hint of a password field too pale to read by day, whatever its colour.
    private func caption(_ text: String) -> some View {
        Text(text).font(.system(size: 25, weight: .semibold)).foregroundStyle(Look.quiet)
            .padding(.leading, 6).padding(.bottom, -14).accessibilityHidden(true)
    }

    private func short(_ address: String) -> String { address.replacingOccurrences(of: "http://", with: "") }

    private func hubRow(_ address: String) -> some View {
        let name = discovery.results.first { $0.value == address }?.key
        let memory = discovery.ramLabel(for: address)
        let known = model.saved.contains(address)
        return HStack(spacing: 30) {
            Button { Task { await model.connect(address) } } label: {
                HStack(spacing: 22) {
                    Glyph(symbol: "wifi.router.fill", tint: name == nil ? Color(white: 0.45) : sky, size: 60)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(name ?? short(address)).font(.system(size: 31, weight: .semibold)).lineLimit(1)
                        Text(name == nil ? (known ? "Used before" : memory)
                                         : [short(address), memory].filter { $0 != "RAM unknown" }.joined(separator: " · "))
                            .font(.system(size: 24)).opacity(0.66).lineLimit(1).minimumScaleFactor(0.8)
                    }
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right").font(.system(size: 22, weight: .bold)).opacity(0.5)
                }
            }
            .buttonStyle(HubRow())
            .accessibilityLabel(name ?? address)
            if known {
                Button { Task { await model.forget(address) } } label: { Image(systemName: "trash") }
                    .buttonStyle(KeyButton(size: CGSize(width: 76, height: 76)))
                    .accessibilityLabel("Forget " + address)
            }
        }
    }

    private var loginForm: some View {
        VStack(alignment: .leading, spacing: 22) {
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Sign in").font(.system(size: 44, weight: .bold))
                    Text(model.address).font(.system(size: 26, weight: .medium)).foregroundStyle(Look.quiet).lineLimit(1)
                }
                Spacer()
                HubPasswordButton(origin: model.address, login: $login) {
                    focus = login.isComplete ? .signIn : .username
                } onFailure: { model.message = $0 }
                .buttonStyle(ActionButton())
            }
            // Keep these adjacent native fields for Remote / Continuity Keyboard.
            caption("Username")
            TextField("Username", text: $login.username, prompt: hint("Username"))
                .paper(focused: focus == .username).textContentType(.username).autocorrectionDisabled().textInputAutocapitalization(.never)
                .focused($focus, equals: .username)
                .submitLabel(.next).onSubmit { focus = login.isComplete ? .signIn : .password }
            caption("Password")
            SecureField("Password", text: $login.password, prompt: hint("Password"))
                .paper(focused: focus == .password).textContentType(.password)
                .focused($focus, equals: .password)
                .prefersDefaultFocus(!login.username.isEmpty, in: loginScope)
                .submitLabel(.done).onSubmit {
                    if login.isComplete { focus = .signIn }
                }
            Button { signIn(remember: true) } label: {
                Label("Sign in and remember", systemImage: "key.fill")
            }
            .buttonStyle(ActionButton(prominent: true, wide: true))
            .focused($focus, equals: .signIn)
            .disabled(!login.isComplete)
            HStack(spacing: 22) {
                Button("Sign in once") { signIn(remember: false) }.disabled(!login.isComplete)
                Button("Choose another Hub") { login = HubLogin(); model.needsLogin = false }
            }.buttonStyle(ActionButton(wide: true))
            VStack(alignment: .leading, spacing: 8) {
                Label("Anyone using this Apple TV can reopen a remembered Hub with your permissions.", systemImage: "person.2.fill")
                if !model.address.lowercased().hasPrefix("https://") {
                    Label("This Hub uses unencrypted HTTP. Sign in only on a trusted network.", systemImage: "lock.open.fill")
                }
            }.font(.system(size: 24)).foregroundStyle(Look.quiet)
        }
    }

    var body: some View {
        HStack(spacing: 110) {
            VStack(alignment: .leading, spacing: 16) {
                Spacer()
                Text("Harmony-NG").font(.system(size: 100, weight: .bold)).tracking(-2.4).fixedSize()
                Text("Everything in the room, from one place.").font(.system(size: 32, weight: .medium)).foregroundStyle(Look.quiet)
                Text("By iranl and contributors").font(.system(size: 24)).foregroundStyle(Look.faint)
            }
            .shadow(color: Look.halo(0.4), radius: 18)
            .frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 30)
            Group {
                if model.needsLogin { loginForm } else { hubList }
            }
            .focusScope(loginScope).disabled(model.busy)
            .padding(44).frame(width: 900)
            .background(Look.scrim(0.42), in: RoundedRectangle(cornerRadius: 44, style: .continuous))
            .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 44, style: .continuous))
            .glassEdge(44)
            .overlay { if model.busy { connecting } }
            .animation(Look.settle, value: model.needsLogin)
        }
        .background { Backdrop(sharp: true, dim: 0.12) }
        .onChange(of: model.needsLogin && !model.busy, initial: true) { _, ready in
            // Do not steal focus on every keystroke or when a remote fill updates both fields.
            if ready { resetFocus(in: loginScope) }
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

private struct HubRow: ButtonStyle {
    @Environment(\.isFocused) private var focused
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .padding(.horizontal, 22).frame(height: 100)
            .foregroundStyle(focused ? Look.onPlate : Look.ink)
            .plate(focused ? Look.plate : Look.surface, radius: Look.row, lifted: focused)
            .scaleEffect(configuration.isPressed ? 0.98 : focused ? 1.02 : 1)
            .animation(Look.lift, value: focused)
    }
}
