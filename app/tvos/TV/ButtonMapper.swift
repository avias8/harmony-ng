import SwiftUI
import AppleHubKit

/// Gold-standard visual button mapper for tvOS (designed for Siri Remote focus navigation).
/// Renders the remote photo with interactive focusable hotspot dots derived from the
/// input plugin's `remote_definition.mapper.layout`, a live inspector card, and one-click
/// `Apply defaults` powered by `remote_definition.default_bindings`.
struct ButtonMapper: View {
    @Environment(Session.self) private var model
    @Environment(\.dismiss) private var dismiss

    let pluginID: String
    let remoteTitle: String
    let imageName: String
    /// `0` for Bluetooth / PS3 BD remote (`remote-mapping`), `1...6` for RF slots.
    let slot: Int

    @State private var input: RemoteInput?
    @State private var rawMap: [String: Any] = [:]
    @State private var originalData = Data()
    @State private var scopeID = "-1"
    @State private var selectedButton: String?
    @FocusState private var focusedButton: String?

    @State private var showCommandPicker = false
    @State private var showDefaultsPicker = false
    @State private var loading = true
    @State private var saving = false
    @State private var statusMessage = ""
    @State private var errorMessage: String?

    private var activitiesRoot: [String: Any] {
        (rawMap["activities"] as? [String: Any]) ?? rawMap
    }

    private var currentBindings: [String: Any] {
        (activitiesRoot[scopeID] as? [String: Any]) ?? [:]
    }

    private var isDirty: Bool {
        guard let current = try? JSONSerialization.data(withJSONObject: rawMap, options: [.sortedKeys]) else {
            return false
        }
        return current != originalData
    }

    private var changedCount: Int {
        guard isDirty,
              let orig = try? JSONSerialization.jsonObject(with: originalData) as? [String: Any]
        else { return 0 }
        let origActs = (orig["activities"] as? [String: Any]) ?? orig
        var diffs = 0
        let allScopes = Set(activitiesRoot.keys).union(origActs.keys)
        for s in allScopes {
            let a = (activitiesRoot[s] as? [String: Any]) ?? [:]
            let b = (origActs[s] as? [String: Any]) ?? [:]
            for k in Set(a.keys).union(b.keys) {
                let da = (try? JSONSerialization.data(withJSONObject: a[k] ?? NSNull(), options: [.sortedKeys])) ?? Data()
                let db = (try? JSONSerialization.data(withJSONObject: b[k] ?? NSNull(), options: [.sortedKeys])) ?? Data()
                if da != db { diffs += 1 }
            }
        }
        return diffs
    }

    private func mapKey(for button: String) -> String {
        slot == 0 ? "ps3:\(button)" : button
    }

    private func bindingEntry(for button: String) -> [String: Any]? {
        currentBindings[mapKey(for: button)] as? [String: Any]
    }

    private func inheritedEntry(for button: String) -> [String: Any]? {
        guard scopeID != "-1" else { return nil }
        return (activitiesRoot["-1"] as? [String: Any])?[mapKey(for: button)] as? [String: Any]
    }

    private func describeBinding(_ entry: [String: Any]?) -> String? {
        guard let entry else { return nil }
        let action = (entry["action"] as? String) ?? (entry["type"] as? String) ?? "device_cmd"
        switch action {
        case "activity_stop":
            return "Stop activity"
        case "activity_start":
            if let id = entry["activityId"] as? String,
               let act = model.activities.first(where: { $0.id == id }) {
                return "Start \(act.name)"
            }
            return "Start activity"
        default:
            guard let cmd = entry["command"] as? String, !cmd.isEmpty else { return nil }
            if let devID = entry["deviceId"] as? String,
               let dev = model.devices.first(where: { $0.id == devID }) {
                return "\(dev.name) · \(cmd)"
            }
            return cmd
        }
    }

    private func setBinding(_ value: [String: Any]?, for button: String) {
        let key = mapKey(for: button)
        var acts = activitiesRoot
        var page = (acts[scopeID] as? [String: Any]) ?? [:]
        if let value {
            page[key] = value
        } else {
            page.removeValue(forKey: key)
        }
        acts[scopeID] = page
        if rawMap["activities"] is [String: Any] {
            rawMap["activities"] = acts
        } else {
            rawMap = acts
        }
        statusMessage = ""
    }

