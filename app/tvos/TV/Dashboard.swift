import SwiftUI
import AppleHubKit

enum SectionTab: String, CaseIterable {
    case home = "Home", devices = "Devices", remotes = "Remotes", settings = "Settings"
}

struct Dashboard: View {
    let hub: HubStatus
    @Environment(Session.self) var model
    @Environment(\.scenePhase) private var phase
    @State private var tab = SectionTab.home
    @State private var initialized = false
    @State private var opening = true
    /// A page is open on top of the home screen or the devices, so the tabs step back.
    @State private var remote = false
    @State private var device: Device?
    @State private var editing = false
    /// Activities are edited on top of the page, in the same place, so that the picture can stay.
    @State private var studio: Studio.Entry?
    @Environment(\.accessibilityReduceMotion) private var still
    @FocusState private var tabFocus: SectionTab?

    private func show(_ section: SectionTab) {
        guard section != tab else { return }
        opening = false
        tab = section
        device = nil
        remote = false
    }

    var body: some View {
        ZStack {
            Backdrop(sharp: tab == .home && !remote, dim: tab == .settings ? 0.18 : 0)
            VStack(spacing: 0) {
                header.disabled(model.busy && tab == .settings)
                page.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            }
            // Back climbs to the tabs first. From there the system takes the person out of the app.
            .onExitCommand(perform: tabFocus == nil ? { opening = false; tabFocus = tab } : nil)
            .opacity(studio == nil ? 1 : 0).disabled(studio != nil).accessibilityHidden(studio != nil)
            if let studio {
                Studio(entry: studio, hub: hub) { self.studio = nil }.transition(.opacity)
            }
        }
        .animation(.easeOut(duration: still ? 0.1 : 0.22), value: studio)
        .task(id: phase) { if phase == .active { await model.monitor() } else { model.resetControl() } }
        .onDisappear { model.resetControl() }
        .onAppear {
            guard !initialized else { return }
            initialized = true
            #if DEBUG
            let args = ProcessInfo.processInfo.arguments
            if args.contains("-fixture") {
                if args.contains("-direct") { device = model.devices.first; tab = .devices }
                else if args.contains("Devices") { tab = .devices }
                else if args.contains("Remotes") { tab = .remotes }
                else if args.contains("Settings") { tab = .settings }
                else if args.contains("EditActivities") { tab = .settings; studio = .all }
                else if args.contains("EditActivity"), let id = model.shown.dropFirst().first?.id { studio = .one(id) }
                else if args.contains("EditDevices") { tab = .settings; editing = true }
            }
            #endif
            if tab != .home && device == nil && studio == nil { tabFocus = tab }
        }
        .onChange(of: tabFocus) { before, value in
            guard let value else { return }
            // The first focus is the system's own choice. Only a move by the person cancels the one Home asks for.
            if before != nil { opening = false }
            // Coming up from the page lands on whichever tab is above. That must not change the page.
            if before == nil && value != tab { tabFocus = tab } else { show(value) }
        }
        .fullScreenCover(isPresented: $editing) { DeviceEditor(hub: hub) }
    }

    @ViewBuilder private var page: some View {
        switch tab {
        case .home: Home(opening: $opening, remote: $remote, away: studio != nil) { studio = .one($0) }
        case .devices: DevicesPage(chosen: $device)
        case .remotes:
            Handsets().padding(.top, 34).task { if hub.isAdmin, let api = model.client { await model.loadRemotes(api) } }
        case .settings: SettingsPage(hub: hub, away: studio != nil, activities: { studio = .all }) { editing = true }.padding(.top, 34)
        }
    }

    // MARK: Header

