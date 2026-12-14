import AppleHubKit
import SwiftUI

enum Destination: Hashable {
    case devices, settings, remote(RemoteTarget), commands(RemoteTarget), sleep(String)
}

struct ActivitiesView: View {
    let name: String
    @Environment(WatchSession.self) private var model
    @State private var path: [Destination] = []

    var body: some View {
        NavigationStack(path: $path) {
            List {
                if model.offline {
                    RetryConnection()
                } else if model.current?.transitioning == true || model.busy || model.checking {
                    HStack {
                        ProgressView().controlSize(.small)
                        Text(model.current?.state == 3 ? "Stopping…" : "Updating…")
                    }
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
                    NavigationLink(value: Destination.settings) {
                        Label(name, systemImage: "gearshape.fill")
                    }
                    .accessibilityLabel("Hub settings, \(name)")
                    .accessibilityIdentifier("hub-settings")
                }
            }
            .navigationTitle("Activities")
            .navigationDestination(for: Destination.self) { destination in
                switch destination {
                case .devices: DeviceList()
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
            HStack(spacing: 9) {
                Image(systemName: activity.symbol)
                    .font(.body.weight(.medium))
                    .foregroundStyle(playing ? Color.black : .sky)
                    .frame(width: 32, height: 32)
                    .background(playing ? Color.sky : .sky.opacity(0.14), in: Circle())
                VStack(alignment: .leading, spacing: 1) {
                    if playing {
                        Text("Active").font(.caption2.weight(.medium)).foregroundStyle(Color.sky)
                    }
                    Text(activity.name).font(.body.weight(.medium)).lineLimit(2)
                }
                if playing {
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(Color.sky)
                }
            }
            .padding(.vertical, 3)
        }
        .listRowBackground(RoundedRectangle(cornerRadius: 21, style: .continuous)
            .fill(playing ? Color.ocean.opacity(0.55) : Color.white.opacity(0.11)))
        .accessibilityLabel(playing ? "Open \(activity.name) remote" : "Start \(activity.name)")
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
            if !model.handsets.isEmpty {
                Section("Paired remotes") {
                    ForEach(model.handsets) { handset in
                        VStack(alignment: .leading) {
                            Text(handset.name)
                            Text(handset.linkSummary).font(.caption)
                            if let battery = handset.battery { Text("Battery \(battery)%").font(.caption) }
                        }
                    }
                }
            }
        }
        .navigationTitle("Devices")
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
        Button("Retry Hub", systemImage: "wifi.exclamationmark") { Task { await model.refresh() } }
            .accessibilityHint("Hub unavailable. Try connecting again.")
            .tint(.orange)
            .disabled(model.busy)
    }
}
