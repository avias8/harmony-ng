#if HNG_INPUT
import AppleHubKit
import DeviceLibrary
import SwiftUI

/// The local Rust planner owns plugin compatibility, merging and readback. The native
/// sheet keeps the original snapshot in memory, and never retries a write.
@MainActor @Observable
final class TelevisionSetup {
  struct Saved: Decodable, Hashable {
    let name, host: String
    let port: Int
    var address: String { port == 0 ? host : "\(host):\(port)" }
  }
  struct Option: Codable, Equatable {
    let kind, id, name: String
    var title: String {
      switch kind {
      case "use": "Keep \(name)"
      case "combine": "Combine with \(name)"
      case "finish": "Finish combining \(name)"
      default: "Add a separate Apple TV"
      }
    }
    var detail: String {
      switch kind {
      case "use": "Keep the existing device and its assignments."
      case "combine": "Keep this infrared device, its learned commands and activity links. Hide the separate network entry only after verification."
      case "finish": "Verify the combined device, then hide its separate network entry. Existing links still work."
      default: "Create a new network device without changing your infrared devices."
      }
    }
  }
  private struct PlannerError: Error { let reason: String }
  private struct Reply: Decodable {
    let saved: [Saved]?
    let options: [Option]?
    let needsCode, checkOnly, confirmed: Bool?
    let operation, body, error: String?
  }
  enum Stage { case loading, address, code, review, done, interrupted }
  private(set) var stage: Stage = .loading
  private(set) var busy = false
  private(set) var error: String?
  private(set) var saved: [Saved] = []
  private(set) var options: [Option] = []
  var host = ""
  var port = ""
  var pin = ""
  var name = "Apple TV"
  var choice: Option?
  var validCode: Bool { pin.utf8.count == 4 && pin.utf8.allSatisfy { (48...57).contains($0) } }
  private var snapshot = [String: Any]()
  private typealias JSON = [String: Any]
  typealias Exchange = @MainActor (String, Data?) async throws -> Data
  private let exchange: Exchange
  init(exchange: @escaping Exchange) { self.exchange = exchange }

  private func get(_ operation: String, _ body: Data? = nil) async throws -> JSON {
    try Task.checkCancellation()
    let data = try await exchange(operation, body)
    try Task.checkCancellation()
    guard let json = try JSONSerialization.jsonObject(with: data) as? JSON else {
      throw HubError.invalidResponse
    }
    return json
  }
  private func plan(_ op: String, _ fields: JSON = [:]) throws -> Reply {
    var input = snapshot.merging(fields, uniquingKeysWith: { _, new in new })
    input["op"] = op
    let data = try JSONSerialization.data(withJSONObject: ["appleTV": input])
    let result = try JSONDecoder().decode(Reply.self, from: renderInput(data))
    if let error = result.error { throw PlannerError(reason: error) }
    return result
  }
  private func checked(_ op: String, _ fields: JSON = [:]) async throws -> Reply {
    var request = fields
    request["current"] = try await get("devices")
    request["currentPlugins"] = try await get("plugins")
    return try plan(op, request)
  }
  private func send(_ reply: Reply, allowing: [String]) async throws -> JSON {
    guard let op = reply.operation, allowing.contains(op), let body = reply.body else {
      throw HubError.invalidResponse
    }
    return try await get(op, Data(body.utf8))
  }
  private func interrupt(_ cause: Error, _ message: String) {
    snapshot.removeAll()
    pin = ""
    stage = .interrupted
    if let code = cause as? HubError, code == .unauthorized || code == .http(403) {
      error = HubError.message(for: cause)
    } else {
      // Never surface a plugin's pairing reply. It may contain private configuration.
      error = message
    }
  }
  func load() async {
    guard !busy else { return }
    busy = true
    defer { busy = false }
    error = nil
    snapshot = [:]
    saved = []
    options = []
    pin = ""
    choice = nil
    do {
      snapshot["plugins"] = try await get("plugins")
      snapshot["before"] = try await get("devices")
      saved = try plan("load").saved ?? []
      stage = .address
    } catch {
      interrupt(error, "Check that the supported Apple TV plugin is enabled, running and ready on this Hub.")
    }
  }
  func use(_ item: Saved) {
    guard !busy, stage == .address, saved.contains(item) else { return }
    host = item.host
    port = item.port == 0 ? "" : String(item.port)
    snapshot["host"] = host
    snapshot["port"] = port
    snapshot["reuse"] = true
    do { try review() } catch { interrupt(error, "Refresh the saved Apple TV and try again.") }
  }
  private func review() throws {
    let reply = try plan("review")
    if reply.needsCode == true { stage = .code; return }
    guard let rows = reply.options, let first = rows.first else { throw HubError.invalidResponse }
    options = rows
    choice = rows.first { $0.kind == "use" || $0.kind == "new" } ?? first
    stage = .review
  }
  func pair() async {
    guard !busy, stage == .address || (stage == .code && validCode) else { return }
    let submitted = stage == .code
    error = nil
    busy = true
    defer { busy = false; pin = "" }
    if !submitted {
      snapshot["host"] = host.trimmingCharacters(in: .whitespacesAndNewlines)
      snapshot["port"] = port.trimmingCharacters(in: .whitespacesAndNewlines)
    }
    do {
      let request = try await checked(submitted ? "pin" : "start", submitted ? ["code":pin] : [:])
      pin = ""
      let answer: JSON
      do { answer = try await send(request, allowing: ["pair"]) }
      catch {
        interrupt(error, "Pairing unconfirmed. Check the TV and refresh before requesting another code.")
        return
      }
      snapshot["answer"] = answer
      snapshot["submitted"] = submitted
      try review()
    } catch {
      // Local planner validation is safe to display. Do not echo a Hub response.
      if let local = error as? PlannerError, !submitted, snapshot["answer"] == nil {
        self.error = local.reason
      } else {
        interrupt(error, "Check your Hub, address and pairing code. Refresh before pairing again.")
      }
    }
  }
  func save() async {
    guard !busy, stage == .review, let choice, options.contains(choice) else { return }
    busy = true
    defer { busy = false }
    error = nil
    var attempted = false
    do {
      snapshot["choice"] = try JSONSerialization.jsonObject(with: JSONEncoder().encode(choice))
      snapshot["name"] = name
      var result = try await checked("save")
      if result.checkOnly != true {
        attempted = true
        snapshot["receipt"] = try await send(result, allowing: ["new", "update"])
      }
      result = try await checked("verify")
      if result.confirmed != true {
        attempted = true
        snapshot["hideReceipt"] = try await send(result, allowing: ["update"])
        result = try await checked("finish")
      }
      guard result.confirmed == true else { throw HubError.invalidResponse }
      snapshot.removeAll()
      stage = .done
    } catch {
      interrupt(error, attempted
        ? "Save unconfirmed. Refresh devices to check what was saved before trying again."
        : "Couldn’t verify this Hub, plugin and device list. Refresh before saving.")
    }
  }
}