    private var header: some View {
        HStack(spacing: 24) {
            HStack(spacing: 16) {
                Circle().fill(model.disconnected ? .orange : model.running != nil ? Look.live : Look.ink.opacity(0.4))
                    .frame(width: 13, height: 13)
                Text(hub.name).font(.system(size: 31, weight: .semibold)).lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
            .accessibilityValue(state)
            HStack(spacing: 4) {
                ForEach(SectionTab.allCases, id: \.self) { item in
                    Button(item.rawValue) { show(item) }
                        .buttonStyle(SetupButton(selected: item == tab, compact: true))
                        .focused($tabFocus, equals: item)
                        .accessibilityAddTraits(item == tab ? .isSelected : [])
                }
            }
            .fixedSize().padding(6)
            .background(.ultraThinMaterial, in: Capsule())
            .glassEdge(38, strength: 0.5)
            .defaultFocus($tabFocus, tab)
            .focusSection()
            TimelineView(.everyMinute) { moment in
                Text(moment.date, format: .dateTime.hour().minute())
                    .font(.system(size: 31, weight: .semibold)).monospacedDigit()
            }.frame(maxWidth: .infinity, alignment: .trailing)
        }
        .shadow(color: Look.halo(0.3), radius: 12)
    }

    private var state: String {
        if model.disconnected { return "Reconnecting" }
        if let running = model.running { return running.name + " is on" }
        switch model.current?.state {
        case 0: return "Everything is off"
        case 1, 3: return "Switching"
        default: return "Checking"
        }
    }
}

/// Changing devices: the list on the left, what can be set on the right.
struct DeviceEditor: View {
    let hub: HubStatus
    @Environment(Session.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var selected: String?
    @State private var dirty = false
    @State private var revision = 0
    @FocusState private var row: String?
    @FocusState private var firstSetting: Bool

    private var initial: String? { model.devices.first?.id }

    var body: some View {
        VStack(alignment: .leading, spacing: 26) {
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text(hub.name).font(.system(size: 28, weight: .semibold)).foregroundStyle(Look.quiet)
                    Text("Devices").font(.system(size: 56, weight: .bold)).tracking(-0.8)
                }
                Spacer()
                Button("Done") { dismiss() }.buttonStyle(ActionButton()).disabled(dirty || model.busy)
            }.focusSection()
            HStack(alignment: .top, spacing: 56) {
                sidebar.disabled(dirty || model.busy)
                Group {
                    if let device = model.devices.first(where: { $0.id == selected ?? initial }) {
                        DevicePane(model: model, device: device, dirty: $dirty, first: $firstSetting) {
                            dirty = false
                            revision += 1
                            row = device.id
                        }
                        .id(device.id)
                        .id(revision)
                        .transition(.opacity)
                    } else {
                        Notice(symbol: "tv", title: "No devices yet", detail: "Add devices in Harmony-NG Setup, then refresh under Settings.")
                    }
                }
                .animation(.easeOut(duration: 0.18), value: selected)
                .frame(maxWidth: .infinity, maxHeight: .infinity).focusSection()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(Backdrop(dim: 0.22))
        .onAppear { selected = initial; row = initial }
        .defaultFocus($row, initial)
        .onExitCommand(perform: dirty ? nil : { dismiss() })
        .onChange(of: row) { _, value in
            guard let value, !dirty else { return }
            if selected != value { model.savedMessage = nil }
            selected = value
        }
    }

    private var sidebar: some View {
        ScrollView {
            VStack(spacing: 12) {
                ForEach(model.devices) { item in
                    Button {
                        selected = item.id
                        if hub.isAdmin { firstSetting = true }
                    } label: {
                        HStack(spacing: 20) {
                            Image(systemName: deviceIcon(item.type + " " + item.name)).frame(width: 56)
                            Text(item.name).lineLimit(1).minimumScaleFactor(0.75)
                            Spacer(minLength: 0)
                        }
                    }
                    .buttonStyle(SetupButton(selected: selected == item.id, tint: Look.ink))
                    .focused($row, equals: item.id)
                    .accessibilityLabel(item.name)
                }
            }.padding(.horizontal, 16).padding(.vertical, 14)
        }.scrollIndicators(.hidden)
            .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .white, location: 0.018),
                                         .init(color: .white, location: 0.94), .init(color: .clear, location: 1)],
                                 startPoint: .top, endPoint: .bottom))
            .frame(width: 540).padding(.leading, -16).focusSection()
    }
}

