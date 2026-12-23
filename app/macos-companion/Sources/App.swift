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
        #if DEBUG
        .transformEnvironment(\._colorSchemeContrast) { if Shots.contrast { $0 = .increased } }
        #endif
        .frame(minWidth: 920, minHeight: 620)
    }.defaultSize(width: 1090, height: 730).opensAtLaunch(!app.quiet)
      .commands {
        CommandGroup(replacing: .newItem) {
          Button("New Activity…") {
            open(id: "main")
            s.draft = .activity(nil)
          }.keyboardShortcut("n").disabled(!s.admin || !s.online || s.busy || s.occupied)
        }
        CommandGroup(after: .newItem) {
          Button("Add or Manage Devices…") {
            open(id: "main")
            s.openLibrary()
          }.keyboardShortcut("n", modifiers: [.command, .shift]).disabled(!s.canOpenLibrary)
          Divider()
          Button("Edit…") {
            open(id: "main")
            s.draft = s.editable
          }.keyboardShortcut("e").disabled(s.editable == nil)
        }
        CommandGroup(after: .toolbar) { SizePicker() }
        CommandMenu("Activities") {
          ActivityMenu(session: s, openMain: app.showMain, openCompact: app.compact.show)
        }
        CommandMenu("Hub") {
          Button("Live Remote") {
            s.selection = .live
            open(id: "main")
          }.keyboardShortcut("1").disabled(s.occupied)
          Button("Compact Remote") { app.compact.show() }.keyboardShortcut("2")
          Button("Handsets") {
            s.selection = .handsets
            open(id: "main")
          }.keyboardShortcut("3").disabled(!s.admin || s.occupied)
          Divider()
          Button("Refresh") { Task { await s.refresh() } }.keyboardShortcut("r").disabled(
            s.hub == nil || s.busy || s.draft != nil)
          Button("Switch Hub…") {
            s.leave()
            open(id: "main")
          }.keyboardShortcut("k").disabled(s.hub == nil || s.occupied || s.busy)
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
        Text(s.active?.name ?? s.hub?.name ?? "Harmony-NG").interfaceFont(.headline).lineLimit(1).padding(.leading, 22)
          .layoutPriority(1)
        Text(status).interfaceFont(.callout).foregroundStyle(.secondary).lineLimit(1)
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
      } else {
        if s.online, !s.activities.isEmpty {
          // The panel grows with its content, so a long list scrolls instead of leaving the screen.
          if s.activities.count > 9 {
            ScrollView { choices }.frame(height: 400 * scale.text)
          } else {
            choices
          }
        } else {
          Text(s.hub == nil ? "Not connected to a Hub" : s.online ? "No activities yet" : "Offline")
            .foregroundStyle(.secondary).padding(.top, 8)
        }
        Button("Open Harmony-NG") { openMain() }
      }
    }.padding(EdgeInsets(top: 4, leading: 14, bottom: 14, trailing: 14)).frame(width: scale(330))
      .background(WindowLevel(pinned: pinned))
  }
  private var choices: some View {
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
  }
  private var status: String {
    if s.active == nil { return "" }
    if s.draft != nil { return "Paused while you edit" }
    if !s.online { return "Offline" }
    return s.current?.transitioning == true ? "Switching…" : s.feedback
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
  @Environment(Session.self) var s
  let openCompact: () -> Void
  var body: some View {
    @Bindable var s = s
    Group {
      if let hub = s.hub {
        NavigationSplitView {
          VStack(spacing: 0) {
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
            // Below the list, not over it, so long lists never run through it.
            Menu {
              if let policy = hub.policy { Text(policy.detail) }
              if hub.ramLabel != "RAM unknown" { Text(hub.ramLabel) }
              Button("Refresh", systemImage: "arrow.clockwise") { Task { await s.refresh() } }
              Divider()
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
              .padding(8).accessibilityLabel("Hub: \(hub.name)")
              .accessibilityValue(!s.online ? "Offline" : s.admin ? "Administrator" : "Operator")
          }
          .navigationSplitViewColumnWidth(
            min: 195 * scale.text, ideal: 224 * scale.text, max: 300 * scale.text)
          .controlSize(scale.control)
        } detail: {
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
            .safeAreaInset(edge: .top, spacing: 0) {
              if !s.online || (s.message != nil && !s.succeeded) { Banner().padding(.horizontal, 28).padding(.vertical, 8) }
            }
            .overlay(alignment: .bottom) { if s.succeeded, s.online { Toast(text: s.message ?? "") } }
            .animation(.easeOut(duration: 0.2), value: s.succeeded)
            .controlSize(scale.control)
          .navigationTitle(hub.name).navigationSubtitle(
            !s.online
              ? "Offline"
              : s.current?.transitioning == true
                ? "Switching activities…"
                : onNow
          )
          .toolbar {
            if s.admin {
              Menu("Add", systemImage: "plus") {
                Button("New Activity…", systemImage: "square.grid.2x2") { s.draft = .activity(nil) }
                Button("Add or Manage Devices…", systemImage: "tv") { s.openLibrary() }
                #if HNG_INPUT
                Divider()
                Button("Device Plugins…", systemImage: "puzzlepiece.extension") { s.shelf = .devices }
                  .disabled(!s.canControl)
                Button("Input Plugins…", systemImage: "av.remote") { s.shelf = .inputs }.disabled(!s.canControl)
                #endif
              }.disabled(!s.online || s.busy).help("Add activities, devices and plugins")
            }
            Button("Compact Remote", systemImage: "pip.enter") { openCompact() }
              .help("Open a small remote that stays above other windows")
          }
        }
        // The toolbar takes its size from here. At the regular size its round buttons are ovals.
        .controlSize(scale.text >= 1.3 ? .extraLarge : .large)
      } else {
        Connect()
      }
    }
    #if HNG_INPUT
    .sheet(item: $s.shelf,onDismiss:{Task{await s.refresh()}}) { which in
      if let api=s.api {PluginShelf(api:api,shelf:which).environment(s)}
    }
    #endif
    .sheet(
      isPresented: $s.library,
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
                s.library = false
                s.failure(HubError.unauthorized)
              }
              throw HubError.unauthorized
            }
          }, readyWare: catalog, close: { s.library = false }
        )
        .interfaceSheet(width: 560, height: 590)
      }
    }.sheet(item: $s.draft) { draft in DraftSheet(opened: draft).interactiveDismissDisabled() }
      .sheet(item: $s.help) { _ in HelpSheet().interactiveDismissDisabled(s.busy) }
      .modifier(RemoveDevice())
  }
  /// What is on, unless the page says so itself.
  private var onNow: String {
    guard let active = s.active else { return s.selection == .live ? "" : "Everything’s off" }
    guard s.selection == .live || s.selection == .activity(active.id) else {
      return "On now: " + active.name + s.sleepSummary
    }
    return s.sleepSummary.trimmingCharacters(in: CharacterSet(charactersIn: " •"))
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
        Circle().fill(s.online ? Color.green : .secondary).frame(width: 7 * scale.text)
          .accessibilityLabel(s.online ? "On now" : "On when last seen")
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
struct HubNotice: ViewModifier {
  @Environment(Session.self) var s
  func body(content: Content) -> some View {
    content.onChange(of: s.message, initial: true) { _, message in
      if let message { AccessibilityNotification.Announcement(message).post() }
    }
  }
}
/// Says briefly that something worked, without moving the page.
struct Toast: View {
  let text: String
  var body: some View {
    HStack(spacing: 7) {
      Image(systemName: "checkmark.circle.fill").foregroundStyle(.green).accessibilityHidden(true)
      Text(text)
    }
      .padding(.horizontal, 16).padding(.vertical, 9)
      .background(.regularMaterial, in: Capsule()).edge(Capsule(), 0.1)
      .shadow(color: .black.opacity(0.18), radius: 12, y: 4).padding(.bottom, 24)
      .transition(.opacity).onAppear { AccessibilityNotification.Announcement(text).post() }
  }
}
private struct DraftSheet: View {
  @Environment(Session.self) private var s
  let opened: Draft
  var body: some View { Editor(draft: s.draft ?? opened).id(s.draftCopy) }
}
struct Banner: View {
  @Environment(Session.self) var s
  /// Whether reloading would throw changes away.
  var edited = false
  private var changed: Bool {
    s.online && !s.login && s.draft != nil && s.draft?.id != "a" && s.message?.contains("changed on the Hub") == true
  }
  private var text: String {
    if s.login { return s.message ?? "" }
    if !s.online {
      let known = s.message == nil || s.message == HubError.unavailable
      return (known ? "Can’t reach the Hub." : s.message ?? "") + " Retrying…"
    }
    if changed {
      return (s.message?.hasPrefix("The inputs") == true ? "A device’s inputs" : "This") + " changed on the Hub while it was open here." + (edited ? " Reloading discards your changes." : "")
    }
    return s.message ?? ""
  }
  var body: some View {
    HStack(spacing: 10) {
      Image(
        systemName: s.login ? "key.fill" : !s.online ? "wifi.slash" : "exclamationmark.triangle.fill")
        .foregroundStyle(.orange).accessibilityHidden(true)
      Text(text)
        .modifier(HubNotice()).lineLimit(3)
      Spacer()
      if !s.online && !s.login {
        Button("Reconnect") { Task { await s.refresh() } }.disabled(s.busy)
      } else if !s.login {
        if changed {
          Button(edited ? "Discard and Reload" : "Reload") { Task { await s.reloadDraft() } }.disabled(s.busy)
        }
        Button("Dismiss", systemImage: "xmark") { s.message = nil }.labelStyle(.iconOnly)
          .buttonStyle(.borderless)
      }
    }.padding(.horizontal, 14).padding(.vertical, 9)
      .background(Color.orange.opacity(0.12), in: RoundedRectangle(cornerRadius: 10))
      // Pages scroll beneath it.
      .background(.background, in: RoundedRectangle(cornerRadius: 10))
  }
}
