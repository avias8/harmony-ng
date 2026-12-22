import SwiftUI
import AppleHubKit

/// The first screen: what is on, its remote, and everything else that can be started.
/// The three bands never move, so the way to a key can be learned by thumb.
struct Control: View {
    /// True until the person has been to another tab. Later visits leave focus on the tabs.
    var claimsFocus = false
    @Environment(Session.self) private var model
    @State private var claimed = false
    @State private var chosen: String?
    @State private var stopping: ActivityState?
    @State private var launching: String?
    @State private var line = KeyLine()
    @FocusState private var spot: Spot?

    enum Spot: Hashable { case activity(String), device(String), key(String), back }

    private var activities: [Activity] { model.activities.filter { $0.id != "-1" } }
    private var devices: [Device] { model.devices.filter { !$0.settings.hiddenOnRemote } }
    private var device: Device? { model.devices.first { $0.id == chosen } }

    private var home: Spot? {
        if let first = model.running ?? activities.first { return .activity(first.id) }
        return devices.first.map { .device($0.id) }
    }

    private func send(_ action: Session.Action) { line.add(action, to: model) }

    var body: some View {
        ZStack {
            if let device {
                DeviceRemote(device: device, spot: $spot, send: { send(.direct(device.id, $0)) }) { leaveDevice() }
                    .transition(.opacity.combined(with: .scale(scale: 0.985)))
            } else {
                room.transition(.opacity)
            }
        }
        .animation(Look.settle, value: chosen)
        #if DEBUG && targetEnvironment(simulator)
        .onAppear {
            let args = ProcessInfo.processInfo.arguments
            if args.contains("-fixture"), args.contains("-direct") { chosen = model.devices.first?.id }
        }
        #endif
        .onExitCommand(perform: device == nil ? nil : { leaveDevice() })
        .onPlayPauseCommand {
            if device == nil, model.route("PlayPause") != nil { send(.key("PlayPause")) }
        }
        .confirmationDialog("Turn everything off?", isPresented: Binding(
            get: { stopping != nil }, set: { if !$0 { stopping = nil } }), titleVisibility: .visible) {
            if let expected = stopping {
                Button("Power off", role: .destructive) {
                    launching = nil
                    Task { await model.perform(.stop, expected: expected) }
                }
            }
        } message: { Text("This ends \(model.running?.name ?? "the activity") and turns off its devices.") }
        .onChange(of: model.current, initial: true) { _, now in
            if now?.state == 0 || now?.state == 2 {
                launching = nil
                claimFocus()
            }
        }
        .onChange(of: model.disconnected) { _, lost in
            if lost {
                launching = nil
                claimed = true
            }
        }
    }

    /// The first launch opens on Select, or on the first activity when everything is off.
    /// Left alone, the focus engine picks Power off.
    private func claimFocus() {
        guard claimsFocus, !claimed else { return }
        claimed = true
        guard chosen == nil else { return }
        // The keys exist only after this update.
        Task { @MainActor in spot = model.running != nil && model.route("Select") != nil ? .key("Select") : home }
    }

    private func leaveDevice() {
        let last = chosen
        chosen = nil
        // The tile exists again only after this update.
        Task { @MainActor in if let last { spot = .device(last) } }
    }

