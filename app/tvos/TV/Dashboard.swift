import SwiftUI
import AppleHubKit

enum SectionTab: String, CaseIterable {
    case control = "Control", activities = "Activities", devices = "Devices", remotes = "Remotes", hub = "Hub"
}

enum Selection: Hashable {
    case activity(String), device(String), create
}

struct Dashboard: View {
    let hub: HubStatus
    @Environment(Session.self) var model
    @Environment(\.scenePhase) private var phase
    @State private var tab = SectionTab.control
    @State private var selected: Selection?
    @State private var dirty = false
    @State private var initialized = false
    @State private var revision = 0
    @State private var opening = true
    @FocusState private var tabFocus: SectionTab?
    @FocusState private var row: Selection?
    @FocusState private var firstSetting: Bool

    private var initial: Selection? {
        switch tab {
        case .activities: model.activities.first.map { .activity($0.id) }
        case .devices: model.devices.first.map { .device($0.id) }
        case .control, .remotes, .hub: nil
        }
    }

    private func show(_ section: SectionTab) {
        guard section != tab else { return }
        opening = false
        tab = section
        selected = initial
        model.savedMessage = nil
    }

    var body: some View {
        VStack(spacing: 34) {
            header.disabled(dirty || (model.busy && tab != .control))
            page.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
        // Back climbs to the tabs first. From there the system takes the person out of the app.
        .onExitCommand(perform: tabFocus == nil && !dirty ? { tabFocus = tab } : nil)
        .task(id: phase) { if phase == .active { await model.monitor() } else { model.resetControl() } }
        .onDisappear { model.resetControl() }
        .onAppear {
            guard !initialized else { return }
            initialized = true
            #if DEBUG
            let args = ProcessInfo.processInfo.arguments
            if args.contains("-fixture") {
                tab = SectionTab.allCases.first { args.contains($0.rawValue) } ?? .activities
            }
            #endif
            selected = initial
            row = selected
            if tab == .remotes || tab == .hub { tabFocus = tab }
        }
        .onChange(of: tabFocus) { before, value in
            guard let value else { return }
            // The first focus is the system's own choice. Only a move by the person cancels the one Control asks for.
            if before != nil { opening = false }
            // Coming up from the page lands on whichever tab is above. That must not change the page.
            if before == nil && value != tab { tabFocus = tab } else { show(value) }
        }
        .onChange(of: row) { _, value in
            guard let value, !dirty, value != .create else { return }
            if selected != value { model.savedMessage = nil }
            selected = value
        }
    }

    @ViewBuilder private var page: some View {
        switch tab {
        case .control: Control(opening: $opening)
        case .remotes:
            Handsets().task { if hub.isAdmin, let api = model.client { await model.loadRemotes(api) } }
        case .hub: HubPage(hub: hub) { selected = initial; revision += 1 }
        case .activities, .devices: settings
        }
    }

    // MARK: Header

    private var header: some View {
        HStack(spacing: 24) {
            HStack(spacing: 20) {
                Image("Mark").resizable().frame(width: 72, height: 72).clipShape(.circle)
                VStack(alignment: .leading, spacing: 2) {
                    Text(hub.name).font(.system(size: 32, weight: .bold)).lineLimit(1)
                    HStack(spacing: 10) {
                        Circle().fill(model.disconnected ? .orange : model.running != nil ? .green : .white.opacity(0.35))
                            .frame(width: 11, height: 11)
                        Text(state).lineLimit(1)
                    }.font(.system(size: 24, weight: .medium)).foregroundStyle(Look.quiet)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
            HStack(spacing: 4) {
                ForEach(SectionTab.allCases, id: \.self) { item in
                    Button(item.rawValue) {
                        show(item)
                        row = selected
                    }
                    .buttonStyle(SetupButton(selected: item == tab, compact: true))
                    .focused($tabFocus, equals: item)
                    .accessibilityAddTraits(item == tab ? .isSelected : [])
                }
            }
            .fixedSize().padding(7)
            .background(.white.opacity(0.07), in: Capsule())
            .overlay(Capsule().strokeBorder(Look.hairline, lineWidth: 1))
            .defaultFocus($tabFocus, tab)
            .focusSection()
            TimelineView(.everyMinute) { moment in
                Text(moment.date, format: .dateTime.hour().minute())
                    .font(.system(size: 34, weight: .semibold)).monospacedDigit().foregroundStyle(.white.opacity(0.86))
            }.frame(maxWidth: .infinity, alignment: .trailing)
        }
    }

    private var state: String {
        if model.disconnected { return "Reconnecting…" }
        if let running = model.running { return running.name }
        switch model.current?.state {
        case 0: return "Everything is off"
        case 1, 3: return "Switching…"
        default: return "Checking…"
        }
    }

    // MARK: Settings

    private var settings: some View {
        HStack(alignment: .top, spacing: 56) {
            sidebar.disabled(dirty || model.busy)
            Group {
                if let selection = selected ?? initial {
                    SettingsPane(model: model, selection: selection, dirty: $dirty, first: $firstSetting) {
                        dirty = false
                        revision += 1
                        if selection == .create { selected = initial }
                        row = selected ?? initial
                    }
                    .id(selection)
                    .id(revision)
                    .transition(.opacity)
                } else if tab == .activities {
                    Notice(symbol: "square.stack.3d.up", title: "No activities yet",
                           detail: !model.devices.isEmpty && hub.isAdmin ? "Select New activity to make the first one."
                                                                         : "Add devices in Harmony-NG Setup, then refresh from the Hub tab.")
                } else {
                    Notice(symbol: "tv", title: "No devices yet", detail: "Add devices in Harmony-NG Setup, then refresh from the Hub tab.")
                }
            }
            .animation(.easeOut(duration: 0.18), value: selected)
            .frame(maxWidth: .infinity, maxHeight: .infinity).focusSection()
        }
    }

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 18) {
            ScrollView {
                VStack(spacing: 12) {
                    if tab == .activities {
                        ForEach(model.activities) { item in
                            entry(.activity(item.id), item.name, Mood(item).symbol, Mood(item).tint)
                        }
                    } else {
                        ForEach(model.devices) { item in
                            entry(.device(item.id), item.name, deviceIcon(item.type + " " + item.name), sky)
                        }
                    }
                }.padding(.horizontal, 16).padding(.vertical, 14)
            }.scrollIndicators(.hidden)
                .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .white, location: 0.018),
                                             .init(color: .white, location: 0.94), .init(color: .clear, location: 1)],
                                     startPoint: .top, endPoint: .bottom))
            if tab == .activities && hub.isAdmin && !model.devices.isEmpty {
                Button {
                    selected = .create
                    dirty = true
                    model.savedMessage = nil
                    firstSetting = true
                } label: {
                    Label("New activity", systemImage: "plus").frame(maxWidth: .infinity)
                }.buttonStyle(SetupButton(selected: selected == .create))
                .padding(.horizontal, 16)
            }
        }.frame(width: 540).padding(.leading, -16).focusSection()
    }

    private func entry(_ target: Selection, _ name: String, _ symbol: String, _ tint: Color) -> some View {
        Button {
            selected = target
            if hub.isAdmin { firstSetting = true }
        } label: {
            HStack(spacing: 20) {
                Glyph(symbol: symbol, tint: tint, size: 52)
                Text(name).lineLimit(1).minimumScaleFactor(0.75)
                Spacer(minLength: 0)
            }
        }
        .buttonStyle(SetupButton(selected: selected == target, tint: .white))
        .focused($row, equals: target)
        .accessibilityLabel(name)
    }
}

