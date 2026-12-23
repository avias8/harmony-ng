import SwiftUI
import UniformTypeIdentifiers

private enum Page: String {
  case start = "Device library"
  case brands = "Find a brand"
  case models = "Choose a model"
  case finder = "Remote Finder"
  case existing = "Your devices"
  case commands = "Review commands"
  case update = "Find new buttons"
  case activities = "Activities"
  case review = "Review changes"
  case done = "Saved to Hub"
  case stopped = "Check your Hub"

  var title: String {
    #if os(macOS)
      switch self {
      case .start: return "Device Library"
      case .brands: return "Find a Brand"
      case .models: return "Choose a Model"
      case .existing: return "Your Devices"
      case .commands: return "Review Commands"
      case .update: return "Find New Buttons"
      case .review: return "Review Changes"
      case .stopped: return "Check Your Hub"
      default: break
      }
    #endif
    return rawValue
  }
}

public struct DeviceLibraryView: View {
  @Environment(\.interfaceScale) private var scale
  private let hub: LibraryHub
  private let readyWare: (any ReadyWareCatalog)?
  @State private var finderQuery = ""
  @State private var results = Results.idle
  private let close: () -> Void
  @State private var cached = false
  private var archive: Archive { Archive(onCached: { cached = true }) }
  @Environment(\.openURL) private var openURL
  @State private var page = Page.start
  @State private var history = [Page]()
  @State private var busy = ""
  @State private var problem = ""
  @State private var devices = [Equipment]()
  @State private var scenes = [Scene]()
  @State private var plan = Plan()
  @State private var profile: Profile?
  @State private var selected = Set<String>()
  @State private var query = ""
  @State private var brands = [Entry]()
  @State private var models = [Entry]()
  @State private var brand: Entry?
  @State private var edition = ""
  @State private var source = ""
  @State private var importing = false
  @State private var limit = 40
  @State private var failure = ""
  @State private var updating: Equipment?
  @State private var choosingUpdate = false

  #if DEBUG && os(macOS)
    /// Opens on Remote Finder with these results, or on the devices of this Hub, for pictures.
    public enum Preview { case finder(String), devices, review(String) }
    private var preview: Preview?
    public func showing(_ preview: Preview) -> Self {
      var copy = self
      copy.preview = preview
      return copy
    }
    private func openPreview() async {
      switch preview {
      case .finder(let text):
        openFinder(text)
        searchFinder()
      case .devices: browseDevices(forUpdate: false)
      case .review(let text):
        guard let readyWare, let match = try? await ReadyWare.matches(text, in: readyWare).first,
          let record = try? await ReadyWare.profile(for: match, in: readyWare)
        else { return }
        try? await prepare(record, match.plan, "Sample · \(match.name)")
      case nil: break
      }
    }
  #endif

  public init(
    request: @escaping LibraryRequest, readyWare: (any ReadyWareCatalog)? = nil,
    close: @escaping () -> Void
  ) {
    self.readyWare = readyWare
    hub = LibraryHub(request: request)
    self.close = close
  }

  private var saving: Bool { page == .review && !busy.isEmpty }
  private var complete: Bool { page == .done || page == .stopped }
  private var available: [Signal] {
    profile?.missing(from: plan.target) ?? []
  }
  #if os(macOS)
    // The Mac app follows the system’s appearance and accent.
    private var accent: Color { .accentColor }
    private let gold = Color.orange
    private let plain = Color.gray
    private let green = Color.green
    private let card = Color.primary.opacity(0.045)
  #else
    // The iPhone app’s colors, from gpui-ios/src/theme.rs.
    private var accent: Color { Color(red: 0x38 / 255, green: 0xBD / 255, blue: 0xF8 / 255) }
    private var plain: Color { accent }
    private let gold = Color(red: 0xFB / 255, green: 0xBF / 255, blue: 0x24 / 255)
    private let green = Color.mint
    private let ink = Color(red: 0x08 / 255, green: 0x0B / 255, blue: 0x12 / 255)
    private let card = Color(red: 0x14 / 255, green: 0x1B / 255, blue: 0x28 / 255)
  #endif

