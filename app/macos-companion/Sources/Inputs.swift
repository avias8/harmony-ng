import AppleHubKit
import DeviceLibrary
import SwiftUI

/// What command names suggest. Only a starting point, because a name proves nothing.
enum InputHints {
  private static func plain(_ name: String) -> String {
    name.lowercased().filter { $0.isASCII && ($0.isLetter || $0.isNumber) }
  }
  private static func withoutPrefix(_ name: String) -> String? {
    for prefix in ["input", "source"] where name.lowercased().hasPrefix(prefix) {
      let rest = name.dropFirst(prefix.count).drop { " -_:".contains($0) }
      if !rest.isEmpty { return String(rest) }
    }
    return nil
  }
  /// A command for one input, such as InputHDMI1.
  static func isDirect(_ name: String) -> Bool {
    let prefixed = withoutPrefix(name).map(plain)
    let part = prefixed ?? plain(name)
    let navigation = [
      "next", "prev", "scroll", "select", "toggle", "list", "menu", "cycle", "mode", "up", "down",
      "left", "right",
    ]
    if part.isEmpty || part.contains("cec")
      || navigation.contains(where: { part.hasSuffix($0) || ($0.count > 4 && part.contains($0)) })
    {
      return false
    }
    let connectors = [
      "hdmi", "displayport", "component", "composite", "vga", "dvi", "svideo", "optical", "phono",
      "usbc",
    ]
    return prefixed != nil || part == "tv" || connectors.contains(where: part.hasPrefix)
      || ["av", "aux"].contains { part.hasPrefix($0) && part.dropFirst($0.count).allSatisfy(\.isNumber) }
  }
  /// The button that opens a source menu or steps through the inputs.
  static func isOpener(_ name: String) -> Bool {
    [
      "input", "source", "inputs", "sources", "inputsource", "inputselect", "sourceselect",
      "inputmenu", "sourcemenu", "inputlist", "sourcelist", "inputtoggle", "inputnext", "nextinput",
      "tvinput", "tvav", "tvvideo",
    ].contains(plain(name))
  }
  /// “InputHDMI1” reads as “HDMI 1”.
  static func friendly(_ command: String) -> String {
    var out = ""
    var last: Character?
    for c in withoutPrefix(command) ?? command {
      if let last, (last.isLetter && c.isNumber) || (last.isLowercase && c.isUppercase) { out += " " }
      out.append(c == "_" ? " " : c)
      last = c
    }
    return out.lowercased().hasPrefix("hdmi") ? "HDMI" + out.dropFirst(4) : out
  }
  enum Slot { case open, next, cycle, previous, confirm }
  static func suggestion(_ slot: Slot, _ usable: [String]) -> String? {
    func pick(_ words: [String]) -> String? {
      words.lazy.compactMap { word in usable.first { plain($0) == word } }.first
    }
    switch slot {
    case .open:
      return pick(["source", "input", "inputsource"])
        ?? usable.first { isOpener($0) && !plain($0).contains("next") }
    case .cycle: return pick(["inputnext", "nextinput", "inputtoggle"]) ?? usable.first(where: isOpener)
    case .next: return pick(["directiondown", "down", "cursordown", "arrowdown"])
    case .previous: return pick(["directionup", "up", "cursorup", "arrowup"])
    case .confirm: return pick(["select", "ok", "enter", "directionselect"])
    }
  }
  /// Start steps that seem to change the same input by hand. A step with such a name can have
  /// another purpose, so they are only pointed out.
  static func conflicts(_ steps: [SequenceStep], _ device: Device, _ shape: InputShape?) -> String? {
    guard device.inputBlock(on: shape) == nil else { return nil }
    let menu = device.settings.inputSwitching
    var used = device.storedInputs.compactMap(\.command)
    if let menu, let key = menu.mode == .cycle ? menu.next : menu.open { used.append(key) }
    let found = steps.enumerated().filter { _, step in
      ["Command", "BTCommand"].contains(step.type) && step.deviceID == device.id
        && !step.command.isEmpty
        && (used.contains { $0.caseInsensitiveCompare(step.command) == .orderedSame }
          || isDirect(step.command) || isOpener(step.command))
    }.map { "\($0.offset + 1) (\(words($0.element.command)))" }
    guard let first = found.first else { return nil }
    return found.count == 1
      ? "Start step \(first) may change this input too. If it does, remove it so the Hub only switches once."
      : "Start steps \(found.joined(separator: ", ")) may change this input too. If they do, remove them so the Hub only switches once."
  }
}

