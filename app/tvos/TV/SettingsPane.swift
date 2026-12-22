import SwiftUI
import AppleHubKit

struct SettingsPane: View {
    let model: Session
    let selection: Selection
    let activity: Activity?
    let device: Device?
    @Binding var dirty: Bool
    @FocusState.Binding var first: Bool
    let finish: () -> Void
    @State private var plan: ActivitySettings
    @State private var equipment: DeviceSettings?
    @State private var discard = false
    @State private var page: Page?
    @State private var pulseStatus = ""

    enum Page: String, Identifiable {
        case devices = "Included devices", start = "Start sequence", stop = "Stop sequence"
        case timing = "Command delays", emitters = "IR emitters", order = "Display order"
        var id: String { rawValue }
    }

    init(model: Session, selection: Selection, dirty: Binding<Bool>, first: FocusState<Bool>.Binding,
         finish: @escaping () -> Void) {
        self.model = model
        self.selection = selection
        self.finish = finish
        _first = first
        _dirty = dirty
        let activity = model.activities.first { Selection.activity($0.id) == selection }
        let device = model.devices.first { Selection.device($0.id) == selection }
        self.activity = activity
        self.device = device
        let order = min(99, (model.activities.compactMap { $0.settings?.order }.max() ?? 0) + 1)
        _plan = State(initialValue: activity?.settings ?? ActivitySettings(order: order))
        _equipment = State(initialValue: device?.settings)
    }

