import AppleHubKit
import SwiftUI
import WatchKit

struct RemoteView: View {
    let target: RemoteTarget
    @Environment(WatchSession.self) private var model
    @State private var page = 0
    @State private var crown = 0
    @State private var adjustment: String?
    @FocusState private var focused: Bool

    private var title: String {
        switch target {
        case .device: model.targets(target).first?.name ?? "Device"
        case .activity: model.running?.name ?? "Remote"
        }
    }

    private var hasPad: Bool {
        ["DirectionUp", "DirectionDown", "DirectionLeft", "DirectionRight", "Select", "Home",
         "Back", "Menu"].contains { available($0) }
    }
    private var hasMedia: Bool {
        ["VolumeUp", "VolumeDown", "VolumeMute", "PlayPause", "Play", "Pause", "Stop",
         "Rewind", "FastForward", "ChannelUp", "ChannelDown"].contains { available($0) }
    }
    private var crownEnabled: Bool {
        page != 2 && model.ready && (available("VolumeUp") || available("VolumeDown"))
    }

    var body: some View {
        Group {
            if model.offline {
                RetryConnection()
            } else if !model.ready && model.active {
                ProgressView("Updating…")
            } else {
                TabView(selection: $page) {
                    if hasPad { pad.tag(0) }
                    if hasMedia { media.tag(1) }
                    more.tag(2)
                }
                .tabViewStyle(.page(indexDisplayMode: .automatic))
                .overlay(alignment: .bottom) {
                    if crownEnabled {
                        Label("Crown volume", systemImage: "speaker.wave.2.fill")
                            .font(.caption2.weight(.medium))
                            .foregroundStyle(Color.sky)
                            .lineLimit(1).minimumScaleFactor(0.75)
                            .allowsHitTesting(false)
                    }
                }
                .focusable(crownEnabled)
                .focused($focused)
                .digitalCrownRotation(detent: $crown, from: -100_000, through: 100_000,
                                      by: 1, sensitivity: .low, isHapticFeedbackEnabled: true)
                .onChange(of: crown) { old, new in
                    let key = new > old ? "VolumeUp" : "VolumeDown"
                    guard focused, crownEnabled, old != new, available(key) else { return }
                    model.tap(key, on: target)
                    adjustment = key
                }
                .overlay {
                    if let adjustment {
                        Image(systemName: adjustment == "VolumeUp" ? "speaker.plus.fill" : "speaker.minus.fill")
                            .font(.title2).frame(width: 58, height: 58)
                            .background(.black, in: Circle()).foregroundStyle(Color.sky)
                            .allowsHitTesting(false)
                    }
                }
                .task(id: crown) {
                    guard adjustment != nil else { return }
                    try? await Task.sleep(for: .milliseconds(500))
                    if !Task.isCancelled { adjustment = nil }
                }
                .onAppear {
                    if page == 0 && !hasPad { page = hasMedia ? 1 : 2 }
                    focused = crownEnabled
                }
                .onChange(of: page) { _, _ in
                    adjustment = nil
                    focused = crownEnabled
                }
                .onChange(of: crownEnabled) { _, enabled in focused = enabled }
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .onDisappear { model.stopKeys() }
    }

    private func available(_ key: String) -> Bool { model.command(key, on: target) != nil }

    private var pad: some View {
        RemoteGrid {
            key("Back", "arrow.uturn.backward", "Back")
            key("DirectionUp", "chevron.up", "Up", .direction)
            key("Home", "house.fill", "Home")
            key("DirectionLeft", "chevron.left", "Left", .direction)
            key("Select", "", "OK", .primary)
            key("DirectionRight", "chevron.right", "Right", .direction)
            key("Menu", "line.3.horizontal", "Menu")
            key("DirectionDown", "chevron.down", "Down", .direction)
            key("VolumeMute", "speaker.slash.fill", "Mute")
        }
    }

    private var media: some View {
        RemoteGrid {
            key("Rewind", "backward.fill", "Rewind")
            if available("PlayPause") { key("PlayPause", "playpause.fill", "Play or pause", .primary) }
            else { key("Play", "play.fill", "Play", .primary) }
            key("FastForward", "forward.fill", "Fast forward")
            key("ChannelDown", "chevron.down.2", "Channel down")
            if available("Stop") && (available("PlayPause") || !available("Pause")) {
                key("Stop", "stop.fill", "Stop")
            } else {
                key("Pause", "pause.fill", "Pause")
            }
            key("ChannelUp", "chevron.up.2", "Channel up")
            key("VolumeDown", "minus", "Volume down", .direction)
            key("VolumeMute", "speaker.slash.fill", "Mute", .direction)
            key("VolumeUp", "plus", "Volume up", .direction)
        }
    }

    private var more: some View {
        VStack(spacing: 4) {
            NavigationLink(value: Destination.commands(target)) {
                Label("All commands", systemImage: "list.bullet")
            }
            if case .activity(let id) = target {
                NavigationLink(value: Destination.sleep(id)) {
                    Label("Sleep timer", systemImage: "moon.fill")
                }
                PowerOffButton()
            }
        }
        .buttonStyle(RemoteOptionStyle())
        .font(.footnote.weight(.medium))
        .lineLimit(1).minimumScaleFactor(0.75)
        .padding(.vertical, 2)
    }

    private func key(_ key: String, _ symbol: String, _ label: String,
                     _ style: KeyStyle.Kind = .normal) -> some View {
        Button {
            model.tap(key, on: target)
            WKInterfaceDevice.current().play(.click)
        } label: {
            Group {
                if symbol.isEmpty { Text(label).font(.body.bold()).minimumScaleFactor(0.65) }
                else { Image(systemName: symbol).font(.system(size: 18, weight: .semibold)) }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(KeyStyle(kind: style))
        .accessibilityLabel(label)
        .accessibilityIdentifier("key-" + key)
        .disabled(!available(key) || !model.ready)
    }
}

private struct RemoteOptionStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        let color: Color = configuration.role == .destructive ? .red : .sky
        configuration.label
            .foregroundStyle(color)
            .frame(maxWidth: .infinity, minHeight: 32, maxHeight: 48)
            .background(color.opacity(configuration.isPressed ? 0.36 : 0.22), in: Capsule())
            .contentShape(Capsule())
    }
}

private struct RemoteGrid<Content: View>: View {
    @ViewBuilder let content: Content
    var body: some View {
        GeometryReader { geometry in
            let columns = Array(repeating: GridItem(.flexible(), spacing: 5), count: 3)
            LazyVGrid(columns: columns, spacing: 5) {
                Group { content }
                    .frame(height: max(32, (geometry.size.height - 30) / 3))
            }
            .padding(.horizontal, 3)
        }
    }
}

private struct KeyStyle: ButtonStyle {
    enum Kind { case normal, direction, primary }
    let kind: Kind
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        let fill: Color = switch kind {
        case .normal: .white.opacity(0.115)
        case .direction: .ocean.opacity(0.54)
        case .primary: .sky
        }
        configuration.label
            .foregroundStyle(kind == .primary ? Color.black : kind == .direction ? .sky : .white)
            .background(fill.gradient, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
            .opacity(enabled ? 1 : 0.26)
            .scaleEffect(configuration.isPressed ? 0.9 : 1)
    }
}

struct CommandList: View {
    let target: RemoteTarget
    @Environment(WatchSession.self) private var model

    @State private var search = ""

    private func entries(for device: Device) -> [DeviceCommand] {
        device.catalog.filter {
            search.isEmpty || $0.name.localizedCaseInsensitiveContains(search)
        }
    }

    var body: some View {
        let devices = model.targets(target).filter { !entries(for: $0).isEmpty }
        List {
            if devices.isEmpty {
                Text(search.isEmpty ? "No commands available" : "No matching commands").foregroundStyle(.secondary)
            }
            ForEach(devices) { device in
                Section(device.name) {
                    ForEach(Array(entries(for: device).enumerated()), id: \.offset) { _, entry in
                        Button {
                            model.tap(entry, deviceID: device.id, on: target)
                            WKInterfaceDevice.current().play(.click)
                        } label: {
                            VStack(alignment: .leading) {
                                Text(entry.name)
                                if let route = entry.plugin ?? entry.transport {
                                    Text(route).font(.caption2).foregroundStyle(.secondary)
                                }
                            }
                        }.disabled(!model.ready)
                    }
                }
            }
        }
        .navigationTitle("Commands")
        .searchable(text: $search, prompt: "Search")
        .onDisappear { model.stopKeys() }
    }
}
