import SwiftUI
import AppleHubKit

/// The remote on its own, small enough to park next to a film or a browser.
struct CompactRemote: View {
    @EnvironmentObject var hub: Session
    @Environment(\.openWindow) private var openWindow
    @Environment(\.scenePhase) private var phase

    var body: some View {
        Group {
            if hub.status == nil {
                ContentUnavailableView {
                    Label("No Hub connected", systemImage: "dot.radiowaves.left.and.right")
                } actions: {
                    if !hub.mainWindowOpen {
                        Button("Choose a Hub") { openWindow(id: "main") }
                            .lineLimit(1).minimumScaleFactor(0.6)
                    }
                }
            } else {
                RemotePad(compact: true)
            }
        }
        .frame(width: 460, height: 640)
        .task(id: "\(phase)\(hub.status != nil)") {
            if phase == .active && hub.status != nil { await hub.attend() }
        }
    }
}

struct RemotePad: View {
    var compact = false
    @EnvironmentObject var hub: Session
    @State private var showingCommands = false
    @Environment(\.openWindow) private var openWindow
    @Environment(\.dynamicTypeSize) private var typeSize

    private var accent: Color {
        hub.device == nil ? hub.running?.look.color ?? ActivityLook.tv.color : ActivityLook.tv.color
    }

    var body: some View {
        if hub.current?.transitioning == true {
            let next = hub.activities.first { $0.id == hub.current?.id }
            VStack(spacing: 18) {
                if hub.current?.state == 1, let next {
                    LookIcon(symbol: next.look.symbol, color: next.look.color, size: 88)
                }
                ProgressView()
                Text(hub.current?.state == 1 ? "Starting \(next?.name ?? "activity")" : "Powering off").font(.title3)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if hub.device == nil && hub.running == nil {
            ContentUnavailableView {
                Label("Everything’s off", systemImage: "moon.zzz.fill")
            } description: {
                Text("Start an activity or select a device to open its remote.")
            } actions: {
                // Activities are in the full window, so a remote left on its own needs a way there.
                if compact && !hub.mainWindowOpen {
                    Button("Open Harmony-NG") { openWindow(id: "main") }
                        .lineLimit(1).minimumScaleFactor(0.6)
                }
            }
        } else {
            // Scroll only if large text needs more height than the window has.
            ViewThatFits(in: .vertical) {
                remote
                ScrollView { remote }
            }
            .disabled(hub.working || hub.offline)
            .sheet(isPresented: $showingCommands) { Commands() }
        }
    }

    private var remote: some View {
        VStack(spacing: 20) {
            header
            Spacer(minLength: 0)
            if !listening { keys }
            else if playing { player }
            else { catalog }
            Spacer(minLength: 0)
            Button("All commands", systemImage: "square.grid.2x2.fill") { showingCommands = true }
                .lineLimit(1).minimumScaleFactor(0.6)
                .disabled(hub.targets.isEmpty)
        }
        .padding(26)
        // Stay clear of the bar that overlaps the main window's lower edge.
        .padding(.bottom, compact ? 0 : 24)
    }

    private var playing: Bool {
        listening && has("Play", "PlayPause", "Pause", "Stop", "VolumeUp", "VolumeDown", "Mute")
    }

    /// Nothing to steer, such as music on a receiver. A pad of dim arrows would only be in the way.
    private var listening: Bool {
        !has("DirectionUp", "DirectionDown", "DirectionLeft", "DirectionRight", "Select", "Back", "Home",
             "Menu", "Guide", "Exit", "ChannelUp", "ChannelDown")
    }

    private func has(_ names: String...) -> Bool { names.contains { command($0) != nil } }

    /// Lights and other devices without remote keys show their own commands instead.
    private var catalog: some View {
        let few = hub.targets.reduce(0) { $0 + $1.catalog.count } <= 4
        return LazyVGrid(columns: [few ? .init(.flexible()) : .init(.adaptive(minimum: 170), spacing: 14)],
                         spacing: 14) {
            ForEach(hub.targets) { device in
                ForEach(Array(device.catalog.enumerated()), id: \.offset) { _, entry in
                    Button { hub.send(device.id, entry.name, entry: entry) } label: {
                        Text(entry.title).font(.headline).multilineTextAlignment(.center)
                            .padding(12).frame(maxWidth: .infinity, minHeight: 72)
                    }
                    .buttonStyle(TileStyle())
                }
            }
        }
    }

    private var player: some View {
        VStack(spacing: 34) {
            if let device = hub.device { LookIcon(symbol: device.symbol, color: accent, size: 150) }
            else if let activity = hub.running { LookIcon(symbol: activity.look.symbol, color: accent, size: 150) }
            transport
            HStack(spacing: 0) {
                wide("VolumeDown", "minus", "Volume down").buttonRepeatBehavior(.enabled)
                wide("Mute", "speaker.slash.fill", "Mute")
                wide("VolumeUp", "plus", "Volume up").buttonRepeatBehavior(.enabled)
            }
            .background(.white.opacity(0.10), in: Capsule())
        }
    }

    private func wide(_ name: String, _ icon: String, _ label: String) -> some View {
        let command = command(name)
        return Button { if let command { send(command) } } label: {
            Image(systemName: icon).font(.title3.weight(.semibold)).frame(width: 110, height: 64)
        }
        .buttonStyle(PadKeyStyle(shape: Capsule(), fill: .clear))
        .accessibilityLabel(label)
        .help(label)
        .disabled(command == nil)
    }

    private var keys: some View {
        VStack(spacing: 20) {
            HStack(spacing: 14) {
                rocker("VolumeUp", "plus", "Volume up", "VolumeDown", "minus", "Volume down", Image(systemName: "speaker.wave.2.fill"))
                DirectionPad(accent: accent, command: command, send: send)
                rocker("ChannelUp", "chevron.up", "Channel up", "ChannelDown", "chevron.down", "Channel down", Text("CH").bold())
            }
            HStack(spacing: 10) {
                key("Back", "arrow.uturn.backward")
                key("Home", "house.fill")
                key("Mute", "speaker.slash.fill")
                key("Guide", "list.bullet.rectangle.fill")
                key("Menu", "line.3.horizontal")
                key("Exit", "rectangle.portrait.and.arrow.right")
            }
            transport
        }
    }

    private var header: some View {
        let stacked = typeSize.isAccessibilitySize && hub.device != nil
        let layout = stacked ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12))
            : AnyLayout(HStackLayout(spacing: 14))
        return layout {
            title
            if compact && !hub.mainWindowOpen {
                Button("Open Harmony-NG", systemImage: "macwindow") { openWindow(id: "main") }
                    .labelStyle(.iconOnly).buttonBorderShape(.circle)
                    .dynamicTypeSize(...DynamicTypeSize.xxLarge) // Leave the room for the name.
                    .help("Open the full window")
            }
            if hub.device != nil {
                Button(hub.running == nil ? "Close" : "Activity") { hub.device = nil }
            }
        }
        .frame(minHeight: 48)
    }

