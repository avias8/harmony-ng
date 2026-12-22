import SwiftUI
import AppleHubKit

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

/// Words on the left, the keys on the right. An activity and a device look the same here, so the
/// way to a key can be learned by thumb.
private struct RemoteFrame<Status: View, Extra: View, Actions: View, Keys: View>: View {
    let title: String
    @ViewBuilder let status: () -> Status
    @ViewBuilder let extra: () -> Extra
    @ViewBuilder let actions: () -> Actions
    @ViewBuilder let keys: () -> Keys

    var body: some View {
        HStack(alignment: .center, spacing: 60) {
            VStack(alignment: .leading, spacing: 0) {
                status().font(.system(size: 29, weight: .semibold)).frame(height: 40).padding(.bottom, 8)
                Text(title).font(.system(size: 84, weight: .bold)).tracking(-1.8).lineLimit(2).minimumScaleFactor(0.6)
                    .fixedSize(horizontal: false, vertical: true)
                extra().padding(.top, 22)
                HStack(spacing: 22) { actions() }.buttonStyle(ActionButton(large: true)).padding(.top, 40)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .focusSection()
            keys()
        }
        .frame(maxHeight: .infinity)
        .padding(.bottom, 30)
    }
}

/// The remote of the activity that is on.
struct RemotePage: View {
    let activity: Activity
    let line: KeyLine
    let open: (Device) -> Void
    let stop: () -> Void
    let close: () -> Void
    @Environment(Session.self) private var model
    @FocusState private var key: String?

    private var devices: [Device] { activity.deviceIDs.compactMap { id in model.devices.first { $0.id == id } } }

    var body: some View {
        RemoteFrame(title: activity.name) {
            Trouble { HStack(spacing: 14) { Circle().fill(Look.live).frame(width: 13, height: 13); Text("On now") } }
        } extra: {
            // Each one opens its own remote, for the key that no activity has.
            VStack(alignment: .leading, spacing: 10) {
                ForEach(devices.prefix(4)) { item in
                    Button { open(item) } label: {
                        HStack(spacing: 16) {
                            Image(systemName: deviceIcon(item.type + " " + item.name)).frame(width: 44)
                            Text(item.name).lineLimit(1)
                        }
                    }
                    .buttonStyle(QuietButton())
                    .accessibilityLabel(item.name)
                }
            }.padding(.leading, -22)
        } actions: {
            Button(action: stop) { Label("Power off", systemImage: "power") }
        } keys: {
            RemoteKeys(has: { model.route($0) != nil }, press: { line.add(.key($0), to: model) }, focus: $key)
        }
        .defaultFocus($key, "Select")
        .onAppear { Task { @MainActor in key = "Select" } }
        .onExitCommand(perform: close)
    }
}

/// Says in place that the Hub is gone. The keys stay where they are.
private struct Trouble<Normal: View>: View {
    @ViewBuilder let normal: () -> Normal
    @Environment(Session.self) private var model
    var body: some View {
        if model.disconnected {
            Label("Can’t reach \(model.hub?.name ?? "the Hub")", systemImage: "wifi.exclamationmark").foregroundStyle(.orange)
        } else { normal() }
    }
}

/// One device with the keys it has, and the rest of its commands a page away.
struct DevicePage: View {
    let device: Device
    let close: () -> Void
    @Environment(Session.self) private var model
    @State private var line = KeyLine()
    @State private var all = false
    @FocusState private var key: String?
    @FocusState private var more: Bool

    private func send(_ entry: DeviceCommand) { line.add(.direct(device.id, entry), to: model) }

    /// The command behind a key of the on-screen remote, if this device has one.
    private func entry(_ key: String) -> DeviceCommand? {
        let names = HarmonyRemoteSpec.defaultCandidates[key] ?? [key]
        for name in names {
            let hits = device.catalog.filter { $0.name.caseInsensitiveCompare(name) == .orderedSame }
            // The same name over two transports is ambiguous: both stay in the list of all commands.
            if hits.count == 1 { return hits[0] }
        }
        return nil
    }

    private var pad: Bool { !RemoteKeys.shown { entry($0) != nil }.isEmpty }
    private var power: [(String, DeviceCommand)] {
        [("Turn on", "PowerOn"), ("Turn off", "PowerOff"), ("Power", "PowerToggle")].compactMap { title, name in
            let hits = device.catalog.filter { $0.name.caseInsensitiveCompare(name) == .orderedSame }
            return hits.count == 1 ? (title, hits[0]) : nil
        }
    }

