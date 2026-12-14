import SwiftUI
import AppleHubKit

struct Handsets: View {
    @EnvironmentObject var hub: Session

    var body: some View {
        VStack(alignment: .leading, spacing: 22) {
            HStack(spacing: 24) {
                Image("ps3-bd").resizable().scaledToFit().frame(width: 66, height: 200)
                VStack(alignment: .leading, spacing: 12) {
                    Text("PS3 Blu-ray remote").font(.title3)
                    if let bt = hub.bluetooth {
                        if bt.paired {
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