    private var editable: Bool {
        model.hub?.isAdmin == true && !model.busy && (selection == .create || activity?.settings != nil || device != nil)
    }
    private var name: String { equipment?.name ?? plan.name }
    private var valid: Bool {
        !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && (selection != .create || !plan.deviceIDs.isEmpty)
    }
    private var subtitle: String {
        if let device {
            let count = model.activities.filter { $0.deviceIDs.contains(device.id) }.count
            return [device.type, "\(device.commands.count) commands", count == 1 ? "1 activity" : "\(count) activities"]
                .filter { !$0.isEmpty }.joined(separator: "  ·  ")
        }
        let names = plan.deviceIDs.map { id in model.devices.first { $0.id == id }?.name ?? "Device \(id)" }
        return names.isEmpty ? "Choose the devices this activity uses" : names.joined(separator: "  ·  ")
    }
    private var hero: some View {
        let title = name.isEmpty ? (activity?.name ?? (device == nil ? "New activity" : "Device")) : name
        let place = activity.flatMap { Place.all(for: model.activities.filter { $0.id != "-1" })[$0.id] } ?? .living
        return HStack(spacing: 30) {
            if let device {
                Image(systemName: deviceIcon(device.type + " " + title)).font(.system(size: 56, weight: .medium)).frame(width: 96)
            }
            VStack(alignment: .leading, spacing: 8) {
                Text(title).font(.system(size: 48, weight: .bold)).lineLimit(1).minimumScaleFactor(0.6)
                Text(subtitle).font(.system(size: 27)).foregroundStyle(Look.quiet).lineLimit(2)
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 36).frame(height: 172)
        .background {
            if device == nil {
                Image(decorative: place.rawValue + "-card").resizable().scaledToFill()
                    .overlay(LinearGradient(colors: [Look.scrim(0.88), Look.scrim(0.5), Look.scrim(0)], startPoint: .leading, endPoint: .trailing))
            } else { Look.glass(0.10) }
        }
        .clipShape(RoundedRectangle(cornerRadius: Look.card, style: .continuous))
        .glassEdge(Look.card)
    }

    var body: some View {
        VStack(spacing: 16) {
            hero
            if activity != nil && activity?.settings == nil {
                Notice(symbol: "exclamationmark.arrow.circlepath", title: "Not fully loaded",
                       detail: "The Hub didn’t return this whole activity. Refresh under Settings before editing it.")
            } else {
                ScrollView {
                    VStack(spacing: 12) {
                        HStack(spacing: 22) {
                            Image(systemName: "pencil").frame(width: 46)
                            Text("Name").padding(.trailing, 10)
                            TextField(device == nil ? "Activity name" : "Device name", text: Binding(get: { name }, set: {
                                if device != nil { equipment?.name = $0 } else { plan.name = $0 }
                            })).autocorrectionDisabled().paper().focused($first)
                        }.font(.system(size: 31, weight: .medium)).padding(.leading, 26).padding(.trailing, 10).frame(height: 84)
                            .background(Look.surface, in: RoundedRectangle(cornerRadius: Look.row, style: .continuous))
                        if let settings = Binding($equipment) {
                            deviceRows(settings)
                        } else {
                            setting("Display order", "number", String(plan.order)) { page = .order }
                            setting("Included devices", "square.stack.3d.up", String(plan.deviceIDs.count)) { page = .devices }
                            setting("Start sequence", "arrow.right.to.line", steps(plan.start)) { page = .start }
                            setting("Stop sequence", "arrow.left.to.line", steps(plan.stop)) { page = .stop }
                        }
                    }.padding(18).disabled(!editable)
                }.scrollIndicators(.hidden)
                    .mask(LinearGradient(stops: [.init(color: .white, location: 0.93), .init(color: dirty ? .clear : .white, location: 1)],
                                         startPoint: .top, endPoint: .bottom).padding(.horizontal, -20))
                    .padding(.horizontal, -18)
            }
            footer
        }
        .animation(Look.settle, value: dirty)
        .onChange(of: plan) { dirty = selection == .create || plan != activity?.settings }
        .onChange(of: equipment) { dirty = equipment != device?.settings }
        .onExitCommand {
            guard !model.busy else { return }
            if dirty { discard = true } else { finish() }
        }
        .alert("Discard unsaved changes?", isPresented: $discard) {
            Button("Keep editing", role: .cancel) {}
            Button("Discard", role: .destructive) { finish() }
        }
        .fullScreenCover(item: $page) { item in
            SetupPage(title: item.rawValue, context: name) {
                switch item {
                case .devices: membership
                case .order:
                    NumberRow(title: "Display order", value: $plan.order, range: 1...99, increment: 1)
                    Text("Lower numbers appear first. This is how the list will look:").foregroundStyle(Look.quiet).padding(.top, 14)
                    preview
                case .start, .stop:
                    SequenceEditor(steps: item == .start ? $plan.start : $plan.stop,
                                   devices: model.devices.filter { plan.deviceIDs.contains($0.id) })
                case .timing:
                    if let settings = Binding($equipment) {
                        NumberRow(title: "Power on", value: settings.warmup, range: 0...120000, increment: 100)
                        NumberRow(title: "Between devices", value: settings.betweenDevices, range: 0...10000, increment: 50)
                        NumberRow(title: "Between commands", value: settings.betweenKeys, range: 0...10000, increment: 50)
                        NumberRow(title: "Repeated command", value: settings.repeatDelay, range: 0...10000, increment: 50)
                    }
                case .emitters:
                    if let settings = Binding($equipment), let currentMask = settings.emitterMask.wrappedValue {
                        let outputs = model.hub?.irOutputs ?? 3
                        let allMask = (1 << outputs) - 1
                        let items = DeviceSettings.emitterLabels(count: outputs)
                        HStack(spacing: 24) {
                            Button("All outputs") { settings.emitterMask.wrappedValue = allMask }
                                .buttonStyle(ActionButton())
                                .disabled((currentMask & allMask) == allMask)
                            Button("None") { settings.emitterMask.wrappedValue = 0 }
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
                                    settings.emitterMask.wrappedValue = on
                                        ? (currentMask & ~item.bit)
                                        : (currentMask | item.bit)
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
                    Label("Enter a name" + (selection == .create ? " and choose devices" : ""), systemImage: "exclamationmark.circle")
                        .foregroundStyle(.orange)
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

    private var preview: some View {
        let title = name.isEmpty ? "New activity" : name
        var all = model.activities.filter { $0.id != "-1" }.map { item in
            item.id == activity?.id ? (title, plan.order, true) : (item.name, item.settings?.order ?? 99, false)
        }
        if activity == nil { all.append((title, plan.order, true)) }
        // Equal numbers keep the order the Hub lists them in.
        let rows = all.enumerated().sorted { ($0.element.1, $0.offset) < ($1.element.1, $1.offset) }.map(\.element)
        return LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 18), count: 2), spacing: 12) {
            ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                HStack(spacing: 20) {
                    Text("\(index + 1)").monospacedDigit().foregroundStyle(Look.quiet).frame(width: 44)
                    Text(row.0).fontWeight(row.2 ? .bold : .regular).lineLimit(1)
                    Spacer()
                }
                .padding(.horizontal, 22).frame(height: 68)
                .background(row.2 ? sky.opacity(0.28) : Look.surface, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
            }
        }.animation(Look.settle, value: plan.order)
    }

    private func steps(_ list: [SequenceStep]) -> String { list.count == 1 ? "1 step" : "\(list.count) steps" }

    private func deviceRows(_ settings: Binding<DeviceSettings>) -> some View {
        Group {
            setting("Power management", "power", settings.alwaysOn.wrappedValue ? "Always on" : "Managed by Hub", chevron: false) {
                settings.alwaysOn.wrappedValue.toggle()
            }
            setting("Command delays", "timer", "Edit timing") { page = .timing }
            if let mask = settings.emitterMask.wrappedValue {
                setting(
                    "IR emitters",
                    "dot.radiowaves.left.and.right",
                    DeviceSettings.emitterSummary(mask: mask, count: model.hub?.irOutputs ?? 3)
                ) {
                    pulseStatus = ""
                    page = .emitters
                }
            }
            setting("Show on remotes", "av.remote", settings.hiddenOnRemote.wrappedValue ? "Off" : "On", chevron: false) {
                settings.hiddenOnRemote.wrappedValue.toggle()
            }
            setting("Show in web Devices tab", "safari", settings.hiddenOnWeb.wrappedValue ? "Off" : "On", chevron: false) {
                settings.hiddenOnWeb.wrappedValue.toggle()
            }
        }
    }

    @ViewBuilder private var membership: some View {
        ForEach(model.devices) { device in
            let included = plan.deviceIDs.contains(device.id)
            let required = included && plan.requiresDevice(device.id)
            Button {
                if included { plan.deviceIDs.removeAll { $0 == device.id } }
                else { plan.deviceIDs.append(device.id) }
            } label: {
                HStack {
                    Label(device.name, systemImage: deviceIcon(device.type))
                    Spacer()
                    if required { Text("Used in a sequence").font(.system(size: 27, weight: .regular)) }
                    Image(systemName: required ? "lock.fill" : included ? "checkmark.circle.fill" : "circle")
                }
            }.buttonStyle(SetupButton(selected: included, locked: required)).disabled(required)
        }
        if plan.deviceIDs.contains(where: plan.requiresDevice) {
            Text("Remove a device’s start and stop steps before excluding it.").foregroundStyle(Look.quiet)
        }
    }

    private func save() async {
        guard dirty && valid && editable else { return }
        let title = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let success = await model.save { api in
            if let device, var draft = equipment {
                draft.name = title
                try await api.saveDevice(draft, original: device)
            } else {
                var draft = plan
                draft.name = title
                try await api.saveActivity(draft, original: activity)
            }
        }
        if success { finish() }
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
