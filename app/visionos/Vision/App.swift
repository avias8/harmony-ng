import SwiftUI
import AppleHubKit

@main
struct HarmonyVision: App {
    @StateObject private var hub = Session.launched()

    private func alert(shown: Bool) -> Binding<Bool> {
        Binding(get: { shown && hub.problem != nil }, set: { if !$0 { hub.problem = nil } })
    }

    var body: some Scene {
        WindowGroup(id: "main") {
            Group {
                if hub.status != nil { Dashboard() }
                else { HubPicker() }
            }
            .modifier(MainWindow())
            .environmentObject(hub)
            .frame(minWidth: 980, minHeight: 680)
            .alert("Harmony-NG", isPresented: alert(shown: true)) { Button("OK") {} }
                message: { Text(hub.problem ?? "") }
        }
        .defaultSize(width: 1160, height: 760)
        .windowResizability(.contentMinSize)
        .defaultWindowPlacement { _, context in
            // Reopened from the compact remote, it must not land on top of it.
            if let remote = context.windows.first(where: { $0.id == "remote" }) { WindowPlacement(.leading(remote)) }
            else { WindowPlacement(.none) }
        }

        // A small remote to leave beside the couch while other apps stay open.
        // One value per run brings an open remote forward instead of adding a second one.
        WindowGroup(id: "remote", for: String.self) { $run in
            CompactRemote()
                .modifier(ThisRunOnly(run: run))
                .alert("Harmony-NG", isPresented: alert(shown: !hub.mainWindowOpen)) { Button("OK") {} }
                    message: { Text(hub.problem ?? "") }
                .environmentObject(hub)
        }
        .openedOnlyOnRequest()
        .defaultSize(width: 460, height: 640)
        .windowResizability(.contentSize)
        .defaultWindowPlacement { _, context in
            if let main = context.windows.first(where: { $0.id == "main" }) { WindowPlacement(.trailing(main)) }
            else { WindowPlacement(.none) }
        }
    }
}

private extension Scene {
    /// Stops the system from bringing a window of the last run back beside the main one at launch.
    /// visionOS 2 has no way to ask for this, so there only `ThisRunOnly` applies.
    func openedOnlyOnRequest() -> some Scene {
        if #available(visionOS 26.0, *) { return restorationBehavior(.disabled) }
        return self
    }
}

/// Closes a remote the system brought back from an earlier run. restorationBehavior only covers
/// windows opened since it was added, so the first launch after an update still restores one.
private struct ThisRunOnly: ViewModifier {
    static let current = UUID().uuidString
    let run: String?
    @Environment(\.dismiss) private var dismiss

    func body(content: Content) -> some View {
        content.onAppear { if let run, run != Self.current { dismiss() } }
    }
}

private struct MainWindow: ViewModifier {
    @EnvironmentObject var hub: Session
    @Environment(\.scenePhase) private var phase

    func body(content: Content) -> some View {
        content
            .onChange(of: phase, initial: true) { _, phase in hub.mainWindowOpen = phase != .background }
            .onDisappear { hub.mainWindowOpen = false }
    }
}

extension Color {
    static let hub = Color(red: 0.13, green: 0.56, blue: 0.90)
    static let connected = Color(red: 0.35, green: 0.95, blue: 0.69)
}

extension View {
    /// Color only the main action. A window-wide tint fills every plain button too.
    func mainAction() -> some View { buttonStyle(.borderedProminent).tint(.hub) }
}

extension Image {
    /// Product photos are loose files in the bundle, which `Image(_:)` does not search.
    init(product name: String) { self.init(uiImage: UIImage(named: name) ?? UIImage()) }
}

extension Session {
    /// A preview talks only to the loopback fixture and never looks for Hubs on the network.
    static func previewing(_ argument: String = "-fixture") -> Bool {
        #if DEBUG && targetEnvironment(simulator)
        let args = ProcessInfo.processInfo.arguments
        return args.contains("-fixture") && args.contains(argument)
        #else
        return false
        #endif
    }

