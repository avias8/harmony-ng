import AppleHubKit
import Security
import SwiftUI

final class Discovery: NSObject, ObservableObject, NetServiceBrowserDelegate, NetServiceDelegate {
  @Published var results = [String: String]()
  private let browser = NetServiceBrowser()
  private var services = [NetService]()

  func start() {
    browser.delegate = self
    browser.searchForServices(ofType: "_harmony-ng._tcp.", inDomain: "local.")
  }
  func stop() {
    browser.stop()
    services.forEach { $0.stop() }
    services.removeAll()
    results.removeAll()
  }
  func netServiceBrowser(
    _ browser: NetServiceBrowser, didFind service: NetService, moreComing: Bool
  ) {
    services.append(service)
    service.delegate = self
    service.resolve(withTimeout: 6)
  }
  func netServiceBrowser(
    _ browser: NetServiceBrowser, didRemove service: NetService, moreComing: Bool
  ) {
    services.removeAll { $0 == service }
    results[service.name] = nil
  }
  func netServiceDidResolveAddress(_ sender: NetService) {
    if let host = sender.hostName, services.contains(sender) {
      results[sender.name] =
        "http://" + host.trimmingCharacters(in: CharacterSet(charactersIn: ".")) + ":\(sender.port)"
    }
  }
}

func activityIcon(_ name: String) -> String {
  for (key, symbol) in [
    ("game", "gamecontroller.fill"), ("music", "music.note"), ("movie", "film"),
    ("apple", "appletv.fill"), ("radio", "radio.fill"), ("listen", "headphones"),
    ("sport", "soccerball"), ("blu-ray", "opticaldisc"),
  ] {
    if name.lowercased().contains(key) { return symbol }
  }
  return "tv.fill"
}

func deviceIcon(_ name: String) -> String {
  let text = name.lowercased()
  if ["audio", "receiver", "sound", "speaker"].contains(where: text.contains) {
    return "hifispeaker.2.fill"
  }
  if text.contains("apple") { return "appletv.fill" }
  if text.contains("tv") || text.contains("television") { return "tv.fill" }
  if text.contains("bluetooth") { return "dot.radiowaves.left.and.right" }
  return "cpu"
}

