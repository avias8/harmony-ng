import AppleHubKit
import DeviceLibrary
import SwiftUI

@main struct Harmony: App {
  @NSApplicationDelegateAdaptor private var app: AppDelegate
  @Environment(\.openWindow) var open
  private var s: Session { app.session }
  var body: some Scene {
    let _ = app.openWindow = { open(id: "main") }
    Window("Harmony-NG Companion", id: "main") {
      Root(openCompact: app.compact.show).environment(s).scaled()
        .frame(minWidth: 920, minHeight: 620)
    }.defaultSize(width: 1090, height: 730).opensAtLaunch(!app.quiet)
      .commands {
        CommandGroup(replacing: .newItem) {
          Button("New Activity…") {
            open(id: "main")
            s.draft = .activity(nil)
          }.keyboardShortcut("n").disabled(!s.admin || !s.online || s.busy || s.draft != nil)
        }
        CommandGroup(after: .toolbar) { SizePicker() }
        CommandMenu("Activities") {
          ActivityMenu(session: s, openMain: app.showMain, openCompact: app.compact.show)
        }
        CommandMenu("Hub") {
          Button("Live Remote") {
            s.selection = .live
            open(id: "main")
          }.keyboardShortcut("1")
          Button("Compact Remote") { app.compact.show() }.keyboardShortcut("2")
          Button("Handsets") {
            s.selection = .handsets
            open(id: "main")
          }.keyboardShortcut("3").disabled(!s.admin)
          Divider()
          Button("Refresh") { Task { await s.refresh() } }.keyboardShortcut("r").disabled(
            s.hub == nil || s.busy || s.draft != nil)
          Button("Switch Hub…") {
            s.leave()
            open(id: "main")
          }.keyboardShortcut("k").disabled(s.hub == nil || s.draft != nil || s.busy)
        }
      }
    MenuBarExtra("Harmony-NG", systemImage: "av.remote.fill") {
      ActivityMenu(session: s, openMain: app.showMain, openCompact: app.compact.show)
      Divider()
      HubsMenu(session: s, openMain: app.showMain)
      Menu("Options", systemImage: "gearshape") { OptionToggles(options: app.options) }
      Button("Open Harmony-NG", systemImage: "macwindow") { app.showMain() }
      // Trying to reach a Hub that isn’t there is no reason to stay.
      Button("Quit Harmony-NG") { NSApp.terminate(nil) }
        .disabled(s.draft != nil || (s.busy && s.hub != nil))
    }.menuBarExtraStyle(.menu)

    Settings { OptionsForm(options: app.options) }
  }
}
struct Mini: View {
  @Environment(\.interfaceScale) private var scale
  @Environment(Session.self) var s
  let openMain: () -> Void
  @State var pinned = true
  var body: some View {
    VStack(spacing: 12) {
      HStack {
        Spacer()
        Button {
          pinned.toggle()
        } label: {
          Image(systemName: pinned ? "pin.fill" : "pin")
        }.buttonStyle(.plain).help("Keep above other windows")
      }.padding(.trailing)
      if let a = s.active {
        HStack {
          Text(a.name).interfaceFont(.title2, .bold).lineLimit(1)
          Spacer()
          Off()
        }.padding(.horizontal)
        Pad(activity: a, device: nil)
        Text(s.draft != nil ? "Editing • controls paused" : !s.online ? "Offline" : s.feedback)
          .foregroundStyle(.secondary).frame(height: 18 * scale.text)
      } else {
        Text("Nothing playing").interfaceFont(.title2)
        Button("Open Harmony-NG") { openMain() }
      }
    }.padding(12).frame(width: scale(336)).background(ink).environment(\.colorScheme, .dark)
      .background(WindowLevel(pinned: pinned))
  }
}
struct WindowLevel: NSViewRepresentable {
  let pinned: Bool
  func makeNSView(context: Context) -> NSView { NSView() }
  func updateNSView(_ view: NSView, context: Context) {
    DispatchQueue.main.async { view.window?.level = pinned ? .floating : .normal }
  }
}
let ink = Color(red: 0.067, green: 0.099, blue: 0.16)
let ice = Color(red: 0.36, green: 0.82, blue: 1)
struct Root: View {
  @Environment(\.interfaceScale) private var scale
  @Environment(\.sidebarRowSize) private var sidebarRowSize
  #if HNG_INPUT
  @State private var shelf: Shelf?
  #endif
  @State private var library = false
  @Environment(Session.self) var s
  let openCompact: () -> Void
  var body: some View {
    @Bindable var s = s
    Group {
      if let hub = s.hub {
        NavigationSplitView {
          List(selection: $s.selection) {
            Label("Live Remote", systemImage: "dot.radiowaves.left.and.right").interfaceFont(.body).tag(Page.live)
            if s.admin { Label("Handsets", systemImage: "av.remote").interfaceFont(.body).tag(Page.handsets) }
            #if HNG_INPUT
            if s.admin {
              Button("Input plugins", systemImage:"av.remote.fill") { shelf = .inputs }.disabled(!s.canControl)
            }
            #endif
            Section("Activities") {
              ForEach(s.activities.filter { matches($0.name) }) { a in
                HStack {
                  Label(a.name, systemImage: activityIcon(a.name)).interfaceFont(.body)
                  Spacer()
                  if s.active?.id == a.id { Circle().fill(.green).frame(width: 8 * scale.text) }
                }.tag(Page.activity(a.id))
              }
            }
            Section("Devices") {
              if s.admin {
                #if HNG_INPUT
                Button("Device plugins",systemImage:"puzzlepiece.extension") { shelf = .devices }.disabled(!s.canControl)
                #endif
                Button("Add or manage devices", systemImage: "plus.circle") {
                  s.busy = true
                  library = true
                }.disabled(!s.online || s.busy || s.api == nil)
              }
              ForEach(
                s.devices.filter { matches($0.name + " " + $0.model + " " + $0.manufacturer) }
              ) { d in
                Label(d.name, systemImage: deviceIcon(d.name + d.type)).interfaceFont(.body).tag(Page.device(d.id))
              }
            }
          }.listStyle(.sidebar)
          .environment(\.sidebarRowSize, scale.text >= 1.15 ? .large : sidebarRowSize).searchable(
            text: $s.search, placement: .sidebar, prompt: "Activities and devices"
          )
          .safeAreaInset(edge: .bottom) {
            VStack(alignment: .leading, spacing: 4) {
              Label(
                s.admin ? "Administrator" : "Operator",
                systemImage: s.online ? "checkmark.circle" : "wifi.slash"
              ).interfaceFont(.caption).foregroundStyle(.secondary)
              Label(hub.ramLabel, systemImage: "memorychip")
                .interfaceFont(.caption).foregroundStyle(.secondary)
                .help("Estimated from total usable memory reported by this Hub.")
              Menu {
                if let policy = hub.policy { Text(policy.detail) }
                Button("Switch Hub…") { s.leave() }
                Button("Sign Out and Forget") { s.leave(signOut: true) }
              } label: {
                Text(hub.name)
              }.menuStyle(.borderlessButton).disabled(s.busy)
            }.padding()
          }
          .navigationSplitViewColumnWidth(
            min: 195 * scale.text, ideal: 224 * scale.text, max: 300 * scale.text)
        } detail: {
          VStack(spacing: 0) {
            if !s.online || s.message != nil { Banner() }
            Group {
              switch s.selection {
              case .handsets: Handsets()
              case .device(let id):
                if let d = s.devices.first(where: { $0.id == id }) {
                  Console(activity: nil, device: d).id(id)
                }
              case .activity(let id):
                if let a = s.activities.first(where: { $0.id == id }) {
                  Console(activity: a, device: nil).id(id)
                }
              default:
                if let a = s.active { Console(activity: a, device: nil).id(a.id) } else { Idle() }
              }
            }.frame(maxWidth: .infinity, maxHeight: .infinity)
          }.navigationTitle(hub.name).navigationSubtitle(
            !s.online
              ? "Offline"
              : s.current?.transitioning == true
                ? "Switching activities…"
                : s.active.map { "Playing • " + $0.name + s.sleepSummary } ?? "Everything’s off"
          )
          .toolbar {
            Button("Refresh", systemImage: "arrow.clockwise") { Task { await s.refresh() } }
              .disabled(s.busy)
            if s.admin {
              Button("New Activity", systemImage: "plus") { s.draft = .activity(nil) }.disabled(
                !s.online || s.busy)
            }
            Menu("Size", systemImage: "textformat.size") { SizePicker().pickerStyle(.inline) }
              .help("Choose how large everything appears.")
            Button("Compact Remote", systemImage: "pip.enter") { openCompact() }
          }
        }
      } else {
        Connect()
      }
    }
    #if HNG_INPUT
    .sheet(item:$shelf,onDismiss:{Task{await s.refresh()}}) { which in
      if let api=s.api {PluginShelf(api:api,shelf:which).environment(s)}
    }
    #endif
    .sheet(
      isPresented: $library,
      onDismiss: {
        s.busy = false
        Task { await s.refresh() }
      }
    ) {
      if let client = s.api {
        DeviceLibraryView(
          request: { route, body in
            guard s.api === client else { throw CancellationError() }
            guard s.admin else { throw HubError.http(403) }
            guard s.online else { throw URLError(.notConnectedToInternet) }
            do { return try await client.libraryRequest(route, payload: body) }
            catch HubError.unauthorized {
              if s.api === client {
                library = false
                s.failure(HubError.unauthorized)
              }
              throw HubError.unauthorized
            }
          }, readyWare: catalog, close: { library = false }
        )
        .interfaceSheet(width: 560, height: 590)
      }
    }.sheet(item: $s.draft) { draft in Editor(draft: draft).interactiveDismissDisabled() }
      .sheet(item: $s.help) { _ in HelpSheet().interactiveDismissDisabled(s.busy) }
      .modifier(RemoveDevice())
  }
  private var catalog: (any ReadyWareCatalog)? {
    #if DEBUG
      if s.ephemeral && ProcessInfo.processInfo.environment["HNG_LIBRARY_PREVIEW"] == "readyware" {
        return DeviceLibraryView.sampleCatalog
      }
    #endif
    return nil
  }