    private var room: some View {
        VStack(alignment: .leading, spacing: 26) {
            stage.frame(height: 400).focusSection()
            shelf("Activities") {
                ForEach(activities) { item in
                    ActivityTile(item: item, active: model.running?.id == item.id, starting: launching == item.id) {
                        guard model.running?.id != item.id else { spot = .key("Select"); return }
                        guard model.ready else { return }
                        launching = item.id
                        send(.start(item.id))
                    }
                    .focused($spot, equals: .activity(item.id))
                }
            }
            if !devices.isEmpty {
                shelf("Devices") {
                    ForEach(devices) { item in
                        Button { chosen = item.id } label: {
                            HStack(spacing: 18) {
                                Image(systemName: deviceIcon(item.type + " " + item.name)).frame(width: 46)
                                Text(item.name).lineLimit(1)
                            }.frame(minWidth: 230, maxWidth: 420, alignment: .leading)
                        }
                        .buttonStyle(SetupButton())
                        .focused($spot, equals: .device(item.id))
                        .accessibilityLabel(item.name)
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .defaultFocus($spot, home)
    }

    private func shelf(_ title: String, @ViewBuilder items: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(title).font(.system(size: 30, weight: .semibold)).foregroundStyle(Look.quiet)
            ScrollView(.horizontal) {
                LazyHStack(spacing: 28) { items() }
            }
            .scrollIndicators(.hidden)
            .scrollClipDisabled()
        }
        .fixedSize(horizontal: false, vertical: true)
        .focusSection()
    }

    // MARK: Stage

    @ViewBuilder private var stage: some View {
        let mood = model.running.map(Mood.init)
        Group {
            if model.disconnected {
                Notice(symbol: "wifi.exclamationmark", title: "Can’t reach \(model.hub?.name ?? "the Hub")",
                       detail: "Check that it has power and is on this network. Trying again every few seconds.",
                       tint: .orange)
            } else if let name = activities.first(where: { $0.id == launching })?.name {
                Notice(symbol: "", title: "Starting \(name)", detail: "The Hub is switching your devices on.", working: true)
            } else if model.current?.transitioning == true {
                Notice(symbol: "", title: model.current?.state == 3 ? "Turning off" : "Switching activity",
                       detail: "This can take a few seconds.", working: true)
            } else if model.current == nil {
                Notice(symbol: "", title: "Checking what’s on", detail: model.hub?.name ?? "", working: true)
            } else if let running = model.running {
                remote(running)
            } else if activities.isEmpty {
                Notice(symbol: "square.stack.3d.up", title: "No activities yet",
                       detail: model.hub?.isAdmin == true ? "Create one in the Activities tab, then start it from here."
                                                          : "Ask the Hub’s administrator to add one.")
            } else {
                Notice(symbol: "moon.stars.fill", title: "Everything is off", detail: "Choose an activity to begin.")
            }
        }
        .panel(tint: model.disconnected ? .orange.opacity(0.6) : mood?.tint)
        .animation(Look.settle, value: model.running?.id)
        .animation(Look.settle, value: launching)
        .animation(Look.settle, value: model.disconnected)
    }

    private func remote(_ running: Activity) -> some View {
        let mood = Mood(running)
        let names = running.deviceIDs.compactMap { id in model.devices.first { $0.id == id }?.name }
        return HStack(spacing: 44) {
            VStack(alignment: .leading, spacing: 0) {
                Glyph(symbol: mood.symbol, tint: mood.tint, size: 84)
                Spacer(minLength: 16)
                Text(running.name).font(.system(size: 54, weight: .bold)).lineLimit(2).minimumScaleFactor(0.7)
                Text(names.joined(separator: " · ")).font(.system(size: 26)).foregroundStyle(Look.quiet)
                    .lineLimit(2).padding(.top, 6)
                Spacer(minLength: 16)
                Button { stopping = model.current } label: { Label("Power off", systemImage: "power") }
                    .buttonStyle(ActionButton())
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .focusSection()
            keys
        }
        .padding(.horizontal, 44).padding(.vertical, 38)
    }

    private var keys: some View {
        HStack(spacing: 40) {
            column([("VolumeUp", "plus", "Volume up"), (muteKey, "speaker.slash.fill", "Mute"), ("VolumeDown", "minus", "Volume down")],
                   caption: "VOL")
            DirectionPad { name, symbol, label in key(name, symbol, label, bare: true) }
            column([("Home", "house.fill", "Home"), ("Menu", "line.3.horizontal", "Menu"), ("Back", "arrow.uturn.backward", "Back")])
            if model.route("ChannelUp") != nil || model.route("ChannelDown") != nil {
                column([("ChannelUp", "chevron.up", "Channel up"), ("Guide", "list.bullet.rectangle", "Guide"),
                        ("ChannelDown", "chevron.down", "Channel down")], caption: "CH")
            }
            transport
        }
    }

    private var muteKey: String { model.route("VolumeMute") != nil ? "VolumeMute" : "Mute" }

    @ViewBuilder private var transport: some View {
        VStack(spacing: 12) {
            HStack(spacing: 12) {
                key("Rewind", "backward.fill", "Rewind")
                if model.route("PlayPause") != nil { key("PlayPause", "playpause.fill", "Play or pause") }
                else { key("Play", "play.fill", "Play") }
                key("FastForward", "forward.fill", "Fast forward")
            }
            HStack(spacing: 12) {
                if model.route("PlayPause") == nil { key("Pause", "pause.fill", "Pause") }
                key("Stop", "stop.fill", "Stop")
                if model.route("Info") != nil { key("Info", "info", "Info") }
            }
        }
    }

    /// Volume and channel read as one rocker, like on the handsets.
    private func column(_ items: [(String, String, String)], caption: String? = nil) -> some View {
        VStack(spacing: 6) {
            ForEach(items, id: \.0) { key($0.0, $0.1, $0.2, bare: true) }
        }
        .padding(.vertical, 6)
        .background(.white.opacity(0.09), in: Capsule())
        .overlay(Capsule().strokeBorder(Look.hairline, lineWidth: 1))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(caption ?? "")
    }

    private func key(_ name: String, _ symbol: String, _ label: String, bare: Bool = false) -> some View {
        Button { send(.key(name)) } label: { Image(systemName: symbol) }
            .buttonStyle(KeyButton(bare: bare))
            .buttonRepeatBehavior(["VolumeUp", "VolumeDown"].contains(name) || name.hasPrefix("Direction") ? .enabled : .disabled)
            .focused($spot, equals: .key(name))
            .accessibilityLabel(label)
            .accessibilityIdentifier(name)
            // Not tied to `ready`: a key that is disabled while its own command is on the way loses focus.
            .disabled(model.route(name) == nil)
    }
}

/// Four directions around Select, on one plate.
struct DirectionPad<Key: View>: View {
    @ViewBuilder let key: (String, String, String) -> Key
    var body: some View {
        ZStack {
            Circle().fill(.white.opacity(0.09))
            Circle().strokeBorder(Look.hairline, lineWidth: 1)
            Circle().fill(.white.opacity(0.08)).frame(width: 112, height: 112)
            VStack(spacing: 6) {
                key("DirectionUp", "chevron.up", "Up")
                HStack(spacing: 6) {
                    key("DirectionLeft", "chevron.left", "Left")
                    key("Select", "circle.fill", "Select")
                    key("DirectionRight", "chevron.right", "Right")
                }
                key("DirectionDown", "chevron.down", "Down")
            }
        }.frame(width: 324, height: 324)
    }
}

/// Presses are sent one at a time in the order they were made. A short queue keeps quick
/// presses from being dropped while an earlier one is still on its way to the Hub.
@MainActor final class KeyLine {
    private var last: Task<Void, Never>?
    private var waiting = 0

    func add(_ action: Session.Action, to model: Session) {
        guard waiting < 4 else { return }
        let state = model.current
        let before = last
        waiting += 1
        last = Task {
            await before?.value
            await model.perform(action, expected: state)
            waiting -= 1
        }
    }
}

struct ActivityTile: View {
    let item: Activity
    let active: Bool
    let starting: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) { Face(item: item, active: active, starting: starting) }
            .buttonStyle(TileButton())
            .accessibilityLabel(item.name)
            .accessibilityValue(active ? "On" : "")
    }

    private struct Face: View {
        let item: Activity
        let active: Bool
        let starting: Bool
        @Environment(\.isFocused) private var focused
        var body: some View {
            let mood = Mood(item)
            VStack(alignment: .leading) {
                HStack {
                    Image(systemName: mood.symbol).font(.system(size: 46, weight: .semibold))
                    Spacer()
                    if starting { ProgressView() }
                    else if active {
                        HStack(spacing: 8) {
                            Circle().fill(.white).frame(width: 12, height: 12)
                            Text("On").font(.system(size: 24, weight: .bold))
                        }
                        .padding(.horizontal, 16).frame(height: 40)
                        .background(.black.opacity(0.28), in: Capsule())
                    }
                }.frame(height: 50)
                Spacer()
                Text(item.name).font(.system(size: 31, weight: .semibold)).lineLimit(1).minimumScaleFactor(0.75)
            }
            .foregroundStyle(.white)
            .padding(24)
            .frame(width: 322, height: 176)
            .background {
                ZStack {
                    Look.base
                    LinearGradient(colors: [mood.tint.opacity(focused || active ? 1 : 0.52), mood.tint.opacity(focused || active ? 0.62 : 0.24)],
                                   startPoint: .topLeading, endPoint: .bottomTrailing)
                }
            }
        }
    }
}

struct TileButton: ButtonStyle {
    @Environment(\.isFocused) private var focused
    @Environment(\.accessibilityReduceMotion) private var still
    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: 28, style: .continuous)
        configuration.label
            .clipShape(shape)
            .overlay(shape.strokeBorder(.white.opacity(focused ? 1 : 0.10), lineWidth: focused ? 5 : 1))
            .shadow(color: .black.opacity(focused ? 0.55 : 0), radius: 28, y: 18)
            .scaleEffect(still ? 1 : configuration.isPressed ? 1.02 : focused ? 1.08 : 1)
            .animation(Look.lift, value: focused)
            .animation(Look.lift, value: configuration.isPressed)
    }
}

