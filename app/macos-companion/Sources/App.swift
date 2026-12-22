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
    VStack(spacing: scale(14)) {
      // This row shares the title bar with the close button.
      HStack(spacing: 10) {
        Text(s.active?.name ?? "Harmony-NG").interfaceFont(.headline).lineLimit(1).padding(.leading, 26)
        Spacer(minLength: 4)
        Button {
          pinned.toggle()
        } label: {
          Image(systemName: pinned ? "pin.fill" : "pin").foregroundStyle(pinned ? Color.accentColor : .secondary)
        }.help(pinned ? "Stop keeping this above other windows" : "Keep above other windows")
          .accessibilityLabel("Keep above other windows").accessibilityAddTraits(pinned ? .isSelected : [])
        if s.active != nil { Off().labelStyle(.iconOnly).help("Turn everything off") }
      }.buttonStyle(.borderless).frame(height: 24)
      if let a = s.active {
        Pad(activity: a, device: nil)
        Text(status).interfaceFont(.callout).foregroundStyle(.secondary).lineLimit(1)
          .frame(height: 16 * scale.text)
      } else {
        if s.online, !s.activities.isEmpty {
          RowGroup(s.activities) { a in
            Button {
              Task { await s.perform(.start(a.id)) }
            } label: {
              HStack(spacing: 12) {
                Tile(symbol: activityIcon(a.name), tint: ActivityLook(a.name).tint)
                Text(a.name).lineLimit(1)
                Spacer()
                Image(systemName: "play.fill").foregroundStyle(.tertiary).accessibilityHidden(true)
              }.padding(.horizontal, 12).padding(.vertical, 8)
            }.buttonStyle(RowStyle()).disabled(!s.canControl).accessibilityLabel("Start \(a.name)")
          }
        } else {
          Text(s.hub == nil ? "Not connected to a Hub" : s.online ? "No activities yet" : "Offline")
            .foregroundStyle(.secondary).padding(.top, 8)
        }
        Button("Open Harmony-NG") { openMain() }
      }
    }.padding(EdgeInsets(top: 6, leading: 14, bottom: 14, trailing: 14)).frame(width: scale(330))
      .background(WindowLevel(pinned: pinned))
  }
  private var status: String {
    if s.draft != nil { return "Controls pause while you edit" }
    if !s.online { return "Offline" }
    if s.current?.transitioning == true { return s.progress.isEmpty ? "Switching activities…" : s.progress }
    return s.feedback.isEmpty ? " " : s.feedback
  }
}
struct WindowLevel: NSViewRepresentable {
  let pinned: Bool
  func makeNSView(context: Context) -> NSView { NSView() }
  func updateNSView(_ view: NSView, context: Context) {
    DispatchQueue.main.async { view.window?.level = pinned ? .floating : .normal }
  }
}
/// The handset pictures are dark objects, so their backdrop is dark in both appearances.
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
            Label("Now", systemImage: "play.circle").interfaceFont(.body).tag(Page.live)
            if s.admin { Label("Handsets", systemImage: "av.remote").interfaceFont(.body).tag(Page.handsets) }
            let activities = s.activities.filter { matches($0.name) }
            let devices = s.devices.filter { matches($0.name + " " + $0.model + " " + $0.manufacturer) }
            if !activities.isEmpty { Section("Activities") { ForEach(activities, content: activityRow) } }
            if !devices.isEmpty { Section("Devices") { ForEach(devices, content: deviceRow) } }
            if !s.search.isEmpty && activities.isEmpty && devices.isEmpty {
              Text("No results").foregroundStyle(.secondary)
            }
          }.listStyle(.sidebar)
          .environment(\.sidebarRowSize, scale.text >= 1.15 ? .large : sidebarRowSize).searchable(
            text: $s.search, placement: .sidebar, prompt: "Activities and devices"
          )
          .safeAreaInset(edge: .bottom) {
            Menu {
              if let policy = hub.policy { Text(policy.detail) }
              if hub.ramLabel != "RAM unknown" { Text(hub.ramLabel) }
              Button("Switch Hub…") { s.leave() }
              Button("Sign Out and Forget") { s.leave(signOut: true) }
            } label: {
              HStack(spacing: 9) {
                Image(systemName: s.online ? "wifi" : "wifi.slash")
                  .foregroundStyle(s.online ? Color.secondary : .orange).frame(width: 18 * scale.text)
                VStack(alignment: .leading, spacing: 1) {
                  Text(hub.name).interfaceFont(.callout, .medium).lineLimit(1)
                  Text(!s.online ? "Offline" : s.admin ? "Administrator" : "Operator")
                    .interfaceFont(.caption).foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
                Image(systemName: "chevron.up.chevron.down").interfaceFont(.caption).foregroundStyle(.tertiary)
              }.padding(.horizontal, 10).padding(.vertical, 7)
            }.menuStyle(.button).buttonStyle(RowStyle()).menuIndicator(.hidden).disabled(s.busy)
              .padding(.horizontal, 8).padding(.bottom, 8).accessibilityLabel("Hub: \(hub.name)")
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
              .disabled(s.busy).help("Read everything from the Hub again")
            if s.admin {
              Menu("Add", systemImage: "plus") {
                Button("New Activity…", systemImage: "square.grid.2x2") { s.draft = .activity(nil) }
                Button("Add or Manage Devices…", systemImage: "tv") {
                  s.busy = true
                  library = true
                }.disabled(s.api == nil)
                #if HNG_INPUT
                Divider()
                Button("Device Plugins…", systemImage: "puzzlepiece.extension") { shelf = .devices }
                  .disabled(!s.canControl)
                Button("Input Plugins…", systemImage: "av.remote") { shelf = .inputs }.disabled(!s.canControl)
                #endif
              }.disabled(!s.online || s.busy).help("Add activities, devices and plugins")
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

  private func activityRow(_ a: Activity) -> some View {
    HStack {
      Label(a.name, systemImage: activityIcon(a.name)).interfaceFont(.body)
      Spacer()
      if s.active?.id == a.id {
        Circle().fill(.green).frame(width: 7 * scale.text).accessibilityLabel("On now")
      }
    }.tag(Page.activity(a.id)).contextMenu {
      Button("Start") { Task { await s.perform(.start(a.id)) } }
        .disabled(!s.canControl || s.current?.id == a.id)
      if s.admin {
        Button("Edit…") { s.draft = .activity(a) }.disabled(s.busy || !s.online || a.settings == nil)
      }
    }
  }
  private func deviceRow(_ d: Device) -> some View {
    Label(d.name, systemImage: deviceIcon(d)).interfaceFont(.body).tag(Page.device(d.id)).contextMenu {
      if s.admin {
        Button("Edit…") { s.draft = .device(d) }.disabled(s.busy || !s.online)
        Divider()
        Button("Remove…", role: .destructive) { s.removing = d }.disabled(s.busy || !s.online)
      }
    }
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
    let trouble = !s.online || s.login
    HStack(spacing: 10) {
      Image(systemName: s.login ? "key.fill" : s.online ? "info.circle.fill" : "wifi.slash")
        .foregroundStyle(trouble ? Color.orange : .accentColor).accessibilityHidden(true)
      Text((s.message ?? HubError.unavailable) + (s.online || s.login ? "" : " Retrying…"))
        .modifier(HubNotice()).fixedSize(horizontal: false, vertical: true)
      Spacer()
      if !s.online && !s.login {
        Button("Reconnect") { Task { await s.refresh() } }.disabled(s.busy)
      } else if !s.login {
        Button("Dismiss", systemImage: "xmark") { s.message = nil }.labelStyle(.iconOnly)
          .buttonStyle(.borderless)
      }
    }.padding(.horizontal, 14).padding(.vertical, 9)
      .background((trouble ? Color.orange : .accentColor).opacity(0.12), in: RoundedRectangle(cornerRadius: 10))
      .padding(.horizontal, 16).padding(.top, 8)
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
