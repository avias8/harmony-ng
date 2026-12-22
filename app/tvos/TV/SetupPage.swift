import SwiftUI
import AppleHubKit

struct SetupPage<Content: View>: View {
    let title: String
    let context: String
    var close = "Done"
    @ViewBuilder var content: () -> Content
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 30) {
            HStack {
                VStack(alignment: .leading, spacing: 6) {
                    Text(context).font(.system(size: 28, weight: .semibold)).foregroundStyle(Look.quiet).lineLimit(1)
                    Text(title).font(.system(size: 56, weight: .bold)).tracking(-0.8)
                }
                Spacer()
                Button(close) { dismiss() }.buttonStyle(ActionButton())
            }.padding(.horizontal, 30).focusSection()
            ScrollView {
                VStack(alignment: .leading, spacing: 18) { content() }
                    .font(.system(size: 29)).padding(30)
            }.scrollIndicators(.hidden).focusSection()
        }
        .padding(.horizontal, -30)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Backdrop(dim: 0.22))
        .onExitCommand { dismiss() }
    }
}

struct NumberRow: View {
    let title: String
    @Binding var value: Int
    let range: ClosedRange<Int>
    let increment: Int
    var body: some View {
        HStack(spacing: 18) {
            Text(title).font(.system(size: 31, weight: .medium))
            Spacer()
            adjust(-10)
            adjust(-1)
            Text("\(value)" + (increment == 1 ? "" : " ms")).font(.system(size: 34, weight: .semibold)).monospacedDigit()
                .contentTransition(.numericText()).animation(.snappy, value: value).frame(width: 226)
            adjust(1)
            adjust(10)
        }.padding(.leading, 30).padding(.trailing, 18).frame(height: 104).panel(radius: Look.row).focusSection()
    }
    private func adjust(_ scale: Int) -> some View {
        let amount = increment * scale
        let next = min(range.upperBound, max(range.lowerBound, value + amount))
        return Button((amount > 0 ? "+" : "−") + String(abs(amount))) { value = next }
            .buttonStyle(ActionButton()).disabled(next == value)
    }
}

struct SequenceEditor: View {
    @Binding var steps: [SequenceStep]
    let devices: [Device]
    @State private var adding = false
    @State private var device: Device?
    @State private var failure: String?

    private func seconds(_ ms: Int) -> String { (Double(ms) / 1000).formatted(.number.precision(.fractionLength(0...2))) + " s" }

    private func label(_ step: SequenceStep) -> String {
        if step.type == "Delay" { return "Wait \(seconds(step.delay ?? 1000))" }
        if step.type == "Switched" { return "Activity switched" }
        let name = devices.first { $0.id == step.deviceID }?.name ?? step.deviceID
        let delay = (step.delay ?? 0) > 0 ? "  +  \(seconds(step.delay ?? 0))" : ""
        return name + "  ·  " + spoken(step.command) + delay
    }

    var body: some View {
        HStack(spacing: 34) {
            Button("Add command", systemImage: "plus") { adding = true }
                .buttonStyle(ActionButton(prominent: true))
                .disabled(!devices.contains { !$0.commands.isEmpty })
            Menu("Add delay", systemImage: "timer") {
                ForEach([100, 250, 500, 1000, 1500, 2000, 3000, 5000, 10000], id: \.self) { ms in
                    Button(seconds(ms)) { append { try SequenceStep(delay: ms) } }
                }
            }.buttonStyle(ActionButton())
        }.padding(.bottom, 12)
        .fullScreenCover(isPresented: $adding) {
            SetupPage(title: device?.name ?? "Choose a device", context: "Add command") {
                if let device {
                    Button("Change device", systemImage: "chevron.backward") { self.device = nil }.buttonStyle(ActionButton()).padding(.bottom, 10)
                    LazyVGrid(columns: Array(repeating: .init(spacing: 18), count: 4), spacing: 18) {
                        ForEach(Array(device.commands.enumerated()), id: \.offset) { _, command in
                            Button {
                                append { try SequenceStep(deviceID: device.id, command: command) }
                                adding = false
                            } label: { Text(spoken(command)).frame(maxWidth: .infinity).lineLimit(1).minimumScaleFactor(0.75) }
                            .buttonStyle(SetupButton())
                        }
                    }
                } else {
                    ForEach(devices.filter { !$0.commands.isEmpty }) { item in
                        setting(item.name, deviceIcon(item.type), "\(item.commands.count) commands") { device = item }
                    }
                }
            }
        }
        .onChange(of: adding) { if !adding { device = nil } }
        if let failure { Label(failure, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.orange) }
        if steps.isEmpty {
            Text(devices.isEmpty ? "Include a device before adding commands." : "No steps yet. Adding a command won’t run it.")
                .foregroundStyle(Look.quiet)
        }
        ForEach(Array(steps.enumerated()), id: \.offset) { index, step in
            HStack(spacing: 16) {
                Text("\(index + 1)").font(.system(size: 27, weight: .bold)).monospacedDigit().foregroundStyle(sky).frame(width: 52)
                Text(label(step)).font(.system(size: 30, weight: .medium)).lineLimit(2).minimumScaleFactor(0.75)
                Spacer()
                Button { steps.swapAt(index, index - 1) } label: { Image(systemName: "arrow.up") }
                    .accessibilityLabel("Move earlier").disabled(index == 0)
                Button { steps.swapAt(index, index + 1) } label: { Image(systemName: "arrow.down") }
                    .accessibilityLabel("Move later").disabled(index == steps.count - 1)
                Button { steps.remove(at: index) } label: { Image(systemName: "minus.circle") }
                    .accessibilityLabel("Remove step")
            }
            .buttonStyle(ActionButton())
            .padding(.leading, 18).padding(.trailing, 14).frame(height: 96).panel(radius: Look.row).focusSection()
        }
    }

    private func append(_ make: () throws -> SequenceStep) {
        do { steps.append(try make()) } catch { failure = error.localizedDescription }
    }
}