/// Every command of one device, in the groups a handset would use.
private struct DeviceRemote: View {
    let device: Device
    var spot: FocusState<Control.Spot?>.Binding
    let send: (DeviceCommand) -> Void
    let close: () -> Void
    @Environment(Session.self) private var model

    private struct Section: Identifiable {
        let id: String
        var items: [DeviceCommand]
    }

    private var sections: [Section] {
        var out = ["Power", "Inputs", "Volume and channel", "Navigation", "Playback", "Numbers", "More"].map { Section(id: $0, items: []) }
        for entry in device.catalog {
            let name = entry.name.lowercased()
            func has(_ words: String...) -> Bool { words.contains(where: name.contains) }
            let slot: Int
            if has("power") { slot = 0 }
            else if has("input", "hdmi", "source") { slot = 1 }
            else if has("volume", "mute", "channel") { slot = 2 }
            else if has("direction", "cursor", "select", "back", "home", "menu", "guide", "info", "exit", "return")
                        && !has("backward") { slot = 3 }
            else if has("play", "pause", "stop", "rewind", "forward", "record", "skip", "track", "eject") { slot = 4 }
            else if has("number") || Int(name) != nil { slot = 5 }
            else { slot = 6 }
            out[slot].items.append(entry)
        }
        let filled = out.filter { !$0.items.isEmpty }
        // One group needs no heading.
        return filled.count == 1 ? [Section(id: "", items: filled[0].items)] : filled
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 34) {
            HStack(spacing: 28) {
                Glyph(symbol: deviceIcon(device.type + " " + device.name), size: 92)
                VStack(alignment: .leading, spacing: 4) {
                    Text(device.name).font(.system(size: 50, weight: .bold)).lineLimit(1)
                    Text([device.manufacturer, device.model].filter { !$0.isEmpty }.joined(separator: " ").ifEmpty(device.type))
                        .font(.system(size: 27)).foregroundStyle(Look.quiet)
                }
                Spacer()
                if model.disconnected {
                    Label("Reconnecting…", systemImage: "wifi.exclamationmark").font(.system(size: 28)).foregroundStyle(.orange)
                }
                Button(action: close) { Label("All activities", systemImage: "chevron.backward") }
                    .buttonStyle(ActionButton()).focused(spot, equals: .back)
            }.focusSection()
            if device.catalog.isEmpty {
                Notice(symbol: "av.remote", title: "No commands", detail: "Add commands to \(device.name) in Harmony-NG Setup.")
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: 34) {
                        ForEach(sections) { section in
                            VStack(alignment: .leading, spacing: 16) {
                                if !section.id.isEmpty {
                                    Text(section.id).font(.system(size: 28, weight: .semibold)).foregroundStyle(Look.quiet)
                                }
                                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 22), count: 5), alignment: .leading, spacing: 18) {
                                    ForEach(Array(section.items.enumerated()), id: \.offset) { _, entry in
                                        Button { send(entry) } label: {
                                            Text(entry.label ?? spoken(entry.name)).lineLimit(1).minimumScaleFactor(0.7)
                                                .frame(maxWidth: .infinity)
                                        }.buttonStyle(SetupButton())
                                    }
                                }
                            }
                        }
                    }.padding(.vertical, 20)
                }
                .scrollIndicators(.hidden)
                .padding(.horizontal, -30).contentMargins(.horizontal, 30, for: .scrollContent)
                .focusSection()
            }
        }
    }
}

private extension String {
    func ifEmpty(_ other: String) -> String { isEmpty ? other : self }
}