    var body: some View {
        RemoteFrame(title: device.name) {
            Trouble {
                HStack(spacing: 16) {
                    Image(systemName: deviceIcon(device.type + " " + device.name))
                    Text([device.manufacturer, device.model].filter { !$0.isEmpty }.joined(separator: " ").ifEmpty(device.type)).lineLimit(1)
                }.foregroundStyle(Look.quiet)
            }
        } extra: {
            HStack(spacing: 22) {
                ForEach(power.prefix(2), id: \.0) { title, command in
                    Button(title) { send(command) }
                }
            }.buttonStyle(ActionButton(large: true))
        } actions: {
            if !device.catalog.isEmpty {
                Button { all = true } label: { Label("All commands", systemImage: "square.grid.2x2.fill") }.focused($more)
            }
        } keys: {
            if pad {
                RemoteKeys(has: { entry($0) != nil }, press: { if let hit = entry($0) { send(hit) } }, focus: $key)
            } else if device.catalog.isEmpty {
                Notice(symbol: "av.remote", title: "No commands", detail: "Add commands to \(device.name) in Harmony-NG Setup.")
            }
        }
        .onAppear {
            let select = entry("Select") != nil
            Task { @MainActor in if select { key = "Select" } else { more = true } }
        }
        .onExitCommand(perform: close)
        .fullScreenCover(isPresented: $all) { AllCommands(device: device, send: send) }
    }
}

/// Every command of one device, in the groups a handset would use.
private struct AllCommands: View {
    let device: Device
    let send: (DeviceCommand) -> Void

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
        return out.filter { !$0.items.isEmpty }
    }

    var body: some View {
        SetupPage(title: "All commands", context: device.name) {
            ForEach(sections) { section in
                Text(section.id).font(.system(size: 28, weight: .semibold)).foregroundStyle(Look.quiet).padding(.top, 10)
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 22), count: 4), alignment: .leading, spacing: 18) {
                    ForEach(Array(section.items.enumerated()), id: \.offset) { _, entry in
                        Button { send(entry) } label: {
                            Text(entry.label ?? spoken(entry.name)).lineLimit(1).minimumScaleFactor(0.7).frame(maxWidth: .infinity)
                        }.buttonStyle(SetupButton())
                    }
                }
            }
        }
    }
}

/// The keys people use most.
struct RemoteKeys: View {
    let has: (String) -> Bool
    let press: (String) -> Void
    var focus: FocusState<String?>.Binding

    /// Names of the keys this device or activity gets here.
    static func shown(_ has: (String) -> Bool) -> [String] {
        ["DirectionUp", "DirectionDown", "Select", "VolumeUp", "VolumeDown", "VolumeMute", "Mute", "Home", "Menu", "Back",
         "ChannelUp", "ChannelDown", "Play", "PlayPause", "Pause", "Stop", "Rewind", "FastForward"].filter(has)
    }

    private var mute: String { has("VolumeMute") ? "VolumeMute" : "Mute" }
    private func offers(_ names: String...) -> Bool { names.contains(where: has) }

    var body: some View {
        VStack(alignment: .leading, spacing: 44) {
            HStack(spacing: 44) {
                if offers("DirectionUp", "DirectionDown", "Select") { pad.focusSection() }
                if offers("Home", "Menu", "Back") {
                    VStack(spacing: 0) {
                        round("Back", "arrow.uturn.backward", "Back")
                        Spacer()
                        round("Home", "house.fill", "Home")
                        Spacer()
                        round("Menu", "line.3.horizontal", "Menu")
                    }.frame(height: 520).focusSection()
                }
                if offers("VolumeUp", "VolumeDown", mute) {
                    rocker([("VolumeUp", "speaker.plus.fill", "Volume up"), (mute, "speaker.slash.fill", "Mute"),
                            ("VolumeDown", "speaker.minus.fill", "Volume down")], "Volume")
                }
                if offers("ChannelUp", "ChannelDown") {
                    rocker([("ChannelUp", "CH+", "Channel up"), ("Guide", "list.bullet.rectangle", "Guide"),
                            ("ChannelDown", "CH−", "Channel down")], "Channel")
                }
            }
            if offers("Play", "PlayPause", "Pause", "Stop", "Rewind", "FastForward") { transport.focusSection() }
        }
    }

    private var pad: some View {
        let reach: CGFloat = 190
        return ZStack {
            Circle().fill(.white.opacity(0.11))
            Circle().fill(.white.opacity(0.10)).frame(width: 190, height: 190)
            key("DirectionUp", "chevron.up", "Up", size: 118, bare: true).offset(y: -reach)
            key("DirectionDown", "chevron.down", "Down", size: 118, bare: true).offset(y: reach)
            key("DirectionLeft", "chevron.left", "Left", size: 118, bare: true).offset(x: -reach)
            key("DirectionRight", "chevron.right", "Right", size: 118, bare: true).offset(x: reach)
            key("Select", "OK", "Select", size: 176, bare: true)
        }
        .frame(width: 520, height: 520)
        .glassEdge(260)
    }

