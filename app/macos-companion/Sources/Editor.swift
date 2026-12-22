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
  /// The limit message that already held back one Save.
  @State private var noted: String?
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
        .padding(.bottom, 12)
      Divider()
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
                HStack(spacing: 8) {
                  Text("\(plan.order)").monospacedDigit().foregroundStyle(.primary).accessibilityHidden(true)
                  Stepper("Position in the list", value: $plan.order, in: 1...99).labelsHidden()
                    .accessibilityValue("\(plan.order)")
                }
              }
            }
            Section("Devices") {
              ForEach(s.devices) { d in
                let required = plan.deviceIDs.contains(d.id) && plan.requiresDevice(d.id)
                  Toggle(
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
                  ) {
                    Text(d.name)
                    if required { Text("Used in its steps") }
                  }.disabled(required)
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
      if s.message != nil || !s.online { Banner(edited: dirty).padding(.horizontal, 20).padding(.vertical, 10) }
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
        let ready = dirty && valid && inputProblem == nil && s.online && s.admin
        // Gray until there is something to save. A faded blue still looks ready in the dark.
        Button { Task { await save() } } label: {
          Text("Save to Hub").foregroundStyle(ready ? Color.white : .primary)
        }.buttonStyle(.borderedProminent)
          .tint(ready ? nil : .gray.opacity(0.3)).keyboardShortcut("s").disabled(!ready)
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
    if let timingError, timingError != noted {
      noted = timingError
      return
    }
    guard dirty, valid, inputProblem == nil else { return }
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
        Toggle("Hide on the Hub’s web page", isOn: d.hiddenOnWeb)
      }
      if d.wrappedValue.emitterMask != nil {
        let outputs = s.hub?.irOutputs ?? 3
        let allMask = (1 << outputs) - 1
        let items = DeviceSettings.emitterLabels(count: outputs)
        let mask = d.wrappedValue.emitterMask ?? 0
        Section("Send infrared from") {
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
  /// The step whose times are open.
  @State private var open: Int?
  /// The height of the tallest row, so the card ends with its last step.
  @State private var tallest: CGFloat = 0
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
        Trouble(failure)
      }
      if steps.isEmpty {
        ContentUnavailableView(
          "No Steps", systemImage: "list.number",
          description: Text(
            devices.isEmpty ? "Include devices in Details first." : "Add a command or a wait."))
      } else {
        List {
          ForEach(Array(steps.enumerated()), id: \.offset) { i, item in
            row(i, item)
              .onGeometryChange(for: CGFloat.self, of: \.size.height) { tallest = max(tallest, $0) }
              .listRowInsets(EdgeInsets()).listRowSeparatorTint(.primary.opacity(0.1)).contextMenu { moves(i) }
          }.onMove { from, to in
            settle()
            steps.move(fromOffsets: from, toOffset: to)
          }
        }.listStyle(.plain).scrollContentBackground(.hidden)
          .frame(maxHeight: tallest > 0 ? CGFloat(steps.count) * (tallest + 1) + 1 : .infinity).card()
      }
    }.padding(20).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
  }
  private func row(_ i: Int, _ item: SequenceStep) -> some View {
    HStack(spacing: 12) {
      Text("\(i + 1)").interfaceFont(.callout, .medium).monospacedDigit().foregroundStyle(.secondary)
        .frame(width: 26 * scale.text)
      VStack(alignment: .leading, spacing: 1) {
        Text(item.type == "Delay" ? "Wait" : item.title).lineLimit(1)
        if item.type != "Delay" {
          Text(devices.first { $0.id == item.deviceID }?.name ?? item.deviceID)
            .interfaceFont(.callout).foregroundStyle(.secondary).lineLimit(1)
        }
      }
      Spacer(minLength: 8)
      if item.type == "Delay" {
        timing(i, item, false)
      } else if item.type == "Command" || item.type == "BTCommand" {
        if open == i {
          if item.canHold { timing(i, item, true) }
          timing(i, item, false)
        } else if !item.times.isEmpty {
          Text(item.times).interfaceFont(.callout).foregroundStyle(.secondary).lineLimit(1)
        }
        Button("Times of step \(i + 1)", systemImage: open == i ? "checkmark" : "timer") {
          NSApp.keyWindow?.makeFirstResponder(nil)
          open = open == i ? nil : i
        }.labelStyle(.iconOnly).buttonStyle(.borderless).help(open == i ? "Done" : "Hold the key, or wait afterwards")
      }
      Menu { moves(i) } label: {
        Label("Change step \(i + 1)", systemImage: "ellipsis").labelStyle(.iconOnly)
      }.menuStyle(.button).buttonStyle(.borderless).menuIndicator(.hidden).fixedSize()
    }.padding(.horizontal, 12).padding(.vertical, 8).frame(minHeight: 46 * scale.text)
  }
  @ViewBuilder private func moves(_ i: Int) -> some View {
    Button("Move Up", systemImage: "arrow.up") { swap(i, i - 1) }.disabled(i == 0)
    Button("Move Down", systemImage: "arrow.down") { swap(i, i + 1) }.disabled(i == steps.count - 1)
    Divider()
    Button("Remove", systemImage: "trash", role: .destructive) {
      settle()
      guard steps.indices.contains(i) else { return }
      steps.remove(at: i)
      failure = nil
    }
  }
  private func swap(_ a: Int, _ b: Int) {
    guard steps.indices.contains(a), steps.indices.contains(b) else { return }
    settle()
    steps.swapAt(a, b)
  }
  /// Keeps a time that is still being typed before its row moves.
  private func settle() {
    NSApp.keyWindow?.makeFirstResponder(nil)
    open = nil
  }
  func timing(_ i: Int, _ item: SequenceStep, _ hold: Bool) -> some View {
    let label = hold ? "Hold" : item.type == "Delay" ? "Wait" : "Then wait"
    return HStack(spacing: 5) {
      if item.type != "Delay" { Text(label).interfaceFont(.callout).foregroundStyle(.secondary) }
      TimeField(
        label: "\(label), seconds", ms: hold ? item.hold : item.delay ?? 0, required: item.type == "Delay"
      ) { seconds in
        guard steps.indices.contains(i) else { return }
        let old = steps[i]
        let (v, problem) = old.allowed(seconds, hold: hold)
        do {
          steps[i] = try old.timed(delay: hold ? old.delay ?? 0 : v, hold: hold ? v : old.hold)
          failure = problem
        } catch { failure = error.localizedDescription }
      }
      Text("s").interfaceFont(.callout).foregroundStyle(.secondary).accessibilityHidden(true)
    }
  }
}
/// Seconds, stored at every key press. The text is only tidied once editing ends, so “0.5” can be typed.
private struct TimeField: View {
  @Environment(\.interfaceScale) private var scale
  let label: String
  let ms: Int
  /// A wait can’t be nothing, so an empty field goes back to what it was.
  let required: Bool
  let store: (Double) -> Void
  @State private var before = 0
  @State private var text = ""
  @FocusState private var editing: Bool
  var body: some View {
    TextField("", text: $text, prompt: Text("0")).textFieldStyle(.roundedBorder)
      .multilineTextAlignment(.trailing).monospacedDigit().focused($editing)
      .frame(width: 58 * scale.text).accessibilityLabel(label)
      .onAppear { text = shown }
      .onChange(of: text) { _, new in
        guard editing, new != shown else { return }
        let seconds = SequenceStep.seconds(new)
        if let seconds, seconds > 0 || !required { store(seconds) } else { store(Double(before) / 1000) }
      }
      .onChange(of: ms) { if !editing { text = shown } }
      .onChange(of: editing) { if editing { before = ms } else { text = shown } }
      .onSubmit { text = shown }
  }
  private var shown: String {
    ms == 0 ? "" : (Double(ms) / 1000).formatted(.number.grouping(.never).precision(.fractionLength(0...3)))
  }
}