/// The Hub itself: what it is, how it is doing, and leaving it.
private struct HubPage: View {
    let hub: HubStatus
    let reloaded: () -> Void
    @Environment(Session.self) private var model
    @State private var plugins = false
    @State private var note: String?
    @State private var room: [String] = []

    var body: some View {
        HStack(alignment: .top, spacing: 56) {
            VStack(alignment: .leading, spacing: 10) {
                Image("harmony-hub").resizable().scaledToFit().frame(height: 210).frame(maxWidth: .infinity)
                    .shadow(color: .black.opacity(0.5), radius: 30, y: 18).padding(.bottom, 26)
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
                Text("Harmony-NG by iranl and contributors").font(.system(size: 24)).foregroundStyle(.white.opacity(0.55))
            }
            .padding(44).frame(width: 680, alignment: .leading).panel(tint: sky.opacity(0.7))
            VStack(spacing: 14) {
                HStack(spacing: 18) {
                    count(model.activities.filter { $0.id != "-1" }.count, "Activities", "square.stack.3d.up.fill")
                    count(model.devices.count, "Devices", "tv.fill")
                }.padding(.bottom, 16)
                setting("Refresh", "arrow.clockwise", note ?? "Activities and devices", chevron: false) {
                    Task {
                        await model.refresh()
                        if model.message == nil {
                            note = "Up to date"
                            reloaded()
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
        .fullScreenCover(isPresented: $plugins) {
            PluginPage().id(model.hub?.identity)
        }
    }

    private func count(_ amount: Int, _ title: String, _ symbol: String) -> some View {
        HStack(spacing: 24) {
            Glyph(symbol: symbol, size: 72)
            VStack(alignment: .leading, spacing: 0) {
                Text("\(amount)").font(.system(size: 50, weight: .bold)).monospacedDigit().contentTransition(.numericText())
                Text(title).font(.system(size: 26)).foregroundStyle(Look.quiet)
            }
            Spacer(minLength: 0)
        }
        .padding(28).frame(maxWidth: .infinity).panel()
        .accessibilityElement(children: .combine)
    }

    private func fact(_ title: String, _ value: String) -> some View {
        HStack {
            Text(title).foregroundStyle(Look.quiet)
            Spacer()
            Text(value).fontWeight(.semibold).lineLimit(1).minimumScaleFactor(0.7)
        }.font(.system(size: 28)).padding(.vertical, 5)
    }
}