/// The Hub itself: what it is, how it is doing, and leaving it.
struct SettingsPage: View {
    let hub: HubStatus
    /// The activities are open on top of this page.
    let away: Bool
    let activities: () -> Void
    let devices: () -> Void
    @FocusState private var onActivities: Bool
    @Environment(Session.self) private var model
    @State private var plugins = false
    @State private var note: String?
    @State private var room: [String] = []

    var body: some View {
        HStack(alignment: .top, spacing: 56) {
            VStack(alignment: .leading, spacing: 10) {
                Image("harmony-hub").resizable().scaledToFit().frame(height: 210).frame(maxWidth: .infinity)
                    .shadow(color: Look.shadow(0.5), radius: 30, y: 18).padding(.bottom, 26)
                Text(hub.name).font(.system(size: 50, weight: .bold)).lineLimit(2).minimumScaleFactor(0.7)
                Text(model.address).font(.system(size: 26)).foregroundStyle(Look.quiet).lineLimit(1).minimumScaleFactor(0.7)
                Divider().padding(.vertical, 16)
                fact("Access", hub.isAdmin ? "Administrator" : "View only")
                if hub.firmware != "Unknown" { fact("Firmware", hub.firmware) }
                fact("Memory", hub.ramLabel.replacingOccurrences(of: " RAM", with: ""))
                ForEach(room, id: \.self) { text in
                    let parts = text.split(separator: " ", maxSplits: 2).map(String.init)
                    fact(parts.last == "RAM available" ? "Free memory" : "Free storage", parts.prefix(2).joined(separator: " "))
                }
                if let policy = hub.policy {
                    Text(policy.detail).font(.system(size: 24)).foregroundStyle(Look.quiet).padding(.top, 14)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 20)
                Text("Harmony-NG by iranl and contributors").font(.system(size: 24)).foregroundStyle(Look.faint)
            }
            .padding(44).frame(width: 680, alignment: .leading).panel()
            VStack(spacing: 14) {
                setting("Edit activities", "square.stack.3d.up.fill", "\(model.shown.count)") { activities() }
                    .focused($onActivities)
                setting("Edit devices", "tv.fill", "\(model.devices.count)") { devices() }
                setting("Refresh", "arrow.clockwise", note ?? "Activities and devices", chevron: false) {
                    Task {
                        await model.refresh()
                        if model.message == nil {
                            note = "Up to date"
                        }
                    }
                }
                if hub.isAdmin { setting("Plugin status", "puzzlepiece.extension.fill", "Memory and storage") { plugins = true } }
                setting("Switch Hub", "rectangle.2.swap",
                        model.remembered ? "Keeps this sign-in" : model.hasLogin ? "Ends this sign-in" : "Choose another", chevron: false) { model.leave() }
                if model.hasLogin {
                    setting("Sign Out", "rectangle.portrait.and.arrow.right", "Removes it from this Apple TV", chevron: false) {
                        Task { await model.signOut() }
                    }
                }
            }.frame(maxWidth: .infinity).focusSection()
        }
        .padding(.top, 14)
        .task {
            // Extra detail only. The Plugin status page explains a failure.
            guard hub.isAdmin, let sample = try? await model.readPlugins() else { return }
            withAnimation(Look.settle) { room = sample.capacity }
        }
        .onChange(of: away) { _, now in if !now { Task { @MainActor in onActivities = true } } }
        .fullScreenCover(isPresented: $plugins) {
            PluginPage().id(model.hub?.identity)
        }
    }

    private func fact(_ title: String, _ value: String) -> some View {
        HStack {
            Text(title).foregroundStyle(Look.quiet)
            Spacer()
            Text(value).fontWeight(.semibold).lineLimit(1).minimumScaleFactor(0.7)
        }.font(.system(size: 28)).padding(.vertical, 5)
    }
}
