#if HNG_INPUT
  import SwiftUI
  import AppleHubKit
  import DeviceLibrary

  enum Shelf: String, Identifiable {
    case devices = "Device Plugins"
    case inputs = "Input Plugins"
    var id: String { rawValue }
  }

  private struct PluginRow: Decodable, Identifiable, Equatable {
    struct Plan: Codable, Equatable {
      let title, route, body: String
    }
    let id, name, detail, state, source: String
    let input, installed: Bool
    let fit, usage: String?
    let blocked, setupReady: Bool?
    let controls: [Plan]?

    // Resource snapshots fluctuate. Only compare the actionable plugin identity.
    static func == (lhs: Self, rhs: Self) -> Bool {
      lhs.id == rhs.id && lhs.name == rhs.name && lhs.detail == rhs.detail &&
        lhs.state == rhs.state && lhs.source == rhs.source && lhs.input == rhs.input &&
        lhs.installed == rhs.installed && lhs.setupReady == rhs.setupReady && lhs.actions == rhs.actions &&
        lhs.controls == rhs.controls
    }
    let actions: [Plan]
  }

  struct PluginShelf: View {
    @Environment(\.interfaceScale) private var scale
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    let api: HubClient
    let shelf: Shelf
    private struct Catalog: Decodable {
      let rows: [PluginRow]
      let bridge: PluginRow?
      let officialCatalog: Bool?
      let storage, memory: String
    }
    private struct Confirm: Identifiable {
      let row: PluginRow
      let plan: PluginRow.Plan
      var id: String { row.id }
    }
    @State private var hubName = "Harmony Hub"
    @State private var expanded: String?
    @State private var pairingHome = false
    @State private var pairingTV = false
    @State private var adding: PluginRow?
    @State private var catalog: Catalog?
    // Keep the original inventory in this sheet only, never in preferences or diagnostics.
    @State private var inventorySnapshot: Data?
    @State private var rows: [PluginRow] = []
    @State private var pending: Confirm?
    @State private var busy = false
    @State private var message: String?
    @State private var done = false
    @State private var hubID: String?
    @State private var offline = false
    init(api: HubClient, shelf: Shelf, expanded: String? = nil) {
      self.api = api
      self.shelf = shelf
      _expanded = State(initialValue: expanded)
    }
    @MainActor private func fetch(_ planned: Confirm? = nil, receipt: Data? = nil) async throws -> [PluginRow] {
      guard api === session.api, session.admin else { throw HubError.unauthorized }
      let status =
        try JSONSerialization.jsonObject(with: await api.equipmentPlugins("status"))
        as? [String: Any]
      guard let id = status?["hub_id"] as? String, !id.isEmpty, id.lowercased() != "unknown",
        hubID == nil || hubID == id, status?["role"] as? String == "admin",
        status?["auth_enabled"] as? Bool == true
      else {
        throw HubError.rejected("Check the Hub and sign in as administrator to manage plugins.")
      }
      hubID = id
      let hub = try await api.equipmentPlugins("plugins")
      let market: Data
      do {
        market = try await api.equipmentPlugins("plugins/marketplace")
        offline = false
      } catch HubError.unauthorized { throw HubError.unauthorized } catch {
        market = Data("{}".utf8)
        offline = true
      }
      let inventory = try JSONSerialization.jsonObject(with: hub) as? [String:Any] ?? [:]
      var system = [String:Any]()
      if inventory["mem_available_kb"] == nil || inventory["mem_total_kb"] == nil {
        do {
          let info = try JSONSerialization.jsonObject(with: await api.equipmentPlugins("system-info")) as? [String:Any]
          if info?["hub_id"] == nil || info?["hub_id"] as? String == id {
            for key in ["mem_total_kb", "mem_available_kb"] { system[key] = info?[key] }
          }
        } catch HubError.unauthorized { throw HubError.unauthorized }
        catch { /* Optional diagnostics. */ }
      }
      guard session.api === api else { throw CancellationError() }
      var request: [String: Any] = [
        "hub": inventory, "system": system,
        "market": try JSONSerialization.jsonObject(with: market)
      ]
      let baseline = try JSONSerialization.data(withJSONObject: request)
      if let planned {
        guard let inventorySnapshot else { throw HubError.invalidResponse }
        var check: [String: Any] = [
          "id": planned.row.id, "phase": receipt == nil ? "preflight" : "readback",
          "before": try JSONSerialization.jsonObject(with: inventorySnapshot),
          "plan": try JSONSerialization.jsonObject(with: JSONEncoder().encode(planned.plan))
        ]
        if let receipt { check["receipt"] = try JSONSerialization.jsonObject(with: receipt) }
        request["check"] = check
      }
      let input = try JSONSerialization.data(withJSONObject: ["catalog": request])
      let snapshot = try JSONDecoder().decode(Catalog.self, from: renderInput(input))
      hubName = status?["hub_name"] as? String ?? "Harmony Hub"
      inventorySnapshot = baseline
      catalog = snapshot
      return snapshot.rows.filter { $0.input == (shelf == .inputs) }
    }
    @MainActor private func refresh(_ confirmed: Confirm? = nil) async {
      guard !busy else { return }
      busy = true
      message = nil
      done = false
      defer { busy = false }
      var sent = false
      do {
        rows = try await fetch(confirmed)
        guard let confirmed else { return }
        let bridgeSelected = shelf == .devices && catalog?.bridge == confirmed.row
        guard session.api === api, session.admin, let hubID,
          (rows.contains(confirmed.row) || bridgeSelected),
          (confirmed.row.actions + (confirmed.row.controls ?? [])).contains(confirmed.plan)
        else {
          throw HubError.rejected("The plugin changed. Review the refreshed list.")
        }
        try Task.checkCancellation()
        sent = true
        let receipt = try await api.writeEquipmentPlugin(
          confirmed.plan.route, unit: hubID, payload: Data(confirmed.plan.body.utf8))
        // A plugin takes a moment to start or stop. Only the reading is repeated.
        var checks = confirmed.row.controls?.contains(confirmed.plan) == true ? 4 : 1
        while true {
          checks -= 1
          do {
            rows = try await fetch(confirmed, receipt: receipt)
            break
          } catch {
            guard checks > 0, error is DecodingError else { throw error }
            try await Task.sleep(for: .seconds(1))
          }
        }
        done = true
        let result = [
          "Stop": "stopped", "Start": "started", "Restart": "restarted", "Turn on": "turned on",
          "Turn off": "turned off", "Remove": "removed",
        ][confirmed.plan.title] ?? "changed"
        message = "\(confirmed.row.name) was \(result). Checked on \(hubName)."
      } catch {
        rows = []
        catalog = nil
        inventorySnapshot = nil
        message =
          sent
          ? "Plugin change unconfirmed. Refresh before trying again."
          : (confirmed != nil && error as? HubError == nil
            ? "Couldn’t verify the plugin. Refresh before trying again." : HubError.message(for: error))
        if session.api === api, error as? HubError == .unauthorized { session.failure(error) }
      }
    }
    private func symbol(_ row: PluginRow) -> String {
      if row.input { return "av.remote.fill" }
      switch row.id {
      case "apple-tv": return "appletv"
      case "harmony-matter": return "house.fill"
      default:
        let look = deviceSymbol(row.id + " " + row.name)
        return look == "av.remote.fill" ? "puzzlepiece.extension.fill" : look
      }
    }
    private func setUp(_ row: PluginRow) {
      switch row.id {
      case "apple-tv": pairingTV = true
      case "harmony-matter": pairingHome = true
      default: adding = row
      }
    }
    private func item(_ row: PluginRow) -> some View {
      let open = expanded == row.id
      return VStack(alignment: .leading, spacing: 10) {
        HStack(spacing: 10) {
          Button {
            expanded = open ? nil : row.id
          } label: {
            HStack(spacing: 10) {
              Tile(symbol: symbol(row), tint: .gray)
              VStack(alignment: .leading, spacing: 2) {
                Text(row.name).fontWeight(.medium)
                HStack(spacing: 5) {
                  if row.installed {
                    Circle().fill(row.state.contains("Running") ? Color.green : .secondary)
                      .frame(width: 6 * scale.text).accessibilityHidden(true)
                  }
                  Text([row.state, row.fit == "Can’t confirm yet" ? "May not fit on this Hub" : row.fit ?? ""].filter { !$0.isEmpty }.joined(separator: " · "))
                    .foregroundStyle(row.blocked == true ? Color.orange : .secondary)
                }.interfaceFont(.callout)
              }
              Spacer()
            }.contentShape(Rectangle())
          }.buttonStyle(.plain).accessibilityHint(open ? "Hide plugin details" : "Show plugin details")
          if row.setupReady == true && !row.input {
            Button(row.id == "harmony-matter" ? "Pair a Home…" : "Set Up…") { setUp(row) }
              .accessibilityLabel(row.id == "harmony-matter" ? "Pair a home" : "Set up \(row.name)")
          }
          ForEach(row.actions.filter { $0.title != "Remove" }, id: \.title) { plan in
            Button(plan.title.capitalized) { pending = Confirm(row: row, plan: plan) }
          }
          Image(systemName: "chevron.down").interfaceFont(.callout, .semibold).foregroundStyle(.tertiary)
            .rotationEffect(.degrees(open ? 180 : 0)).accessibilityHidden(true)
        }
        if open {
          VStack(alignment: .leading, spacing: 10) {
            if row.installed && row.setupReady != true && ["harmony-matter", "apple-tv"].contains(row.id) {
              Text("Check the plugin version, source and status in Hub setup before pairing.")
            }
            if !row.detail.isEmpty { Text(row.detail).foregroundStyle(.primary) }
            if let usage = row.usage, !usage.isEmpty { Text(usage) }
            let remove = row.actions.first { $0.title == "Remove" }
            if row.controls?.isEmpty == false || remove != nil {
              HStack {
                ForEach(row.controls ?? [], id: \.title) { plan in
                  Button(plan.title.capitalized) { pending = Confirm(row: row, plan: plan) }
                }
                Spacer()
                if let remove {
                  Button("Remove…", role: .destructive) { pending = Confirm(row: row, plan: remove) }
                }
              }.padding(.top, 2)
            }
          }.interfaceFont(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            .padding(.leading, 10 + 26 * scale.text)
        }
      }.padding(.vertical, 4)
    }

    @ViewBuilder private func group(_ installed: Bool) -> some View {
      let items = rows.filter { $0.installed == installed }
      if !items.isEmpty {
        Section(installed ? "Installed" : "Available") { ForEach(items) { item($0) } }
      }
    }

    var body: some View {
      VStack(spacing: 0) {
        PluginSheetHeader(
          symbol: shelf == .inputs ? "av.remote.fill" : "puzzlepiece.extension.fill", title: shelf.rawValue,
          subtitle: hubName, busy: busy)
        Form {
          if let message {
            Section {
              PluginNote(
                text: message, symbol: done ? "checkmark.circle.fill" : "exclamationmark.triangle",
                tint: done ? .green : .orange)
            }
          }
          if offline || catalog?.officialCatalog == false {
            Section {
              PluginNote(
                text: "The Hub could not read the official plugin catalog. Check its internet connection and try again. Showing installed plugins.",
                symbol: "wifi.slash", tint: .secondary)
              Button("Try again") { Task { await refresh() } }
            }
          }
          if shelf == .devices, let bridge = catalog?.bridge {
            Section("Smart home") { item(bridge) }
          }
          group(true)
          group(false)
          if rows.isEmpty && !busy && message == nil && (shelf == .inputs || catalog?.bridge == nil) {
            Section { Text("No plugins available for this Hub.").foregroundStyle(.secondary) }
          }
          if let catalog {
            Section {
              LabeledContent("Storage", value: catalog.storage)
              LabeledContent("Memory", value: catalog.memory)
            } header: {
              Text("Hub")
            } footer: {
              PluginFooter(shelf == .inputs
                ? "Open Handsets to pair and map your remote."
                : "Set up adds a device to your Hub. Change its settings later on the device’s page.")
            }.monospacedDigit()
          }
        }.formStyle(.grouped).scrollContentBackground(.hidden)
        Divider()
        HStack {
          if let url = URL(string: "/#/setup/plugins", relativeTo: api.origin) {
            Link("Configure in Hub setup", destination: url.absoluteURL).interfaceFont(.callout)
          }
          Spacer()
          Button("Refresh", systemImage: "arrow.clockwise") { Task { await refresh() } }.labelStyle(.iconOnly)
            .help("Refresh")
          Button("Done") { dismiss() }.keyboardShortcut(.cancelAction)
        }.padding(16)
      }.interfaceSheet(width: 560, height: 620).disabled(busy).interactiveDismissDisabled(busy)
        .task { await refresh() }
        .sheet(isPresented: $pairingTV, onDismiss: {
          Task { await refresh(); if session.api === api { await session.refresh() } }
        }) {
          AppleTVSetup(hubName: hubName) { operation, body in
            guard let hubID, session.api === api, session.admin else { throw CancellationError() }
            do {
              let result = try await api.appleTVEquipment(operation, unit: hubID, body: body)
              guard session.api === api, session.admin else { throw CancellationError() }
              return result
            } catch {
              if session.api === api, error as? HubError == .unauthorized { session.failure(error) }
              throw error
            }
          }
        }
        .sheet(item: $adding, onDismiss: {
          Task { await refresh(); if session.api === api { await session.refresh() } }
        }) { row in
          PluginSetupSheet(
            title: row.name, hubName: hubName,
            setup: PluginSetup(id: row.id, exchange: pluginExchange(session, api, unit: hubID ?? "")))
        }
        .sheet(isPresented: $pairingHome, onDismiss: { Task { await refresh() } }) {
          MatterGuide(request: { route, body in
            guard session.api === api, session.admin, let id = hubID else { throw CancellationError() }
            if let body {
              guard route == "plugins/action",
                try JSONSerialization.jsonObject(with: body) as? [String: String] ==
                  ["id": "harmony-matter", "action": "restart"] else { throw HubError.invalidAddress }
            } else if !["plugins", "status"].contains(route) { throw HubError.invalidAddress }
            let data: Data
            if let body {
              data = try await api.writeEquipmentPlugin(route, unit: id, payload: body)
            } else {
              data = try await api.equipmentPlugins(route)
            }
            guard session.api === api, session.admin else { throw CancellationError() }
            if route == "status" {
              guard (try JSONSerialization.jsonObject(with: data) as? [String: Any])?["hub_id"] as? String == id
                else { throw HubError.invalidResponse }
            }
            return data
          }, close: { pairingHome = false })
        }
        .alert(item: $pending) { item in
          let removing = item.plan.title == "Remove"
          let detail =
            switch item.plan.title {
            case "Remove": "This may delete plugin data. Devices using it must be removed first."
            case "Stop": "Its devices won’t respond until you start it. It also starts when the Hub restarts."
            case "Turn off": "It stops now and won’t start with the Hub. Its settings and pairings stay."
            case "Turn on": "It starts now and every time the Hub starts."
            case "Restart": "Its devices won’t respond for a moment."
            case "Start": "Its devices can be used again."
            default:
              item.plan.body.contains("sha256")
                ? "Only install plugins you trust. Source\n" + item.row.source
                : "Use the plugin already on this Hub."
            }
          let run = {
            Task { await refresh(item) }
            return
          }
          return Alert(
            title: Text(item.plan.title + " " + item.row.name + "?"), message: Text(detail),
            primaryButton: removing
              ? .destructive(Text("Remove"), action: run) : .default(Text(item.plan.title), action: run),
            secondaryButton: .cancel())
        }
    }
  }
#endif
