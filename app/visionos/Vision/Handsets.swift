import SwiftUI
import CryptoKit
import AppleHubKit

struct Handsets: View {
    @EnvironmentObject var hub: Session

    @State private var review = false
    var body: some View {
        VStack(alignment: .leading, spacing: 22) {
            HStack(spacing: 24) {
                Image("ps3-bd").resizable().scaledToFit().frame(width: 66, height: 200)
                VStack(alignment: .leading, spacing: 12) {
                    Text("PS3 Blu-ray remote").font(.title3)
                    if let bt = hub.bluetooth {
                        if bt.paired {
                            ForEach(hub.bluetoothMap.matterLabels(activityID: hub.running?.id,
                                devices: hub.devices, ps3Only: bt.scopedMapping), id: \.self) { Text($0) }
                            Button("Review button assignments") { review = true }
                                .sheet(isPresented: $review) { AssignmentReview() }
                            Text(bt.mappingAdvice).font(.caption)
                            Label(bt.connected ? "Connected" : "Paired", systemImage: "checkmark.circle.fill")
                                .foregroundStyle(.mint)
                        } else if hub.pairing || bt.pairing {
                            ProgressView("Keep holding START and ENTER…")
                        } else if !bt.enabled {
                            Text("Enable Bluetooth on your Hub to pair.")
                        } else if hub.status?.isAdmin != true {
                            Text("Sign in as an administrator to pair.")
                        } else {
                            Text("Hold START and ENTER until the light blinks. Select Pair and keep holding until registration finishes.")
                                .foregroundStyle(.secondary)
                            Button("Pair") { hub.pair() }.buttonStyle(.borderedProminent)
                                .disabled(hub.working)
                        }
                    } else { Text("Bluetooth status unavailable. Refresh to try again.") }
                }.frame(maxWidth: .infinity, alignment: .leading)
            }
            if let bt = hub.bluetooth, bt.hasHandset {
                Label(bt.handsetConnected ? "Bluetooth handset connected" : "Bluetooth handset disconnected", systemImage: "av.remote")
            }
            Divider()
            Text("Harmony remotes").font(.headline)
            if hub.remotes.isEmpty { Text("No RF remotes reported.").foregroundStyle(.secondary) }
            ForEach(hub.remotes) { remote in
                HStack(spacing: 24) {
                    if let art = artwork(remote.model) {
                        Image(art).resizable().scaledToFit().frame(width: 66, height: 132)
                    } else { Image(systemName: "av.remote").font(.largeTitle).frame(width: 66) }
                    VStack(alignment: .leading, spacing: 6) {
                        Text(remote.name.replacingOccurrences(of: "_", with: " ").capitalized)
                            .font(.headline)
                        Text("Slot \(remote.id)").foregroundStyle(.secondary)
                        Text(remote.linkSummary).font(.caption)
                        if let battery = remote.battery { Text("Battery \(battery)%") }
                    }
                }
            }
        }.padding(22)
    }

    private func artwork(_ model: String) -> String? {
        switch model {
        case "ultimate_one": "harmony-ultimate"
        case "elite", "ultimate", "950", "touch", "companion", "smart_control", "ultimate_home":
            "harmony-" + model.replacingOccurrences(of: "_", with: "-")
        default: nil
        }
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
                Image("ps3-bd").resizable().scaledToFit().frame(height: 600)
                    .overlay(alignment: .topLeading) {
                        if let point = layout?.spots[key] {
                            Circle().stroke(.mint, lineWidth: 3).frame(width: 22, height: 22)
                                .offset(x: CGFloat(point[0]) * scale - 11, y: CGFloat(point[1]) * scale - 11)
                        }
                    }.accessibilityHidden(true)
                VStack(alignment: .leading) {
                    HStack {
                        Text(hub.running?.name ?? "Default").font(.title)
                        Spacer()
                        Button("Done") { dismiss() }
                    }
                    Text(key.capitalized + " · " + summary(key)).foregroundStyle(.mint)
                    List(input.buttons, id: \.self) { name in
                        Button { key = name } label: {
                            HStack { Text(name.capitalized); Spacer(); Text(summary(name)).foregroundStyle(.secondary) }
                        }
                    }
                }
            } else { ContentUnavailableView("Buttons unavailable", systemImage: "av.remote",
                description: Text("Turn on the PS3 Blu-ray remote plugin on your Hub, then refresh.")) }
        }.padding(36).frame(width: 880, height: 690)
    }
}