    private func applyDefaults(using device: Device) {
        guard let input else { return }
        var applied = 0
        for btn in input.buttons where bindingEntry(for: btn) == nil {
            guard let cmd = input.defaultCommand(for: btn, on: device) else { continue }
            setBinding([
                "action": "device_cmd",
                "type": "command",
                "deviceId": device.id,
                "command": cmd.name
            ], for: btn)
            applied += 1
        }
        statusMessage = applied > 0
            ? "Mapped \(applied) default button\(applied == 1 ? "" : "s") to \(device.name)."
            : "All matching buttons for \(device.name) are already mapped."
    }

    var body: some View {
        ZStack {
            RadialGradient(
                colors: [
                    Color(red: 0.06, green: 0.16, blue: 0.26),
                    Color(red: 0.03, green: 0.04, blue: 0.08)
                ],
                center: .topLeading,
                startRadius: 0,
                endRadius: 1700
            )
            .ignoresSafeArea()

            VStack(spacing: 28) {
                headerBar
                if loading {
                    Spacer()
                    ProgressView("Loading remote layout…")
                    Spacer()
                } else if let errorMessage {
                    Spacer()
                    VStack(spacing: 18) {
                        Image(systemName: "exclamationmark.triangle")
                            .font(.system(size: 46))
                            .foregroundStyle(.orange)
                        Text(errorMessage).multilineTextAlignment(.center)
                        Button("Close") { dismiss() }
                    }
                    Spacer()
                } else {
                    HStack(alignment: .center, spacing: 64) {
                        remoteCanvas
                        inspectorPanel
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .padding(.horizontal, 72)
            .padding(.vertical, 44)
        }
        .task { await load() }
        .sheet(isPresented: $showCommandPicker) {
            CommandPickerSheet(
                buttonLabel: selectedLabel,
                devices: model.devices
            ) { device, cmdName in
                if let btn = selectedButton {
                    setBinding([
                        "action": "device_cmd",
                        "type": "command",
                        "deviceId": device.id,
                        "command": cmdName
                    ], for: btn)
                }
            }
        }
        .sheet(isPresented: $showDefaultsPicker) {
            DefaultsDeviceSheet(
                devices: model.devices,
                input: input
            ) { device in
                applyDefaults(using: device)
            }
        }
    }

    private var selectedLabel: String {
        guard let btn = selectedButton else { return "Select a button" }
        return input?.displayName(for: btn) ?? btn.capitalized
    }

    private var headerBar: some View {
        HStack(spacing: 24) {
            VStack(alignment: .leading, spacing: 6) {
                Text(remoteTitle)
                    .font(.system(size: 40, weight: .bold, design: .rounded))
                Text("Visual button mapper · Focus any glowing dot on the remote to inspect or remap")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            if isDirty {
                Text("\(changedCount) unsaved change\(changedCount == 1 ? "" : "s")")
                    .font(.callout.weight(.semibold))
                    .foregroundStyle(.yellow)
                    .padding(.horizontal, 18)
                    .padding(.vertical, 10)
                    .background(.yellow.opacity(0.14), in: Capsule())
                Button("Discard") {
                    if let restored = try? JSONSerialization.jsonObject(with: originalData) as? [String: Any] {
                        rawMap = restored
                        statusMessage = "Changes discarded."
                    }
                }
                Button(saving ? "Saving…" : "Save map") {
                    Task { await save() }
                }
                .disabled(saving)
                .buttonStyle(.borderedProminent)
            }
            Button("Done") { dismiss() }
        }
    }

    private var remoteCanvas: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 36, style: .continuous)
                .fill(.white.opacity(0.05))
                .overlay(
                    RoundedRectangle(cornerRadius: 36, style: .continuous)
                        .strokeBorder(.white.opacity(0.12), lineWidth: 1.5)
                )
            GeometryReader { geo in
                ZStack {
                    Image(imageName)
                        .resizable()
                        .scaledToFit()
                        .frame(width: geo.size.width, height: geo.size.height)
                    if let input, let layout = input.layout {
                        let scale = min(geo.size.width / CGFloat(layout.width), geo.size.height / CGFloat(layout.height))
                        let imgW = CGFloat(layout.width) * scale
                        let imgH = CGFloat(layout.height) * scale
                        let offX = (geo.size.width - imgW) / 2
                        let offY = (geo.size.height - imgH) / 2
                        ForEach(input.buttons, id: \.self) { btn in
                            if let xy = layout.spots[btn], xy.count == 2 {
                                hotspot(
                                    for: btn,
                                    at: CGPoint(
                                        x: offX + CGFloat(xy[0]) * scale,
                                        y: offY + CGFloat(xy[1]) * scale
                                    )
                                )
                            }
                        }
                    }
                }
            }
            .padding(28)
        }
        .frame(width: 440, height: 780)
    }

    private func hotspot(for btn: String, at point: CGPoint) -> some View {
        let isSelected = selectedButton == btn
        let isFocused = focusedButton == btn
        let isMapped = bindingEntry(for: btn) != nil
        let hasDefault = (input?.defaultBindings[btn] != nil)
        let color: Color = isMapped ? sky : (hasDefault ? .mint : .white.opacity(0.55))

        return Button {
            selectedButton = btn
            showCommandPicker = true
        } label: {
            ZStack {
                if isFocused || isSelected {
                    Circle()
                        .fill(color.opacity(0.28))
                        .frame(width: 38, height: 38)
                }
                Circle()
                    .fill(isMapped ? color : .black.opacity(0.55))
                    .frame(width: isFocused ? 22 : 16, height: isFocused ? 22 : 16)
                    .overlay(
                        Circle()
                            .strokeBorder(color, lineWidth: isFocused ? 3 : 2)
                    )
            }
        }
        .buttonStyle(.plain)
        .focused($focusedButton, equals: btn)
        .onChange(of: focusedButton) { _, newValue in
            if newValue == btn { selectedButton = btn }
        }
        .position(point)
        .animation(.easeOut(duration: 0.14), value: isFocused)
        .accessibilityLabel(input?.displayName(for: btn) ?? btn)
    }

    private var inspectorPanel: some View {
        VStack(alignment: .leading, spacing: 26) {
            // Activity scope selector
            VStack(alignment: .leading, spacing: 10) {
                Text("ACTIVITY SCOPE")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)
                    .tracking(1.4)
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 14) {
                        scopeChip(id: "-1", title: "All activities (Default)")
                        ForEach(model.activities) { act in
                            scopeChip(id: act.id, title: act.name)
                        }
                    }
                }
            }