    static func launched() -> Session {
        #if DEBUG && targetEnvironment(simulator)
        // Preview against app/watchos/Tests/fixture.py without touching saved Hubs.
        let args = ProcessInfo.processInfo.arguments
        if args.contains("-fixture") {
            let suite = "HarmonyVision.fixture"
            UserDefaults.standard.removePersistentDomain(forName: suite)
            let hub = Session(defaults: UserDefaults(suiteName: suite)!, vault: HubKeychain(service: suite))
            if args.contains("-devices") { hub.panel = .devices }
            if args.contains("-remotes") { hub.panel = .remotes }
            if !args.contains("-picker") { hub.connect("http://127.0.0.1:18289") }
            return hub
        }
        #endif
        return Session()
    }
}

struct Dashboard: View {
    @EnvironmentObject var hub: Session
    @Environment(\.scenePhase) private var phase
    @State private var editor: RenameTarget?

    var body: some View {
        // The system draws these tabs as an ornament beside the window.
        TabView(selection: $hub.panel) {
            page(.activities, "play.tv.fill") { ActivityGrid(editor: $editor) }
            page(.devices, "hifispeaker.2.fill") { DeviceGrid(editor: $editor) }
            page(.remotes, "av.remote.fill") { Handsets() }
        }
        .ornament(attachmentAnchor: .scene(.bottom), contentAlignment: .center) { RoomBar() }
        .sheet(item: $editor) { RenameSheet(target: $0) }
        .task(id: phase) { if phase == .active { await hub.attend() } }
    }

    private func page(_ panel: Panel, _ symbol: String, @ViewBuilder content: () -> some View) -> some View {
        HStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 22) {
                    Text(panel.rawValue).font(.extraLargeTitle2)
                        .accessibilityAddTraits(.isHeader)
                    content()
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(34)
                .padding(.bottom, 24)
            }
            RemotePad()
                .frame(width: 470)
                .frame(maxHeight: .infinity)
                .background(.black.opacity(0.16))
        }
        .tabItem { Label(panel.rawValue, systemImage: symbol) }
        .tag(panel)
    }
}

/// What's running, which Hub it is on, and power. Always in reach below the window.
private struct RoomBar: View {
    @EnvironmentObject var hub: Session
    @Environment(\.openWindow) private var openWindow
    @State private var details = false
    @State private var confirming = false

    var body: some View {
        HStack(spacing: 14) {
            Button { details = true } label: {
                HStack(spacing: 10) {
                    Circle().fill(hub.offline ? Color.orange : .connected).frame(width: 10, height: 10)
                    VStack(alignment: .leading, spacing: 0) {
                        Text(hub.status?.name ?? "Hub").font(.headline)
                        Text(summary).font(.caption).foregroundStyle(.secondary)
                            .contentTransition(.opacity)
                    }
                    .lineLimit(1)
                }
                .frame(minWidth: 150, maxWidth: 280, alignment: .leading)
            }
            .buttonStyle(.borderless)
            .accessibilityHint("Show Hub details")
            .popover(isPresented: $details) { HubDetails() }
            .onAppear { if Session.previewing("-compact") { openWindow(id: "remote", value: ThisRunOnly.current) } }
            if hub.working { ProgressView().controlSize(.small) }
            Divider().frame(height: 32)
            Button("Open compact remote", systemImage: "rectangle.portrait.on.rectangle.portrait") {
                openWindow(id: "remote", value: ThisRunOnly.current)
            }
            .labelStyle(.iconOnly)
            .help("Open a compact remote")
            Button("Power off", systemImage: "power", role: .destructive) { confirming = true }
                .labelStyle(.iconOnly)
                .help("Power off")
                .disabled(hub.working || hub.offline || hub.current?.state != 2)
                // One stray tap beside the compact remote button must not turn the room off.
                .confirmationDialog("Turn everything off?", isPresented: $confirming, titleVisibility: .visible) {
                    Button("Power off", role: .destructive) { hub.switchActivity(nil) }
                    Button("Cancel", role: .cancel) {}
                } message: {
                    Text("This ends \(hub.running?.name ?? "the activity") and turns off its devices.")
                }
        }
        .padding(.horizontal, 22).padding(.vertical, 12)
        // The bar overlaps the window, so it can't keep growing. Hub details repeats its text in full.
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
        .glassBackgroundEffect(in: .capsule)
        .animation(.smooth, value: summary)
    }

