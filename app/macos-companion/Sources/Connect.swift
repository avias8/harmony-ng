import AppleHubKit
import DeviceLibrary
import SwiftUI

/// Finding a Hub, and signing in to it.
struct Connect: View {
  @Environment(\.interfaceScale) private var scale
  @Environment(Session.self) var s
  @StateObject var discovery = HubDiscovery()
  @State private var account = HubLogin()
  @FocusState private var passwordFocused: Bool
  @State var remember = true

  private struct Found: Identifiable {
    let name, address: String
    let remembered: Bool
    var id: String { address }
  }
  /// Remembered Hubs first, then the others on this network.
  private var hubs: [Found] {
    s.recent.map { Found(name: s.label(for: $0), address: $0, remembered: true) }
      + discovery.results.keys.sorted().compactMap { key in
        guard let host = discovery.results[key], !s.recent.contains(where: { same($0, host) }) else { return nil }
        return Found(name: key, address: host, remembered: false)
      }
  }
  private func same(_ a: String, _ b: String) -> Bool {
    a == b || (try? HubClient(address: a).origin) == (try? HubClient(address: b).origin)
  }
  func connect(_ host: String) {
    guard !s.busy, !s.login || (account.isComplete && HubLogin.validUsername(account.username)) else { return }
    let submitted = account
    Task {
      await s.connect(host, user: submitted.username, password: submitted.password, remember: remember)
      if !s.login { account.password = "" }
    }
  }
  var body: some View {
    GeometryReader { window in
      ScrollView {
        VStack(spacing: scale(26)) {
          VStack(spacing: scale(12)) {
            product("harmony-hub").resizable().scaledToFit().frame(width: scale(s.login ? 110 : 150))
              .shadow(color: .black.opacity(0.28), radius: 14, y: 8).accessibilityHidden(true)
            VStack(spacing: 4) {
              Text(s.login ? "Sign in to \(s.label(for: s.address))" : "Connect to your Hub")
                .interfaceFont(.largeTitle, .bold).lineLimit(1).minimumScaleFactor(0.7)
                .accessibilityAddTraits(.isHeader)
              Text(s.login ? "Use your local Hub account." : "Choose a Hub on your network, or enter its address.")
                .foregroundStyle(.secondary)
            }.multilineTextAlignment(.center)
          }
          if s.login { signIn } else { choose }
          if let message = s.message {
            Label(message, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.orange)
              .modifier(HubNotice()).fixedSize(horizontal: false, vertical: true)
          }
          if !s.address.lowercased().hasPrefix("https://") {
            Label("The connection isn’t encrypted. Use it only on a network you trust.", systemImage: "lock.open")
              .interfaceFont(.callout).foregroundStyle(.secondary)
          }
        }.frame(width: 400 * scale.text).padding(.vertical, scale(28))
          .controlSize(scale.text >= 1.3 ? .extraLarge : .large).disabled(s.busy)
          .frame(maxWidth: .infinity, minHeight: window.size.height)
      }
    }.onAppear { if !s.ephemeral { discovery.start() } }.onDisappear { discovery.stop() }
  }

  private var choose: some View {
    @Bindable var s = s
    return VStack(spacing: 14) {
      if hubs.isEmpty {
        HStack(spacing: 10) {
          ProgressView().controlSize(.small)
          Text("Looking for Hubs…").foregroundStyle(.secondary)
        }.frame(maxWidth: .infinity, minHeight: 52 * scale.text).card()
      } else {
        RowGroup(hubs) { hub in row(hub) }
      }
      HStack(spacing: 8) {
        TextField("Address", text: $s.address, prompt: Text("hub.local or IP address"))
          .textFieldStyle(.roundedBorder).autocorrectionDisabled()
        if s.busy { ProgressView().controlSize(.small) }
        Button("Connect") { connect(s.address) }.keyboardShortcut(.defaultAction).disabled(s.address.isEmpty)
      }
    }
  }
  private func row(_ hub: Found) -> some View {
    let host = URL(string: hub.address)?.host() ?? hub.address
    let memory = discovery.ramLabel(for: hub.address)
    let detail = [hub.name == host ? "" : host, memory == "RAM unknown" ? "" : memory]
    return HStack(spacing: 0) {
      Button {
        connect(hub.address)
      } label: {
        HStack(spacing: 12) {
          Tile(symbol: "homepodmini.fill", tint: .gray)
          VStack(alignment: .leading, spacing: 1) {
            Text(hub.name).lineLimit(1)
            let line = detail.filter { !$0.isEmpty }.joined(separator: " · ")
            if !line.isEmpty {
              Text(line).interfaceFont(.callout).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
            }
          }
          Spacer(minLength: 8)
          if !hub.remembered { Text("New").interfaceFont(.callout).foregroundStyle(.secondary) }
          Image(systemName: "chevron.right").interfaceFont(.callout, .semibold).foregroundStyle(.tertiary)
            .accessibilityHidden(true)
        }.padding(.horizontal, 12).padding(.vertical, 10)
      }.buttonStyle(RowStyle()).accessibilityLabel("Connect to \(hub.name)")
      if hub.remembered {
        Menu {
          Button("Forget This Hub", systemImage: "trash", role: .destructive) { s.forget(hub.address) }
        } label: {
          Label("More for \(hub.name)", systemImage: "ellipsis").labelStyle(.iconOnly)
        }.menuStyle(.button).buttonStyle(.borderless).menuIndicator(.hidden).fixedSize()
          .help("More for \(hub.name)").padding(.trailing, 12)
      }
    }
  }

  private var signIn: some View {
    VStack(alignment: .leading, spacing: 14) {
      VStack(alignment: .leading, spacing: 8) {
        TextField("Username", text: $account.username)
          .textContentType(.username).autocorrectionDisabled()
          .onSubmit { passwordFocused = true }
        if !HubLogin.validUsername(account.username) {
          Text("Use 1–63 letters, digits or _.@+-").interfaceFont(.callout).foregroundStyle(.orange)
        }
        HStack(spacing: 8) {
          SecureField("Password", text: $account.password)
            .textContentType(.password).focused($passwordFocused)
            .onAppear { passwordFocused = true }
          HubPasswordButton(origin: s.address, login: $account, onFailure: { s.message = $0 })
            .controlSize(.regular)
        }
      }.textFieldStyle(.roundedBorder)
      VStack(alignment: .leading, spacing: 3) {
        Toggle("Stay signed in on this Mac", isOn: $remember)
        Text("Your password is never saved.")
          .interfaceFont(.callout).foregroundStyle(.secondary)
      }
      HStack {
        Button("Back") {
          account = HubLogin()
          s.login = false
          // Otherwise the app would try this Hub again and come straight back here.
          s.didManualLeave = true
          s.message = nil
        }.keyboardShortcut(.cancelAction)
        Spacer()
        if s.busy { ProgressView().controlSize(.small) }
        Button("Sign In") { connect(s.address) }.keyboardShortcut(.defaultAction)
          .disabled(!account.isComplete || !HubLogin.validUsername(account.username))
      }
    }
  }
}
