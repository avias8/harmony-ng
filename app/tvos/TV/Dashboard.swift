import SwiftUI
import AppleHubKit

enum SectionTab: String, CaseIterable {
    case activities = "Activities", devices = "Devices", remotes = "Remotes"
}

enum Selection: Hashable {
    case activity(String), device(String), create
}

struct Dashboard: View {
    let hub: HubStatus
    @Environment(Session.self) var model
    @State private var tab = SectionTab.activities
    @State private var selected: Selection?
    @State private var dirty = false
    @State private var initialized = false
    @State private var revision = 0
    @FocusState private var row: Selection?
    @FocusState private var firstSetting: Bool

    private var initial: Selection? {
        switch tab {
        case .activities: model.activities.first.map { .activity($0.id) }
        case .devices: model.devices.first.map { .device($0.id) }
        case .remotes: nil
        }
    }

    private func show(_ section: SectionTab) {
        tab = section
        selected = initial
        model.savedMessage = nil
        row = selected
    }

    var body: some View {
        VStack(spacing: 44) {
            header.disabled(dirty || model.busy)
            if tab == .remotes {
                Handsets()
                    .frame(maxHeight: .infinity)
                    .task { if hub.isAdmin, let api = model.client { await model.loadRemotes(api) } }
            } else {
                HStack(alignment: .top, spacing: 62) {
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
                        } else {
                            ContentUnavailableView(tab == .activities ? "No activities" : "No devices",
                                systemImage: tab == .activities ? "square.stack.3d.up" : "tv",
                                description: Text(tab == .activities && !model.devices.isEmpty && hub.isAdmin
                                    ? "Select New activity to get started." : "Add devices in Harmony-NG Setup, then refresh."))
                        }
                    }.frame(maxWidth: .infinity, maxHeight: .infinity).focusSection()
                }
            }
        }
        .padding(.horizontal, 16)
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
        }
        .onChange(of: row) { _, value in
            guard let value, !dirty, value != .create else { return }
            if selected != value { model.savedMessage = nil }
            selected = value
        }
    }

    private var header: some View {
        HStack(spacing: 20) {
            Image("Mark").resizable().frame(width: 84, height: 84).clipShape(.circle)
            VStack(alignment: .leading, spacing: 4) {
                Text(hub.name).font(.system(size: 34, weight: .semibold)).lineLimit(1)
                Text(hub.ramLabel).font(.caption).foregroundStyle(.secondary)
                if let policy = hub.policy { Text(policy.detail).font(.system(size: 20)).foregroundStyle(.secondary) }
                Label(hub.isAdmin ? "Hub setup" : "View only", systemImage: hub.isAdmin ? "slider.horizontal.3" : "lock")
                    .font(.system(size: 24, weight: .medium)).foregroundStyle(sky)
            }.frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: 6) {
                ForEach(SectionTab.allCases, id: \.self) { item in
                    Button(item.rawValue) { show(item) }
                        .buttonStyle(SetupButton(selected: item == tab, compact: true))
                }
            }.fixedSize(horizontal: true, vertical: false).padding(7).background(.white.opacity(0.065), in: Capsule())
            HStack(spacing: 22) {
                if tab != .remotes {
                    Button {
                        Task {
                            await model.refresh()
                            revision += 1
                            selected = initial
                        }
                    } label: { Image(systemName: "arrow.clockwise") }.accessibilityLabel("Refresh")
                }
                Button("Switch Hub") { model.leave() }
                if model.hasLogin {
                    Button { Task { await model.signOut() } } label: {
                        Label("Sign Out", systemImage: "rectangle.portrait.and.arrow.right")
                            .labelStyle(.iconOnly)
                    }.accessibilityLabel("Sign Out")
                }
            }.font(.system(size: 28)).frame(maxWidth: .infinity, alignment: .trailing)
        }.focusSection()
    }

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 20) {
            HStack {
                Text(tab.rawValue).font(.system(size: 46, weight: .bold))
                Spacer()
                Text("\(tab == .activities ? model.activities.count : model.devices.count)")
                    .font(.system(size: 28, weight: .semibold)).foregroundStyle(.secondary)
            }.padding(.horizontal, 16)
            ScrollView {
                VStack(spacing: 13) {
                    if tab == .activities {
                        ForEach(model.activities) { item in
                            entry(.activity(item.id), item.name, activityIcon(item.name + item.icon))
                        }
                    } else {
                        ForEach(model.devices) { item in
                            entry(.device(item.id), item.name, deviceIcon(item.type + item.name))
                        }
                    }
                }.padding(14)
            }.scrollIndicators(.hidden)
                .mask(LinearGradient(stops: [.init(color: .white, location: 0.94), .init(color: .clear, location: 1)],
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
                .padding(.horizontal, 14)
            }
        }.frame(width: 555).focusSection()
    }

    private func entry(_ target: Selection, _ name: String, _ symbol: String) -> some View {
        Button {
            selected = target
            if hub.isAdmin { firstSetting = true }
        } label: {
            HStack(spacing: 20) {
                Image(systemName: symbol).frame(width: 52)
                Text(name).lineLimit(1).minimumScaleFactor(0.75)
                Spacer()
                Image(systemName: "chevron.right").font(.system(size: 20, weight: .bold)).opacity(0.65)
            }
        }
        .buttonStyle(SetupButton(selected: selected == target))
        .focused($row, equals: target)
        .accessibilityLabel(name)
    }
}

struct SetupButton: ButtonStyle {
    var selected = false
    var compact = false
    @Environment(\.isFocused) private var focused
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: compact ? 29 : 32, weight: .medium))
            .padding(.horizontal, compact ? 32 : 24).frame(height: compact ? 66 : 86)
            .foregroundStyle(focused ? Color.black : selected ? sky : .white)
            .background(focused ? Color.white : selected ? sky.opacity(0.18) : .white.opacity(compact ? 0 : 0.065),
                        in: RoundedRectangle(cornerRadius: compact ? 38 : 19))
            .scaleEffect(configuration.isPressed ? 0.97 : focused ? 1.025 : 1)
            .animation(.easeOut(duration: 0.16), value: focused)
    }
}

func activityIcon(_ name: String) -> String {
    for (key, symbol) in [("game","gamecontroller.fill"),("music","music.note"),("movie","film"),
                          ("apple","appletv.fill"),("radio","radio.fill"),("listen","headphones"),
                          ("sport","soccerball"),("blu-ray","opticaldisc")] {
        if name.lowercased().contains(key) { return symbol }
    }
    return "tv.fill"
}

func deviceIcon(_ name: String) -> String {
    let text = name.lowercased()
    if ["audio","receiver","sound","speaker"].contains(where: text.contains) { return "hifispeaker.2.fill" }
    if text.contains("apple") { return "appletv.fill" }
    if text.contains("tv") || text.contains("television") { return "tv.fill" }
    if text.contains("bluetooth") { return "dot.radiowaves.left.and.right" }
    return "cpu"
}
