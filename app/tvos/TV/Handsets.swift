import SwiftUI
import AppleHubKit

struct Handsets: View {
    private struct MapperTarget: Identifiable {
        let id: Int
        let pluginID: String?
        let title: String
        let model: String
        let imageName: String
    }

    @Environment(Session.self) var model
    @State private var pairing = false
    @State private var mapperTarget: MapperTarget?
    @State private var note = ""
    var body: some View {
        if model.hub?.isAdmin == false {
            Notice(symbol: "lock.fill", title: "Remotes need an administrator",
                   detail: "Sign in to this Hub as an administrator to see batteries and map buttons.")
        } else {
            ScrollView(.horizontal) {
                HStack(spacing: 36) {
                    ForEach(model.remotes) { harmony($0) }
                    if model.remotes.isEmpty { missing }
                    ps3
                }.padding(.vertical, 24)
            }
            .scrollIndicators(.hidden)
            .scrollClipDisabled()
            .defaultScrollAnchor(.leading)
            .focusSection()
            .fullScreenCover(item: $mapperTarget) { target in
                ButtonMapper(
                    pluginID: target.pluginID,
                    remoteTitle: target.title,
                    remoteModel: target.model,
                    imageName: target.imageName,
                    slot: target.id
                )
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
                } catch HubError.unauthorized { model.handle(HubError.unauthorized, from: api) }
                catch HubError.http(404) { note = "This Hub needs firmware with PS3 remote support." }
                catch { note = HubError.message(for: error) }
            }
        }
    }

    // MARK: Cards

    private func card<Content: View>(_ image: String, tint: Color, @ViewBuilder content: () -> Content) -> some View {
        HStack(spacing: 40) {
            Image(image).resizable().scaledToFit().frame(width: 200, height: 620)
                .shadow(color: Look.shadow(0.6), radius: 26, y: 16)
                .background(Ellipse().fill(tint.opacity(0.45)).frame(width: 260, height: 460).blur(radius: 70))
            VStack(alignment: .leading, spacing: 16) { content() }
                .frame(minWidth: 430, maxWidth: .infinity, alignment: .leading)
        }
        .padding(.leading, 44).padding(.trailing, 40).frame(height: 740)
        // Two cards fill the row. More of them scroll.
        .containerRelativeFrame(.horizontal) { width, _ in max(754, (width - 36) / 2) }
        .panel(tint: tint.opacity(0.7))
        .focusSection()
    }

    private func title(_ text: String) -> some View {
        Text(text).font(.system(size: 42, weight: .bold)).lineLimit(3).minimumScaleFactor(0.8)
    }

    private func line(_ text: String, _ symbol: String, _ tint: Color = Look.quiet) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 16) {
            Image(systemName: symbol).frame(width: 40)
            Text(text).fixedSize(horizontal: false, vertical: true)
        }.font(.system(size: 28, weight: .medium)).foregroundStyle(tint)
    }

    private func mapButton(_ target: MapperTarget) -> some View {
        Button { mapperTarget = target } label: { Label("Map buttons", systemImage: "square.grid.3x3.topleft.filled") }
            .buttonStyle(ActionButton(prominent: true)).padding(.top, 20)
    }

    private func battery(_ percent: Int) -> (String, Color) {
        switch percent {
        case ..<15: ("battery.0percent", .orange)
        case ..<40: ("battery.25percent", Look.quiet)
        case ..<65: ("battery.50percent", Look.quiet)
        case ..<90: ("battery.75percent", Look.quiet)
        default: ("battery.100percent", Look.quiet)
        }
    }

    private func harmony(_ remote: Remote) -> some View {
        let asset = HarmonyRemoteSpec.assetName(for: remote.model)
        return card(asset, tint: sky) {
            title(remote.name)
            if let percent = remote.battery {
                let look = battery(percent)
                line("\(percent)% battery", look.0, look.1)
            }
            if remote.linkSummary != "Link unknown" { line(remote.linkSummary, "dot.radiowaves.left.and.right") }
            line("Slot \(remote.id)", "number")
            if model.bluetooth?.hasHandset == true {
                line(model.bluetooth?.handsetConnected == true ? "Bluetooth connected" : "Bluetooth paired", "wave.3.right")
            }
            mapButton(MapperTarget(id: remote.id, pluginID: nil, title: remote.name, model: remote.model, imageName: asset))
        }
    }

    private var missing: some View {
        card("harmony-ultimate", tint: .white.opacity(0.5)) {
            title("No Harmony remote")
            Text(model.rfError ?? "Pair one in Harmony-NG Setup or Companion and it shows up here.")
                .font(.system(size: 28)).foregroundStyle(model.rfError == nil ? Look.quiet : .orange)
            Button("Check again", systemImage: "arrow.clockwise") {
                Task { if let api = model.client { await model.loadRemotes(api) } }
            }.buttonStyle(ActionButton()).padding(.top, 20)
        }
    }

    private var ps3: some View {
        card("ps3-bd", tint: Place.desk.glow) {
            title("PS3 Blu-ray remote")
            if model.bluetooth?.paired == true {
                line(model.bluetooth?.connected == true ? "Connected" : "Paired", "checkmark.circle.fill", Look.live)
                if model.bluetooth?.scopedMapping != true {
                    Text(model.bluetooth?.mappingAdvice ?? "").font(.system(size: 26)).foregroundStyle(Look.quiet)
                }
                mapButton(MapperTarget(id: 0, pluginID: "ps3-bd-remote", title: "PS3 Blu-ray remote", model: "ps3-bd", imageName: "ps3-bd"))
            } else if model.bluetooth?.enabled == false {
                line("Turn on Bluetooth on the Hub first.", "exclamationmark.circle", .orange)
            } else {
                Text("Hold START and ENTER until the light blinks. Select Pair and keep holding both buttons.")
                    .font(.system(size: 28)).foregroundStyle(Look.quiet)
                Button { pairing = true } label: {
                    HStack(spacing: 16) {
                        if pairing { ProgressView() }
                        Text(pairing ? "Searching…" : "Pair")
                    }
                }.buttonStyle(ActionButton(prominent: true)).padding(.top, 20)
                let problem = note.isEmpty ? model.btError ?? "" : note
                if !problem.isEmpty { line(problem, "exclamationmark.circle", .orange) }
            }
        }
    }
}
