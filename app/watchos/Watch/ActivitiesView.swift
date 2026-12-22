import AppleHubKit
import SwiftUI
import WatchKit

enum Destination: Hashable {
    case devices, handsets, settings, remote(RemoteTarget), commands(RemoteTarget), sleep(String)
}

struct ActivitiesView: View {
    let name: String
    @Environment(WatchSession.self) private var model
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var path: [Destination] = []

    var body: some View {
        NavigationStack(path: $path) {
            ScrollViewReader { proxy in
                List {
                    status
                    if model.transition == nil, let running = model.running {
                        row(running, playing: true)
                    }
                    if model.activities.isEmpty {
                        Text("No activities yet. Set up an activity on your Hub or control a device directly.")
                            .font(.footnote).foregroundStyle(.secondary)
                    }
                    ForEach(model.activities.filter { $0.id != model.running?.id }) { item in
                        row(item, playing: false)
                    }
                    if model.current?.state == 2 { PowerOffButton() }
                    Section {
                        HStack(spacing: 6) {
                            shortcut("Devices", "hifispeaker.2.fill", .devices)
                            shortcut("Remotes", "av.remote.fill", .handsets, alert: lowBattery)
                        }
                        .listRowInsets(EdgeInsets())
                        .listRowBackground(Color.clear)
                        NavigationLink(value: Destination.settings) {
                            Label {
                                VStack(alignment: .leading) {
                                    Text(name)
                                    ConnectionLabel()
                                }
                            } icon: { Image(systemName: "gearshape.fill").foregroundStyle(.secondary) }
                        }
                        .accessibilityLabel("Hub settings, \(name)")
                        .accessibilityIdentifier("hub-settings")
                    }
                }
                // A choice further down the list still shows its progress at the top.
                .onChange(of: model.transition) { _, change in
                    if change != nil { withAnimation { proxy.scrollTo("transition", anchor: .top) } }
                }
            }
            .watchTitle("Activities")
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    NavigationLink(value: Destination.settings) {
                        Image(systemName: model.offline ? "wifi.exclamationmark" : "dot.radiowaves.left.and.right")
                            .foregroundStyle(model.offline ? .orange : model.checking ? .sky : Color.connected)
                    }
                    .tint(nil)
                    .accessibilityLabel("\(name) Hub, \(model.connectionText)")
                    .accessibilityIdentifier("hub-connection")
                    .accessibilityHint("Open Hub settings")
                }
            }
            .navigationDestination(for: Destination.self) { destination in
                switch destination {
                case .devices: DeviceList()
                case .handsets: HandsetList()
                case .settings: HubSettings()
                case .remote(let target): RemoteView(target: target)
                case .commands(let target): CommandList(target: target)
                case .sleep(let id): SleepTimerView(activityID: id)
                }
            }
        }
        .onChange(of: model.openActivity, initial: true) { _, _ in syncRemote() }
        .onChange(of: model.current) { old, new in
            syncRemote()
            if old?.state == 1, new?.state == 2 { WKInterfaceDevice.current().play(.success) }
            if old?.state == 3, new?.state == 0 { WKInterfaceDevice.current().play(.stop) }
        }
        .onChange(of: path) { _, _ in model.stopKeys() }
    }

    @ViewBuilder private var status: some View {
        if model.offline {
            RetryConnection()
        } else if let change = model.transition {
            TransitionCard(change: change)
                .id("transition")
                .listRowInsets(EdgeInsets())
                .listRowBackground(Color.clear)
        } else if !model.ready {
            ActivityProgress()
        } else if model.current?.state == 0 && !model.activities.isEmpty {
            Label("Everything’s off", systemImage: "moon.zzz.fill")
                .font(.footnote.weight(.medium)).foregroundStyle(.secondary)
                .frame(maxWidth: .infinity)
                .listRowBackground(Color.clear)
        }
    }

    private var lowBattery: Bool {
        model.handsets.contains { (0...20).contains($0.battery ?? 100) }
    }

    private func shortcut(_ title: String, _ symbol: String, _ destination: Destination,
                          alert: Bool = false) -> some View {
        Button { path.append(destination) } label: {
            VStack(spacing: 3) {
                Image(systemName: symbol).font(.title3).foregroundStyle(Color.sky)
                    .overlay(alignment: .topTrailing) {
                        if alert { Circle().fill(.orange).frame(width: 8, height: 8).offset(x: 6, y: -2) }
                    }
                Text(title).font(.footnote.weight(.medium)).lineLimit(1).minimumScaleFactor(0.7)
            }
            .frame(maxWidth: .infinity, minHeight: 58)
            .background(.white.opacity(0.115), in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        }
        .buttonStyle(PressableStyle())
        .accessibilityLabel(title)
        .accessibilityValue(alert ? "Low battery" : "")
    }

    private func syncRemote() {
        #if DEBUG && targetEnvironment(simulator)
        let args = ProcessInfo.processInfo.arguments
        if args.contains("-fixture"), args.contains("-handsets") { path = [.handsets]; return }
        if args.contains("-fixture"), args.contains("-settings") { path = [.settings]; return }
        if args.contains("-fixture"), args.contains("-home") { path = []; return }
        #endif
        if let requested = model.openActivity, requested == model.running?.id {
            path = [.remote(.activity(requested))]
            model.openActivity = nil
        } else if model.current?.transitioning != true {
            if case .remote(.activity(let id)) = path.first, id != model.running?.id {
                path = []
            }
            model.openActivity = nil
        }
    }

    private func row(_ activity: Activity, playing: Bool) -> some View {
        let look = activity.look
        return Button {
            Task { await model.choose(activity) }
        } label: {
            HStack(spacing: 9) {
                ActivityIcon(look: look, size: playing ? 38 : 32)
                VStack(alignment: .leading, spacing: 1) {
                    Text(activity.name).font(playing ? .headline : .body.weight(.medium))
                        .fixedSize(horizontal: false, vertical: true)
                    if playing {
                        HStack(spacing: 4) {
                            Circle().fill(model.ready ? Color.connected : .secondary)
                                .frame(width: 6, height: 6)
                            Text(model.ready ? "Active" : "Last active")
                        }
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(model.ready ? Color.connected : .secondary)
                    }
                }
                if playing && typeSize < .xxLarge {
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right").font(.caption.bold())
                        .foregroundStyle(.white.opacity(0.7))
                }
            }
            .padding(.vertical, playing ? 8 : 3)
        }
        .listRowBackground(ActivityBackground(accent: playing ? look.color : nil))
        .accessibilityLabel(playing ? "Open \(activity.name) remote" : "Start \(activity.name)")
        .accessibilityValue(playing ? (model.ready ? "Active" : "Last active") : "")
        .disabled(!model.ready)
    }
}