extension InputMenu.Mode {
  var label: String {
    switch self {
    case .direct: "A command for each input"
    case .current: "Source menu, opens on the current input"
    case .fixed: "Source menu, always opens on the first item"
    case .cycle: "One button that steps through inputs"
    }
  }
  var help: String {
    switch self {
    case .direct:
      "Each input has its own command, like InputHDMI1. This is the most reliable choice when those commands work."
    case .current:
      "The menu highlights the input you’re watching and wraps around at the end. The Hub remembers the current input."
    case .fixed:
      "The menu starts at the same item every time, so the Hub doesn’t need to know the current input."
    case .cycle:
      "There’s no menu. Every press moves to the next input. The Hub remembers the current input."
    }
  }
}

extension DeviceSettings {
  /// The inputs in one form for both kinds of Hub.
  func inputRows(_ shape: InputShape) -> [DeviceInput] {
    guard shape == .inside else { return inputs }
    let direct = inputSwitching?.mode == .direct
    return (inputSwitching?.names ?? []).map { DeviceInput($0, command: direct ? $0 : nil) }
  }
  mutating func setInputRows(_ rows: [DeviceInput], _ shape: InputShape) {
    if shape == .inside { inputSwitching?.names = rows.map(\.name) } else { inputs = rows }
  }
  /// Spaces at the ends are normal while typing, but the Hub refuses them.
  func trimmingInputs(_ shape: InputShape?) -> Self {
    guard let shape else { return self }
    var copy = self
    var rows = inputRows(shape)
    guard rows.contains(where: { $0.name.hasPrefix(" ") || $0.name.hasSuffix(" ") }) else { return self }
    for i in rows.indices where rows[i].command != rows[i].name || shape == .listed {
      rows[i].name = rows[i].name.trimmingCharacters(in: .whitespaces)
    }
    copy.setInputRows(rows, shape)
    return copy
  }
  func changesInputs(of device: Device) -> Bool {
    inputs != device.settings.inputs || inputSwitching != device.settings.inputSwitching
  }
  func inputProblem(editing device: Device, _ shape: InputShape?) -> String? {
    guard changesInputs(of: device), let shape else { return nil }
    return trimmingInputs(shape).inputProblem(for: shape, commands: device.commands)
  }
  /// Activities that ask for an input this draft no longer has.
  func lostInputs(_ device: Device, _ shape: InputShape, _ activities: [Activity]) -> [String] {
    let kept = trimmingInputs(shape).inputRows(shape).map(\.name)
    return device.inputNames(on: shape).filter { !kept.contains($0) }.compactMap { name in
      let users = activities.filter { $0.settings?.inputTargets[device.id] == name }.map(\.name)
      guard !users.isEmpty else { return nil }
      return "“\(name)” is used by \(users.formatted(.list(type: .and))). After you save, choose the input again there, or the Hub can’t switch to it."
    }
  }
}

private struct Note: View {
  let text: String
  var warning = true
  init(_ text: String, warning: Bool = true) {
    self.text = text
    self.warning = warning
  }
  var body: some View {
    Label {
      Text(text).fixedSize(horizontal: false, vertical: true)
    } icon: {
      Image(systemName: warning ? "exclamationmark.triangle.fill" : "info.circle")
        .foregroundStyle(warning ? AnyShapeStyle(.orange) : AnyShapeStyle(.secondary))
        .accessibilityLabel(warning ? "Warning" : "Note")
    }.interfaceFont(.callout)
  }
}

/// The inputs of one device: their names, commands and the way to reach them.
struct InputsEditor: View {
  @Environment(Session.self) private var s
  @Environment(\.interfaceScale) private var scale
  let device: Device
  @Binding var settings: DeviceSettings
  /// What each way was set to, to return to it without losing anything.
  @State private var kept = [InputMenu.Mode: InputMenu]()
  @FocusState private var typing: Int?
  private var shape: InputShape? { s.hub?.inputShape }
  private var usable: [String] {
    device.commands.filter { DeviceSettings.inputCommandProblem($0, commands: device.commands) == nil }
  }
  var body: some View {
    Form {
      if let block = device.inputBlock(on: shape) {
        readOnly(block.message)
      } else if !s.admin {
        readOnly("Only a Hub administrator can change input settings.")
      } else if let shape {
        method(shape)
        if shape == .listed || settings.inputSwitching != nil { list(shape) }
        if let menu = Binding($settings.inputSwitching), menu.wrappedValue.mode != .direct {
          buttons(menu)
        }
        if device.settings.inputSwitching?.mode.tracks == true {
          CurrentInput(
            device: device, names: device.inputNames(on: shape),
            unsaved: settings.changesInputs(of: device))
        }
      }
    }.formStyle(.grouped)
  }

