import SwiftUI
import AppleHubKit

/// What is installed on the Hub and the room it has left. One read on opening or Refresh,
/// so looking at this page adds nothing to the Hub's work.
struct PluginPage: View {
    @Environment(Session.self) private var model
    @State private var sample: PluginSnapshot?
    @State private var problem: String?
    @State private var reading = 0

    var body: some View {
        SetupPage(title: "Plugin status", context: model.hub?.name ?? "Hub") {
            if let sample {
                HStack(spacing: 20) {
                    ForEach(sample.capacity, id: \.self) { text in
                        // "11.0 MB RAM available": the amount leads, its meaning follows.
                        let parts = text.split(separator: " ", maxSplits: 2).map(String.init)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(parts.prefix(2).joined(separator: " ")).font(.system(size: 46, weight: .bold)).monospacedDigit()
                            Text(parts.last == "RAM available" ? "Memory available" : "Storage free").font(.system(size: 26)).foregroundStyle(Look.quiet)
                        }
                        .padding(28).frame(maxWidth: .infinity, alignment: .leading).panel(tint: sky.opacity(0.7))
                        .accessibilityElement(children: .combine)
                    }
                }
                group("Device plugins", sample.items.filter { !$0.isInput })
                group("Remote inputs", sample.items.filter(\.isInput))
                if sample.items.isEmpty {
                    Text("No plugins installed").font(.system(size: 31, weight: .semibold)).padding(.top, 20)
                }
                HStack(spacing: 28) {
                    Button("Refresh", systemImage: "arrow.clockwise") { again() }.buttonStyle(ActionButton())
                    Text("Add or remove plugins in the Plugin Library on iPhone, iPad or Mac.")
                        .font(.system(size: 26)).foregroundStyle(Look.quiet)
                }.padding(.top, 16)
            } else if let problem {
                Notice(symbol: "exclamationmark.triangle.fill", title: "No plugin status", detail: problem, tint: .orange) {
                    Button("Try again") { again() }.buttonStyle(ActionButton(prominent: true))
                }.padding(.top, 120)
            } else {
                Notice(symbol: "", title: "Checking plugins", detail: "Asking the Hub what is running.", working: true)
                    .padding(.top, 120)
            }
        }
        .task(id: reading) { await read() }
    }

    private func again() {
        problem = nil
        sample = nil
        reading += 1
    }

    private func read() async {
        do {
            let fresh = try await model.readPlugins()
            try Task.checkCancellation()
            withAnimation(Look.settle) { sample = fresh }
        } catch is CancellationError {
        } catch {
            guard !Task.isCancelled else { return }
            switch error {
            case HubError.http(404), HubError.http(501): problem = "This Hub’s firmware doesn’t report plugins."
            case HubError.http(403): problem = "Sign in as an administrator to see plugins."
            default: problem = HubError.message(for: error)
            }
        }
    }

    @ViewBuilder private func group(_ title: String, _ items: [PluginSnapshot.Item]) -> some View {
        if !items.isEmpty {
            Text(title).font(.system(size: 28, weight: .semibold)).foregroundStyle(Look.quiet).padding(.top, 16)
            ForEach(items) { PluginRow(item: $0) }
        }
    }
}

/// Focusable only so that a long list can scroll.
private struct PluginRow: View {
    let item: PluginSnapshot.Item
    @FocusState private var focused: Bool

    private var tint: Color {
        switch item.state {
        case .running: .mint
        case .incompatible: .orange
        default: Look.quiet
        }
    }

    var body: some View {
        HStack(spacing: 24) {
            Glyph(symbol: item.isInput ? "av.remote.fill" : "puzzlepiece.extension.fill", size: 64)
            VStack(alignment: .leading, spacing: 4) {
                Text(item.name).font(.system(size: 31, weight: .semibold)).lineLimit(1)
                if !item.usage.isEmpty { Text(item.usage).font(.system(size: 25)).foregroundStyle(Look.quiet) }
            }
            Spacer()
            if item.pending { Text("Update pending").font(.system(size: 26, weight: .medium)).foregroundStyle(.orange) }
            HStack(spacing: 12) {
                Circle().fill(tint).frame(width: 12, height: 12)
                Text(item.state.rawValue)
            }.font(.system(size: 27, weight: .medium)).foregroundStyle(tint)
        }
        .padding(.horizontal, 26).frame(height: 112)
        .panel(radius: Look.row)
        .overlay(RoundedRectangle(cornerRadius: Look.row, style: .continuous).strokeBorder(.white.opacity(focused ? 0.9 : 0), lineWidth: 4))
        .focusable().focused($focused)
        .animation(Look.lift, value: focused)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("plugin-" + item.id)
    }
}