/// A filled disc reads faster at arm's length than a tinted outline.
struct ActivityIcon: View {
    let look: ActivityLook
    let size: CGFloat

    var body: some View {
        Image(systemName: look.symbol)
            .font(.system(size: size * 0.46, weight: .semibold))
            .foregroundStyle(.black.opacity(0.85))
            .frame(width: size, height: size)
            .background(look.color.gradient, in: Circle())
            .accessibilityHidden(true)
    }
}

private struct ActivityBackground: View {
    let accent: Color?

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 22, style: .continuous)
        if let accent {
            shape.fill(LinearGradient(colors: [accent.opacity(0.42), accent.opacity(0.14)],
                                      startPoint: .topLeading, endPoint: .bottomTrailing))
                .overlay(shape.strokeBorder(accent.opacity(0.35)))
        } else {
            shape.fill(.white.opacity(0.115))
        }
    }
}

struct PressableStyle: ButtonStyle {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .brightness(configuration.isPressed ? 0.14 : 0)
            .scaleEffect(configuration.isPressed && !reduceMotion ? 0.95 : 1)
            .animation(.snappy(duration: 0.16), value: configuration.isPressed)
    }
}

/// What the room is doing while devices switch, with the ring in the activity's color.
struct TransitionCard: View {
    let change: Transition
    var fills = false