enum Vault {
  static func query(_ origin: String) -> [String: Any] {
    [
      kSecClass as String: kSecClassGenericPassword,
      kSecAttrService as String: "org.harmony-ng.MacCompanion.session",
      kSecAttrAccount as String: origin,
    ]
  }
  static func read(_ origin: String) -> String? {
    var q = query(origin)
    q[kSecReturnData as String] = true
    var result: CFTypeRef?
    guard SecItemCopyMatching(q as CFDictionary, &result) == errSecSuccess,
      let data = result as? Data
    else { return nil }
    return String(data: data, encoding: .utf8)
  }
  @discardableResult static func store(_ token: String?, at origin: String) -> Bool {
    var q = query(origin)
    let status = SecItemDelete(q as CFDictionary)
    guard let token else { return status == errSecSuccess || status == errSecItemNotFound }
    q[kSecValueData as String] = Data(token.utf8)
    q[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
    return SecItemAdd(q as CFDictionary, nil) == errSecSuccess
  }
}

enum Page: Hashable {
  case live
  case activity(String)
  case device(String)
  case handsets
}
enum Draft: Identifiable {
  case activity(Activity?)
  case device(Device)
  var id: String {
    switch self {
    case .activity(let a): return "a" + (a?.id ?? "")
    case .device(let d): return "d" + d.id
    }
  }
}
enum Action {
  case start(String)
  case off
  case key(Command)
  case direct(String, DeviceCommand)
  case pair
}

@Observable @MainActor final class Session {
  var hub: HubStatus?
  var api: HubClient?
  var address = ""
  @ObservationIgnored private var usesSavedGrant = false
  var login = false
  private var pickerRAM = UserDefaults.standard.dictionary(forKey: "recentHubRAM") as? [String: String] ?? [:]
  func ramLabel(for origin: String) -> String {
    guard recent.contains(origin), let label = pickerRAM[origin],
      ["32 MB RAM", "64 MB RAM"].contains(label) else { return "RAM unknown" }
    return label
  }
  private func updateRAM(_ origin: String, _ label: String?) {
    guard !ephemeral else { return }
    var updated = pickerRAM.filter { recent.contains($0.key) }
    updated[origin] = label
    if updated != pickerRAM {
      pickerRAM = updated
      UserDefaults.standard.set(updated, forKey: "recentHubRAM")
    }
  }
  var recent = UserDefaults.standard.stringArray(forKey: "recent") ?? []
  var activities = [Activity]()
  var devices = [Device]()
  var current: ActivityState? {
    didSet {
      if oldValue?.id != current?.id || current?.state != 2 { sleepUntil = nil }
      if current?.transitioning != true { progress = "" }
    }
  }
  private(set) var sleepUntil: Date?
  @ObservationIgnored private var activityRevision: UInt64 = 0
  var sleepSummary: String {
    guard let seconds = sleepUntil?.timeIntervalSinceNow, seconds > 0 else { return "" }
    return " • Sleep in \(Int(ceil(seconds / 60))) min"
  }
  var remotes = [Remote]()
  var bluetooth: BluetoothStatus?
  var rfProblem: String?
  var btProblem: String?
  var map = RemoteMapping()
  var mappedSlot: Int?
  var online = false
  var busy = false
  var message: String?
  @ObservationIgnored private var accessGeneration = 0
  @ObservationIgnored private(set) var logoutTask: Task<Void, Never>?
  var feedback = ""
  var progress = ""
  var listening = false
  var reported = [String: String]()
  @ObservationIgnored private var releases = [Int: Task<Void, Never>]()
  var pressed = [Int: String]()
  var lastButton = [Int: String]()
  var selection: Page? = .live
  var draft: Draft?
  var search = ""
  @ObservationIgnored var liveTask: Task<Void, Never>?
  var active: Activity? { activities.first { $0.id == current?.id } }
  var admin: Bool { hub?.isAdmin == true }
  var canControl: Bool { online && !busy && draft == nil && current?.transitioning == false }
  let ephemeral: Bool
  let fixturePort: Int
  init(
    ephemeral: Bool = ProcessInfo.processInfo.arguments.contains("-fixture"),
    fixturePort: Int = 18189
  ) {
    self.fixturePort = fixturePort
    self.ephemeral = ephemeral
    if ephemeral { recent = [] }
  }
  func forget(_ origin: String) {
    if !ephemeral && !Vault.store(nil, at: origin) {
      message = "Couldn’t remove this session from Keychain."
      return
    }
    recent.removeAll { $0 == origin }
    updateRAM(origin, nil)
    if address == origin { address = "" }
    if !ephemeral { UserDefaults.standard.set(recent, forKey: "recent") }
  }
  func connect(_ host: String, user: String = "", password: String = "", remember: Bool = false)
    async
  {
    guard !busy, hub == nil else { return }
    accessGeneration += 1
    busy = true
    message = nil
    defer { busy = false }
    var restoring = false
    do {
      let client = try HubClient(address: host)
      let origin = client.origin.absoluteString
      if ephemeral && origin != "http://127.0.0.1:\(fixturePort)" { throw HubError.invalidAddress }
      address = origin
      if login {
        try await client.login(username: user, password: password)
      } else if recent.contains(origin), !ephemeral, let token = Vault.read(origin) {
        restoring = true
        await client.resumeSession(token: token)
      }
      try await reload(client)
      api = client
      usesSavedGrant = restoring
      if !ephemeral {
        if login && remember, let token = await client.sessionToken() {
          usesSavedGrant = Vault.store(token, at: origin)
          if !usesSavedGrant { message = "Connected for now. Keychain couldn’t save this session." }
        }
        recent = Array(([origin] + recent.filter { $0 != origin }).prefix(10))
        UserDefaults.standard.set(recent, forKey: "recent")
        updateRAM(origin, hub?.ramLabel)
      }
      login = false
      selection = .live
      search = ""
      liveTask = Task { await follow() }
    } catch HubError.unauthorized {
      if restoring {
        Vault.store(nil, at: address)
        message = HubError.unauthorized.localizedDescription
      }
      if login { message = "Sign-in failed. Check your Hub credentials." }
      login = true
    } catch { message = HubError.message(for: error) }
  }
  func leave(signOut: Bool = false) {
    guard !busy, draft == nil else { return }
    message = nil
    accessGeneration += 1
    if signOut {
      forget(address)
      if let old = api {
        let generation = accessGeneration
        logoutTask = Task { [weak self] in
          do {
            try await old.logout()
          } catch {
            // A late result belongs to the departed account, even after reopening the same Hub.
            guard let self, self.accessGeneration == generation else { return }
            let warning = "The Hub didn’t confirm sign-out. Access may still be active."
            self.message = (self.message ?? "Signed out here.") + " " + warning
          }
        }
      }
    }
    api = nil
    usesSavedGrant = false
    hub = nil
    online = false
    current = nil
    activities = []
    devices = []
    remotes = []
    bluetooth = nil
    feedback = ""
    reported = [:]
    releases.values.forEach { $0.cancel() }
    pressed = [:]
    lastButton = [:]
    progress = ""
    listening = false
    liveTask?.cancel()
    liveTask = nil
    needsRefresh = false
  }
  func reload(_ client: HubClient) async throws {
    let connecting = api == nil
    let info = try await client.status(includeLegacyRAM: true)
    let acts = try await client.activities()
    let items = try await client.devices()
    let revision = activityRevision
    let state = try await client.currentActivity()
    var slots = [Remote]()
    var mapping = RemoteMapping()
    var slot: Int?
    var bt: BluetoothStatus?
    rfProblem = nil
    btProblem = nil
    if info.isAdmin {
      do {
        slots = try await client.remotes()
        if let preferred = slots.first(where: { $0.hasScreen }) ?? slots.first {
          mapping = try await client.mapping(slot: preferred.id)
          slot = preferred.id
        }
      } catch HubError.unauthorized { throw HubError.unauthorized }
      catch { rfProblem = HubError.message(for: error) }
      do { bt = try await client.bluetooth() }
      catch HubError.unauthorized { throw HubError.unauthorized }
      catch { btProblem = HubError.message(for: error) }
    }
    guard connecting || client === api else { throw CancellationError() }
    hub = info
    if !connecting { updateRAM(client.origin.absoluteString, info.ramLabel) }
    activities = acts.filter { $0.id != "-1" }.sorted {
      ($0.settings?.order ?? 0) < ($1.settings?.order ?? 0)
    }
    devices = items
    if draft == nil {
      switch selection {
      case .device(let id) where !devices.contains(where: { $0.id == id }): selection = .live
      case .activity(let id) where !activities.contains(where: { $0.id == id }): selection = .live
      case .handsets where !info.isAdmin: selection = .live
      default: break
      }
    }
    if revision == activityRevision { current = state }
    remotes = slots
    bluetooth = bt
    map = mapping
    mappedSlot = slot
    online = true
  }
  func refresh() async {
    guard let api, !busy else { return }
    busy = true
    defer { busy = false }
    do {
      try await reload(api)
      message = nil
    } catch { if api === self.api { failure(error) } }
  }
  func closeDraft() {
    draft = nil
    message = nil
    if login {
      leave()
      message = HubError.unauthorized.localizedDescription
    }
  }

