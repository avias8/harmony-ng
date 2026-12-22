import AppleHubKit
import DeviceLibrary
import SwiftUI

struct Editor: View {
  @Environment(Session.self) var s
  let draft: Draft
  @State var plan = ActivitySettings(order: 1)
  @State var equipment: DeviceSettings?
  @State var discard = false
  @State var tab = 0
  @State var timingError: String?
  @State var pulseFeedback: String?
  var dirty: Bool {
    switch draft {
    case .activity(let a): return (a?.settings ?? blank) != plan
    case .device(let d): return d.settings != equipment
    }
  }
  private var blank: ActivitySettings { ActivitySettings(order: min(99, s.activities.count + 1)) }
  var valid: Bool {
    let name = equipment?.name ?? plan.name
    return !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
      && (equipment != nil || !plan.deviceIDs.isEmpty)
  }
  var inputProblem: String? {
    switch draft {
    case .activity(let a): a?.settings?.inputTargets == plan.inputTargets ? nil : plan.targetProblem()
    case .device(let d): equipment?.inputProblem(editing: d, s.hub?.inputShape)
    }
  }
  var body: some View {
    VStack(spacing: 0) {
      VStack(alignment: .leading, spacing: 12) {
        HStack(spacing: 12) {
          switch draft {
          case .activity:
            let look = ActivityLook(plan.name)
            Tile(symbol: look.symbol, tint: look.tint, size: 36)
          case .device(let d): Tile(symbol: deviceIcon(d), tint: .gray, size: 36)
          }
          VStack(alignment: .leading, spacing: 1) {
            Text(heading).interfaceFont(.title3, .semibold).lineLimit(1).accessibilityAddTraits(.isHeader)
            Text(equipment != nil ? "Device settings" : draft.id == "a" ? "Choose its devices, then the steps to start and stop them" : "Activity settings")
              .interfaceFont(.callout).foregroundStyle(.secondary)
          }
        }
        sections
      }.frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 20).padding(.top, 20)
      if let d = Binding($equipment) {
        if tab == 1, case .device(let original) = draft {
          InputsEditor(device: original, settings: d)
        } else {
          deviceForm(d)
        }
      } else {
        if tab == 0 {
          Form {
            Section {
              TextField("Name", text: $plan.name, prompt: Text("Watch TV"))
              LabeledContent("Position in the list") {
                Stepper(value: $plan.order, in: 1...99) { Text("\(plan.order)").monospacedDigit() }
              }
            }
            Section("Devices") {
              ForEach(s.devices) { d in
                let required = plan.deviceIDs.contains(d.id) && plan.requiresDevice(d.id)
                HStack {
                  Toggle(
                    d.name,
                    isOn: Binding(
                      get: { plan.deviceIDs.contains(d.id) },
                      set: { on in
                        if on {
                          plan.deviceIDs.append(d.id)
                        } else {
                          plan.deviceIDs.removeAll { $0 == d.id }
                          plan.inputTargets[d.id] = nil
                        }
                      })
                  ).disabled(required)
                  if required {
                    Text("Used in steps").interfaceFont(.callout).foregroundStyle(.secondary)
                  }
                }
              }
            }
            ActivityInputs(plan: $plan)
          }.formStyle(.grouped)
        } else {
          Steps(
            steps: tab == 1 ? $plan.start : $plan.stop, failure: $timingError,
            devices: s.devices.filter { plan.deviceIDs.contains($0.id) }
          ).id(tab).onDisappear { timingError = nil }
        }
      }
      if s.message != nil || !s.online { Banner().padding(.horizontal, 20).padding(.bottom, 12) }
      Divider()
      HStack {
        Text(
          !valid
            ? "Enter a name\(equipment == nil ? " and include a device" : "")."
            : inputProblem ?? (dirty ? "Unsaved changes" : "No changes")
        ).foregroundStyle(.secondary)
        Spacer()
        Button(dirty ? "Discard" : "Cancel") { if dirty { discard = true } else { s.closeDraft() } }
          .keyboardShortcut(.cancelAction)
        Button("Save to Hub") { Task { await save() } }.buttonStyle(.borderedProminent)
          .keyboardShortcut("s").disabled(
            !dirty || !valid || inputProblem != nil || !s.online || !s.admin || timingError != nil)
      }.disabled(s.busy).padding(.horizontal, 20).padding(.vertical, 14)
    }.disabled(s.busy).interfaceSheet(width: 674, height: 570)
      .onAppear {
        s.message = nil
        #if DEBUG
          tab = Shots.editorTab
        #endif
        switch draft {
        case .device(let d): equipment = d.settings
        case .activity(let a):
          plan = a?.settings ?? blank
        }
      }
      .alert("Discard unsaved changes?", isPresented: $discard) {
        Button("Keep Editing", role: .cancel) {}
        Button("Discard", role: .destructive) {
          s.closeDraft()
        }
      }
  }
  private var heading: String {
    let name = (equipment?.name ?? plan.name).trimmingCharacters(in: .whitespacesAndNewlines)
    return name.isEmpty ? (draft.id == "a" ? "New Activity" : "Untitled") : name
  }
  private var sections: some View {
    Picker("Section", selection: $tab) {
      Text("Details").tag(0)
      if equipment != nil {
        Text("Inputs").tag(1)
      } else {
        Text("Start (\(plan.start.count))").tag(1)
        Text("Stop (\(plan.stop.count))").tag(2)
      }
    }.pickerStyle(.segmented).labelsHidden()
  }
  func save() async {
    // A number still being typed counts only once its field ends editing.
    NSApp.keyWindow?.makeFirstResponder(nil)
    guard dirty, valid, inputProblem == nil, timingError == nil else { return }
    switch draft {
    case .activity(let a):
      let snapshot = plan
      await s.save { try await $0.saveActivity(snapshot, original: a) }
    case .device(let d):
      if let edited = equipment?.trimmingInputs(s.hub?.inputShape) {
        await s.save { try await $0.saveDevice(edited, original: d) }
      }
    }
  }
  func deviceForm(_ d: Binding<DeviceSettings>) -> some View {
    Form {
      Section {
        TextField("Name", text: d.name)
        Toggle("Always on", isOn: d.alwaysOn)
        Toggle("Hide on remotes", isOn: d.hiddenOnRemote)
        Toggle("Hide in web Devices tab", isOn: d.hiddenOnWeb)
      }
      if d.wrappedValue.emitterMask != nil {
        let outputs = s.hub?.irOutputs ?? 3
        let allMask = (1 << outputs) - 1
        let items = DeviceSettings.emitterLabels(count: outputs)
        let mask = d.wrappedValue.emitterMask ?? 0
        Section("Infrared outputs") {
          HStack {
            Text(DeviceSettings.emitterSummary(mask: mask, count: outputs))
              .foregroundStyle(.secondary)
            Spacer()
            Button("All") { d.wrappedValue.emitterMask = allMask }
              .disabled((mask & allMask) == allMask)
            Button("None") { d.wrappedValue.emitterMask = 0 }
              .disabled(mask == 0)
          }
          ForEach(items, id: \.bit) { item in
            HStack {
              Toggle(
                item.label,
                isOn: Binding(
                  get: { mask & item.bit != 0 },
                  set: { on in d.wrappedValue.emitterMask = on ? mask | item.bit : mask & ~item.bit })
              ).toggleStyle(.checkbox)
              Spacer()
              Button("Test") {
                let api = s.api
                let label = item.label
                let bit = item.bit
                pulseFeedback = nil
                Task {
                  guard let api else { return }
                  do {
                    try await api.pulseInfrared(portMask: bit)
                    pulseFeedback = "Sent a test pulse from \(label)."
                  } catch {
                    pulseFeedback = HubError.message(for: error)
                  }
                }
              }
              .disabled(s.api == nil)
            }
          }
          if let pulseFeedback {
            Text(pulseFeedback).interfaceFont(.callout).foregroundStyle(.secondary)
          }
        }
      }
      Section("Timing, in milliseconds") {
        field("Power on", d.warmup)
        field("Between devices", d.betweenDevices)
        field("Between keys", d.betweenKeys)
        field("Repeated key", d.repeatDelay)
      }
    }.formStyle(.grouped)
  }
  func field(_ title: String, _ value: Binding<Int>) -> some View {
    TextField(title, value: value, format: .number.grouping(.never)).monospacedDigit()
  }
}