    var body: some View {
        let activity: Activity? = if case .starting(let item) = change { item } else { nil }
        let stopping = change == .stopping
        VStack(spacing: 8) {
            ZStack {
                SpinningRing(color: stopping ? .white.opacity(0.7) : activity?.look.color ?? .sky)
                    .frame(width: 58, height: 58)
                if let activity { ActivityIcon(look: activity.look, size: 44) }
                else {
                    Image(systemName: stopping ? "power" : "play.fill").font(.title3.weight(.semibold))
                        .frame(width: 44, height: 44).background(.white.opacity(0.15), in: Circle())
                }
            }
            VStack(spacing: 0) {
                Text(stopping ? "Powering off" : "Starting").font(.caption2.weight(.medium))
                    .foregroundStyle(.secondary)
                if !stopping { Text(activity?.name ?? "Activity").font(.headline).lineLimit(2) }
            }
            .multilineTextAlignment(.center)
        }
        .frame(maxWidth: .infinity, maxHeight: fills ? .infinity : nil)
        .padding(.vertical, 6)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(stopping ? "Powering off" : "Starting \(activity?.name ?? "activity")")
    }
}

private struct SpinningRing: View {
    let color: Color
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var turning = false

    var body: some View {
        Circle().stroke(color.opacity(0.2), lineWidth: 4)
            .overlay {
                Circle().trim(from: 0, to: 0.28)
                    .stroke(color, style: StrokeStyle(lineWidth: 4, lineCap: .round))
                    .rotationEffect(.degrees(turning ? 270 : -90))
            }
            .onAppear {
                guard !reduceMotion else { return }
                withAnimation(.linear(duration: 1.1).repeatForever(autoreverses: false)) { turning = true }
            }
    }
}