  func failure(_ error: Error) {
    message = HubError.message(for: error)
    if error as? HubError == .unauthorized {
      if usesSavedGrant { Vault.store(nil, at: address) }
      usesSavedGrant = false
      login = true
      busy = false
      online = false
      liveTask?.cancel()
      liveTask = nil
      api = nil
      listening = false
      needsRefresh = false
      pressed = [:]
      if draft == nil {
        leave()
        message = HubError.unauthorized.localizedDescription
      } else {
        message = "Sign in again. Close this draft to continue. Your changes haven’t been saved."
      }
    } else if error is URLError || HubError.isUnavailable(error) {
      online = false
    }
  }
  func perform(_ action: Action) async {
    guard let api, canControl else { return }
    activityRevision &+= 1
    busy = true
    defer { busy = false }
    do {
      switch action {
      case .start(let id):
        guard current?.id != id, activities.contains(where: { $0.id == id }) else { return }
        try await api.start(activityID: id)
      case .off:
        guard active != nil else { return }
        try await api.powerOff()
      case .key(let k):
        try await api.send(mapped: k)
        feedback = k.name
        return
      case .direct(let id, let entry):
        try await api.send(deviceID: id, entry: entry)
        feedback = entry.name
        return
      case .pair:
        guard admin, let bt = bluetooth, bt.enabled, !bt.paired, !bt.pairing else { return }
        do { try await api.pairPS3() } catch HubError.http(404) {
          message = "This firmware doesn’t support PS3 pairing."
          return
        }
        bluetooth = try await api.bluetooth()
        return
      }
      selection = .live
      feedback = ""
      try await readActivity(api)
    } catch { if api === self.api { failure(error) } }
  }
  func save(_ write: (HubClient) async throws -> Void) async {
    guard let api, admin, online, !busy, draft != nil else { return }
    busy = true
    defer { busy = false }
    do { try await write(api) } catch {
      if api === self.api { failure(error) }
      return
    }
    guard api === self.api else { return }
    draft = nil
    do {
      try await reload(api)
      message = "Saved to Hub."
    } catch {
      guard api === self.api else { return }
      failure(error)
      message = "Saved to Hub. " + HubError.message(for: error)
    }
  }
  var needsRefresh = false
  // A suspended HTTP read must never overwrite a newer reconnect snapshot.
  private func readActivity(_ client: HubClient) async throws {
    let revision = activityRevision
    let state = try await client.currentActivity()
    if client === api && revision == activityRevision && !Task.isCancelled {
      current = state
    }
  }

