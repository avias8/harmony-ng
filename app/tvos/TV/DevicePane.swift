import SwiftUI
import AppleHubKit

/// What can be set on a device.
struct DevicePane: View {
    let model: Session
    let device: Device
    @Binding var dirty: Bool
    @FocusState.Binding var first: Bool
    let finish: () -> Void
    @State private var plan: DeviceSettings
    @State private var discard = false
    @State private var page: Page?
    @State private var pulseStatus = ""

    enum Page: String, Identifiable {
        case timing = "Command delays", emitters = "IR emitters"
        var id: String { rawValue }
    }

    init(model: Session, device: Device, dirty: Binding<Bool>, first: FocusState<Bool>.Binding,
         finish: @escaping () -> Void) {
        self.model = model
        self.device = device
        self.finish = finish
        _first = first
        _dirty = dirty
        _plan = State(initialValue: device.settings)
    }

    private var editable: Bool { model.hub?.isAdmin == true && !model.busy }
    private var valid: Bool { !plan.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    private var subtitle: String {
        let count = model.shown.filter { $0.deviceIDs.contains(device.id) }.count
        return [device.type, "\(device.commands.count) commands", count == 1 ? "1 activity" : "\(count) activities"]
            .filter { !$0.isEmpty }.joined(separator: "  ·  ")
    }
    private var hero: some View {
        let title = plan.name.isEmpty ? "Device" : plan.name
        return HStack(spacing: 30) {
            Image(systemName: deviceIcon(device.type + " " + title)).font(.system(size: 56, weight: .medium)).frame(width: 96)
            VStack(alignment: .leading, spacing: 8) {
                Text(title).font(.system(size: 48, weight: .bold)).lineLimit(1).minimumScaleFactor(0.6)
                Text(subtitle).font(.system(size: 27)).foregroundStyle(Look.quiet).lineLimit(2)
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 36).frame(height: 172)
        .background(Look.glass(0.10))
        .clipShape(RoundedRectangle(cornerRadius: Look.card, style: .continuous))
        .glassEdge(Look.card)
    }

    var body: some View {
        VStack(spacing: 16) {
            hero
            ScrollView {
                VStack(spacing: 12) {
                    HStack(spacing: 22) {
                        Image(systemName: "pencil").frame(width: 46)
                        Text("Name").padding(.trailing, 10)
                        TextField("Device name", text: $plan.name)
                            .autocorrectionDisabled().focused($first).paper(focused: first)
                    }.font(.system(size: 31, weight: .medium)).padding(.leading, 26).padding(.trailing, 10).frame(height: 84)
                        .background(Look.surface, in: RoundedRectangle(cornerRadius: Look.row, style: .continuous))
                    rows
                }.padding(18).disabled(!editable)
            }.scrollIndicators(.hidden)
                .mask(LinearGradient(stops: [.init(color: .white, location: 0.93), .init(color: dirty ? .clear : .white, location: 1)],
                                     startPoint: .top, endPoint: .bottom).padding(.horizontal, -20))
                .padding(.horizontal, -18)
            footer
        }
        .animation(Look.settle, value: dirty)
        .onChange(of: plan) { dirty = plan != device.settings }
        .onExitCommand {
            guard !model.busy else { return }
            if dirty { discard = true } else { finish() }
        }
        .alert("Discard unsaved changes?", isPresented: $discard) {
            Button("Keep editing", role: .cancel) {}
            Button("Discard", role: .destructive) { finish() }
        }
        .fullScreenCover(item: $page) { item in
            SetupPage(title: item.rawValue, context: plan.name) {
                switch item {
                case .timing:
                    NumberRow(title: "Power on", value: $plan.warmup, range: 0...120000, increment: 100)
                    NumberRow(title: "Between devices", value: $plan.betweenDevices, range: 0...10000, increment: 50)
                    NumberRow(title: "Between commands", value: $plan.betweenKeys, range: 0...10000, increment: 50)
                    NumberRow(title: "Repeated command", value: $plan.repeatDelay, range: 0...10000, increment: 50)
                case .emitters: emitters
                }
            }
        }
    }

    @ViewBuilder private var emitters: some View {
        if let currentMask = plan.emitterMask {
            let outputs = model.hub?.irOutputs ?? 3
            let allMask = (1 << outputs) - 1
            let items = DeviceSettings.emitterLabels(count: outputs)
            HStack(spacing: 24) {
                Button("All outputs") { plan.emitterMask = allMask }
                    .buttonStyle(ActionButton())
                    .disabled((currentMask & allMask) == allMask)
                Button("None") { plan.emitterMask = 0 }
                    .buttonStyle(ActionButton())
                    .disabled(currentMask == 0)
                Spacer()
                if !pulseStatus.isEmpty {
                    Text(pulseStatus).font(.system(size: 27)).foregroundStyle(sky)
                }
            }
            ForEach(items, id: \.bit) { item in
                let on = (currentMask & item.bit) != 0
                HStack(spacing: 20) {
                    Button {
                        plan.emitterMask = on ? (currentMask & ~item.bit) : (currentMask | item.bit)
                    } label: {
                        HStack {
                            Label(item.label, systemImage: "dot.radiowaves.left.and.right")
                            Spacer()
                            Image(systemName: on ? "checkmark.circle.fill" : "circle")
                        }
                    }
                    .buttonStyle(SetupButton(selected: on))
                    Button {
                        Task {
                            guard let api = model.client else { return }
                            do {
                                try await api.pulseInfrared(portMask: item.bit)
                                pulseStatus = "Pulsed \(item.label)."
                            } catch {
                                pulseStatus = HubError.message(for: error)
                            }
                        }
                    } label: {
                        Label("Pulse", systemImage: "bolt.fill")
                    }
                    .buttonStyle(ActionButton())
                    .disabled(model.client == nil)
                }
            }
        }
    }

    @ViewBuilder private var footer: some View {
        if dirty {
            HStack(spacing: 24) {
                if model.busy {
                    ProgressView()
                    Text("Saving to \(model.hub?.name ?? "the Hub")…").foregroundStyle(Look.quiet)
                } else if !valid {
                    Label("Enter a name", systemImage: "exclamationmark.circle").foregroundStyle(.orange)
                } else {
                    Circle().fill(.orange).frame(width: 12, height: 12)
                    Text("Unsaved changes").foregroundStyle(Look.quiet)
                }
                Spacer()
                Button("Discard") { discard = true }.buttonStyle(ActionButton())
                Button("Save to Hub") { Task { await save() } }.buttonStyle(ActionButton(prominent: true))
                    .disabled(!valid || !editable)
            }
            .font(.system(size: 28, weight: .medium))
            .padding(.leading, 32).padding(.trailing, 20).frame(height: 100)
            .panel(radius: 50)
            .disabled(model.busy)
            .focusSection()
            .transition(.move(edge: .bottom).combined(with: .opacity))
        } else if let message = model.savedMessage {
            Label(message, systemImage: "checkmark.circle.fill").foregroundStyle(Look.live)
                .font(.system(size: 28, weight: .semibold)).frame(height: 60).transition(.opacity)
        }
    }

    @ViewBuilder private var rows: some View {
        setting("Power management", "power", plan.alwaysOn ? "Always on" : "Managed by Hub", chevron: false) {
            plan.alwaysOn.toggle()
        }
        setting("Command delays", "timer", "Edit timing") { page = .timing }
        if let mask = plan.emitterMask {
            setting("IR emitters", "dot.radiowaves.left.and.right",
                    DeviceSettings.emitterSummary(mask: mask, count: model.hub?.irOutputs ?? 3)) {
                pulseStatus = ""
                page = .emitters
            }
        }
        setting("Show on remotes", "av.remote", plan.hiddenOnRemote ? "Off" : "On", chevron: false) {
            plan.hiddenOnRemote.toggle()
        }
        setting("Show in web Devices tab", "safari", plan.hiddenOnWeb ? "Off" : "On", chevron: false) {
            plan.hiddenOnWeb.toggle()
        }
    }

    private func save() async {
        guard dirty && valid && editable else { return }
        var draft = plan
        draft.name = plan.name.trimmingCharacters(in: .whitespacesAndNewlines)
        if await model.save({ try await $0.saveDevice(draft, original: device) }) { finish() }
    }
}

func setting(_ title: String, _ symbol: String, _ detail: String, chevron: Bool = true, action: @escaping () -> Void) -> some View {
    Button(action: action) {
        HStack(spacing: 22) {
            Image(systemName: symbol).frame(width: 46)
            Text(title).lineLimit(1)
            Spacer()
            Text(detail).fontWeight(.regular).opacity(0.7).lineLimit(1)
            if chevron { Image(systemName: "chevron.right").font(.system(size: 22, weight: .bold)).opacity(0.5) }
        }
    }.buttonStyle(SetupButton()).accessibilityLabel(title).accessibilityValue(detail)
}
