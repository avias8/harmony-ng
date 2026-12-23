import SwiftUI
import AppleHubKit

func seconds(_ ms: Int) -> String { (Double(ms) / 1000).formatted(.number.precision(.fractionLength(0...2))) + " s" }

extension SequenceStep {
    /// The Hub waits one second when a wait doesn't say how long.
    var pause: Int { delay ?? 1000 }

    var symbol: String {
        if type == "Delay" { return "timer" }
        if type == "Switched" { return "flag.checkered" }
        return commandSymbol(command)
    }
}

private func commandSymbol(_ command: String) -> String {
    let text = command.lowercased()
    let signs: [(String, String)] = [
        ("power", "power"), ("input", "cable.connector"), ("hdmi", "cable.connector"), ("rewind", "backward.fill"), ("fastforward", "forward.fill"),
        ("info", "info.circle.fill"), ("record", "record.circle"), ("mute", "speaker.slash.fill"),
        ("volume", "speaker.wave.2.fill"), ("pause", "pause.fill"), ("play", "play.fill"), ("stop", "stop.fill"), ("home", "house.fill"),
        ("menu", "line.3.horizontal"), ("back", "arrow.uturn.backward"), ("channel", "number"), ("direction", "dpad.fill"),
        ("select", "circle.inset.filled"), ("guide", "list.bullet.rectangle.fill"),
    ]
    return signs.first { text.contains($0.0) }?.1 ?? "dot.radiowaves.right"
}

/// The steps from left to right, in the order they are sent.
struct Timeline: View {
    let steps: [Step]
    let devices: [Device]
    /// Its card stays marked while the tools below have the focus.
    let at: UUID?
    @FocusState.Binding var spot: ActivityEditor.Spot?
    let canAdd: Bool
    let add: () -> Void
    @Environment(\.accessibilityReduceMotion) private var still

    static let height: CGFloat = 264

    var body: some View {
        ScrollViewReader { reader in
            ScrollView(.horizontal) {
                HStack(spacing: 0) {
                    ForEach(Array(steps.enumerated()), id: \.element.id) { index, item in
                        HStack(spacing: 0) {
                            card(item, number: index + 1)
                            Capsule().fill(Look.ink.opacity(0.28)).frame(width: 26, height: 4).padding(.horizontal, 7)
                                .opacity(index < steps.count - 1 || canAdd ? 1 : 0)
                        }
                        .id(item.id)
                        .transition(still ? .opacity : .scale(scale: 0.7).combined(with: .opacity))
                    }
                    if canAdd {
                        Button(action: add) {
                            VStack(spacing: 14) {
                                Image(systemName: "plus").font(.system(size: 48, weight: .medium))
                                Text("Add step").font(.system(size: 28, weight: .semibold))
                            }.frame(width: 230, height: Self.height)
                        }
                        .buttonStyle(PaneButton())
                        .focused($spot, equals: .add)
                        .accessibilityLabel("Add step")
                    } else if steps.isEmpty {
                        Text("No steps").font(.system(size: 31, weight: .semibold)).foregroundStyle(Look.quiet).frame(height: Self.height)
                    }
                }
                .padding(.vertical, 26)
            }
            .scrollIndicators(.hidden).scrollClipDisabled()
            .padding(.vertical, -26)
            // A step that is moved with the tools must stay in sight.
            .onChange(of: steps.map(\.id)) { _, _ in
                guard let at else { return }
                withAnimation(Look.settle) { reader.scrollTo(at, anchor: .center) }
            }
        }
        .focusSection()
    }

    private func card(_ item: Step, number: Int) -> some View {
        let step = item.step
        let device = devices.first { $0.id == step.deviceID }
        let command = step.type != "Delay" && step.type != "Switched"
        let marked: Bool = { if case .tool? = spot { return at == item.id }; return false }()
        let name = command ? spoken(step.command) : step.type == "Delay" ? "Wait" : "Activity is on"
        let detail = command ? device?.name ?? "Unknown device" : step.type == "Delay" ? seconds(step.pause) : "The rest runs in the background"
        return Button { if case .step? = spot { spot = .tool(.earlier) } } label: {
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Image(systemName: step.symbol).font(.system(size: 42, weight: .medium)).frame(height: 50)
                    Spacer()
                    Text("\(number)").font(.system(size: 26, weight: .bold)).monospacedDigit().opacity(0.5).contentTransition(.numericText())
                }
                Spacer(minLength: 0)
                Text(name).font(.system(size: 31, weight: .semibold)).lineLimit(2).minimumScaleFactor(0.8)
                Text(detail).font(.system(size: 25)).opacity(0.7).lineLimit(command ? 1 : 2).contentTransition(.numericText())
                if command, step.hold > 0 || (step.delay ?? 0) > 0 {
                    HStack(spacing: 16) {
                        if step.hold > 0 { Label(seconds(step.hold), systemImage: "hand.tap.fill") }
                        if let delay = step.delay, delay > 0 { Label(seconds(delay), systemImage: "timer") }
                    }
                    .font(.system(size: 24, weight: .semibold)).labelStyle(TightLabel()).padding(.top, 4)
                    .contentTransition(.numericText())
                }
            }
            .padding(28).frame(width: command ? 300 : 214, height: Self.height, alignment: .leading)
        }
        .buttonStyle(PaneButton())
        .overlay(RoundedRectangle(cornerRadius: 42, style: .continuous).inset(by: -4).strokeBorder(Look.plate.opacity(marked ? 0.9 : 0), lineWidth: 4))
        .animation(Look.lift, value: marked)
        .animation(Look.lift, value: step)
        .focused($spot, equals: .step(item.id))
        .accessibilityLabel("Step \(number), \(name)")
        .accessibilityValue(detail)
    }
}

