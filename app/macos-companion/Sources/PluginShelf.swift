#if HNG_INPUT
  import SwiftUI
  import AppleHubKit

  enum Shelf: String, Identifiable {
    case devices = "Device plugins"
    case inputs = "Input plugins"
    var id: String { rawValue }
  }

  private struct PluginRow: Decodable, Identifiable, Equatable {
    struct Plan: Decodable, Equatable {
      let title, route, body: String
    }
    let id, name, detail, state, source: String
    let input: Bool
    let actions: [Plan]
  }

  struct PluginShelf: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    let api: HubClient
    let shelf: Shelf
    private struct Catalog: Decodable {
      let rows: [PluginRow]
    }
    private struct Confirm: Identifiable {
      let row: PluginRow
      let plan: PluginRow.Plan
      var id: String { row.id }
    }
    @State private var rows: [PluginRow] = []
    @State private var pending: Confirm?
    @State private var busy = false
    @State private var message: String?
    @State private var hubID: String?
    @State private var offline = false
    @MainActor private func fetch() async throws -> [PluginRow] {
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
      let input = try JSONSerialization.data(withJSONObject: [
        "catalog": [
          "hub": try JSONSerialization.jsonObject(with: hub),
          "market": try JSONSerialization.jsonObject(with: market),
        ]
      ])
      guard let output = String(decoding: input, as: UTF8.self).withCString(renderInput) else {
        throw HubError.invalidResponse
      }
      defer { free(output) }
      return try JSONDecoder().decode(
        Catalog.self, from: Data(bytes: output, count: strlen(output))
      ).rows.filter { $0.input == (shelf == .inputs) }
    }
    @MainActor private func refresh(_ confirmed: Confirm? = nil) async {
      guard !busy else { return }
      busy = true
      message = nil
      defer { busy = false }
      var sent = false
      do {
        rows = try await fetch()
        guard let confirmed else { return }
        guard session.api === api, rows.contains(confirmed.row),
          confirmed.row.actions.contains(confirmed.plan)
        else {
          throw HubError.rejected("The plugin changed. Review the refreshed list.")
        }
        try Task.checkCancellation()
        sent = true
        _ = try await api.equipmentPlugins(
          confirmed.plan.route, payload: Data(confirmed.plan.body.utf8))
        rows = try await fetch()
        message = "Request processed. Check the updated plugin status below."
      } catch {
        rows = []
        message =
          sent
          ? "Plugin change unconfirmed. Refresh before trying again." : HubError.message(for: error)
        if session.api === api, error as? HubError == .unauthorized { session.failure(error) }
      }
    }
    var body: some View {
      VStack(alignment: .leading, spacing: 14) {
        HStack {
          Text(shelf.rawValue).font(.title.bold())
          Spacer()
          if busy { ProgressView().controlSize(.small) }
          Button("Refresh") { Task { await refresh() } }
          Button("Done") { dismiss() }.keyboardShortcut(.cancelAction)
        }
        Text(
          shelf == .inputs
            ? "After enabling the plugin, open Handsets to pair and map your remote."
            : "Use Hub setup to configure network devices. For Apple TV, pair and combine with an existing infrared device in Harmony-NG Setup."
        ).foregroundStyle(.secondary)
        if let url = URL(string: "/#/setup/plugins", relativeTo: api.origin) {
          Link("Configure in Hub setup ↗", destination: url.absoluteURL)
        }
        if let message { Text(message).foregroundStyle(.orange) }
        if offline {
          Text("Marketplace unavailable. Showing built-in and installed plugins.").font(.caption)
        }
        ScrollView {
          if rows.isEmpty && !busy && message == nil { Text("No plugins available for this Hub.") }
          ForEach(rows) { row in
            HStack(alignment: .top, spacing: 14) {
              Image(systemName: row.input ? "av.remote" : "tv").font(.title).foregroundStyle(ice)
              VStack(alignment: .leading, spacing: 6) {
                Text(row.name).font(.headline)
                if !row.state.isEmpty { Text(row.state).foregroundStyle(.secondary) }
                Text(row.detail).fixedSize(horizontal: false, vertical: true)
                HStack {
                  ForEach(row.actions, id: \.title) { plan in
                    Button(plan.title, role: plan.title == "Remove" ? .destructive : nil) {
                      pending = Confirm(row: row, plan: plan)
                    }
                  }
                }
              }
              Spacer()
            }.padding().background(.quaternary, in: RoundedRectangle(cornerRadius: 16))
          }
        }
      }.padding(24).frame(width: 560, height: 620).disabled(busy).interactiveDismissDisabled(busy)
        .task { await refresh() }
        .alert(item: $pending) { item in
          let removing = item.plan.title == "Remove"
          let detail =
            removing
            ? "This may delete plugin data. Devices using it must be removed first."
            : (item.plan.body.contains("sha256")
              ? "Only install plugins you trust. Source\n" + item.row.source
              : "Use the bundled Hub plugin.")
          let run = {
            Task { await refresh(item) }
            return
          }
          return Alert(
            title: Text(item.plan.title + " · " + item.row.name + "?"), message: Text(detail),
            primaryButton: removing
              ? .destructive(Text("Remove"), action: run) : .default(Text("Continue"), action: run),
            secondaryButton: .cancel())
        }
    }
  }
#endif
