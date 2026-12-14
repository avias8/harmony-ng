import AppleHubKit
import SwiftUI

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
            List {
                if model.offline {
                    RetryConnection()
                } else if !model.ready {
                    ActivityProgress()
                } else if model.current?.state == 0 && !model.activities.isEmpty {
                    Label("No activity running", systemImage: "power")
                        .font(.footnote).foregroundStyle(.secondary)
                        .listRowBackground(Color.clear)
                }
                if let running = model.running {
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
                    NavigationLink(value: Destination.devices) {
                        Label("Devices", systemImage: "hifispeaker.2.fill")
                    }
                    NavigationLink(value: Destination.handsets) {
                        Label("Remotes", systemImage: "av.remote")
                    }
                    NavigationLink(value: Destination.settings) {
                        Label {
                            VStack(alignment: .leading) {
                                Text(name)
                                ConnectionLabel()
                            }
                        } icon: { Image(systemName: "gearshape.fill") }
                    }
                    .accessibilityLabel("Hub settings, \(name)")
                    .accessibilityIdentifier("hub-settings")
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
        .onChange(of: model.current) { _, _ in syncRemote() }
        .onChange(of: path) { _, _ in model.stopKeys() }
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
        Button {
            Task { await model.choose(activity) }
        } label: {
            HStack(spacing: 8) {
                Image(systemName: activity.symbol)
                    .font(.body.weight(.semibold))
                    .imageScale(playing ? .large : .medium)
                    .foregroundStyle(playing ? Color.black : .sky)
                    .frame(width: playing ? 36 : 30, height: playing ? 36 : 30)
                    .background(playing ? Color.sky : .sky.opacity(0.13), in: Circle())
                VStack(alignment: .leading, spacing: 1) {
                    if playing {
                        Text(model.ready ? "Active" : "Last active")
                            .font(.caption2.weight(.semibold)).foregroundStyle(Color.sky)
                    }
                    Text(activity.name).font(playing ? .headline : .body.weight(.medium))
                        .fixedSize(horizontal: false, vertical: true)
                }
                if playing && typeSize < .xxLarge {
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(.white)
                }
            }
            .padding(.vertical, playing ? 6 : 2)
        }
        .listRowBackground(
            LinearGradient(colors: playing ? [.ocean.opacity(0.9), .ocean.opacity(0.45)] : [.white.opacity(0.115)],
                           startPoint: .leading, endPoint: .trailing)
                .clipShape(RoundedRectangle(cornerRadius: 21, style: .continuous))
        )
        .accessibilityLabel(playing ? "Open \(activity.name) remote" : "Start \(activity.name)")
        .accessibilityValue(playing ? (model.ready ? "Active" : "Last active") : "")
        .disabled(!model.ready)
    }
}

private extension Activity {
    var symbol: String {
        let value = (icon + " " + name).lowercased()
        if value.contains("apple") { return "appletv.fill" }
        if value.contains("movie") || value.contains("cinema") || value.contains("blu") { return "film.fill" }
        if value.contains("game") || value.contains("xbox") || value.contains("playstation") { return "gamecontroller.fill" }
        if value.contains("music") || value.contains("listen") || value.contains("radio") { return "music.note" }
        return "tv.fill"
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
                    VStack(alignment: .leading) {
                        Text(device.name)
                        if !device.type.isEmpty {
                            Text(device.type).font(.caption).foregroundStyle(.secondary)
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

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 4) {
                    Text(handset.name).font(.headline).fixedSize()
                    Spacer(minLength: 0)
                    battery
                }
                VStack(alignment: .leading, spacing: 3) {
                    Text(handset.name).font(.headline)
                    battery
                }
            }
            Text(handset.linkSummary).font(.caption).foregroundStyle(.secondary)
        }
        .padding(.vertical, 2)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("handset-\(handset.id)")
    }

    @ViewBuilder private var battery: some View {
        if let level = handset.battery, (0...100).contains(level) {
            let symbol = level == 0 ? 0 : ((level + 24) / 25) * 25
            HStack(spacing: 3) {
                Image(systemName: "battery.\(symbol)percent")
                Text("\(level)%").monospacedDigit()
            }
            .font(.caption.weight(.semibold))
            .foregroundStyle(level <= 20 ? Color.orange : .connected)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(level <= 20 ? "Low battery, \(level) percent" : "Battery, \(level) percent")
        } else {
            Text("Battery unknown").font(.caption).foregroundStyle(.secondary)
        }
    }
}
