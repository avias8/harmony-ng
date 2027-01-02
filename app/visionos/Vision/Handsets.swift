import SwiftUI
import CryptoKit
import AppleHubKit

struct Handsets: View {
    @EnvironmentObject var hub: Session

    @State private var review = false
    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            if hub.remotes.isEmpty { Text("No RF remotes reported.").foregroundStyle(.secondary) }
            TileGrid(minimum: 250) {
                ForEach(hub.remotes) { handset($0) }
            }
            HStack(alignment: .top, spacing: 26) {
                Image(product: "ps3-bd").resizable().scaledToFit().frame(width: 60, height: 180)
                    .shadow(color: .black.opacity(0.35), radius: 10, y: 6)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 12) {
                    Text("PS3 Blu-ray remote").font(.title3.weight(.semibold))
                    ps3
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .modifier(Panelled())
            if let bt = hub.bluetooth, bt.hasHandset {
                Label(bt.handsetConnected ? "Bluetooth handset connected" : "Bluetooth handset disconnected",
                      systemImage: "av.remote.fill")
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .modifier(Panelled())
            }
        }
    }

    @ViewBuilder private var ps3: some View {
        if let bt = hub.bluetooth {
            if bt.paired {
                Label(bt.connected ? "Connected" : "Paired", systemImage: "checkmark.circle.fill")
                    .foregroundStyle(Color.connected)
                ForEach(hub.bluetoothMap.matterLabels(activityID: hub.running?.id,
                    devices: hub.devices, ps3Only: bt.scopedMapping), id: \.self) { Text($0) }
                Button("Review button assignments") { review = true }
                    // The system's own fill disappears on a glass panel.
                    .background(.white.opacity(0.22), in: .capsule)
                    .sheet(isPresented: $review) { AssignmentReview() }
                Text(bt.mappingAdvice).font(.footnote).foregroundStyle(.secondary)
            } else if hub.pairing || bt.pairing {
                ProgressView("Keep holding START and ENTER…")
            } else if !bt.enabled {
                Text("Enable Bluetooth on your Hub to pair.").foregroundStyle(.secondary)
            } else if hub.status?.isAdmin != true {
                Text("Sign in as an administrator to pair.").foregroundStyle(.secondary)
            } else {
                Text("Hold START and ENTER until the light blinks. Select Pair and keep holding until registration finishes.")
                    .foregroundStyle(.secondary)
                Button("Pair") { hub.pair() }.mainAction()
                    .disabled(hub.working)
            }
        } else { Text("Bluetooth status unavailable. Refresh to try again.").foregroundStyle(.secondary) }
    }

    private func handset(_ remote: Remote) -> some View {
        HStack(spacing: 20) {
            if let art = artwork(remote.model) {
                Image(product: art).resizable().scaledToFit().frame(width: 60, height: 130)
                    .shadow(color: .black.opacity(0.35), radius: 10, y: 6)
            } else { Image(systemName: "av.remote").font(.system(size: 54)).frame(width: 60, height: 130) }
            VStack(alignment: .leading, spacing: 6) {
                Text(remote.name.replacingOccurrences(of: "_", with: " ").capitalized)
                    .font(.headline).lineLimit(2)
                Text(remote.linkSummary).font(.subheadline).foregroundStyle(.secondary)
                if let battery = remote.battery, (0...100).contains(battery) {
                    let low = battery <= 20
                    Label("\(battery)%", systemImage: low ? "battery.25percent" : battery > 60 ? "battery.100percent" : "battery.50percent")
                        .foregroundStyle(low ? .orange : Color.connected)
                        .accessibilityLabel(low ? "Low battery, \(battery) percent" : "Battery, \(battery) percent")
                }
                Text("Slot \(remote.id)").font(.caption).foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
        }
        .modifier(Panelled())
        .accessibilityElement(children: .combine)
    }

    private func artwork(_ model: String) -> String? {
        switch model.lowercased().replacingOccurrences(of: " ", with: "_") {
        case "ultimate_one": "harmony-ultimate"
        case "elite", "ultimate", "950", "touch", "companion", "smart_control", "ultimate_home":
            "harmony-" + model.lowercased().replacingOccurrences(of: "_", with: "-").replacingOccurrences(of: " ", with: "-")
        default: nil
        }
    }
}

private struct Panelled: ViewModifier {
    func body(content: Content) -> some View {
        content.padding(20).background(.thinMaterial, in: .rect(cornerRadius: 28, style: .continuous))
    }
}

private struct AssignmentReview: View {
    /// The bundled photo's digest. A plugin's layout fits only the photo it names.
    private static let photo: String? = {
        guard let file = Bundle.main.url(forResource: "ps3-bd", withExtension: "png"),
              let data = try? Data(contentsOf: file) else { return nil }
        return SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
    }()
    @EnvironmentObject var hub: Session
    @Environment(\.dismiss) private var dismiss
    @State private var key = "play"

    private func summary(_ name: String) -> String {
        let prefix = hub.bluetooth?.scopedMapping == true ? "ps3:" : ""
        return hub.bluetoothMap.assignment(prefix + name, activityID: hub.running?.id,
            devices: hub.devices, activities: hub.activities) ?? "No assignment reported"
    }

    var body: some View {
        HStack(spacing: 36) {
            if let input = hub.ps3 {
                let layout = input.image == Self.photo ? input.layout : nil
                let scale = CGFloat(600) / CGFloat(layout?.height ?? 600)
                Image(product: "ps3-bd").resizable().scaledToFit().frame(height: 600)
                    .overlay(alignment: .topLeading) {
                        if let point = layout?.spots[key] {
                            Circle().stroke(Color.connected, lineWidth: 3).frame(width: 22, height: 22)
                                .offset(x: CGFloat(point[0]) * scale - 11, y: CGFloat(point[1]) * scale - 11)
                        }
                    }.accessibilityHidden(true)
                VStack(alignment: .leading) {
                    HStack {
                        Text(hub.running?.name ?? "Default").font(.title)
                        Spacer()
                        Button("Done") { dismiss() }
                    }
                    Text(key.capitalized + " · " + summary(key)).foregroundStyle(Color.connected)
                    List(input.buttons, id: \.self) { name in
                        Button { key = name } label: {
                            HStack { Text(name.capitalized); Spacer(); Text(summary(name)).foregroundStyle(.secondary) }
                        }
                    }
                }
            } else {
                ContentUnavailableView {
                    Label("Buttons unavailable", systemImage: "av.remote")
                } description: {
                    Text("Turn on the PS3 Blu-ray remote plugin on your Hub, then refresh.")
                } actions: {
                    Button("Done") { dismiss() }
                }
            }
        }.padding(36).frame(width: 880, height: 690)
    }
}
