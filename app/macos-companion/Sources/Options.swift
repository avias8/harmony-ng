import ServiceManagement
import SwiftUI

/// Choices about starting and connecting. The fixture has the standard ones and saves nothing.
@Observable @MainActor final class Options {
  @ObservationIgnored private let store: UserDefaults?
  @ObservationIgnored var dockChanged: () -> Void = {}
  var autoConnect: Bool { didSet { store?.set(autoConnect, forKey: "autoConnect") } }
  var openAtLaunch: Bool { didSet { store?.set(openAtLaunch, forKey: "openAtLaunch") } }
  var dockIcon: Bool {
    didSet {
      store?.set(dockIcon, forKey: "dockIcon")
      dockChanged()
    }
  }
  /// What macOS says, as people can also change this in System Settings.
  private(set) var login = SMAppService.Status.notRegistered
  private(set) var loginProblem: String?
  var canStartAtLogin: Bool { store != nil }

  init(store: UserDefaults?) {
    self.store = store
    func on(_ key: String) -> Bool { store?.object(forKey: key) as? Bool ?? true }
    autoConnect = on("autoConnect")
    openAtLaunch = on("openAtLaunch")
    dockIcon = on("dockIcon")
  }
  var startAtLogin: Bool {
    get { login == .enabled }
    set { setLogin(newValue) }
  }
  var loginDetail: String? {
    loginProblem ?? (login == .requiresApproval ? "Allow Harmony-NG in System Settings → Login Items." : nil)
  }
  func readLogin() {
    guard canStartAtLogin else { return }
    let status = SMAppService.mainApp.status
    if login != status { login = status }
  }
  private func setLogin(_ on: Bool) {
    guard canStartAtLogin else { return }
    loginProblem = nil
    do {
      if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
    } catch {
      // An app that waits for approval also reports an error here. Its status says what to do.
      if SMAppService.mainApp.status != .requiresApproval {
        loginProblem = "Couldn’t change this. " + error.localizedDescription
      }
    }
    readLogin()
    if on && login == .requiresApproval { SMAppService.openSystemSettingsLoginItems() }
  }
}
struct OptionToggles: View {
  static let connect = "Connect to the last Hub automatically"
  static let login = "Start at login"
  static let dock = "Show icon in Dock"
  static let window = "Open the main window at launch"
  @Bindable var options: Options
  var body: some View {
    Toggle(Self.connect, isOn: $options.autoConnect)
    Toggle(Self.login, isOn: $options.startAtLogin).disabled(!options.canStartAtLogin)
    if let detail = options.loginDetail { Text(detail).foregroundStyle(.secondary) }
    Toggle(Self.dock, isOn: $options.dockIcon)
    Toggle(Self.window, isOn: $options.openAtLaunch)
  }
}
struct OptionsForm: View {
  @Bindable var options: Options
  var body: some View {
    Form {
      Section("Hub") { Toggle(OptionToggles.connect, isOn: $options.autoConnect) }
      Section("Starting") {
        Toggle(OptionToggles.login, isOn: $options.startAtLogin).disabled(!options.canStartAtLogin)
        if let detail = options.loginDetail { Text(detail).foregroundStyle(.secondary) }
        Toggle(OptionToggles.window, isOn: $options.openAtLaunch)
      }
      Section {
        SizePicker()
        Toggle(OptionToggles.dock, isOn: $options.dockIcon)
      } header: {
        Text("Appearance")
      } footer: {
        Text("Harmony-NG stays in the menu bar until you quit it.").foregroundStyle(.secondary)
          .frame(maxWidth: .infinity, alignment: .leading)
      }
    }.formStyle(.grouped).frame(width: 440).fixedSize(horizontal: false, vertical: true)
      .onAppear { options.readLogin() }
  }
}