struct Steps: View {
  @Environment(\.interfaceScale) private var scale
  @Binding var steps: [SequenceStep]
  @Binding var failure: String?
  let devices: [Device]
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      HStack {
        Menu("Add Command", systemImage: "plus") {
          ForEach(devices) { d in
            Menu(d.name) {
              ForEach(Array(d.catalog.enumerated()), id: \.offset) { _, entry in
                Button(entry.displayName) {
                  do { steps.append(try SequenceStep(deviceID: d.id, command: entry)) } catch {
                    failure = error.localizedDescription
                  }
                }.help([entry.name, entry.detail].filter { !$0.isEmpty }.joined(separator: " · "))
              }
            }
          }
        }.menuStyle(.button).fixedSize().disabled(devices.isEmpty)
        Button("Add Wait", systemImage: "timer") {
          do { steps.append(try SequenceStep(delay: 500)) } catch {
            failure = error.localizedDescription
          }
        }
        Spacer()
        Text("Editing doesn’t run the steps.").interfaceFont(.callout).foregroundStyle(.secondary)
      }
      if let failure {
        Label(failure, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.orange)
      }
      if steps.isEmpty {
        ContentUnavailableView(
          "No Steps", systemImage: "list.number",
          description: Text(
            devices.isEmpty ? "Include devices in Details first." : "Add a command or a wait."))
      } else {
        ScrollView {
          RowGroup(Array(steps.enumerated())) { i, item in row(i, item) }
        }
      }
    }.padding(20).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
  }
  private func row(_ i: Int, _ item: SequenceStep) -> some View {
    HStack(spacing: 12) {
      Text("\(i + 1)").interfaceFont(.callout, .medium).monospacedDigit().foregroundStyle(.secondary)
        .frame(width: 26 * scale.text)
      VStack(alignment: .leading, spacing: 1) {
        Text(item.title).lineLimit(1)
        if item.type != "Delay" {
          Text(devices.first { $0.id == item.deviceID }?.name ?? item.deviceID)
            .interfaceFont(.callout).foregroundStyle(.secondary).lineLimit(1)
        }
      }
      Spacer(minLength: 8)
      if item.type == "Delay" || item.type == "Command" || item.type == "BTCommand" {
        if item.canHold { timing(i, item, true) }
        timing(i, item, false)
      }
      HStack(spacing: 4) {
        Button("Move step \(i + 1) up", systemImage: "arrow.up") { steps.swapAt(i, i - 1) }.disabled(i == 0)
        Button("Move step \(i + 1) down", systemImage: "arrow.down") { steps.swapAt(i, i + 1) }
          .disabled(i == steps.count - 1)
        Button("Remove step \(i + 1)", systemImage: "minus.circle") {
          steps.remove(at: i)
          failure = nil
        }
      }.labelStyle(.iconOnly).buttonStyle(.borderless)
    }.padding(.horizontal, 12).padding(.vertical, 8)
  }
  func timing(_ i: Int, _ item: SequenceStep, _ hold: Bool) -> some View {
    let label = hold ? "Hold" : item.type == "Delay" ? "Wait" : "Then wait"
    return HStack(spacing: 5) {
      Text(label).interfaceFont(.callout).foregroundStyle(.secondary)
      TextField(
        "",
        value: Binding<Int?>(
          get: {
            let v = hold ? item.hold : item.delay ?? 0
            return v == 0 ? nil : v
          },
          set: { entered in
            let v = entered ?? 0
            guard steps.indices.contains(i) else { return }
            let old = steps[i]
            do {
              steps[i] = try old.timed(delay: hold ? old.delay ?? 0 : v, hold: hold ? v : old.hold)
              failure = nil
            } catch { failure = error.localizedDescription }
          }), format: .number.grouping(.never), prompt: Text("0")
      ).textFieldStyle(.roundedBorder).multilineTextAlignment(.trailing).monospacedDigit()
        .frame(width: 58 * scale.text).accessibilityLabel("\(label), milliseconds")
      Text("ms").interfaceFont(.callout).foregroundStyle(.secondary).accessibilityHidden(true)
    }
  }
}