  private func readOnly(_ reason: String) -> some View {
    Group {
      Section { Note(reason, warning: false) }
      if !device.storedInputs.isEmpty {
        Section("Inputs on the Hub") {
          ForEach(Array(device.storedInputs.enumerated()), id: \.offset) { _, input in
            LabeledContent(input.name) { Text(input.command ?? "Through the menu") }
          }
        }
      }
      if let menu = device.settings.inputSwitching {
        Section("How the input changes") { Text(menu.mode.label) }
      }
    }
  }

  private func method(_ shape: InputShape) -> some View {
    Section {
      Picker("Change the input with", selection: Binding(get: { settings.inputSwitching?.mode }, set: choose)) {
        if shape == .listed {
          Text(InputMenu.Mode.direct.label).tag(InputMenu.Mode?.none)
        } else {
          Text("Not set up").tag(InputMenu.Mode?.none)
          Text(InputMenu.Mode.direct.label).tag(InputMenu.Mode?.some(.direct))
        }
        ForEach([InputMenu.Mode.current, .fixed, .cycle], id: \.self) { Text($0.label).tag(Optional($0)) }
      }
      Text(
        settings.inputSwitching?.mode.help
          ?? (shape == .listed
            ? InputMenu.Mode.direct.help : "Activities leave the input of this device alone.")
      ).interfaceFont(.callout).foregroundStyle(.secondary)
    }
  }
  private func choose(_ mode: InputMenu.Mode?) {
    let old = settings.inputSwitching
    guard mode != old?.mode else { return }
    if let old { kept[old.mode] = old }
    guard let mode else {
      settings.inputSwitching = nil
      return
    }
    var menu = kept[mode] ?? (old ?? InputMenu(mode)).changed(to: mode)
    if kept[mode] == nil && mode != .direct {
      if old == nil || (mode == .cycle) != (old?.mode == .cycle) { menu.next = nil }
      menu.next = menu.next ?? InputHints.suggestion(mode == .cycle ? .cycle : .next, usable)
      if mode.opensMenu {
        menu.open = menu.open ?? InputHints.suggestion(.open, usable)
        menu.confirm = menu.confirm ?? InputHints.suggestion(.confirm, usable)
      }
      if mode == .current { menu.previous = menu.previous ?? InputHints.suggestion(.previous, usable) }
    }
    if shape == .inside {
      // The menus share one list. The names of direct inputs are commands, so they have their own.
      if mode == .direct {
        menu.names = kept[.direct]?.names ?? []
      } else if let old, old.mode != .direct {
        menu.names = old.names
      } else {
        menu.names = [.current, .fixed, .cycle].lazy.compactMap { kept[$0]?.names }.first ?? []
      }
    }
    settings.inputSwitching = menu
  }

