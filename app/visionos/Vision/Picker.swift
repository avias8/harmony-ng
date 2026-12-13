import SwiftUI
import AppleHubKit

final class Discovery: NSObject, ObservableObject, NetServiceBrowserDelegate, NetServiceDelegate {
    private let browser = NetServiceBrowser()
    private var services: [String: NetService] = [:]
    @Published var nearby: [String: String] = [:]
    @Published var unavailable = false

    func start() {
        unavailable = false
        browser.delegate = self
        browser.searchForServices(ofType: "_harmony-ng._tcp.", inDomain: "local.")
    }

    func stop() {
        browser.stop()
        services.values.forEach { $0.stop() }
        services.removeAll()
        nearby.removeAll()
    }

    func netServiceBrowser(_ browser: NetServiceBrowser, didNotSearch errorDict: [String: NSNumber]) {
        unavailable = true
    }

    func netServiceBrowser(_ browser: NetServiceBrowser, didFind service: NetService, moreComing: Bool) {
        services[service.name] = service
        service.delegate = self
        service.resolve(withTimeout: 6)
    }

    func netServiceDidResolveAddress(_ sender: NetService) {
        guard let host = sender.hostName, sender.port > 0, services[sender.name] === sender else { return }
        nearby[sender.name] = "\(host.trimmingCharacters(in: CharacterSet(charactersIn: "."))):\(sender.port)"
    }

    func netServiceBrowser(_ browser: NetServiceBrowser, didRemove service: NetService, moreComing: Bool) {
        services.removeValue(forKey: service.name)?.stop()
        nearby.removeValue(forKey: service.name)
    }
}

struct HubPicker: View {
    @EnvironmentObject var hub: Session
    @StateObject private var discovery = Discovery()
    @State private var address = ""
    @State private var account = HubLogin()
    @FocusState private var focus: Field?
    enum Field { case address, username, password }

    var body: some View {
        HStack(spacing: 42) {
            VStack(spacing: 14) {
                Image("harmony-hub").resizable().scaledToFit().frame(width: 220)
                    .accessibilityHidden(true)
                Text("Harmony-NG").font(.largeTitle.bold())
                Text("By iranl and contributors").foregroundStyle(.secondary)
            }
            .frame(maxHeight: .infinity)
            .frame(width: 310)
            .background(.teal.opacity(0.12), in: .rect(cornerRadius: 36))
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    if hub.needsLogin {
                        Text("Sign in").font(.title)
                        Text(hub.origin).foregroundStyle(.secondary)
                        TextField("Username", text: $account.username)
                            .textContentType(.username).submitLabel(.next)
                            .focused($focus, equals: .username)
                            .onSubmit { focus = .password }
                        SecureField("Password", text: $account.password)
                            .textContentType(.password)
                            .focused($focus, equals: .password)
                            .onSubmit(login)
                        HStack {
                            Button("Back") { account = HubLogin(); hub.leave() }
                            HubPasswordButton(origin: hub.origin, login: $account, onFailure: { hub.problem = $0 })
                            Button("Sign in", action: login).buttonStyle(.borderedProminent)
                                .disabled(!account.isComplete)
                        }
                    } else {
                        Text("Choose a Hub").font(.title)
                        HStack {
                            TextField("Hub address or IP", text: $address)
                                .focused($focus, equals: .address)
                                .onSubmit { hub.connect(address) }
                            Button("Connect") { hub.connect(address) }
                                .buttonStyle(.borderedProminent).disabled(address.isEmpty)
                        }
                        Text("Use a trusted network. HTTP sends sign-in details in clear text.")
                            .font(.footnote).foregroundStyle(.secondary)
                        if !hub.recent.isEmpty {
                            Text("Recent").font(.headline)
                            ForEach(hub.recent, id: \.self) { origin in
                                HStack {
                                    choice(origin, origin)
                                    Button("Forget", systemImage: "xmark") { hub.forget(origin) }
                                        .labelStyle(.iconOnly)
                                }
                            }
                        }
                        Text("Nearby").font(.headline)
                        ForEach(discovery.nearby.keys.sorted(), id: \.self) { name in
                            if let host = discovery.nearby[name] { choice(name, host) }
                        }
                        if discovery.nearby.isEmpty {
                            Text(discovery.unavailable ? "Allow Local Network access in Settings or enter an address." : "Looking for Hubs on your network…")
                                .foregroundStyle(.secondary)
                        }
                    }
                    if hub.working { ProgressView() }
                }
                .textInputAutocapitalization(.never).autocorrectionDisabled()
                .disabled(hub.working).padding(12)
            }
            .onChange(of: hub.needsLogin) { _, login in focus = login ? .password : nil }
        }
        .padding(36)
        .onAppear { discovery.start() }
        .onDisappear { discovery.stop() }
    }

    private func login() {
        guard account.isComplete, !hub.working else { return }
        hub.login(account.username, account.password)
        account.password = ""
    }

    private func choice(_ name: String, _ host: String) -> some View {
        Button { hub.connect(host) } label: {
            HStack {
                Image(systemName: "network")
                VStack(alignment: .leading) {
                    Text(name)
                    if host != name { Text(host).font(.caption).foregroundStyle(.secondary) }
                }
                Spacer()
                Image(systemName: "chevron.right")
            }.frame(minHeight: 56)
        }
    }
}