struct AppleTVSetup: View {
  @Environment(\.dismiss) private var dismiss
  let hubName: String
  @State private var setup: TelevisionSetup
  @State private var confirming = false
  @MainActor init(hubName: String, exchange: @escaping TelevisionSetup.Exchange) {
    self.hubName = hubName
    _setup = State(initialValue: TelevisionSetup(exchange: exchange))
  }
  var body: some View {
    @Bindable var setup = setup
    VStack(spacing: 0) {
      PluginSheetHeader(symbol: "appletv", title: "Set up Apple TV", subtitle: hubName, busy: setup.busy)
      Form {
        if let error = setup.error { Section { PluginNote(text: error) } }
        switch setup.stage {
        case .loading: Section { Text("Checking your devices…").foregroundStyle(.secondary) }
        case .address:
          if !setup.saved.isEmpty {
            Section("Already paired") {
              ForEach(setup.saved, id: \.self) { saved in
                Button { setup.use(saved) } label: {
                  HStack {
                    Label(saved.name, systemImage: "appletv")
                    Spacer()
                    Text(saved.address).foregroundStyle(.secondary)
                    Image(systemName: "chevron.forward").foregroundStyle(.tertiary).accessibilityHidden(true)
                  }.contentShape(Rectangle())
                }.buttonStyle(.plain)
              }
            }
          }
          Section {
            TextField("Address", text: $setup.host, prompt: Text("IP address or host name"))
            TextField("Port", text: $setup.port, prompt: Text("Automatic"))
          } header: {
            Text("Pair over Wi-Fi")
          } footer: {
            PluginFooter("Wake your Apple TV. Its address is in Settings → Network.")
          }
        case .code:
          Section {
            SecureField("Code", text: $setup.pin, prompt: Text("Four digits")).monospacedDigit()
              .accessibilityLabel("Four-digit Apple TV pairing code")
          } header: {
            Text("Enter the code shown on Apple TV")
          } footer: {
            PluginFooter(setup.host)
          }
        case .review:
          Section {
            ForEach(setup.options.indices, id: \.self) { i in
              let option = setup.options[i]
              Button { setup.choice = option } label: {
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                  Image(systemName: setup.choice == option ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(setup.choice == option ? Color.accentColor : .secondary)
                  VStack(alignment: .leading, spacing: 3) {
                    Text(option.title).fontWeight(.medium)
                    Text(option.detail).interfaceFont(.callout).foregroundStyle(.secondary)
                      .fixedSize(horizontal: false, vertical: true)
                  }
                  Spacer()
                }.padding(.vertical, 2).contentShape(Rectangle())
              }.buttonStyle(.plain).accessibilityAddTraits(setup.choice == option ? .isSelected : [])
            }
          } header: {
            Text("Choose how Apple TV appears")
          } footer: {
            PluginFooter(setup.host)
          }
          if setup.choice?.kind == "new" {
            Section { TextField("Name", text: $setup.name, prompt: Text("Required")) }
          }
        case .done:
          Section {
            PluginNote(
              text: "Apple TV is ready on \(hubName). Open Devices to control it or add it to an activity.",
              symbol: "checkmark.circle.fill", tint: .green)
          }
        case .interrupted: EmptyView()
        }
      }.formStyle(.grouped).scrollContentBackground(.hidden)
      Divider()
      HStack {
        Button(setup.stage == .done ? "Done" : "Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Spacer()
        Group {
          switch setup.stage {
          case .address:
            Button("Request code") { Task { await setup.pair() } }
              .disabled(setup.host.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
          case .code:
            Button("Pair") { Task { await setup.pair() } }.disabled(!setup.validCode)
          case .review:
            Button("Review changes") { confirming = true }
              .disabled(setup.choice?.kind == "new" && setup.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
          case .interrupted:
            Button("Refresh devices") { Task { await setup.load() } }
          default: EmptyView()
          }
        }.keyboardShortcut(.defaultAction)
      }.padding(16)
    }.interfaceSheet(width: 500, height: 480).disabled(setup.busy).interactiveDismissDisabled(setup.busy)
      .task { await setup.load() }
      .alert(setup.choice?.title ?? "Save Apple TV", isPresented: $confirming) {
        Button("Cancel", role: .cancel) {}
        Button("Save") { Task { await setup.save() } }
      } message: { Text(setup.choice?.detail ?? "") }
  }
}
#endif
