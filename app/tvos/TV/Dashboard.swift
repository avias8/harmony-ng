import SwiftUI
import AppleHubKit

struct Dashboard: View {
    let hub: HubStatus
    @Environment(Session.self) var model
    @State private var tab = "Activities"
    @State private var device: Device?
    @State private var confirm = false
    private var active: Activity? { model.activities.first { $0.id == model.current?.id } }
    private var status: String {
        switch model.current?.state {
        case 1: "Starting…"
        case 2: active?.name ?? "Running"
        case 3: "Powering off…"
        default: "Everything’s off"
        }
    }
    var body: some View {
        VStack(spacing: 34) {
            HStack(spacing: 22) {
                Image("Mark").resizable().frame(width: 96, height: 96).clipShape(.circle)
                VStack(alignment: .leading) {
                    Text(hub.name).font(.title2).lineLimit(1)
                    Text(status).font(.callout).foregroundStyle(sky)
                }
                Spacer()
                if model.busy || model.current?.transitioning == true { ProgressView() }
                if active != nil {
                    Button("Power off", systemImage: "power") { confirm = true }
                        .disabled(model.busy || model.current?.transitioning == true)
                }
                Button("Switch Hub", systemImage: "arrow.triangle.2.circlepath") { model.leave() }
            }
            HStack(spacing: 30) {
                ForEach(["Activities", "Devices", "Remotes", "Controls"], id: \.self) { item in
                    Button {
                        tab = item
                        if item != "Controls" { device = nil }
                    } label: {
                        Text(item).frame(width: 275)
                            .overlay(alignment: .bottom) {
                                if tab == item { Capsule().fill(sky).frame(height: 5).offset(y: 16) }
                            }
                    }.disabled(item == "Controls" && active == nil && device == nil)
                }
            }.focusSection()
            Group {
                if tab == "Activities" {
                    if model.activities.isEmpty { Text("No activities configured on this Hub.") }
                    else {
                        tileGrid {
                            ForEach(model.activities) { activity in
                                let running = active == activity
                                Button {
                                    if running { tab = "Controls" }
                                    else { Task { await model.change(activity) } }
                                } label: {
                                    Tile(title: activity.name, symbol: icon(activity),
                                         detail: running ? "Open remote" : "\(activity.deviceIDs.count) devices", active: running)
                                }.disabled(model.busy || model.current?.transitioning == true)
                            }
                        }
                    }
                } else if tab == "Devices" {
                    if model.devices.isEmpty { Text("No devices configured on this Hub.") }
                    else {
                        tileGrid {
                            ForEach(model.devices) { item in
                                Button { device = item; tab = "Controls" } label: {
                                    Tile(title: item.name, symbol: "hifispeaker", detail: item.type, active: false)
                                }
                            }
                        }
                    }
                } else if tab == "Remotes" {
                    Handsets()
                } else if device != nil || active != nil {
                    Controller(activity: device == nil ? active : nil, device: device)
                        .id(device?.id ?? active?.id)
                        .onExitCommand { tab = device == nil ? "Activities" : "Devices"; device = nil }
                } else { Text("Choose an activity or device.") }
            }.frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .padding(.horizontal, 26)
        .alert("Power off all activities?", isPresented: $confirm) {
            Button("Cancel", role: .cancel) {}
            Button("Power off", role: .destructive) { Task { await model.change(nil) } }
        }
        #if DEBUG
        .onAppear {
            let args = ProcessInfo.processInfo.arguments
            if args.contains("-fixture") {
                tab = ["Controls", "Remotes", "Devices"].first(where: args.contains) ?? "Activities"
            }
        }
        #endif
        .onChange(of: model.current) {
            if active == nil && tab == "Controls" && device == nil { tab = "Activities" }
        }
    }
    func tileGrid<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        ScrollView {
            LazyVGrid(columns: [.init(spacing: 50), .init()], spacing: 42) { content() }
                .padding(42)
        }
    }
    func icon(_ activity: Activity) -> String {
        let name = (activity.name + activity.icon).lowercased()
        for (key, symbol) in [("game","gamecontroller"),("music","music.note"),("movie","film"),
                              ("apple","appletv"),("radio","radio"),("listen","headphones"),("play","gamecontroller")] {
            if name.contains(key) { return symbol }
        }
        return "tv"
    }
}