private struct DeviceList: View {
    @Environment(WatchSession.self) private var model
    var body: some View {
        let devices = model.devices.filter { !$0.settings.hiddenOnRemote }
        List {
            if devices.isEmpty { Text("No visible devices").foregroundStyle(.secondary) }
            ForEach(devices) { device in
                NavigationLink(value: Destination.remote(.device(device.id))) {
                    HStack(spacing: 9) {
                        Image(systemName: device.symbol)
                            .font(.system(size: 14, weight: .semibold)).foregroundStyle(Color.sky)
                            .frame(width: 32, height: 32)
                            .background(Color.sky.opacity(0.16), in: Circle())
                            .accessibilityHidden(true)
                        VStack(alignment: .leading, spacing: 0) {
                            Text(device.name).font(.body.weight(.medium))
                            if !device.type.isEmpty {
                                Text(device.type).font(.caption2).foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
        }
        .watchTitle("Devices")
    }
}

struct PowerOffButton: View {
    @Environment(WatchSession.self) private var model
    @State private var stopping: ActivityState?

    var body: some View {
        Button("Power off", systemImage: "power", role: .destructive) { stopping = model.current }
            .tint(.red)
            .disabled(!model.ready || model.current?.state != 2)
            .confirmationDialog("Stop \(model.running?.name ?? "this activity")?", isPresented: Binding(
                get: { stopping != nil }, set: { if !$0 { stopping = nil } }
            ), titleVisibility: .visible, presenting: stopping) { state in
                Button("Power off", role: .destructive) {
                    Task { if state == model.current { await model.choose(nil) } }
                }
            }
    }
}

struct RetryConnection: View {
    @Environment(WatchSession.self) private var model

    var body: some View {
        VStack(spacing: 6) {
            Label("Hub offline", systemImage: "wifi.exclamationmark")
                .font(.headline).foregroundStyle(.orange)
            Button(model.busy ? "Retrying…" : "Retry Hub", systemImage: "arrow.clockwise") {
                Task { await model.refresh() }
            }
            .buttonStyle(.bordered)
            .accessibilityHint("Try connecting again.")
            .disabled(model.busy)
        }
        .frame(maxWidth: .infinity)
        .listRowBackground(Color.clear)
    }
}

struct ActivityProgress: View {
    @Environment(WatchSession.self) private var model

    private var message: String {
        if model.checking { return "Checking Hub…" }
        if model.current?.state == 3 { return "Stopping…" }
        if model.current?.state == 1 {
            let activity = model.activities.first { $0.id == model.current?.id }
            return "Starting \(activity?.name ?? "activity")…"
        }
        return "Updating…"
    }

    var body: some View {
        if model.current == nil && !model.busy && !model.checking {
            Text("Activity unavailable").font(.footnote).foregroundStyle(.orange)
        } else {
            HStack {
                ProgressView().controlSize(.small)
                Text(message).font(.footnote.weight(.medium))
            }
            .accessibilityElement(children: .combine)
        }
    }
}

private struct HandsetList: View {
    @Environment(WatchSession.self) private var model

    var body: some View {
        List {
            if model.offline { RetryConnection() }
            if !model.handsets.isEmpty {
                Section("Radio · RF") {
                    ForEach(model.handsets) { handset in
                        HandsetRow(handset: handset)
                    }
                }
            }
            if let bt = model.bluetooth {
                Section("Bluetooth") {
                    if bt.paired { bluetoothRow("PS3 Blu-ray", connected: bt.connected) }
                    if bt.hasHandset { bluetoothRow("Handset", connected: bt.handsetConnected) }
                    if !bt.paired && !bt.hasHandset { Text("No paired handsets") }
                }
                let labels = model.bluetoothLayout.matterLabels(activityID: model.running?.id,
                    devices: model.devices, ps3Only: bt.scopedMapping && !bt.hasHandset)
                if !labels.isEmpty {
                    Section("Bluetooth · Matter") {
                        ForEach(labels, id: \.self) { Text($0) }
                    }
                }
            }
            let labels = model.mapping.matterLabels(activityID: model.running?.id, devices: model.devices)
            if !labels.isEmpty {
                Section("Primary RF · Matter") {
                    ForEach(labels, id: \.self) { Text($0) }
                }
            }
            if model.handsets.isEmpty && model.bluetooth == nil {
                Text(model.hub?.isAdmin == true ? "No handset details available" : "Administrator required")
            }
            Button(model.busy ? "Refreshing…" : "Refresh", systemImage: "arrow.clockwise") {
                Task { await model.refresh() }
            }
            .disabled(model.busy)
            VStack(alignment: .leading, spacing: 6) {
                if let bt = model.bluetooth, bt.paired { Text(bt.mappingAdvice) }
                Text("Edit button assignments and activity overrides on iPhone, iPad or Mac.")
            }
            .font(.footnote).foregroundStyle(.secondary)
            .listRowBackground(Color.clear)
        }
        .watchTitle("Remotes")
        .task {
            if !model.offline && model.hub?.isAdmin == true { await model.refresh() }
        }
    }

    private func bluetoothRow(_ name: String, connected: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name).font(.headline)
            Label(connected ? "Connected" : "Disconnected",
                  systemImage: connected ? "checkmark.circle.fill" : "minus.circle")
                .font(.caption).foregroundStyle(connected ? Color.connected : .orange)
        }
        .accessibilityElement(children: .combine)
    }
}

private struct HandsetRow: View {
    let handset: AppleHubKit.Remote
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let layout = typeSize >= .xxLarge
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 3))
            : AnyLayout(HStackLayout(spacing: 7))
        layout {
            battery
            VStack(alignment: .leading, spacing: 2) {
                Text(handset.name).font(.headline)
                Text(contact).font(.caption2).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityLabel(handset.linkSummary)
                if level == nil {
                    Label("Battery unknown", systemImage: "questionmark.circle")
                        .font(.caption2).foregroundStyle(.secondary)
                }
            }
        }
        .padding(.vertical, 3)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("handset-\(handset.id)")
    }

    private var contact: String {
        let summary = handset.linkSummary
        let prefix = "Last seen "
        guard summary.hasPrefix(prefix) else { return summary }
        return String(summary.dropFirst(prefix.count))
    }

    private var level: Int? {
        guard let value = handset.battery, (0...100).contains(value) else { return nil }
        return value
    }

    @ViewBuilder private var battery: some View {
        if let level {
            let color = level <= 20 ? Color.orange : .connected
            Gauge(value: Double(level), in: 0...100) {
                Text("Battery")
            } currentValueLabel: {
                Text("\(level)%").font(.caption2.bold().monospacedDigit())
                    .foregroundStyle(color)
            }
            .gaugeStyle(.accessoryCircularCapacity)
            .tint(color)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(level <= 20 ? "Low battery, \(level) percent" : "Battery, \(level) percent")
        }
    }
}