  public var body: some View {
    #if DEBUG && os(macOS)
      main.task { await openPreview() }
    #else
      main
    #endif
  }
  private var main: some View {
    layout.fileImporter(isPresented: $importing, allowedContentTypes: [.json]) { result in
      if case .failure(let error) = result, (error as NSError).code == NSUserCancelledError {
        return
      }
      run("Reading infrared commands…") {
        cached = false
        let url = try result.get()
        let profile = try await Task.detached { try ReadyWare.read(url) }.value
        let title = url.deletingPathExtension().lastPathComponent.replacingOccurrences(
          of: "_harmonyng", with: ""
        ).replacingOccurrences(of: "_", with: " ")
        try await prepare(profile, Plan(name: title), "ReadyWare · \(url.lastPathComponent)")
      }
    }
    .alert(
      "Device library",
      isPresented: Binding(get: { !problem.isEmpty }, set: { if !$0 { problem = "" } })
    ) {
      Button("OK") { problem = "" }
    } message: {
      Text(problem)
    }
  }
  private func back() {
    page = history.removeLast()
    resetSearch()
  }
  @ViewBuilder private var content: some View {
    if cached && [.brands, .models, .commands, .review].contains(page) {
      Label(
        "Using cached archive data. Reopen the archive online to check for newer codes.",
        systemImage: "wifi.slash"
      )
      .interfaceFont(.callout).foregroundColor(gold)
    }
    switch page {
    case .start: landing
    case .brands, .models: catalog
    case .finder: finder
    case .commands: commands
    case .existing: existing
    case .update: update
    case .activities: activities
    case .review, .done, .stopped: summary
    }
  }
  #if os(macOS)
  private var layout: some View {
    VStack(spacing: 0) {
      HStack(spacing: 10) {
        if !history.isEmpty && !complete {
          Button("Back", systemImage: "chevron.left", action: back).labelStyle(.iconOnly)
            .disabled(!busy.isEmpty).keyboardShortcut("[")
        }
        LibraryHeader(title: page.title, symbol: "books.vertical.fill")
      }.padding(.horizontal, 20).padding(.top, 20).padding(.bottom, 14)
      ScrollView {
        VStack(alignment: .leading, spacing: 14) { content }
          .frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 20).padding(.bottom, 20)
      }.id(page).disabled(!busy.isEmpty)
      Divider()
      HStack(spacing: 8) {
        if !busy.isEmpty {
          ProgressView().controlSize(.small)
          Text(busy).foregroundStyle(.secondary).lineLimit(1)
        }
        Spacer()
        if complete {
          Button("Done", action: close).keyboardShortcut(.defaultAction)
        } else {
          // Only the last steps hold something that can be cancelled.
          Button(page == .commands || page == .review ? "Cancel" : "Close", action: close).keyboardShortcut(.cancelAction).disabled(saving)
          footer.disabled(!busy.isEmpty)
        }
      }.padding(16)
    }.interactiveDismissDisabled()
  }
  #else
  private var layout: some View {
    VStack(spacing: 0) {
      HStack {
        if !history.isEmpty && !complete {
          Button(action: back) {
            Label("Back", systemImage: "chevron.left")
          }.disabled(!busy.isEmpty)
        }
        Spacer()
        Button(complete ? "Done" : "Cancel", action: close).disabled(saving)
      }.foregroundColor(accent).padding(.horizontal, 22).frame(minHeight: 46)
      ScrollView {
        VStack(alignment: .leading, spacing: 16) {
          Text(page.rawValue).interfaceFont(.largeTitle, .bold)
          content
        }.frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 20).padding(
          .bottom, 24)
      }.id(page).disabled(!busy.isEmpty)
      if !busy.isEmpty {
        HStack {
          ProgressView()
          Text(busy)
        }.padding()
      } else if !complete {
        footer.padding(.horizontal, 20).padding(.bottom, 14)
      }
    }
    .frame(maxWidth: scale(680), maxHeight: .infinity)
    .frame(maxWidth: .infinity)
    .background(ink.ignoresSafeArea())
    .foregroundColor(.white).tint(accent).buttonStyle(.plain)
    .environment(\.colorScheme, .dark)
    .interactiveDismissDisabled()
  }
  #endif

  private func resetSearch() {
    query = ""
    limit = 40
  }
  private func go(_ next: Page) {
    history.append(page)
    page = next
    resetSearch()
  }
  private func run(_ message: String, _ action: @escaping @MainActor () async throws -> Void) {
    guard busy.isEmpty else { return }
    busy = message
    Task { @MainActor in
      defer { busy = "" }
      do { try await action() } catch { problem = explain(error) }
    }
  }
  private func refresh() {
    run("Checking the archive…") {
      cached = false
      (edition, brands) = try await archive.index()
      if page != .brands {
        if let item = updating, !item.brand.searchKey.isEmpty {
          let matches = brands.filter { $0.key == item.brand.searchKey }
          if matches.count == 1 {
            brand = matches[0]
            models = try await archive.models(matches[0])
            go(.models)
            query = item.model
            return
          }
        }
        go(.brands)
        query = updating?.brand ?? ""
      }
    }
  }
  private func prepare(_ profile: Profile?, _ initial: Plan, _ origin: String) async throws {
    let inventory = try await hub.devices()
    let current = try await hub.activities()
    devices = inventory
    scenes = current
    plan = initial
    source = origin
    self.profile = profile
    if let updating, profile != nil {
      guard let current = inventory.first(where: { updating.sameDevice($0) && $0.infrared }) else {
        throw LibraryError("The device changed. Reopen the library to refresh it.")
      }
      destination(current)
    } else {
      selected = Set(profile?.commands.map(\.name) ?? [])
    }
    go(profile == nil ? .existing : .commands)
  }
  private func destination(_ item: Equipment?) {
    plan.target = item
    plan.changes = []
    selected = Set(available.map(\.name))
  }

  private var landing: some View {
    Group {
      #if os(macOS)
      hint("Choose a source, preview its infrared buttons and decide where to use them.")
      #else
      VStack(alignment: .leading, spacing: 14) {
        HStack(spacing: 10) {
          Image(systemName: "tv")
          Image(systemName: "hifispeaker.2")
          Image(systemName: "av.remote")
          Spacer()
          Image(systemName: "waveform")
        }.interfaceFont(.title).foregroundColor(accent)
        Text("Find your remote").interfaceFont(.title, .bold)
        hint("Choose a source, preview its infrared buttons and decide where to use them.")
      }.padding(21).background(
        LinearGradient(
          colors: [
            Color(red: 0.07, green: 0.31, blue: 0.39), Color(red: 0.12, green: 0.16, blue: 0.30),
          ], startPoint: .topLeading, endPoint: .bottomTrailing),
        in: RoundedRectangle(cornerRadius: 22))
      #endif
      caption("Add or update")
      rows {
      tile("Harmony IR Archive", "Browse by brand and model", "books.vertical.fill", accent) {
        updating = nil
        refresh()
      }
      tile(
        "ReadyWare",
        readyWare?.sampleHint == nil
          ? "Search Remote Finder or import " + word("a file", "JSON") : "Search sample remotes or import " + word("a file", "JSON"),
        "magnifyingglass", gold
      ) {
        updating = nil
        openFinder()
      }
      }
      caption("On this Hub")
      rows {
      tile("Manage activities", "Change where a device appears", "square.stack.3d.up.fill", green) {
        browseDevices(forUpdate: false)
      }
      tile(
        "Check for new buttons", word("Find buttons missing from a device", "Compare a saved IR device with a new profile"),
        "arrow.triangle.2.circlepath", .purple
      ) {
        browseDevices(forUpdate: true)
      }
      }
      hint(
        "Updates are optional. Import a newer profile into an existing IR device to add missing buttons and keep your learned commands."
      )
    }
  }

  private var catalog: some View {
    let isBrand = page == .brands
    let items = Entry.matches(isBrand ? brands : models, query)
    let kind = isBrand ? "brand" : "model"
    return Group {
      HStack {
        hint(isBrand ? "Harmony archive · \(edition)" : "\(brand?.name ?? "") · \(edition)")
        Spacer()
        Button {
          if isBrand { refresh() } else if let brand { load(brand) }
        } label: {
          Image(systemName: "arrow.clockwise").foregroundColor(accent)
            .frame(width: Self.target, height: Self.target)
        }.accessibilityLabel("Refresh")
      }
      search(isBrand ? "Search brands" : "Enter model number")
      caption("\(items.count.formatted()) \(kind)\(items.count == 1 ? "" : "s")")
      if items.isEmpty {
        rows {
          tile("Try ReadyWare", "Search for this device online", "magnifyingglass", gold) {
            let phrase = [isBrand ? "" : brand?.name ?? "", query].joined(separator: " ").trimmed
            openFinder(phrase)
          }
        }
      }
      LazyVStack(spacing: Self.rowSpacing) {
        ForEach(items.prefix(limit)) { item in
          tile(item.name, item.detail, isBrand ? "building.2" : "av.remote", plain) {
            if isBrand {
              load(item)
            } else if let brand {
              run("Looking up \(item.name)…") {
                let record = try await archive.profile(brand, item)
                try await prepare(
                  record,
                  Plan(name: "\(brand.name) \(item.name)", brand: brand.name, model: item.name),
                  "Harmony archive · \(edition) · \(item.detail)")
              }
            }
          }
        }
      }.modifier(RowCard())
      Group {
        if items.count > limit { primary("Show more") { limit += 40 } }
        if !items.isEmpty && !isBrand && !query.isEmpty {
          Button(word("Search This Model in ReadyWare", "Search this model in ReadyWare")) {
            let phrase = [brand?.name ?? "", query].joined(separator: " ").trimmed
            openFinder(phrase)
          }.foregroundColor(gold).padding()
        }
      }
    }
  }

  private func load(_ item: Entry) {
    run("Finding \(item.name) models…") {
      models = try await archive.models(item)
      brand = item
      if page != .models {
        go(.models)
        query = updating?.model ?? ""
      }
    }
  }

  private enum Results {
    case idle
    case loading(UUID)
    case found([ReadyWareMatch])
    case failed
    var requestID: UUID? {
      if case .loading(let id) = self { return id }
      return nil
    }
  }

  private func openFinder(_ phrase: String = "") {
    cached = false
    finderQuery = phrase
    results = .idle
    go(.finder)
  }

  private func searchFinder() {
    guard readyWare != nil, !finderQuery.trimmed.isEmpty else { return }
    results = .loading(UUID())
  }

  @ViewBuilder private var finder: some View {
    HStack {
      Label("READYWARE", systemImage: "waveform").interfaceFont(.headline)
        .foregroundColor(Self.quiet ? nil : gold)
      Spacer()
      Link("readyware.net ↗", destination: URL(string: "https://readyware.net/")!)
    }
    if let readyWare {
      hint(readyWare.sampleHint ?? "Search for an infrared remote by brand, model or device type.")
    } else {
      hint("Search READYWARE in your browser, then import the HarmonyNG export here.")
    }
    #if os(macOS)
    HStack(spacing: 8) {
      finderField
      if readyWare != nil { finderButton }
    }
    #else
    finderField
    if readyWare != nil { finderButton }
    #endif
    if let readyWare {
      finderResults(readyWare)
      caption("More ways to add a remote")
    }
    rows {
      tile("Open ReadyWare", "Search in your browser with the text above", "safari", gold) {
        openURL(ReadyWare.finder(finderQuery))
      }
    }
    primary(Self.importTitle) { importing = true }
    DisclosureGroup("How to export from Remote Finder") {
      VStack(alignment: .leading, spacing: 8) {
        hint("1. Choose a remote in Finder and open its builder.")
        hint("2. Download the HarmonyNG batch JSON file. A single HarmonyNG command works too.")
        hint("3. Return here and choose \(Self.importTitle). Leave the device ID as it is.")
      }.padding(.top, 8)
    }
    hint("Only infrared commands can be imported. Saved buttons keep their current codes.")
  }
  private var finderField: some View {
    HStack {
      TextField(
        "Brand, model or device type",
        text: Binding(
          get: { finderQuery },
          set: { term in
            if finderQuery != term {
              finderQuery = term
              results = .idle
            }
          })
      )
      .textFieldStyle(.plain).disableAutocorrection(true).submitLabel(.search)
      .onSubmit(searchFinder)
      if !finderQuery.isEmpty {
        Button {
          finderQuery = ""
          results = .idle
        } label: {
          Image(systemName: "xmark.circle.fill")
        }
        .accessibilityLabel("Clear search")
      }
    }.modifier(Box(card: card, radius: 20))
  }
  private var finderButton: some View {
    primary(word("Search", "Search remotes"), action: searchFinder)
      .disabled(finderQuery.trimmed.isEmpty || results.requestID != nil)
      .opacity(finderQuery.trimmed.isEmpty && !Self.quiet ? 0.5 : 1)
  }

  @ViewBuilder private func finderResults(_ catalog: any ReadyWareCatalog) -> some View {
    switch results {
    case .idle:
      EmptyView()
    case .loading(let id):
      ProgressView("Searching remotes…")
        .task(id: id) {
          do {
            let items = try await ReadyWare.matches(finderQuery, in: catalog)
            guard results.requestID == id else { return }
            results = .found(items)
          } catch {
            guard !Task.isCancelled, results.requestID == id else { return }
            results = .failed
          }
        }
    case .failed:
      rows {
        tile(
          "Try again", "Search unavailable. Retry or import a JSON file.", "arrow.clockwise", gold,
          action: searchFinder)
      }
    case .found(let matches):
      if matches.isEmpty {
        Label("No matching IR remotes", systemImage: "magnifyingglass").interfaceFont(.headline)
        hint("Check the model number or try just the brand.")
      } else {
        caption("\(matches.count) \(matches.count == 1 ? "match" : "matches") · infrared")
        rows { ForEach(matches) { item in
          tile(item.name, item.category + " · Preview buttons", "av.remote", gold) {
            run("Loading \(item.name)…") {
              let record: Profile
              do {
                record = try await ReadyWare.profile(for: item, in: catalog)
              } catch let error as LibraryError {
                throw error
              } catch {
                throw LibraryError("Couldn’t load this remote. Try again or import a JSON file.")
              }
              let provider = catalog.sampleHint == nil ? "READYWARE" : "READYWARE sample"
              try await prepare(
                record, item.plan, "\(provider) · \(item.name) · \(item.category)")
            }
          }
        } }
      }
    }
  }

  private func browseDevices(forUpdate: Bool) {
    cached = false
    updating = nil
    choosingUpdate = forUpdate
    run("Reading your Hub…") { try await prepare(nil, Plan(), "On this Hub") }
  }

  @ViewBuilder private var update: some View {
    if let item = updating {
      Text(item.name).interfaceFont(.title2, .bold).foregroundColor(accent)
      hint("\(item.codes.count) saved buttons · Device #\(item.id)")
      rows {
      tile(
        "Check Harmony archive", "Search the latest index by brand and model",
        "books.vertical.fill", accent
      ) {
        refresh()
      }
      tile("Check ReadyWare", "Open Finder or choose a new export", "magnifyingglass", gold) {
        openFinder([item.brand, item.model].joined(separator: " ").trimmed)
      }
      }
      hint(
        "Choose the right model before adding new commands. Existing buttons, including learned codes, are protected."
      )
    }
  }

  /// The Hub’s number for a device, only where two share a name.
  private func tag(_ item: Equipment) -> String {
    !Self.quiet || devices.filter { $0.name == item.name }.count > 1 ? " · #\(item.id)" : ""
  }
  private var existing: some View {
    Group {
      let options = devices.filter { !choosingUpdate || $0.infrared }
      if options.isEmpty {
        hint(
          choosingUpdate
            ? "No standalone IR devices to update." : "Add a device first to use it in activities.")
      }
      rows { ForEach(options) { item in
        let count = scenes.filter { $0.members.contains(item.id) }.count
        tile(item.name, "\(count == 0 ? word("No", "0") : String(count)) \(count == 1 ? "activity" : "activities")" + tag(item), Self.quiet ? deviceSymbol(item.name + " " + item.kind) : "av.remote", plain) {
          if choosingUpdate {
            updating = item
            go(.update)
          } else {
            destination(item)
            go(.activities)
          }
        }
      } }
    }
  }

  private var commands: some View {
    let eligible = devices.filter(\.infrared)
    let choices = available
    return Group {
      hint(source)
      if let updating {
        Label(updating.name, systemImage: "av.remote").interfaceFont(.headline).foregroundColor(accent)
      } else if !eligible.isEmpty {
        caption("Save to")
        #if os(macOS)
        Picker(
          "Save to",
          selection: Binding(
            get: { plan.target?.id ?? "" },
            set: { id in destination(eligible.first { $0.id == id }) })
        ) {
          Text("New device").tag("")
          Divider()
          ForEach(eligible) { item in Text(item.name + tag(item)).tag(item.id) }
        }.labelsHidden().fixedSize()
        #else
        Menu {
          Button("New device") { destination(nil) }
          ForEach(eligible) { item in Button("\(item.name) · #\(item.id)") { destination(item) } }
        } label: {
          HStack {
            Text(plan.target.map { "\($0.name) · #\($0.id)" } ?? "New device")
            Spacer()
            Image(systemName: "chevron.up.chevron.down")
          }.modifier(Box(card: card, radius: 20)).foregroundColor(accent)
        }
        #endif
      }
      if plan.target == nil {
        field("Device name", $plan.name)
        HStack {
          field("Brand", $plan.brand)
          field("Model", $plan.model)
        }
        if devices.contains(where: {
          $0.name.trimmed.lowercased() == plan.name.trimmed.lowercased()
        }) {
          hint(
            "Name already in use. Give this device a unique name or choose the existing device above."
          )
        }
      } else {
        let overlap = (profile?.commands.count ?? 0) - choices.count
        let different = (profile?.commands ?? []).filter { signal in
          guard let saved = plan.target?.codes[signal.name.lowercased()] else { return false }
          return saved != signal.raw
        }
        hint("Keeping \(overlap) matching buttons. Saved codes always take priority.")
        if !different.isEmpty {
          DisclosureGroup("\(different.count) codes differ") {
            Text(different.map(\.name).joined(separator: " · ")).interfaceFont(.callout)
          }
        }
      }
      if let skipped = profile?.skipped, skipped > 0 {
        hint("\(skipped) duplicate or unsupported entries skipped.")
      }
      HStack {
        caption("\(selected.count) of \(choices.count) new buttons")
        Spacer()
        Button(selected.isEmpty ? word("Select All", "Select all") : "Clear") {
          selected = selected.isEmpty ? Set(choices.map(\.name)) : []
        }.foregroundColor(Self.quiet ? nil : accent).frame(minHeight: Self.target)
      }
      if choices.isEmpty { hint("This device already has every button in the profile.") }
      LazyVGrid(columns: [GridItem(.adaptive(minimum: 132), spacing: 8)], spacing: 8) {
        ForEach(choices, id: \.name) { signal in
          Button {
            if !selected.insert(signal.name).inserted { selected.remove(signal.name) }
          } label: {
            HStack {
              mark(selected.contains(signal.name))
              Text(word(words(signal.name), signal.name)).interfaceFont(.callout).fixedSize(horizontal: false, vertical: true)
              Spacer(minLength: 0)
            }.padding(.horizontal, 10).padding(.vertical, Self.pressPadding).frame(minHeight: Self.press)
              .background(card, in: RoundedRectangle(cornerRadius: Self.corner))
              .contentShape(Rectangle())
          }.buttonStyle(.plain)
          .accessibilityLabel(signal.name)
          .accessibilityValue(selected.contains(signal.name) ? "Included" : "Excluded")
        }
      }
    }
  }

  private func member(_ scene: Scene) -> Bool {
    plan.target.map { scene.members.contains($0.id) } ?? false
  }
  private func activityIcon(_ name: String) -> String {
    let key = name.lowercased()
    if key.contains("game") { return "gamecontroller" }
    if key.contains("music") { return "music.note" }
    if key.contains("movie") { return "film" }
    if key.contains("tv") { return "tv" }
    return "rectangle.stack"
  }
  private var activities: some View {
    Group {
      Text(plan.target?.name ?? plan.name).interfaceFont(.title2, .bold).foregroundColor(accent)
      hint(
        "Select the activities that should include this device. Power sequences and remote assignments stay as they are."
      )
      if scenes.isEmpty { hint("You can add this device to an activity later.") }
      ForEach(scenes) { scene in
        let locked = member(scene) && scene.required(plan.target?.id ?? "")
        let changed = plan.changes.contains { $0.id == scene.id }
        let names = scene.members.compactMap { id in devices.first { $0.id == id }?.name }
        Button {
          if changed {
            plan.changes.removeAll { $0.id == scene.id }
          } else {
            plan.changes.append(scene)
          }
        } label: {
          HStack(spacing: 14) {
            Image(systemName: activityIcon(scene.name)).foregroundColor(accent).frame(width: 24)
            VStack(alignment: .leading, spacing: 5) {
              Text(scene.name).interfaceFont(.headline)
              hint(
                locked
                  ? "Required by sequence or number pad"
                  : names.joined(separator: " · ").nonEmpty ?? "No devices")
            }
            Spacer()
            if locked { Image(systemName: "lock.fill") } else { mark(member(scene) != changed) }
          }.modifier(Box(card: card, radius: 20)).contentShape(Rectangle())
        }.buttonStyle(.plain).disabled(locked)
      }
    }
  }

  private var summary: some View {
    Group {
      Image(
        systemName: page == .done
          ? "checkmark.circle.fill" : page == .stopped ? "exclamationmark.triangle" : "av.remote"
      )
      .interfaceFont(.largeTitle).foregroundColor(page == .stopped ? gold : accent)
      Text(plan.target?.name ?? plan.name).interfaceFont(.title, .bold)
      hint(source)
      if page == .stopped {
        Text(failure).foregroundColor(gold)
        hint(
          "Some changes may already be saved. Check Devices and activities first. To finish a partial import, choose that device when reopening the profile."
        )
      } else {
        if !plan.commands.isEmpty {
          Label("\(plan.commands.count) new IR commands", systemImage: "waveform")
          if page == .review {
            hint(
              plan.commands.prefix(8).map(\.name).joined(separator: " · ")
                + (plan.commands.count > 8 ? " …" : ""))
          }
        }
        ForEach(plan.changes) { scene in
          let verb =
            member(scene)
            ? (page == .done ? "Removed from " : "Remove from ")
            : (page == .done ? "Added to " : "Add to ")
          Label(verb + scene.name, systemImage: member(scene) ? "minus.circle" : "plus.circle")
        }
        if plan.changes.isEmpty { hint("No activity changes.") }
        hint(
          page == .done
            ? "Verified on the Hub. Sync your handset in Setup if needed."
            : "Only these changes will be saved. No signals will be sent.")
      }
    }
  }

  @ViewBuilder private var footer: some View {
    if page == .commands {
      let duplicate = devices.contains {
        $0.name.trimmed.lowercased() == plan.name.trimmed.lowercased()
      }
      confirm("Continue", "Activities  →") {
        plan.commands = available.filter { selected.contains($0.name) }
        go(.activities)
      }.disabled(plan.target == nil && (selected.isEmpty || !plan.name.validLabel || duplicate))
    } else if page == .activities {
      confirm(word("Review Changes", "Review changes")) { go(.review) }.disabled(
        plan.commands.isEmpty && plan.changes.isEmpty)
    } else if page == .review {
      confirm(plan.target == nil ? "Add to Hub" : word("Save Changes", "Save changes")) {
        run("Checking your Hub…") {
          do {
            try await hub.apply(plan) { busy = $0 }
            page = .done
          } catch {
            page = .stopped
            failure = explain(error, reaching: "the Hub")
          }
        }
      }
    }
  }

  #if os(macOS)
    private static let target: CGFloat = 24
    private static let quiet = true
    private static let importTitle = "Import Remote File…"
    private static let rowSpacing: CGFloat = 0
    private static let press: CGFloat = 30
    private static let pressPadding: CGFloat = 5
    private static let corner: CGFloat = 8
    private func hint(_ text: String) -> some View {
      Text(text).interfaceFont(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
    }
    private func caption(_ text: String) -> some View {
      Text(text).interfaceFont(.headline).padding(.top, 4).accessibilityAddTraits(.isHeader)
    }
    private func rows(@ViewBuilder _ content: () -> some View) -> some View {
      VStack(spacing: 0, content: content).modifier(RowCard())
    }
    private func confirm(_ text: String, _: String = "", action: @escaping () -> Void) -> some View {
      Button(text, action: action).buttonStyle(.borderedProminent).keyboardShortcut(.defaultAction)
    }
    private func primary(_ text: String, action: @escaping () -> Void) -> some View {
      Button(text, action: action)
    }
    private func tile(
      _ title: String, _ info: String, _ symbol: String, _ color: Color, action: @escaping () -> Void
    ) -> some View {
      Button(action: action) { LibraryRow(title: title, info: info, symbol: symbol, tint: color) }
        .buttonStyle(LibraryRowStyle())
    }
  #else
    private static let target: CGFloat = 44
    private static let quiet = false
    private static let importTitle = "Import JSON"
    private static let rowSpacing: CGFloat = 8
    private static let press: CGFloat = 48
    private static let pressPadding: CGFloat = 8
    private static let corner: CGFloat = 12
    private func hint(_ text: String) -> some View {
      Text(text).interfaceFont(.subheadline).foregroundColor(.white.opacity(0.74)).fixedSize(
        horizontal: false, vertical: true)
    }
    private func caption(_ text: String) -> some View {
      Text(text.uppercased()).tracking(1.3).interfaceFont(.caption, .bold).foregroundColor(accent)
    }
    private func rows<Rows: View>(@ViewBuilder _ content: () -> Rows) -> some View { content() }
    private func confirm(_ text: String, _ touch: String = "", action: @escaping () -> Void) -> some View {
      primary(touch.isEmpty ? text : touch, action: action)
    }
    private func tile(
    _ title: String, _ info: String, _ symbol: String, _ color: Color, action: @escaping () -> Void
    ) -> some View {
      Button(action: action) {
        HStack(spacing: 14) {
          Image(systemName: symbol).interfaceFont(.title3).foregroundColor(color).frame(width: 44, height: 44)
            .background(color.opacity(0.13), in: RoundedRectangle(cornerRadius: 13))
          VStack(alignment: .leading, spacing: 5) {
            Text(title).interfaceFont(.headline)
            hint(info)
          }
          Spacer(minLength: 1)
          Image(systemName: "chevron.right").foregroundColor(.secondary)
        }.multilineTextAlignment(.leading).padding(14).background(
          card, in: RoundedRectangle(cornerRadius: 20))
      }
    }
    private func primary(_ text: String, action: @escaping () -> Void) -> some View {
      Button(action: action) {
        Text(text).interfaceFont(.headline).foregroundColor(ink).frame(maxWidth: .infinity, minHeight: 50)
          .background(accent, in: RoundedRectangle(cornerRadius: 16))
      }
    }
  #endif
  private func mark(_ checked: Bool) -> some View {
    Image(systemName: checked ? "checkmark.circle.fill" : "circle")
      .interfaceFont(.title3).foregroundColor(checked ? accent : .secondary).accessibilityLabel(
        checked ? "Included" : "Excluded")
  }
  private func search(_ title: String) -> some View {
    HStack {
      Image(systemName: "magnifyingglass").foregroundColor(accent)
      TextField(
        title,
        text: Binding(
          get: { query },
          set: {
            query = $0
            limit = 40
          })
      ).textFieldStyle(.plain).disableAutocorrection(true)
      if !query.isEmpty {
        Button {
          query = ""
        } label: {
          Image(systemName: "xmark.circle.fill")
        }.accessibilityLabel("Clear search")
      }
    }.modifier(Box(card: card, radius: 20))
  }
  private func field(_ title: String, _ binding: Binding<String>) -> some View {
    VStack(alignment: .leading, spacing: 5) {
      hint(title)
      #if os(macOS)
        TextField(title, text: binding).textFieldStyle(.roundedBorder).labelsHidden()
      #else
        TextField(title, text: binding).textFieldStyle(.plain).padding(12).background(
          card, in: RoundedRectangle(cornerRadius: 12))
      #endif
    }
  }
}