  private func list(_ shape: InputShape) -> some View {
    let rows = settings.inputRows(shape)
    let direct = shape == .inside && settings.inputSwitching?.mode == .direct
    let missing = suggestions(rows)
    return Section {
      if rows.isEmpty {
        Text("No inputs yet").foregroundStyle(.secondary)
      }
      ForEach(rows.indices, id: \.self) { i in
        HStack(spacing: 8) {
          Text("\(i + 1)").monospacedDigit().foregroundStyle(.secondary).frame(
            width: 22 * scale.text, alignment: .trailing)
          if direct {
            commandPicker("Command for input \(i + 1)", none: nil, command(i, shape)).labelsHidden()
            Spacer(minLength: 0)
          } else {
            TextField("Name of input \(i + 1)", text: name(i, shape), prompt: Text("Name"))
              .labelsHidden().textFieldStyle(.roundedBorder).multilineTextAlignment(.leading)
              .focused($typing, equals: i)
            if shape == .listed {
              commandPicker(
                "Command for \(rows[i].name)",
                none: settings.inputSwitching == nil ? "Choose a command" : "Through the menu",
                command(i, shape)
              ).labelsHidden().frame(width: 200 * scale.text, alignment: .trailing)
            }
          }
          Menu {
            Button("Move Up", systemImage: "arrow.up") { move(i, i - 1, shape) }.disabled(i == 0)
            Button("Move Down", systemImage: "arrow.down") { move(i, i + 1, shape) }
              .disabled(i == rows.count - 1)
            Divider()
            Button("Remove", systemImage: "trash", role: .destructive) {
              typing = nil
              edit(shape) { $0.remove(at: i) }
            }
          } label: {
            Label("Change \(rows[i].name.isEmpty ? "input \(i + 1)" : rows[i].name)", systemImage: "ellipsis")
              .labelStyle(.iconOnly)
          }.menuStyle(.button).buttonStyle(.borderless).menuIndicator(.hidden).fixedSize()
        }
      }
      ForEach(settings.lostInputs(device, shape, s.activities), id: \.self) { Note($0) }
      ForEach(settings.inputCommandProblems(commands: device.commands), id: \.self) { Note($0) }
      HStack {
        if direct {
          Menu("Add Input", systemImage: "plus") {
            ForEach(usable.filter { name in !rows.contains { $0.name == name } }, id: \.self) { name in
              Button(name) { edit(shape) { $0.append(DeviceInput(name)) } }
            }
          }.fixedSize()
        } else {
          Button("Add Input", systemImage: "plus") {
            edit(shape) { $0.append(DeviceInput("")) }
            typing = rows.count
          }
        }
        if !missing.isEmpty {
          Button("Add \(missing.count) from this device’s commands") {
            edit(shape) { $0 += missing.prefix(DeviceSettings.maximumInputs - $0.count) }
          }.help(missing.map(\.name).formatted(.list(type: .and)))
        }
      }.disabled(rows.count >= DeviceSettings.maximumInputs)
    } header: {
      Text("Inputs")
    } footer: {
      if let mode = settings.inputSwitching?.mode, mode != .direct {
        Text(
          "Keep the order the device uses, and include inputs you don’t need. The Hub counts them to know how often to press."
        ).interfaceFont(.callout).foregroundStyle(.secondary).frame(maxWidth: .infinity, alignment: .leading)
      }
    }
  }
  private func suggestions(_ rows: [DeviceInput]) -> [DeviceInput] {
    let direct = settings.inputSwitching?.mode == .direct
    var found = [DeviceInput]()
    for command in usable where InputHints.isDirect(command) {
      let name = direct ? command : InputHints.friendly(command)
      let known = (rows + found).contains {
        $0.name.caseInsensitiveCompare(name) == .orderedSame || $0.command == command
      }
      if !known { found.append(DeviceInput(name, command: command)) }
    }
    return found
  }
  private func edit(_ shape: InputShape, _ change: (inout [DeviceInput]) -> Void) {
    var rows = settings.inputRows(shape)
    change(&rows)
    settings.setInputRows(rows, shape)
  }
  private func move(_ from: Int, _ to: Int, _ shape: InputShape) {
    typing = nil
    edit(shape) { $0.swapAt(from, to) }
  }
  /// A field can still be asked for a row that was just removed.
  private func row(_ i: Int, _ shape: InputShape) -> DeviceInput? {
    let rows = settings.inputRows(shape)
    return rows.indices.contains(i) ? rows[i] : nil
  }
  private func name(_ i: Int, _ shape: InputShape) -> Binding<String> {
    Binding(
      get: { row(i, shape)?.name ?? "" },
      set: { v in if row(i, shape) != nil { edit(shape) { $0[i].name = v } } })
  }
  private func command(_ i: Int, _ shape: InputShape) -> Binding<String?> {
    Binding(
      get: { row(i, shape)?.command },
      set: { v in
        guard row(i, shape) != nil else { return }
        edit(shape) {
          if shape == .inside { $0[i].name = v ?? "" } else { $0[i].command = v }
          if shape == .listed, $0[i].name.isEmpty, let v { $0[i].name = InputHints.friendly(v) }
        }
      })
  }

  private func buttons(_ menu: Binding<InputMenu>) -> some View {
    let mode = menu.wrappedValue.mode
    return Section(mode.opensMenu ? "Source menu" : "Input button") {
      if mode.opensMenu { commandPicker("Open the menu", none: "Choose a command", menu.open) }
      commandPicker(mode.opensMenu ? "Next item" : "Next input", none: "Choose a command", menu.next)
      if mode == .current { commandPicker("Previous item", none: "Not used", menu.previous) }
      if mode.opensMenu {
        commandPicker("Confirm", none: "Not used", menu.confirm)
        delay("Wait after opening, in ms", menu.menuDelay, InputMenu.standardMenuDelay)
      }
      delay("Wait between presses, in ms", menu.stepDelay, InputMenu.standardStepDelay)
      if mode == .current {
        Text("With a previous button, the Hub goes whichever way is shorter.")
          .interfaceFont(.callout).foregroundStyle(.secondary)
      }
    }
  }
  private func delay(_ title: String, _ value: Binding<Int?>, _ standard: Int) -> some View {
    TextField(
      title,
      value: Binding(
        get: { value.wrappedValue ?? standard },
        set: { if $0 != value.wrappedValue ?? standard { value.wrappedValue = $0 } }),
      format: .number.grouping(.never)
    ).monospacedDigit()
  }
  private func commandPicker(_ title: String, none: String?, _ choice: Binding<String?>) -> some View {
    Picker(title, selection: choice) {
      if let none { Text(none).tag(String?.none) }
      if let current = choice.wrappedValue, !usable.contains(current) {
        Text(current.isEmpty ? "Choose a command" : current).tag(String?.some(current))
      }
      ForEach(usable, id: \.self) { Text(words($0)).tag(String?.some($0)) }
    }
  }
}