struct Tile: View {
    let title, symbol, detail: String
    let active: Bool
    var body: some View {
        HStack(spacing: 28) {
            Image(systemName: symbol).font(.system(size: 52))
                .frame(width: 110, height: 110).background(sky.opacity(0.22), in: Circle())
            VStack(alignment: .leading, spacing: 8) {
                Text(title).font(.title3).lineLimit(1).minimumScaleFactor(0.7)
                Text(detail).font(.callout).opacity(0.75)
            }
            Spacer()
            Image(systemName: active ? "dot.radiowaves.left.and.right" : "chevron.right")
        }.frame(maxWidth: .infinity, minHeight: 158).padding(.horizontal, 18)
            .background(active ? sky.opacity(0.25) : .clear, in: RoundedRectangle(cornerRadius: 24))
    }
}

struct Handsets: View {
    @Environment(Session.self) var model
    @State private var pairing = false
    @State private var note = ""
    var body: some View {
        if model.hub?.isAdmin == false { Text("Sign in as an administrator to manage remotes.") }
        else {
            HStack(spacing: 56) {
                Image("harmony-ultimate").resizable().scaledToFit().frame(height: 490)
                ScrollView {
                    VStack(alignment: .leading, spacing: 25) {
                        Text("Harmony remotes").font(.title2)
                        if model.bluetooth?.hasHandset == true {
                            Text(model.bluetooth?.handsetConnected == true ? "Bluetooth remote · Connected" : "Bluetooth remote · Paired")
                        }
                        if model.remotes.isEmpty { Text(model.rfError ?? "No paired RF remotes") }
                        ForEach(model.remotes) { remote in
                            VStack(alignment: .leading) {
                                Text(remote.name)
                                Text(remote.battery.map { "Battery · \($0)%" } ?? "Slot \(remote.id)").foregroundStyle(sky)
                            }.focusable()
                        }
                        Button("Refresh") { Task { if let api = model.client { await model.loadRemotes(api) } } }
                    }.padding(25)
                }.frame(width: 570, height: 530)
                Divider().frame(height: 480)
                Image("ps3-bd").resizable().scaledToFit().frame(height: 490)
                VStack(alignment: .leading, spacing: 26) {
                    Text("PS3 Blu-ray remote").font(.title2)
                    if model.bluetooth?.paired == true {
                        Text(model.bluetooth?.connected == true ? "Connected" : "Paired").foregroundStyle(sky)
                    } else if model.bluetooth?.enabled == false {
                        Text("Enable Bluetooth on the Hub first.")
                    } else {
                        Text("Hold START and ENTER until the light blinks. Select Pair and keep holding both buttons.")
                        Button(pairing ? "Searching…" : "Pair") { pairing = true }.disabled(pairing)
                        Text(note.isEmpty ? model.btError ?? "" : note).font(.callout).foregroundStyle(sky)
                    }
                }.frame(width: 560)
            }
            .task(id: pairing) {
                guard pairing, let api = model.client else { return }
                defer { pairing = false }
                note = ""
                do {
                    try await api.pairPS3()
                    for _ in 0..<16 {
                        try await Task.sleep(for: .seconds(1))
                        let state = try await api.bluetooth()
                        try Task.checkCancellation()
                        guard api === model.client else { return }
                        model.bluetooth = state
                        if state.paired { return }
                    }
                    note = "No remote found. Hold both buttons and try again."
                } catch HubError.http(404) { note = "This Hub needs firmware with PS3 remote support." }
                catch { note = error.localizedDescription }
            }
        }
    }
}
