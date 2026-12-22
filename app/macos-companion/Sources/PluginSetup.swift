import AppleHubKit
import DeviceLibrary
import SwiftUI

#if HNG_INPUT
  /// One setting as the shared Rust rules describe it. A stored secret is only ever `saved`.
  struct PluginField: Decodable, Identifiable, Equatable {
    let key, label, kind, value: String
    let placeholder, note: String?
    let secret, essential, required, saved, editable: Bool
    var id: String { key }
  }

  private struct PluginPlannerError: Error { let reason: String }

  /// Sends snapshots to the local Rust planner. It decides what a form holds, what may be sent and
  /// whether the Hub’s answer confirms it.
  @MainActor private struct PluginPlanner {
    typealias JSON = [String: Any]
    typealias Exchange = @MainActor (PluginSetupRoute, Data?) async throws -> Data
    let exchange: Exchange
    // Holds the Hub’s settings, secrets included. Never store or log it.
    var snapshot = JSON()

    func read(_ route: PluginSetupRoute, _ body: String? = nil) async throws -> JSON {
      try Task.checkCancellation()
      let data = try await exchange(route, body.map { Data($0.utf8) })
      guard let json = try JSONSerialization.jsonObject(with: data) as? JSON else {
        throw HubError.invalidResponse
      }
      return json
    }
    func plan<Reply: Decodable>(_ op: String, _ fields: JSON = [:], as: Reply.Type) throws -> Reply {
      var input = snapshot.merging(fields) { _, new in new }
      input["op"] = op
      let data = try renderInput(JSONSerialization.data(withJSONObject: ["pluginSetup": input]))
      if let failed = try? JSONDecoder().decode([String: String].self, from: data),
        let reason = failed["error"]
      {
        throw PluginPlannerError(reason: reason)
      }
      return try JSONDecoder().decode(Reply.self, from: data)
    }
  }
  private struct PlannedBody: Decodable {
    let body: String
    let wait: Int?
  }
  private struct PlannedCheck: Decodable { let confirmed: Bool }

  /// The Hub answered and changed nothing. Any other failure leaves the result unknown.
  private func refused(_ error: Error) -> Bool {
    switch error as? HubError {
    case .http(400..<500), .rejected, .invalidAddress, .unauthorized: true
    default: false
    }
  }

  // MARK: - Adding a device

  @MainActor @Observable final class PluginSetup {
    struct Pairing: Decodable {
      enum Kind: String, Decodable { case pin, confirm, listen }
      let kind: Kind
      let title, button, description, instructions, prompt: String?
      let pinLength: Int?
      let must: Bool
    }
    private struct Form: Decodable {
      let name: String
      let hint: String?
      let fields: [PluginField]
      let pairing: Pairing?
    }
    private struct Answer: Decodable {
      let next: String
      let wait: Int?
      let filled: [String: String]?
    }
    enum Stage { case loading, fields, waiting, code, ready, saving, done, interrupted }
    let id: String
    private(set) var stage = Stage.loading
    private(set) var busy = false
    private(set) var error: String?
    private(set) var notice: String?
    private(set) var fields: [PluginField] = []
    private(set) var pairing: Pairing?
    private(set) var hint: String?
    var values: [String: String] = [:]
    var name = ""
    var code = ""
    private var planner: PluginPlanner
    /// How often an accept or a search is checked. Tests shorten it.
    private let interval: Duration
    init(
      id: String, interval: Duration = .seconds(1),
      exchange: @escaping @MainActor (PluginSetupRoute, Data?) async throws -> Data
    ) {
      self.id = id
      self.interval = interval
      planner = PluginPlanner(exchange: exchange)
    }

    /// A device that must be paired is saved with the settings it was paired with.
    /// The address can’t change while a request for it is on its way either.
    var locked: Bool { busy || stage != .fields }
    var filled: Bool { !fields.contains { $0.required && blank(values[$0.key]) } }
    var canPair: Bool {
      guard stage == .fields, let pairing else { return false }
      // A search fills in required settings itself. The planner still asks for an address.
      return pairing.kind == .listen || filled
    }
    var canSubmitCode: Bool {
      let text = code.trimmingCharacters(in: .whitespaces)
      return stage == .code && !text.isEmpty && (pairing?.pinLength.map { text.count == $0 } ?? true)
    }
    var canSave: Bool {
      !busy && !blank(name) && filled && (stage == .ready || (stage == .fields && pairing?.must != true))
    }
    private func blank(_ text: String?) -> Bool {
      (text ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    func load() async {
      guard !busy else { return }
      busy = true
      defer { busy = false }
      error = nil
      notice = nil
      code = ""
      stage = .loading
      planner.snapshot = ["id": id]
      do {
        planner.snapshot["plugins"] = try await planner.read(.plugins)
        let devices = try await planner.read(.inventory)
        let form = try planner.plan("form", as: Form.self)
        fields = form.fields
        pairing = form.pairing
        hint = form.hint
        if values.isEmpty {
          values = Dictionary(form.fields.map { ($0.key, $0.value) }) { first, _ in first }
          let taken = (devices["devices"] as? [[String: Any]] ?? []).compactMap {
            ($0["name"] as? String)?.lowercased()
          }
          name = form.name
          var next = 2
          while taken.contains(name.lowercased()) {
            name = "\(form.name) \(next)"
            next += 1
          }
        }
        stage = .fields
      } catch {
        let reason = (error as? PluginPlannerError)?.reason
        interrupt(error, reason ?? "Couldn’t read this plugin from the Hub. Try again.")
      }
    }

    /// Starts pairing, or sends the code. Each request is sent once. Waiting only asks for progress.
    func pair() async {
      guard !busy, stage == .fields || canSubmitCode else { return }
      let submitted = stage == .code
      busy = true
      error = nil
      notice = nil
      defer { busy = false }
      var input: [String: Any] = ["typed": values]
      if submitted { input["code"] = code }
      code = ""
      var sent = false
      do {
        input["currentPlugins"] = try await planner.read(.plugins)
        var step = try planner.plan(submitted ? "pin" : "start", input, as: PlannedBody.self)
        let started = ContinuousClock.now
        var limit = Duration.seconds(step.wait ?? 32)
        if !submitted && pairing?.kind != .pin { stage = .waiting }
        while true {
          sent = true
          let reply = try await planner.read(.pair, step.body)
          let answer = try planner.plan(
            "answer", ["answer": reply, "submitted": submitted], as: Answer.self)
          switch answer.next {
          case "code":
            stage = .code
            return
          case "done":
            planner.snapshot["found"] = reply["config"] ?? [:]
            planner.snapshot["paired"] = true
            values.merge(answer.filled ?? [:]) { _, new in new }
            stage = pairing?.must == true ? .ready : .fields
            notice = pairing?.must == true ? "Paired" : "Found. Check the settings, then add the device."
            return
          case "wait":
            if let wait = answer.wait { limit = .seconds(wait) }
            guard started.duration(to: .now) < limit else {
              restart("Nothing happened in time. Check the device, then try again.")
              return
            }
            try await Task.sleep(for: interval)
            step = try planner.plan(
              "status", ["currentPlugins": try await planner.read(.plugins)], as: PlannedBody.self)
          default:
            // A plugin’s own sentence can quote its settings, so it stays hidden.
            restart(submitted
              ? "The code wasn’t accepted. Start again for a new one."
              : "The device didn’t pair. Check that it’s on and its address is right.")
            return
          }
        }
      } catch {
        if Task.isCancelled || error is CancellationError {
          restart(sent ? "Stopped waiting. The device may still show its request for a moment." : nil)
        } else if let local = error as? PluginPlannerError {
          if submitted { restart(local.reason) } else { stage = .fields; self.error = local.reason }
        } else if case .http(400) = error as? HubError {
          restart(submitted
            ? "The code wasn’t accepted. Start again for a new one."
            : "The device didn’t pair. Check that it’s on and its address is right.")
        } else if let hub = error as? HubError, hub == .unauthorized || hub == .http(403) {
          interrupt(error, "")
        } else {
          restart("Pairing unconfirmed. Check the device before starting again.")
        }
      }
    }
    func startOver() {
      guard !busy, stage == .code || stage == .ready else { return }
      restart(nil)
    }
    private func restart(_ reason: String?) {
      planner.snapshot["paired"] = nil
      planner.snapshot["found"] = nil
      code = ""
      notice = nil
      error = reason
      stage = .fields
    }

    func save() async {
      guard canSave else { return }
      let from = stage
      busy = true
      stage = .saving
      error = nil
      defer { busy = false }
      var attempted = false
      do {
        var input: [String: Any] = ["typed": values, "name": name]
        input["currentPlugins"] = try await planner.read(.plugins)
        input["before"] = try await planner.read(.inventory)
        let step = try planner.plan("save", input, as: PlannedBody.self)
        attempted = true
        do { input["receipt"] = try await planner.read(.create, step.body) } catch {
          if refused(error) { attempted = false }
          throw error
        }
        input["current"] = try await planner.read(.inventory)
        guard try planner.plan("verify", input, as: PlannedCheck.self).confirmed else {
          throw HubError.invalidResponse
        }
        forget()
        stage = .done
      } catch {
        if !attempted, let local = error as? PluginPlannerError {
          stage = from
          self.error = local.reason
        } else {
          interrupt(error, attempted
            ? "Save unconfirmed. Check your devices before adding it again."
            : "The Hub didn’t add this device. Nothing was saved.")
        }
      }
    }
    private func forget() {
      planner.snapshot.removeAll()
      code = ""
      for field in fields where field.secret { values[field.key] = "" }
    }
    private func interrupt(_ cause: Error, _ message: String) {
      forget()
      stage = .interrupted
      if let hub = cause as? HubError, hub == .unauthorized || hub == .http(403) {
        error = HubError.message(for: cause)
      } else {
        error = message
      }
    }
  }

  // MARK: - Changing a saved device

  @MainActor @Observable final class PluginSettings {
    struct Part: Decodable, Identifiable {
      let id, name: String
      let locked: String?
      let pairs: Bool
      let fields: [PluginField]
      var editable: Bool { locked == nil && fields.contains(where: \.editable) }
    }
    private struct Parts: Decodable { let sections: [Part] }
    enum Stage { case loading, ready, interrupted }
    let deviceID: String
    private(set) var stage = Stage.loading
    private(set) var parts: [Part] = []
    private(set) var busy = false
    private(set) var error: String?
    private(set) var saved = false
    var values: [String: String] = [:]
    private var planner: PluginPlanner
    init(
      deviceID: String,
      exchange: @escaping @MainActor (PluginSetupRoute, Data?) async throws -> Data
    ) {
      self.deviceID = deviceID
      planner = PluginPlanner(exchange: exchange)
    }
    /// A combined device can use several plugins. The Hub can only merge changes to its main one.
    var main: Part? { parts.first(where: \.editable) }
    var changed: Bool {
      main?.fields.contains { $0.editable && values[$0.key, default: $0.value] != $0.value } == true
    }
    var addressChanged: Bool {
      main?.pairs == true && main?.fields.contains {
        ["host", "ip_address"].contains($0.key) && values[$0.key, default: $0.value] != $0.value
      } == true
    }

    func load() async {
      guard !busy else { return }
      busy = true
      defer { busy = false }
      await read()
    }
    private func read() async {
      error = nil
      planner.snapshot = ["deviceId": deviceID]
      do {
        let devices = try await planner.read(.inventory)
        // Most devices use no plugin. Leave the Hub’s slower plugin list alone for them.
        let device = (devices["devices"] as? [[String: Any]])?.first {
          ($0["id"] as? String ?? ($0["id"] as? Int).map(String.init)) == deviceID
        }
        guard let device, device["plugin"] != nil || device["plugins"] != nil
          || (device["type"] as? String)?.hasPrefix("plugin:") == true
        else {
          planner.snapshot.removeAll()
          parts = []
          stage = .ready
          return
        }
        planner.snapshot["before"] = devices
        planner.snapshot["plugins"] = try await planner.read(.plugins)
        parts = try planner.plan("edit", as: Parts.self).sections
        revert()
        stage = .ready
      } catch { interrupt(error, "Couldn’t read this device’s plugin settings.") }
    }
    func revert() {
      error = nil
      saved = false
      values = Dictionary(main?.fields.map { ($0.key, $0.value) } ?? []) { first, _ in first }
    }
    func save() async {
      guard !busy, stage == .ready, changed, let main else { return }
      busy = true
      error = nil
      saved = false
      defer { busy = false }
      var attempted = false
      do {
        let editable = Set(main.fields.filter(\.editable).map(\.key))
        var input: [String: Any] = ["id": main.id, "typed": values.filter { editable.contains($0.key) }]
        input["currentPlugins"] = try await planner.read(.plugins)
        input["current"] = try await planner.read(.inventory)
        let step = try planner.plan("change", input, as: PlannedBody.self)
        attempted = true
        do { input["receipt"] = try await planner.read(.update, step.body) } catch {
          if refused(error) { attempted = false }
          throw error
        }
        input["current"] = try await planner.read(.inventory)
        guard try planner.plan("changed", input, as: PlannedCheck.self).confirmed else {
          throw HubError.invalidResponse
        }
        await read()
        saved = stage == .ready
      } catch {
        if !attempted, let local = error as? PluginPlannerError {
          self.error = local.reason
        } else {
          interrupt(error, attempted
            ? "Save unconfirmed. Reload to see what the Hub has."
            : "The Hub didn’t save this. Reload the settings and try again.")
        }
      }
    }
    private func interrupt(_ cause: Error, _ message: String) {
      planner.snapshot.removeAll()
      values = [:]
      stage = .interrupted
      if let hub = cause as? HubError, hub == .unauthorized || hub == .http(403) {
        error = HubError.message(for: cause)
      } else {
        error = message
      }
    }
  }

  /// Both sheets talk to the Hub the window shows, and only while it is still the same one.
  @MainActor func pluginExchange(_ session: Session, _ api: HubClient, unit: String)
    -> @MainActor (PluginSetupRoute, Data?) async throws -> Data
  {
    { route, body in
      guard session.api === api, session.admin else { throw CancellationError() }
      do {
        let data = try await api.pluginSetup(route, unit: unit, body: body)
        guard session.api === api, session.admin else { throw CancellationError() }
        return data
      } catch {
        if session.api === api, error as? HubError == .unauthorized { session.failure(error) }
        throw error
      }
    }
  }

  // MARK: - Views

  /// The title of a plugin sheet.
  struct PluginSheetHeader: View {
    @Environment(\.interfaceScale) private var scale
    let symbol, title, subtitle: String
    var busy = false
    var body: some View {
      HStack(spacing: 12) {
        Tile(symbol: symbol, tint: .gray, size: 36)
        VStack(alignment: .leading, spacing: 2) {
          Text(title).interfaceFont(.title3, .semibold).accessibilityAddTraits(.isHeader)
          Text(subtitle).interfaceFont(.callout).foregroundStyle(.secondary)
        }
        Spacer()
        if busy { ProgressView().controlSize(.small).accessibilityLabel("Working") }
      }.padding(.horizontal, 20).padding(.top, 20)
    }
  }
  struct PluginNote: View {
    let text: String
    var symbol = "exclamationmark.triangle"
    var tint = Color.orange
    var body: some View {
      Label {
        Text(text).fixedSize(horizontal: false, vertical: true)
      } icon: {
        Image(systemName: symbol).foregroundStyle(tint)
      }.interfaceFont(.callout)
    }
  }

  /// The words under a form section. The system would align them to the right.
  struct PluginFooter: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View {
      Text(text).foregroundStyle(.secondary).multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
  }

  private struct PluginFieldRow: View {
    let field: PluginField
    @Binding var value: String
    private var prompt: Text {
      Text(field.saved ? "Saved. Type to replace" : field.placeholder ?? (field.required ? "Required" : "Optional"))
    }
    var body: some View {
      VStack(alignment: .leading, spacing: 3) {
        if field.kind == "boolean" {
          Toggle(field.label, isOn: Binding(get: { value == "true" }, set: { value = $0 ? "true" : "false" }))
            .disabled(!field.editable)
        } else if field.secret {
          SecureField(field.label, text: $value, prompt: prompt).disabled(!field.editable)
        } else {
          TextField(field.label, text: $value, prompt: prompt).disabled(!field.editable)
        }
        if let note = field.note {
          Text(note).interfaceFont(.caption).foregroundStyle(.secondary)
        }
      }
    }
  }
  private struct PluginFieldRows: View {
    let fields: [PluginField]
    @Binding var values: [String: String]
    /// A saved device shows everything at once.
    var folds = true
    @State private var more = false
    private var first: [PluginField] { fields.filter(\.essential) }
    private var rest: [PluginField] { fields.filter { !$0.essential } }
    private func row(_ field: PluginField) -> some View {
      PluginFieldRow(field: field, value: Binding(
        get: { values[field.key, default: field.value] }, set: { values[field.key] = $0 }))
    }
    var body: some View {
      ForEach(first) { row($0) }
      if first.isEmpty || !folds {
        ForEach(rest) { row($0) }
      } else if !rest.isEmpty {
        DisclosureGroup("More settings", isExpanded: $more) { ForEach(rest) { row($0) } }
      }
    }
  }

  struct PluginSetupSheet: View {
    @Environment(\.dismiss) private var dismiss
    let title, hubName: String
    @State private var setup: PluginSetup
    @State private var pairing: Task<Void, Never>?
    @FocusState private var typingCode: Bool
    init(title: String, hubName: String, setup: PluginSetup) {
      self.title = title
      self.hubName = hubName
      _setup = State(initialValue: setup)
    }
    private var pairTitle: String {
      if let button = setup.pairing?.button, !button.isEmpty { return button }
      return setup.pairing?.kind == .listen ? "Find" : "Pair"
    }
    private var waitingText: String {
      if let text = setup.pairing?.prompt ?? setup.pairing?.instructions, !text.isEmpty { return text }
      return setup.pairing?.kind == .listen
        ? "Listening for the device. Turn it on or press a button on it."
        : "Accept the request on the device’s screen."
    }
    private func pair() { pairing = Task { await setup.pair() } }
    var body: some View {
      VStack(spacing: 0) {
        PluginSheetHeader(
          symbol: "puzzlepiece.extension.fill", title: "Set Up \(title)", subtitle: hubName,
          busy: setup.busy && setup.stage != .waiting)
        Form {
          if let error = setup.error { Section { PluginNote(text: error) } }
          switch setup.stage {
          case .loading:
            Section { Text("Reading the plugin’s settings…").foregroundStyle(.secondary) }
          case .fields, .ready, .saving: form
          case .waiting:
            Section {
              HStack(spacing: 14) {
                ProgressView().controlSize(.small)
                VStack(alignment: .leading, spacing: 4) {
                  Text(setup.pairing?.title ?? "Waiting for the device").interfaceFont(.headline)
                  Text(waitingText).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
              }.padding(.vertical, 6)
            }
          case .code:
            Section {
              TextField("Code", text: $setup.code, prompt: Text("Code on the device"))
                .monospacedDigit().focused($typingCode).onAppear { typingCode = true }
                .onSubmit { if setup.canSubmitCode { pair() } }
            } header: {
              Text(setup.pairing?.title ?? "Enter the code")
            } footer: {
              PluginFooter(setup.pairing?.prompt ?? "Type the code the device shows now.")
            }
          case .done:
            Section {
              PluginNote(
                text: "\(setup.name) is on \(hubName). Use it on its own or add it to an activity.",
                symbol: "checkmark.circle.fill", tint: .green)
              if let hint = setup.hint { Text(hint).foregroundStyle(.secondary) }
            }
          case .interrupted: EmptyView()
          }
        }.formStyle(.grouped).scrollContentBackground(.hidden)
        Divider()
        buttons.padding(16)
      }.interfaceSheet(width: 500, height: [.waiting, .code, .done].contains(setup.stage) ? 270 : 400)
        .interactiveDismissDisabled(setup.busy)
        .onDisappear { pairing?.cancel() }
        .task { if setup.stage == .loading { await setup.load() } }
    }
    @ViewBuilder private var form: some View {
      if let notice = setup.notice {
        Section { PluginNote(text: notice, symbol: "checkmark.circle.fill", tint: .green) }
      }
      Section {
        TextField("Name", text: $setup.name, prompt: Text("Required"))
      } footer: {
        if let hint = setup.hint { PluginFooter(hint) }
      }.disabled(setup.stage == .saving)
      if !setup.fields.isEmpty {
        Section {
          PluginFieldRows(fields: setup.fields, values: $setup.values).disabled(setup.locked)
        } header: {
          Text("Settings")
        } footer: {
          if setup.stage == .fields, let text = setup.pairing?.description ?? setup.pairing?.instructions {
            PluginFooter(text)
          }
        }
      }
    }
    private var buttons: some View {
      HStack {
        if setup.stage == .waiting {
          Spacer()
          Button("Stop Waiting") { pairing?.cancel() }.keyboardShortcut(.cancelAction)
        } else {
          if setup.stage == .code || setup.stage == .ready {
            Button("Start Over") { setup.startOver() }.disabled(setup.busy)
          }
          Spacer()
          Button(setup.stage == .done ? "Done" : "Cancel") { dismiss() }
            .keyboardShortcut(.cancelAction).disabled(setup.busy)
          Group {
            switch setup.stage {
            case .fields:
              if setup.pairing != nil {
                Button(pairTitle) { pair() }.disabled(!setup.canPair)
                  .keyboardShortcut(setup.pairing?.must == true ? .defaultAction : nil)
              }
              if setup.pairing?.must != true {
                Button("Add Device") { Task { await setup.save() } }
                  .keyboardShortcut(.defaultAction).disabled(!setup.canSave)
              }
            case .code:
              Button("Continue") { pair() }.keyboardShortcut(.defaultAction).disabled(!setup.canSubmitCode)
            case .ready:
              Button("Add Device") { Task { await setup.save() } }
                .keyboardShortcut(.defaultAction).disabled(!setup.canSave)
            case .interrupted:
              Button("Try Again") { Task { await setup.load() } }.keyboardShortcut(.defaultAction)
            default: EmptyView()
            }
          }.disabled(setup.busy)
        }
      }
    }
  }

  struct PluginSettingsSheet: View {
    @Environment(\.dismiss) private var dismiss
    let title, hubName: String
    let settings: PluginSettings
    var body: some View {
      @Bindable var settings = settings
      VStack(spacing: 0) {
        PluginSheetHeader(
          symbol: "puzzlepiece.extension.fill", title: "Plugin Settings", subtitle: "\(title) on \(hubName)",
          busy: settings.busy)
        Form {
          if let error = settings.error { Section { PluginNote(text: error) } }
          if settings.saved && !settings.changed {
            Section { PluginNote(text: "Saved and checked on the Hub.", symbol: "checkmark.circle.fill", tint: .green) }
          }
          ForEach(settings.stage == .interrupted ? [] : settings.parts) { part in
            Section {
              PluginFieldRows(
                fields: part.fields,
                values: part.id == settings.main?.id ? $settings.values : .constant([:]),
                folds: false)
              if part.fields.isEmpty && part.locked == nil {
                Text("This plugin has no settings.").foregroundStyle(.secondary)
              }
            } header: {
              Text(part.name)
            } footer: {
              if let locked = part.locked {
                PluginFooter(locked)
              } else if part.id == settings.main?.id, settings.addressChanged {
                PluginFooter("If this is a different device, pair it again in Hub setup.")
              }
            }
          }
        }.formStyle(.grouped).scrollContentBackground(.hidden).disabled(settings.busy)
        Divider()
        HStack {
          if settings.stage != .interrupted, settings.main != nil {
            Button("Reload") { Task { await settings.load() } }
          }
          Spacer()
          Button(settings.changed ? "Cancel" : "Done") { dismiss() }.keyboardShortcut(.cancelAction)
          if settings.stage == .interrupted {
            Button("Reload") { Task { await settings.load() } }.keyboardShortcut(.defaultAction)
          } else if settings.main != nil {
            Button("Save to Hub") { Task { await settings.save() } }
              .keyboardShortcut(.defaultAction).disabled(!settings.changed)
          }
        }.disabled(settings.busy).padding(16)
      }.interfaceSheet(width: 500, height: 480).interactiveDismissDisabled(settings.busy)
        .onDisappear { settings.revert() }
    }
  }
#endif

/// A device page’s own row for its plugin. It shows nothing for other devices.
struct DevicePluginSettings: View {
  let device: Device
  #if HNG_INPUT
    @Environment(Session.self) private var session
    @Environment(\.interfaceScale) private var scale
    @State private var settings: PluginSettings?
    @State private var editing = false
    /// Other devices get no row, and no request is made for them.
    private var usesPlugin: Bool {
      device.plugin?.isEmpty == false || device.type.hasPrefix("plugin:")
        || (device.type == "Combined" && device.catalog.contains { $0.plugin != nil })
    }
    private var available: Bool {
      session.admin && session.online && session.hub?.identity != nil && session.api != nil
    }
    private var detail: String {
      guard let part = settings?.parts.first else { return "" }
      if part.locked != nil { return "Read only" }
      return part.fields.first { ["host", "ip_address"].contains($0.key) }?.value ?? ""
    }
    var body: some View {
      if usesPlugin { row }
    }
    /// Read again after an edit, or the Hub would refuse the next save as outdated.
    private struct Reading: Hashable {
      let device: Device
      let available: Bool
    }
    private var row: some View {
      Group {
        if let settings, let part = settings.parts.first,
          settings.parts.contains(where: { !$0.fields.isEmpty || $0.locked != nil })
        {
          HStack(spacing: 12) {
            Tile(symbol: "puzzlepiece.extension.fill", tint: .gray)
            VStack(alignment: .leading, spacing: 2) {
              Text(settings.parts.count > 1 ? "\(part.name) and more" : part.name)
              if !detail.isEmpty {
                Text(detail).interfaceFont(.callout).foregroundStyle(.secondary)
              }
            }
            Spacer()
            Button("Plugin Settings…") { editing = true }.disabled(session.busy || !session.online)
          }.padding(.horizontal, 12).padding(.vertical, 9).card()
            .sheet(isPresented: $editing, onDismiss: {
              Task {
                await session.refresh()
                if settings.stage == .interrupted { await settings.load() }
              }
            }) {
              PluginSettingsSheet(title: device.name, hubName: session.hub?.name ?? "Harmony Hub", settings: settings)
                .occupies(session)
            }
        } else {
          // Takes no room between its neighbours.
          Color.clear.frame(height: 0).padding(.top, -scale(24))
        }
      }.task(id: Reading(device: device, available: available)) {
        guard !editing else { return }
        guard available, let api = session.api, let unit = session.hub?.identity else {
          settings = nil
          return
        }
        // A Hub without sign-in is read only here, and asking would end the session.
        guard await api.sessionToken() != nil else { return }
        let model = PluginSettings(deviceID: device.id, exchange: pluginExchange(session, api, unit: unit))
        await model.load()
        // Quiet when it can’t be read. The page itself still works.
        if !Task.isCancelled { settings = model.stage == .ready ? model : nil }
      }
    }
  #else
    var body: some View { EmptyView() }
  #endif
}