/// The Hub's estimate of the input a device shows. Correcting it sends no button.
private struct CurrentInput: View {
  @Environment(Session.self) private var s
  let device: Device
  let names: [String]
  let unsaved: Bool
  @State private var current: String?
  @State private var loaded = false
  @State private var working = false
  @State private var failure: String?
  var body: some View {
    Section {
      Picker("Set current input", selection: Binding(get: { current }, set: set)) {
        Text("Unknown").tag(String?.none)
        ForEach(names, id: \.self) { Text($0).tag(String?.some($0)) }
      }.disabled(!loaded || working || unsaved || !s.online)
      if let failure { Note(failure) }
      Text(
        unsaved
          ? "Save your changes first. The Hub then needs to know the current input again."
          : "Choose what the device shows now. This only corrects what the Hub remembers and doesn’t send a command."
      ).interfaceFont(.callout).foregroundStyle(.secondary)
    } header: {
      Text("Current input")
    }.task { await run { try await $0.inputPosition(deviceID: device.id) } }
  }
  private func set(_ input: String?) {
    Task { await run { try await $0.setInputPosition(deviceID: device.id, input: input) } }
  }
  private func run(_ call: (HubClient) async throws -> String?) async {
    guard let api = s.api, !working else { return }
    working = true
    defer { working = false }
    do {
      current = try await call(api)
      loaded = true
      failure = nil
    } catch is CancellationError {
    } catch { failure = HubError.message(for: error) }
  }
}

/// The input each device of an activity switches to.
struct ActivityInputs: View {
  @Environment(Session.self) private var s
  @Binding var plan: ActivitySettings
  private var shape: InputShape? { s.hub?.inputShape }
  private var shown: [Device] {
    s.devices.filter { d in
      guard plan.deviceIDs.contains(d.id) else { return false }
      return plan.inputTargets[d.id] != nil || !d.inputNames(on: shape).isEmpty
    }
  }
  private var full: Bool {
    plan.inputTargets.count { plan.deviceIDs.contains($0.key) } >= ActivitySettings.maximumTargets
  }
  var body: some View {
    if !plan.canEditTargets {
      Section("Inputs") { Note(InputBlock.unreadable.message, warning: false) }
    } else if !shown.isEmpty {
      Section {
        ForEach(shown) { d in row(d) }
        if full {
          Text("An activity can set the input of up to eight devices.")
            .interfaceFont(.callout).foregroundStyle(.secondary)
        }
      } header: {
        Text("Inputs")
      } footer: {
        Text("The Hub switches inputs after the start sequence.").interfaceFont(.callout)
          .foregroundStyle(.secondary).frame(maxWidth: .infinity, alignment: .leading)
      }
    }
  }
  @ViewBuilder private func row(_ d: Device) -> some View {
    let target = plan.inputTargets[d.id]
    let names = d.inputNames(on: shape)
    if let block = d.inputBlock(on: shape) {
      LabeledContent(d.name) { Text(target ?? "Leave unchanged") }
      Note(block.message, warning: false)
    } else {
      Picker(
        d.name,
        selection: Binding(get: { plan.inputTargets[d.id] }, set: { plan.inputTargets[d.id] = $0 })
      ) {
        Text("Leave unchanged").tag(String?.none)
        ForEach(names, id: \.self) { Text($0).tag(String?.some($0)) }
        if let target, !names.contains(target) { Text("\(target) (not set up)").tag(String?.some(target)) }
      }.disabled(target == nil && full)
      if let target, !names.contains(target) {
        Note("“\(target)” isn’t one of the inputs set up for \(d.name). Choose another, or add it in the device’s settings.")
      } else if target != nil, let warning = InputHints.conflicts(plan.start, d, shape) {
        Note(warning)
      }
    }
  }
}