    private var summary: String {
        if hub.offline { return "Unavailable. Reconnecting…" }
        if let feedback = hub.feedback { return feedback }
        if hub.current?.state == 1 { return "Starting…" }
        if hub.current?.state == 3 { return "Powering off…" }
        return hub.running?.name ?? "Everything’s off"
    }
}

private struct HubDetails: View {
    @EnvironmentObject var hub: Session
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        ViewThatFits(in: .vertical) {
            content
            ScrollView { content }
        }
    }

    private var content: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(hub.status?.name ?? "Hub").font(.title2.bold())
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: 10) { facts }
            } else {
                Grid(alignment: .leading, horizontalSpacing: 20, verticalSpacing: 10) { facts }
            }
            if let policy = hub.status?.policy {
                Text(policy.detail).font(.footnote).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            let actions = typeSize.isAccessibilitySize
                ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12)) : AnyLayout(HStackLayout(spacing: 12))
            actions {
                Button("Refresh", systemImage: "arrow.clockwise") { hub.load() }
                    .disabled(hub.working || hub.pairing)
                Button("Switch Hubs", systemImage: "arrow.left.arrow.right") { hub.leave() }
                    .disabled(hub.working)
            }
            .padding(.top, 6)
        }
        .padding(28).frame(width: typeSize.isAccessibilitySize ? 560 : 420, alignment: .leading)
    }

    @ViewBuilder private var facts: some View {
        row("Address", hub.origin)
        row("Firmware", hub.status?.firmware ?? "Unknown")
        row("Memory", hub.status?.ramLabel ?? "Unknown")
    }

    private func row(_ title: String, _ value: String) -> some View {
        GridRow {
            Text(title).foregroundStyle(.secondary)
            Text(value).textSelection(.enabled)
        }
        .accessibilityElement(children: .combine)
    }
}

/// Two or more tiles a row, or one when text is too large to share it.
struct TileGrid<Content: View>: View {
    let minimum: CGFloat
    @ViewBuilder let content: Content
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let wide = typeSize.isAccessibilitySize
        LazyVGrid(columns: [wide ? .init(.flexible()) : .init(.adaptive(minimum: minimum), spacing: 18)],
                  spacing: 18) { content }
    }
}

/// Glass tile with a system hover highlight. Pressing sinks it slightly.
struct TileStyle: ButtonStyle {
    var accent: Color?
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: 28, style: .continuous)
        configuration.label
            .background {
                if let accent {
                    shape.fill(LinearGradient(colors: [accent.opacity(0.42), accent.opacity(0.14)],
                                              startPoint: .topLeading, endPoint: .bottomTrailing))
                        .overlay(shape.strokeBorder(accent.opacity(0.45)))
                } else {
                    shape.fill(.thinMaterial)
                }
            }
            .contentShape([.interaction, .hoverEffect], shape)
            .hoverEffect(.highlight, isEnabled: enabled)
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            // A colored tile is the one in use or starting. Only the others step back.
            .opacity(enabled || accent != nil ? 1 : 0.6)
            .animation(.snappy(duration: 0.2), value: configuration.isPressed)
    }
}

struct LookIcon: View {
    let symbol: String
    let color: Color
    var size: CGFloat = 60

    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.44, weight: .semibold))
            .foregroundStyle(.black.opacity(0.82))
            .frame(width: size, height: size)
            .background(color.gradient, in: Circle())
            .shadow(color: .black.opacity(0.25), radius: 6, y: 3)
            .accessibilityHidden(true)
    }
}

private struct ActivityGrid: View {
    @Binding var editor: RenameTarget?
    @EnvironmentObject var hub: Session