            // Legend
            HStack(spacing: 24) {
                legendDot(color: sky, label: "Mapped")
                legendDot(color: .mint, label: "Default available")
                legendDot(color: .white.opacity(0.55), label: "Unmapped")
            }
            .font(.caption)
            .foregroundStyle(.secondary)

            // Selected button inspector card
            VStack(alignment: .leading, spacing: 18) {
                if let btn = selectedButton {
                    let explicit = describeBinding(bindingEntry(for: btn))
                    let inherited = describeBinding(inheritedEntry(for: btn))
                    HStack(alignment: .firstTextBaseline) {
                        Text(selectedLabel)
                            .font(.system(size: 36, weight: .bold, design: .rounded))
                        Spacer()
                        Text(btn)
                            .font(.caption.monospaced())
                            .foregroundStyle(.secondary)
                    }
                    if let explicit {
                        Label(explicit, systemImage: "checkmark.circle.fill")
                            .font(.title3.weight(.medium))
                            .foregroundStyle(sky)
                    } else if let inherited {
                        Label("Inherited · \(inherited)", systemImage: "arrow.turn.down.right")
                            .font(.title3)
                            .foregroundStyle(.secondary)
                    } else if let candidates = input?.defaultBindings[btn] {
                        Label("Unmapped · Suggests \(candidates.joined(separator: " / "))", systemImage: "sparkles")
                            .font(.callout)
                            .foregroundStyle(.mint)
                    } else {
                        Label("Unmapped", systemImage: "circle.dashed")
                            .font(.title3)
                            .foregroundStyle(.secondary)
                    }

                    HStack(spacing: 18) {
                        Button("Choose command…") { showCommandPicker = true }
                            .buttonStyle(.borderedProminent)
                        if explicit != nil {
                            Button("Clear") { setBinding(nil, for: btn) }
                        }
                    }
                    .padding(.top, 6)
                } else {
                    Text("Move focus onto any button dot on the remote to view or change its command.")
                        .foregroundStyle(.secondary)
                }
            }
            .padding(32)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 28, style: .continuous)
                    .fill(.white.opacity(0.06))
                    .overlay(
                        RoundedRectangle(cornerRadius: 28, style: .continuous)
                            .strokeBorder(.white.opacity(0.12), lineWidth: 1)
                    )
            )

            // One-click apply defaults
            if let input, !input.defaultBindings.isEmpty {
                HStack(spacing: 20) {
                    Button {
                        showDefaultsPicker = true
                    } label: {
                        Label("Apply default mappings…", systemImage: "wand.and.stars")
                    }
                    Text("Fills unassigned D-pad, Enter, Back, playback & menu keys without overwriting your edits.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }

            if !statusMessage.isEmpty {
                Text(statusMessage)
                    .font(.callout.weight(.medium))
                    .foregroundStyle(sky)
            }
            Spacer()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func scopeChip(id: String, title: String) -> some View {
        let active = scopeID == id
        return Button {
            scopeID = id
        } label: {
            Text(title)
                .font(.callout.weight(active ? .bold : .regular))
                .foregroundStyle(active ? .black : .white)
                .padding(.horizontal, 20)
                .padding(.vertical, 10)
                .background(active ? sky : .white.opacity(0.09), in: Capsule())
        }
        .buttonStyle(.plain)
    }

    private func legendDot(color: Color, label: String) -> some View {
        HStack(spacing: 8) {
            Circle().fill(color).frame(width: 10, height: 10)
            Text(label)
        }
    }

    private func load() async {
        loading = true
        errorMessage = nil
        defer { loading = false }
        guard let api = model.client else {
            errorMessage = "Not connected to a Hub."
            return
        }
        do {
            async let profileTask = api.remoteInput(pluginID)
            let readRoute = slot == 0 ? "remote-mapping" : "rf-mapping?slot=\(slot)"
            async let mapDataTask = api.mapperRequest(readRoute, slot: slot, payload: nil)
            let (profile, mapData) = try await (profileTask, mapDataTask)
            input = profile
            if let obj = try JSONSerialization.jsonObject(with: mapData) as? [String: Any] {
                rawMap = obj
                originalData = try JSONSerialization.data(withJSONObject: obj, options: [.sortedKeys])
            }
            selectedButton = profile?.buttons.first(where: { $0 == "select" }) ?? profile?.buttons.first
            focusedButton = selectedButton
        } catch {
            errorMessage = HubError.message(for: error)
        }
    }

    private func save() async {
        guard let api = model.client else { return }
        saving = true
        defer { saving = false }
        do {
            let writeRoute = slot == 0 ? "remote-mapping-save" : "rf-mapping-save?slot=\(slot)"
            let payload = try JSONSerialization.data(withJSONObject: rawMap, options: [.sortedKeys])
            _ = try await api.mapperRequest(writeRoute, slot: slot, payload: payload)
            originalData = payload
            statusMessage = "Button map saved to Hub."
        } catch {
            statusMessage = HubError.message(for: error)
        }
    }
}

private struct CommandPickerSheet: View {
    @Environment(\.dismiss) private var dismiss
    let buttonLabel: String
    let devices: [Device]
    let onPick: (Device, String) -> Void

    var body: some View {
        NavigationStack {
            List {
                ForEach(devices) { device in
                    Section(device.name) {
                        ForEach(device.catalog, id: \.name) { entry in
                            Button(entry.label ?? entry.name) {
                                onPick(device, entry.name)
                                dismiss()
                            }
                        }
                    }
                }
            }
            .navigationTitle("Map \(buttonLabel)")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
        }
    }
}

private struct DefaultsDeviceSheet: View {
    @Environment(\.dismiss) private var dismiss
    let devices: [Device]
    let input: RemoteInput?
    let onPick: (Device) -> Void

    var body: some View {
        NavigationStack {
            List {
                ForEach(devices) { device in
                    let matchCount = input?.buttons.filter { input?.defaultCommand(for: $0, on: device) != nil }.count ?? 0
                    Button {
                        onPick(device)
                        dismiss()
                    } label: {
                        HStack {
                            Text(device.name)
                            Spacer()
                            Text("\(matchCount) matching key\(matchCount == 1 ? "" : "s")")
                                .font(.callout)
                                .foregroundStyle(.secondary)
                        }
                    }
                }
            }
            .navigationTitle("Apply defaults from device")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
        }
    }
}