    private var transport: some View {
        HStack(spacing: 20) {
            pill("Rewind", "backward.fill", "Rewind")
            if has("PlayPause") { pill("PlayPause", "playpause.fill", "Play or pause", width: 340) }
            else {
                pill("Play", "play.fill", "Play")
                pill("Pause", "pause.fill", "Pause")
            }
            pill("FastForward", "forward.fill", "Fast forward")
            pill("Stop", "stop.fill", "Stop")
            if has("Info") { pill("Info", "info", "Info") } else if has("Record") { pill("Record", "record.circle", "Record") }
        }
    }

    /// Volume and channel read as one rocker, like on the handsets.
    private func rocker(_ items: [(String, String, String)], _ title: String) -> some View {
        VStack(spacing: 0) {
            ForEach(Array(items.enumerated()), id: \.offset) { at, item in
                if at > 0 { Spacer() }
                key(item.0, item.1, item.2, size: 116, bare: true)
            }
        }
        .padding(.vertical, 8).frame(width: 128, height: 520)
        .background(.white.opacity(0.11), in: Capsule())
        .glassEdge(64)
        .focusSection()
        .accessibilityElement(children: .contain)
        .accessibilityLabel(title)
    }

    private func round(_ name: String, _ symbol: String, _ label: String) -> some View {
        key(name, symbol, label, size: 128).glassEdge(64, strength: has(name) ? 0.8 : 0.3)
    }

    private func pill(_ name: String, _ symbol: String, _ label: String, width: CGFloat = 156) -> some View {
        key(name, symbol, label, size: 104, width: width)
    }

    private func key(_ name: String, _ symbol: String, _ label: String, size: CGFloat, width: CGFloat? = nil, bare: Bool = false) -> some View {
        Button { press(name) } label: {
            // Channel keys are words: arrows there look like the direction pad.
            if symbol.hasPrefix("CH") { Text(symbol).font(.system(size: 30, weight: .bold)) }
            else if symbol == "OK" { Text(symbol).font(.system(size: 42, weight: .bold)) }
            else { Image(systemName: symbol) }
        }
        .buttonStyle(KeyButton(size: CGSize(width: width ?? size, height: size), bare: bare))
        .buttonRepeatBehavior(["VolumeUp", "VolumeDown"].contains(name) || name.hasPrefix("Direction") ? .enabled : .disabled)
        .focused(focus, equals: name)
        .accessibilityLabel(label)
        .accessibilityIdentifier(name)
        // Not tied to `ready`: a key that is disabled while its own command is on the way loses focus.
        .disabled(!has(name))
    }
}

/// Every device in the room, each with its own remote.
struct DevicesPage: View {
    @Binding var chosen: Device?
    @Environment(Session.self) private var model
    @FocusState private var card: String?

    private var devices: [Device] { model.devices.filter { !$0.settings.hiddenOnRemote } }

    var body: some View {
        ZStack {
            if let chosen {
                DevicePage(device: chosen) {
                    let last = chosen.id
                    self.chosen = nil
                    // The card exists again only after this update.
                    Task { @MainActor in card = last }
                }.transition(.opacity.combined(with: .scale(scale: 0.985)))
            } else if devices.isEmpty {
                Notice(symbol: "tv", title: "No devices yet", detail: "Add devices in Harmony-NG Setup, then refresh under Settings.")
            } else {
                ScrollView {
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 36), count: 3), spacing: 36) {
                        ForEach(devices) { item in
                            Button { chosen = item } label: {
                                VStack(alignment: .leading, spacing: 0) {
                                    Image(systemName: deviceIcon(item.type + " " + item.name)).font(.system(size: 60, weight: .medium))
                                        .frame(height: 74)
                                    Spacer(minLength: 24)
                                    Text(item.name).font(.system(size: 40, weight: .bold)).lineLimit(1).minimumScaleFactor(0.7)
                                    Text([item.manufacturer, item.model].filter { !$0.isEmpty }.joined(separator: " ").ifEmpty(item.type))
                                        .font(.system(size: 27, weight: .medium)).opacity(0.66).lineLimit(1).padding(.top, 4)
                                }
                                .padding(38).frame(maxWidth: .infinity, alignment: .leading).frame(height: 292)
                            }
                            .buttonStyle(PaneButton())
                            .focused($card, equals: item.id)
                            .accessibilityLabel(item.name)
                        }
                    }.padding(.top, 64).padding(.bottom, 40).padding(.horizontal, 24)
                }
                .scrollIndicators(.hidden).scrollClipDisabled()
                .padding(.horizontal, -24)
                .focusSection()
                .transition(.opacity)
            }
        }
        .animation(Look.settle, value: chosen)
    }
}

extension String {
    func ifEmpty(_ other: String) -> String { isEmpty ? other : self }
}