private struct TightLabel: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 7) { configuration.icon; configuration.title }
    }
}

/// What can be done with the step above: move it, change its times, try it, remove it.
struct StepTools: View {
    enum Tool: Hashable { case earlier, later, insert, holdLess, holdMore, waitLess, waitMore, send, remove }

    static let height: CGFloat = 112

    let step: Step
    let first, last: Bool
    @FocusState.Binding var spot: ActivityEditor.Spot?
    let change: (SequenceStep) -> Void
    let move: (Int) -> Void
    let insert: () -> Void
    let send: (SequenceStep) async -> Bool
    let remove: () -> Void
    @State private var sending = false
    @State private var sent = false

    /// Fine steps for short times and coarse ones for long times.
    private static let waits = [0, 100, 250, 500, 750, 1000, 1500, 2000, 2500, 3000, 4000, 5000, 7500, 10000, 15000, 20000, 30000, 45000, 60000, 90000, 120000]
    private static let holds = [0, 250, 500, 1000, 1500, 2000, 3000, 4000, 5000, 7500, 10000]

    var body: some View {
        let row = step.step
        HStack(spacing: 30) {
            HStack(spacing: 12) {
                // Kept pressable at the ends: a button that turns off under the thumb throws the focus away.
                tool(.earlier, "arrow.left", "Move earlier", faint: first) { if !first { move(-1) } }
                tool(.later, "arrow.right", "Move later", faint: last) { if !last { move(1) } }
                Button(action: insert) { Label("Add after", systemImage: "plus") }.focused($spot, equals: .tool(.insert))
            }
            if row.canHold {
                time("Hold", row.hold, Self.holds, .holdLess, .holdMore) { set(delay: row.delay ?? 0, hold: $0) }
            }
            if row.type != "Switched" {
                let wait = row.type == "Delay"
                time(wait ? "Wait" : "Then wait", wait ? row.pause : row.delay ?? 0, wait ? Array(Self.waits.dropFirst()) : Self.waits,
                     .waitLess, .waitMore) { set(delay: $0, hold: row.hold) }
            }
            Spacer(minLength: 0)
            HStack(spacing: 12) {
                if !row.deviceID.isEmpty, row.type != "Delay", row.type != "Switched" {
                    Button {
                        guard !sending else { return }
                        sending = true
                        Task {
                            sent = await send(row)
                            sending = false
                            try? await Task.sleep(for: .seconds(1.4))
                            sent = false
                        }
                    } label: { Label(sent ? "Sent" : "Try it", systemImage: sent ? "checkmark" : "play.fill").contentTransition(.symbolEffect(.replace)) }
                        .focused($spot, equals: .tool(.send))
                }
                tool(.remove, "trash", "Remove step", faint: false, action: remove)
            }
        }
        .buttonStyle(ActionButton())
        .padding(.horizontal, 22).frame(height: Self.height).panel(radius: Self.height / 2)
        .focusSection()
    }

    private func set(delay: Int, hold: Int) {
        guard let next = try? step.step.timed(delay: delay, hold: hold) else { return }
        change(next)
    }

    private func tool(_ which: Tool, _ symbol: String, _ label: String, faint: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) { Image(systemName: symbol).opacity(faint ? 0.35 : 1) }
            .focused($spot, equals: .tool(which)).accessibilityLabel(label)
    }

    private func time(_ title: String, _ value: Int, _ ladder: [Int], _ less: Tool, _ more: Tool, set: @escaping (Int) -> Void) -> some View {
        let down = ladder.last { $0 < value }, up = ladder.first { $0 > value }
        return HStack(spacing: 12) {
            Text(title).font(.system(size: 27, weight: .medium)).foregroundStyle(Look.quiet)
            tool(less, "minus", title + " less", faint: down == nil) { if let down { set(down) } }
            Text(value == 0 ? "Off" : seconds(value)).font(.system(size: 30, weight: .semibold)).monospacedDigit()
                .contentTransition(.numericText(value: Double(value))).animation(.snappy(duration: 0.2), value: value).frame(width: 104)
            tool(more, "plus", title + " more", faint: up == nil) { if let up { set(up) } }
        }
    }
}