    private var title: some View {
        HStack(spacing: 14) {
            if playing { EmptyView() } // The large icon below already says it.
            else if let device = hub.device { LookIcon(symbol: device.symbol, color: accent, size: 44) }
            else if let activity = hub.running { LookIcon(symbol: activity.look.symbol, color: accent, size: 44) }
            VStack(alignment: .leading, spacing: 0) {
                Text(hub.device?.name ?? hub.running?.name ?? "").font(.title3.bold()).lineLimit(1)
                // Two Hubs can run the same activity, so a detached remote names its own.
                if hub.offline { Text("Reconnecting…").font(.caption).foregroundStyle(.orange) }
                else if compact { Text(hub.status?.name ?? "").font(.caption).foregroundStyle(.secondary) }
                else if hub.device != nil { Text("Device control").font(.caption).foregroundStyle(.secondary) }
            }
            Spacer(minLength: 0)
        }
    }

    private var transport: some View {
        HStack(spacing: 14) {
            key("Rewind", "backward.fill")
            if command("PlayPause") != nil {
                key("PlayPause", "playpause.fill", "Play or pause", prominent: true)
            } else {
                key("Play", "play.fill", prominent: true)
                key("Pause", "pause.fill")
            }
            key("Stop", "stop.fill")
            key("FastForward", "forward.fill", "Fast forward")
        }
    }

    private func command(_ name: String) -> Command? {
        let map = hub.mapping ?? RemoteMapping()
        if let device = hub.device { return map.deviceCommand(for: name, device: device) }
        return map.command(for: name, activityID: hub.running?.id, devices: hub.targets)
    }

    private func send(_ command: Command) { hub.send(command.deviceID, command.name, mapped: command) }

    private func key(_ name: String, _ icon: String, _ label: String? = nil, prominent: Bool = false) -> some View {
        let command = command(name)
        return Button { if let command { send(command) } } label: {
            Image(systemName: icon).font(.title3.weight(.medium)).frame(width: 60, height: 60)
        }
        .buttonStyle(PadKeyStyle(shape: Capsule(), fill: prominent ? accent : nil))
        .accessibilityLabel(label ?? name)
        .help(label ?? name)
        .disabled(command == nil)
    }

    private func rocker(_ up: String, _ upIcon: String, _ upLabel: String,
                        _ down: String, _ downIcon: String, _ downLabel: String, _ mark: some View) -> some View {
        VStack(spacing: 0) {
            half(up, upIcon, upLabel)
            mark.font(.caption).foregroundStyle(.secondary).accessibilityHidden(true)
                .dynamicTypeSize(...DynamicTypeSize.xLarge)
                .opacity(hub.offline || !has(up, down) ? 0.4 : 1)
            half(down, downIcon, downLabel)
        }
        .frame(width: 64)
        .background(.white.opacity(0.10), in: Capsule())
    }

    private func half(_ name: String, _ icon: String, _ label: String) -> some View {
        let command = command(name)
        return Button { if let command { send(command) } } label: {
            Image(systemName: icon).font(.title3.weight(.semibold)).frame(width: 64, height: 84)
        }
        .buttonStyle(PadKeyStyle(shape: Capsule(), fill: .clear))
        .buttonRepeatBehavior(.enabled)
        .accessibilityLabel(label)
        .help(label)
        .disabled(command == nil)
    }
}