  func matches(_ name: String) -> Bool {
    s.search.isEmpty || name.localizedCaseInsensitiveContains(s.search)
  }
}
/// Asks before a device is deleted, or says what still needs it.
private struct RemoveDevice: ViewModifier {
  @Environment(Session.self) var s
  func body(content: Content) -> some View {
    let uses = s.removing.map(s.uses) ?? []
    content.alert(
      uses.isEmpty
        ? "Remove “\(s.removing?.name ?? "")”?" : "“\(s.removing?.name ?? "")” is still in use",
      isPresented: Binding { s.removing != nil } set: { if !$0 { s.removing = nil } },
      presenting: s.removing
    ) { device in
      if uses.isEmpty {
        Button("Remove Device", role: .destructive) { Task { await s.remove(device) } }
        Button("Cancel", role: .cancel) {}
      } else {
        Button("OK") {}
      }
    } message: { _ in
      Text(
        uses.isEmpty
          ? "This deletes its commands from the Hub, including learned infrared. You can’t undo this."
          : "Remove it from \(uses.map(\.name).formatted(.list(type: .and))) first.")
    }
  }
}
private struct HubNotice: ViewModifier {
  @Environment(Session.self) var s
  func body(content: Content) -> some View {
    content.onChange(of: s.message, initial: true) { _, message in
      if let message { AccessibilityNotification.Announcement(message).post() }
    }
  }
}
struct Banner: View {
  @Environment(Session.self) var s
  var body: some View {
    HStack {
      Image(systemName: s.login ? "key" : s.online ? "info.circle" : "wifi.slash")
        .accessibilityHidden(true)
      Text((s.message ?? HubError.unavailable) + (s.online || s.login ? "" : " Retrying…"))
        .modifier(HubNotice())
      Spacer()
      if !s.online && !s.login {
        Button("Reconnect") { Task { await s.refresh() } }.disabled(s.busy)
      } else if !s.login {
        Button("Dismiss", systemImage: "xmark") { s.message = nil }.labelStyle(.iconOnly)
          .buttonStyle(.plain)
      }
    }.padding(10).background(.orange.opacity(0.13))
  }
}
struct Connect: View {
  @Environment(\.interfaceScale) private var scale
  @Environment(Session.self) var s
  @StateObject var discovery = HubDiscovery()
  @State private var account = HubLogin()
  @FocusState private var passwordFocused: Bool
  @State var remember = true
  func connect(_ host: String) {
    guard !s.busy, !s.login || (account.isComplete && HubLogin.validUsername(account.username)) else { return }
    let submitted = account
    Task {
      await s.connect(host, user: submitted.username, password: submitted.password, remember: remember)
      if !s.login { account.password = "" }
    }
  }
  var body: some View {
    @Bindable var s = s
    HStack(spacing: 0) {
      VStack(spacing: 22) {
        product("harmony-hub").resizable().scaledToFit().frame(width: scale(252)).shadow(
          color: .black.opacity(0.4), radius: 16, y: 12)
        Text("Harmony-NG").font(.system(size: 36 * scale.text, weight: .bold))
        Text("Companion for Mac").interfaceFont(.title3).foregroundStyle(ice)
      }.frame(maxWidth: .infinity, maxHeight: .infinity).background(
        RadialGradient(
          colors: [Color(red: 0.12, green: 0.26, blue: 0.39), ink], center: .center, startRadius: 0,
          endRadius: scale(360))
      ).foregroundStyle(.white)
      VStack(alignment: .leading, spacing: 16) {
        Text(s.login ? "Sign in to your Hub" : "Connect to a Hub").interfaceFont(.largeTitle, .bold)
          .accessibilityAddTraits(.isHeader)
        if s.login {
          Text(s.address).textSelection(.enabled)
          HStack {
            Text("Use your local Hub account.").foregroundStyle(.secondary)
            Spacer()
            HubPasswordButton(origin: s.address, login: $account, onFailure: { s.message = $0 })
              .controlSize(.regular)
          }
          TextField("Username", text: $account.username)
            .textContentType(.username).autocorrectionDisabled()
            .onSubmit { passwordFocused = true }
          Text("Use admin or an email address. 1–63 letters, digits or _.@+-")
            .interfaceFont(.caption).foregroundStyle(HubLogin.validUsername(account.username) ? Color.secondary : Color.orange)
          SecureField("Password", text: $account.password)
            .textContentType(.password).focused($passwordFocused)
            .onAppear { passwordFocused = true }
          Toggle("Remember this Mac", isOn: $remember)
          Text("Keychain saves a revocable Hub token. Your password stays in Apple Passwords.").interfaceFont(.caption)
          HStack {
            Button("Back") {
              account = HubLogin()
              s.login = false
              // Otherwise the app would try this Hub again and come straight back here.
              s.didManualLeave = true
              s.message = nil
            }
            Spacer()
            Button("Sign In") { connect(s.address) }.keyboardShortcut(.defaultAction)
              .disabled(!account.isComplete || !HubLogin.validUsername(account.username))
          }
        } else {
          Text("Enter the address or choose a Hub on your network.").foregroundStyle(.secondary)
          HStack {
            TextField("hub.local or IP address", text: $s.address)
            Button("Connect") { connect(s.address) }.keyboardShortcut(.defaultAction).disabled(
              s.address.isEmpty)
          }
          Divider()
          Text("Nearby").interfaceFont(.headline)
          if discovery.results.isEmpty { Text("Looking for Hubs…").foregroundStyle(.secondary) }
          ForEach(discovery.results.keys.sorted(), id: \.self) { key in
            if let host = discovery.results[key] {
              Button { s.address = host } label: {
                HStack {
                  VStack(alignment: .leading, spacing: 3) {
                    Text(key).fontWeight(.medium)
                    Text(host).lineLimit(1).truncationMode(.middle).interfaceFont(.caption).foregroundStyle(.secondary)
                  }
                  Spacer()
                  Text(discovery.ramLabel(for: host)).interfaceFont(.caption).foregroundStyle(.secondary)
                }.contentShape(Rectangle())
              }.buttonStyle(.plain)
            }
          }
          if !s.recent.isEmpty {
            Text("Recent").interfaceFont(.headline)
            ScrollView {
              ForEach(s.recent, id: \.self) { host in
                HStack {
                  Button(host) { connect(host) }.buttonStyle(.link).lineLimit(1).truncationMode(.middle)
                  Text(discovery.ramLabel(for: host)).interfaceFont(.caption).foregroundStyle(.secondary)
                  Spacer()
                  Button("Forget") { s.forget(host) }
                }
              }
            }.frame(maxHeight: scale(150))
          }
        }
        if !s.address.lowercased().hasPrefix("https://") {
          Label("HTTP is unencrypted. Use only on a trusted network.", systemImage: "lock.open")
            .interfaceFont(.callout).foregroundStyle(.secondary)
        }
        if s.busy { ProgressView().controlSize(.small) }
        if let msg = s.message { Text(msg).modifier(HubNotice()) }
      }.frame(width: 386 * scale.text).padding(55).controlSize(
        scale.text >= 1.3 ? .extraLarge : .large).textFieldStyle(.roundedBorder).disabled(
        s.busy)
    }.ignoresSafeArea().onAppear { if !s.ephemeral { discovery.start() } }.onDisappear {
      discovery.stop()
    }
  }
}