/// Choosing the next step: a device on the left, what it can do on the right.
struct StepPicker: View {
    let title: String
    let devices: [Device]
    let pick: (SequenceStep) -> Void
    let cancel: () -> Void
    @State private var source: String?
    @FocusState private var row: String?

    private static let wait = "wait"
    private static let waits = [250, 500, 1000, 1500, 2000, 3000, 5000, 10000, 15000, 30000, 60000, 120000]

    private var sources: [Device] { devices.filter { !$0.commands.isEmpty } }

    var body: some View {
        VStack(alignment: .leading, spacing: 30) {
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text(title).font(.system(size: 28, weight: .semibold)).foregroundStyle(Look.quiet)
                    Text("Add a step").font(.system(size: 56, weight: .bold)).tracking(-0.8)
                }
                Spacer()
                Button("Cancel", action: cancel).buttonStyle(ActionButton())
            }.focusSection()
            HStack(alignment: .top, spacing: 56) {
                ScrollView {
                    VStack(spacing: 12) {
                        ForEach(sources) { source($0.id, $0.name, deviceIcon($0.type + " " + $0.name)) }
                        source(Self.wait, "Wait", "timer")
                    }.padding(20)
                }
                .scrollIndicators(.hidden).frame(width: 500).padding(-20)
                .focusSection()
                ScrollView {
                    Group {
                        if source == Self.wait {
                            grid { ForEach(Self.waits, id: \.self) { ms in option(seconds(ms), "timer") { try? SequenceStep(delay: ms) } } }
                        } else if let device = sources.first(where: { $0.id == source }) {
                            commands(device)
                        }
                    }
                    .id(source).transition(.opacity)
                    .padding(20)
                }
                .scrollIndicators(.hidden).padding(-20)
                .frame(maxWidth: .infinity)
                .animation(.easeOut(duration: 0.15), value: source)
                .focusSection()
            }
        }
        .onAppear {
            source = sources.first?.id ?? Self.wait
            Task { @MainActor in row = source }
        }
        .onChange(of: row) { _, now in if let now { source = now } }
    }

    private func source(_ id: String, _ name: String, _ symbol: String) -> some View {
        Button { source = id } label: {
            HStack(spacing: 20) {
                Image(systemName: symbol).frame(width: 52)
                Text(name).lineLimit(1).minimumScaleFactor(0.75)
                Spacer(minLength: 0)
                Image(systemName: "chevron.right").font(.system(size: 22, weight: .bold)).opacity(source == id ? 0.6 : 0)
            }
        }
        .buttonStyle(SetupButton(selected: source == id, tint: Look.ink))
        .focused($row, equals: id)
        .accessibilityLabel(name)
    }

    /// Steps are mostly inputs and power, so those come first.
    @ViewBuilder private func commands(_ device: Device) -> some View {
        let all = Array(device.catalog.enumerated())
        let usual = all.filter { entry in ["power", "input", "hdmi"].contains { entry.element.name.lowercased().contains($0) } }
        let rest = all.filter { entry in !usual.contains { $0.offset == entry.offset } }
        VStack(alignment: .leading, spacing: 18) {
            if !usual.isEmpty {
                label("Power and inputs")
                grid { ForEach(usual, id: \.offset) { command(device, $0.element) } }
                label("Everything else").padding(.top, 14).opacity(rest.isEmpty ? 0 : 1)
            }
            grid { ForEach(rest, id: \.offset) { command(device, $0.element) } }
        }
    }

    private func command(_ device: Device, _ entry: DeviceCommand) -> some View {
        option(entry.label ?? spoken(entry.name), commandSymbol(entry.name)) { try? SequenceStep(deviceID: device.id, command: entry) }
    }

    private func label(_ text: String) -> some View {
        Text(text).font(.system(size: 27, weight: .semibold)).foregroundStyle(Look.quiet)
    }

    private func grid(@ViewBuilder _ content: () -> some View) -> some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 16), count: 3), spacing: 16, content: content)
    }

    private func option(_ name: String, _ symbol: String, _ make: @escaping () -> SequenceStep?) -> some View {
        Button { if let step = make() { pick(step) } } label: {
            HStack(spacing: 16) {
                Image(systemName: symbol).font(.system(size: 26, weight: .semibold)).opacity(0.7).frame(width: 40)
                Text(name).lineLimit(1).minimumScaleFactor(0.7)
                Spacer(minLength: 0)
            }
        }
        .buttonStyle(SetupButton())
        .accessibilityLabel(name)
    }
}