  func follow() async {
    guard let api else { return }
    let events = Task { await watch(api) }
    defer { events.cancel() }
    var tick = 0
    while !Task.isCancelled, api === self.api {
      try? await Task.sleep(for: .seconds(2))
      guard !Task.isCancelled, api === self.api, !busy else { continue }
      if !online || needsRefresh {
        let prior = message
        let wasOnline = online
        needsRefresh = false
        await refresh()
        if online && wasOnline && draft != nil { message = prior }
        continue
      }
      do {
        try await readActivity(api)
        guard api === self.api, !busy, !Task.isCancelled else { continue }
        tick += 1
        if admin && (tick % 5 == 0 || bluetooth?.pairing == true) {
          do {
            let bt = try await api.bluetooth()
            if api === self.api { bluetooth = bt }
          } catch HubError.unauthorized { throw HubError.unauthorized }
          catch { /* Optional status may be unavailable on older Hubs. */ }
        }
      } catch {
        if api === self.api && !Task.isCancelled && (!busy || error as? HubError == .unauthorized) {
          failure(error)
          if !online { try? await Task.sleep(for: .seconds(4)) }
        }
      }
    }
  }
  func watch(_ client: HubClient) async {
    while !Task.isCancelled, client === api {
      var handshake: URLSessionWebSocketTask?
      do {
        let socket = try await client.eventSocket()
        handshake = socket
        socket.resume()
        try await withTaskCancellationHandler(
          operation: {
            while !Task.isCancelled {
              let packet = try await socket.receive()
              guard client === api, !Task.isCancelled else { return }
              listening = true
              let data: Data
              switch packet {
              case .data(let d): data = d
              case .string(let s): data = Data(s.utf8)
              @unknown default: continue
              }
              if let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
                event(json)
              }
            }
          }, onCancel: { socket.cancel(with: .goingAway, reason: nil) })
      } catch {
        if client === api {
          listening = false
          sleepUntil = nil
          pressed = [:]
          let code = (handshake?.response as? HTTPURLResponse)?.statusCode
          if code == 401 || error as? HubError == .unauthorized {
            failure(HubError.unauthorized)
            return
          }
          if code == 403 {
            failure(HubError.http(403))
            return
          }
        }
      }
      try? await Task.sleep(for: .seconds(4))
    }
  }
  @discardableResult private func restoreActivity(_ row: [String: Any]?) -> Bool {
    guard let row, let activity = ActivityState(payload: row) else {
      needsRefresh = true
      return false
    }
    activityRevision &+= 1
    current = activity
    return true
  }

  private func restoreTimer(_ row: [String: Any]?) {
    sleepUntil = current?.remainingSleepSeconds(row).map { Date().addingTimeInterval(Double($0)) }
  }

  func event(_ json: [String: Any]) {
    switch json["type"] as? String {
    case "snapshot", "device_state":
      let full = json["type"] as? String == "snapshot"
      if full {
        reported = [:]
        if restoreActivity(json["activity_state"] as? [String: Any]) {
          restoreTimer(json["sleep_timer"] as? [String: Any])
        } else {
          sleepUntil = nil
        }
      }
      for row in json[full ? "device_state" : "devices"] as? [[String: Any]] ?? [] {
        guard let id = row["device"] as? String else { continue }
        let value = [row["power"] as? String, row["input"] as? String].compactMap { $0 }.joined(
          separator: " • ")
        reported[id] =
          row["removed"] as? Bool == true
          ? nil : row["available"] as? Bool == false ? "Unavailable" : value
      }
    case "config_changed", "rf_status", "bt_status": needsRefresh = true
    case "activity_state": restoreActivity(json)
    case "sleep_timer": restoreTimer(json)
    case "activity_progress": progress = json["desc"] as? String ?? ""
    case "button":
      let slot = json["slot"] as? Int ?? 0
      guard slot > 0 || json["source"] as? String == "bt_remote",
        let key = json["button"] as? String
      else { return }
      if json["action"] as? String == "release" {
        guard pressed[slot] == key else { return }
        releases[slot]?.cancel()
        releases[slot] = Task {
          try? await Task.sleep(for: .milliseconds(320))
          if !Task.isCancelled && pressed[slot] == key { pressed[slot] = nil }
        }
      } else {
        releases[slot]?.cancel()
        pressed[slot] = key
        lastButton[slot] = key
      }
    default: break
    }
  }
}