    var body: some View {
        if hub.activities.isEmpty {
            ContentUnavailableView("No activities", systemImage: "tv",
                description: Text("Add activities in the Hub web interface."))
        }
        TileGrid(minimum: 210) {
            ForEach(hub.activities) { activity in
                let active = hub.running?.id == activity.id
                let starting = hub.current?.state == 1 && hub.current?.id == activity.id
                Button {
                    if active { hub.device = nil }
                    else { hub.switchActivity(activity) }
                } label: {
                    VStack(alignment: .leading, spacing: 0) {
                        HStack(alignment: .top) {
                            LookIcon(symbol: activity.look.symbol, color: activity.look.color)
                            Spacer()
                            if starting { ProgressView() }
                        }
                        Spacer(minLength: 18)
                        Text(activity.name).font(.title3.weight(.semibold))
                            .lineLimit(2).minimumScaleFactor(0.8)
                        HStack(spacing: 6) {
                            if active && !hub.offline { Circle().fill(Color.connected).frame(width: 8, height: 8) }
                            Text(starting ? "Starting…" : active ? activeText : devices(activity))
                        }
                        .font(.subheadline)
                        .foregroundStyle(active || starting ? .primary : .secondary)
                    }
                    .padding(20)
                    .frame(maxWidth: .infinity, minHeight: 168, alignment: .leading)
                }
                .buttonStyle(TileStyle(accent: (active || starting) && !hub.offline ? activity.look.color : nil))
                .offset(z: active ? 10 : 0)
                .disabled(hub.working || hub.offline || hub.current?.transitioning == true)
                .accessibilityLabel(active ? "Open \(activity.name) remote" : "Start \(activity.name)")
                .accessibilityValue(active ? activeText : "")
                .contextMenu {
                    if hub.status?.isAdmin == true, hub.status?.identity != nil, activity.settings != nil {
                        Button("Rename activity", systemImage: "pencil") {
                            editor = RenameTarget(activity: activity, device: nil)
                        }
                    }
                }
            }
        }
        .animation(.smooth, value: hub.current)
    }

    private var activeText: String { hub.offline ? "Last active" : "Active" }

    private func devices(_ activity: Activity) -> String {
        activity.deviceIDs.count == 1 ? "1 device" : "\(activity.deviceIDs.count) devices"
    }
}

private struct DeviceGrid: View {
    @Binding var editor: RenameTarget?
    @EnvironmentObject var hub: Session

    var body: some View {
        if hub.devices.isEmpty { ContentUnavailableView("No devices", systemImage: "tv") }
        TileGrid(minimum: 250) {
            ForEach(hub.devices) { item in
                let selected = hub.device?.id == item.id
                Button { hub.device = item } label: {
                    HStack(spacing: 16) {
                        LookIcon(symbol: item.symbol, color: selected ? ActivityLook.tv.color : .white.opacity(0.85), size: 48)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(item.name).font(.headline).lineLimit(2)
                            if !item.type.isEmpty {
                                Text(item.type).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
                            }
                        }
                        Spacer(minLength: 0)
                    }
                    .padding(16)
                    .frame(maxWidth: .infinity, minHeight: 84)
                }
                .buttonStyle(TileStyle(accent: selected ? ActivityLook.tv.color : nil))
                .accessibilityAddTraits(selected ? .isSelected : [])
                .contextMenu {
                    if hub.status?.isAdmin == true, hub.status?.identity != nil {
                        Button("Rename device", systemImage: "pencil") {
                            editor = RenameTarget(activity: nil, device: item)
                        }
                    }
                }
            }
        }
    }
}

private struct RenameTarget: Identifiable {
    let id = UUID()
    let activity: Activity?
    let device: Device?
    var name: String { activity?.name ?? device?.name ?? "" }
}

private struct RenameSheet: View {
    let target: RenameTarget
    @EnvironmentObject var hub: Session
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var failed = false

    var body: some View {
        VStack(spacing: 24) {
            Text("Rename \(target.name)").font(.title2.bold())
            TextField("New name", text: $name).textFieldStyle(.roundedBorder)
            if failed { Text("Change unconfirmed. Refresh before trying again.").foregroundStyle(.orange) }
            HStack {
                Button("Cancel") { dismiss() }
                Button("Save name") {
                    Task {
                        if await hub.rename(activity: target.activity, device: target.device, to: name) { dismiss() }
                        else { failed = true }
                    }
                }.mainAction()
                    .disabled(name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || name == target.name || failed)
            }
        }.disabled(hub.working).padding(44).frame(width: 540)
            .interactiveDismissDisabled(hub.working || name != target.name)
            .onAppear { name = target.name }
    }
}
