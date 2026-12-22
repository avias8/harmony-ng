import SwiftUI
import AppleHubKit

struct HubPicker: View {
    @EnvironmentObject var hub: Session
    @StateObject private var discovery = HubDiscovery()
    @State private var address = ""
    @State private var remember = false
    @State private var removing: String?
    @State private var account = HubLogin()
    @FocusState private var focus: Field?
    enum Field { case address, username, password }

    var body: some View {
        HStack(spacing: 0) {
            VStack(spacing: 18) {
                Image(product: "harmony-hub").resizable().scaledToFit().frame(width: 230)
                    .shadow(color: .black.opacity(0.4), radius: 24, y: 16)
                    .offset(z: 24)
                    .accessibilityHidden(true)
                Text("Harmony-NG").font(.extraLargeTitle2).lineLimit(1).minimumScaleFactor(0.5)
                Text("By iranl and contributors").foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }
            .padding(.horizontal, 30)
            .frame(width: 380)
            .frame(maxHeight: .infinity)
            .background(.black.opacity(0.16))
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    if hub.needsLogin { signIn } else { choose }
                }
                .textInputAutocapitalization(.never).autocorrectionDisabled()
                .textFieldStyle(.roundedBorder)
                .disabled(hub.working)
                .frame(maxWidth: 560, alignment: .leading)
                .frame(maxWidth: .infinity)
                .padding(44)
            }
            .overlay { if hub.working { ProgressView().controlSize(.large) } }
            .onChange(of: hub.needsLogin) { _, login in focus = login ? .password : nil }
        }
        .confirmationDialog("Forget Hub and revoke saved access?", isPresented: Binding(
            get: { removing != nil }, set: { if !$0 { removing = nil } })) {
            if let address = removing {
                Button("Forget Hub", role: .destructive) { hub.forget(address) }
            }
        }
        .onChange(of: hub.origin) { _, _ in account = HubLogin(); remember = false }
        .onAppear { if !Session.previewing() { discovery.start() } }
        .onDisappear { discovery.stop() }
    }

    @ViewBuilder private var signIn: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text("Sign in").font(.extraLargeTitle2)
            Text(hub.origin).foregroundStyle(.secondary)
        }
        TextField("Username", text: $account.username)
            .textContentType(.username).submitLabel(.next)
            .focused($focus, equals: .username)
            .onSubmit { focus = .password }
        SecureField("Password", text: $account.password)
            .textContentType(.password)
            .focused($focus, equals: .password)
            .onSubmit(login)
        Toggle("Remember on this Vision Pro", isOn: $remember)
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) { signInActions }
            VStack(alignment: .leading, spacing: 12) { signInActions }
        }
    }

    @ViewBuilder private var signInActions: some View {
        Button("Sign in", action: login).mainAction()
            .disabled(!account.isComplete)
        HubPasswordButton(origin: hub.origin, login: $account, onFailure: { hub.problem = $0 })
        Button("Back") { account = HubLogin(); hub.leave() }
    }

    @ViewBuilder private var choose: some View {
        Text("Choose a Hub").font(.extraLargeTitle2)
        section("Nearby")
        ForEach(discovery.results.keys.sorted(), id: \.self) { name in
            if let host = discovery.results[name] { choice(name, host) }
        }
        if discovery.results.isEmpty {
            HStack(spacing: 12) {
                if discovery.unavailable { Image(systemName: "wifi.exclamationmark").foregroundStyle(.orange) }
                else { ProgressView().controlSize(.small) }
                Text(discovery.unavailable ? "Allow Local Network access in Settings or enter an address."
                     : "Looking for Hubs on your network…")
            }
            .foregroundStyle(.secondary)
        }
        if !hub.recent.isEmpty {
            section("Recent")
            ForEach(hub.recent, id: \.self) { origin in
                HStack(spacing: 12) {
                    // Plain HTTP is the usual case. Keep the scheme only where it says more.
                    choice(origin.replacingOccurrences(of: "http://", with: ""), origin)
                    Button("Forget", systemImage: "xmark") { removing = origin }
                        .labelStyle(.iconOnly).buttonBorderShape(.circle)
                        .help("Forget this Hub")
                }
            }
        }
        section("By address")
        HStack(spacing: 12) {
            TextField("Hub address or IP", text: $address)
                .focused($focus, equals: .address)
                .onSubmit { hub.connect(address) }
            Button("Connect") { hub.connect(address) }
                .mainAction().disabled(address.isEmpty)
        }
        Label("Use a trusted network. HTTP sends sign-in details in clear text.", systemImage: "lock.open")
            .font(.footnote).foregroundStyle(.secondary)
    }

    private func section(_ title: String) -> some View {
        Text(title).font(.headline).foregroundStyle(.secondary).padding(.top, 8)
            .accessibilityAddTraits(.isHeader)
    }

    private func login() {
        guard account.isComplete, !hub.working else { return }
        hub.login(account.username, account.password, remember: remember)
        remember = false
        account.password = ""
    }

    private func choice(_ name: String, _ host: String) -> some View {
        Button { hub.connect(host) } label: {
            HStack(spacing: 16) {
                LookIcon(symbol: "dot.radiowaves.left.and.right", color: ActivityLook.tv.color, size: 46)
                VStack(alignment: .leading, spacing: 2) {
                    Text(name).font(.headline)
                    if host != name && host != "http://" + name { Text(host).font(.subheadline).foregroundStyle(.secondary) }
                    Text(discovery.ramLabel(for: host)).font(.caption).foregroundStyle(.secondary)
                }
                .lineLimit(2)
                Spacer()
                Image(systemName: "chevron.right").foregroundStyle(.secondary)
            }
            .padding(16)
            .frame(maxWidth: .infinity, minHeight: 76)
        }
        .buttonStyle(TileStyle())
    }
}
