import SwiftUI
import AppleHubKit

struct Controller: View {
    let activity: Activity?
    let device: Device?
    @Environment(Session.self) var model
    @State private var expanded = false
    @FocusState private var focus: String?
    var targets: [Device] {
        if let device { return [device] }
        return model.devices.filter { activity?.deviceIDs.contains($0.id) == true }
    }
    func binding(_ key: String) -> Command? {
        model.mapping.command(for: key, activityID: activity?.id, devices: targets)
    }
    func press(_ key: String) {
        guard let command = binding(key) else { return }
        model.send(command)
        if key == "Play" { model.playing = true }
        if key == "Pause" || key == "Stop" { model.playing = false }
    }
    func key(_ name: String, _ symbol: String) -> some View {
        Button { press(name) } label: {
            Image(systemName: symbol).font(.system(size: 38, weight: .medium)).frame(width: 94, height: 65)
        }.accessibilityLabel(name).disabled(binding(name) == nil).focused($focus, equals: name)
    }
    var body: some View {
        VStack(spacing: 32) {
            HStack {
                Text(device?.name ?? activity?.name ?? "").font(.title2)
                Spacer()
                Text(model.feedback).foregroundStyle(sky).lineLimit(1)
                Button(expanded ? "Keypad" : "All commands") { expanded.toggle() }
            }
            if expanded {
                ScrollView {
                    ForEach(targets) { item in
                        Text(item.name).font(.headline)
                        LazyVGrid(columns: Array(repeating: .init(spacing: 30), count: 4), spacing: 26) {
                            ForEach(Array(item.commands.enumerated()), id: \.offset) { _, name in
                                Button { model.send(Command(deviceID: item.id, name: name)) } label: {
                                    Text(name).lineLimit(1).minimumScaleFactor(0.6).frame(maxWidth: .infinity)
                                }
                            }
                        }.padding(32)
                    }
                }
            } else {
                HStack(spacing: 110) {
                    VStack(spacing: 24) {
                        Text("Volume").foregroundStyle(sky)
                        key("VolumeUp","plus")
                        key("Mute","speaker.slash")
                        key("VolumeDown","minus")
                    }
                    VStack(spacing: 24) {
                        HStack(spacing: 26) { key("Back","arrow.uturn.left"); key("DirectionUp","chevron.up"); key("Home","house") }
                        HStack(spacing: 26) { key("DirectionLeft","chevron.left"); key("Select","checkmark.circle"); key("DirectionRight","chevron.right") }
                        HStack(spacing: 26) { key("Menu","line.3.horizontal"); key("DirectionDown","chevron.down"); key("Guide","list.bullet.rectangle") }
                    }
                    VStack(spacing: 24) {
                        Text("Channel").foregroundStyle(sky)
                        key("ChannelUp","plus")
                        key("Info","info.circle")
                        key("ChannelDown","minus")
                    }
                }
                HStack(spacing: 28) {
                    key("Rewind","backward.fill")
                    if binding("PlayPause") != nil { key("PlayPause","playpause.fill") }
                    else { key("Play","play.fill"); key("Pause","pause.fill") }
                    key("Stop","stop.fill")
                    key("FastForward","forward.fill")
                }
            }
        }
        .onAppear { focus = "Select"; model.feedback = ""; model.playing = false }
        .onPlayPauseCommand {
            if binding("PlayPause") != nil { press("PlayPause") }
            else {
                let preferred = model.playing ? "Pause" : "Play"
                press(binding(preferred) != nil ? preferred : (model.playing ? "Play" : "Pause"))
            }
        }
    }
}