private struct PadKeyStyle<S: Shape>: ButtonStyle {
    let shape: S
    /// Nil draws a neutral key. Clear leaves the background to the control around it.
    var fill: Color?
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        let solid = fill != nil && fill != .clear
        configuration.label
            .dynamicTypeSize(...DynamicTypeSize.xxLarge) // Keys have a fixed size.
            .foregroundStyle(solid ? AnyShapeStyle(.black.opacity(0.85)) : AnyShapeStyle(.primary))
            .background {
                if let fill, solid { shape.fill(fill.gradient) }
                else if fill == nil { shape.fill(.white.opacity(0.10)) }
            }
            .overlay { if configuration.isPressed { shape.fill(.white.opacity(0.22)) } }
            .contentShape([.interaction, .hoverEffect], shape)
            .hoverEffect(.highlight, isEnabled: enabled)
            .opacity(enabled ? 1 : 0.32)
            .scaleEffect(configuration.isPressed ? 0.95 : 1)
            .animation(.snappy(duration: 0.15), value: configuration.isPressed)
    }
}

/// Four quarter-ring targets around OK. Each highlights on its own when looked at.
private struct DirectionPad: View {
    let accent: Color
    let command: (String) -> Command?
    let send: (Command) -> Void
    private let size: CGFloat = 250
    private let center: CGFloat = 92

    var body: some View {
        ZStack {
            Circle().fill(accent.opacity(0.16))
            arrow("DirectionUp", "chevron.up", "Up", -90)
            arrow("DirectionRight", "chevron.right", "Right", 0)
            arrow("DirectionDown", "chevron.down", "Down", 90)
            arrow("DirectionLeft", "chevron.left", "Left", 180)
            let select = command("Select")
            Button { if let select { send(select) } } label: {
                Text("OK").font(.title2.bold()).frame(width: center, height: center)
            }
            .buttonStyle(PadKeyStyle(shape: Circle(), fill: accent))
            .disabled(select == nil)
            .offset(z: 8)
        }
        .frame(width: size, height: size)
        .overlay(Circle().strokeBorder(.white.opacity(0.14)))
    }

    private func arrow(_ name: String, _ icon: String, _ label: String, _ angle: Double) -> some View {
        let command = command(name)
        let radius = (size + center) / 4 + 4
        let radians = angle * .pi / 180
        return Button { if let command { send(command) } } label: {
            Image(systemName: icon).font(.title2.weight(.semibold))
                .offset(x: cos(radians) * radius, y: sin(radians) * radius)
                .frame(width: size, height: size)
        }
        .buttonStyle(PadKeyStyle(shape: RingQuarter(middle: angle, hole: center + 14), fill: .clear))
        .buttonRepeatBehavior(.enabled)
        .accessibilityLabel(label)
        .help(label)
        .disabled(command == nil)
    }
}

private struct RingQuarter: Shape {
    let middle: Double
    let hole: CGFloat

    func path(in rect: CGRect) -> Path {
        let center = CGPoint(x: rect.midX, y: rect.midY)
        var path = Path()
        path.addArc(center: center, radius: rect.width / 2 - 3, startAngle: .degrees(middle - 43),
                    endAngle: .degrees(middle + 43), clockwise: false)
        path.addArc(center: center, radius: hole / 2, startAngle: .degrees(middle + 41),
                    endAngle: .degrees(middle - 41), clockwise: true)
        path.closeSubpath()
        return path
    }
}

private struct Commands: View {
    @EnvironmentObject var hub: Session
    @Environment(\.dismiss) var dismiss
    @State private var search = ""

    private func matches(_ device: Device) -> [(offset: Int, element: DeviceCommand)] {
        Array(device.catalog.enumerated()).filter {
            search.isEmpty || $0.element.name.localizedCaseInsensitiveContains(search)
                || $0.element.title.localizedCaseInsensitiveContains(search)
        }.map { ($0.offset, $0.element) }
    }

    var body: some View {
        NavigationStack {
            List {
                ForEach(hub.targets) { device in
                    let found = matches(device)
                    if !found.isEmpty {
                        Section(device.name) {
                            ForEach(found, id: \.offset) { _, entry in
                                Button { hub.send(device.id, entry.name, entry: entry) } label: {
                                    HStack {
                                        Text(entry.title)
                                        Spacer()
                                        if let route = entry.plugin ?? entry.transport {
                                            Text(route).font(.subheadline).foregroundStyle(.secondary)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            .disabled(hub.offline || hub.working)
            .overlay {
                if !search.isEmpty && hub.targets.allSatisfy({ matches($0).isEmpty }) {
                    ContentUnavailableView.search(text: search)
                }
            }
            .searchable(text: $search, prompt: "Find a command")
            .navigationTitle("All commands")
            .toolbar { Button("Done") { dismiss() } }
        }.frame(width: 580, height: 580)
    }
}
