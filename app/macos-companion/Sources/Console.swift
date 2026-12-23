import AppleHubKit
import DeviceLibrary
import SwiftUI

struct Off: View {
  @Environment(Session.self) var s
  var body: some View {
    Button("All Off", systemImage: "power") { Task { await s.perform(.off) } }.disabled(
      !s.canControl || s.active == nil)
  }
}
struct Idle: View {
  @Environment(\.interfaceScale) private var scale
  @Environment(Session.self) var s
  /// Without devices, an activity has nothing to do.
  private var first: Bool { s.admin && s.devices.isEmpty }
  private var switching: Bool { s.current?.transitioning == true }
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: scale(22)) {
        VStack(alignment: .leading, spacing: 5) {
          Text(switching ? "Switching activities…" : first ? "Set up this Hub" : "Everything’s off")
            .interfaceFont(.largeTitle, .bold).accessibilityAddTraits(.isHeader)
          if switching {
            Text(s.progress).foregroundStyle(.secondary)
          } else if !s.activities.isEmpty {
            Text("Press play to start an activity.").foregroundStyle(.secondary)
          }
        }
        if s.activities.isEmpty {
          ContentUnavailableView {
            Label(
              first ? "Add Your Devices" : "No Activities", systemImage: first ? "tv" : "square.grid.2x2")
          } description: {
            Text(
              first
                ? "Start with the TV, receiver and players this Hub should control. Then create an activity."
                : s.admin
                ? "An activity turns on the right devices and sets up their remote."
                : "Ask an administrator of this Hub to create one.")
          } actions: {
            if first {
              Button("Add Devices…") { s.openLibrary() }.disabled(!s.canOpenLibrary)
            } else if s.admin {
              Button("New Activity…") { s.draft = .activity(nil) }.disabled(!s.online || s.busy)
            }
          }.frame(maxWidth: .infinity, minHeight: scale(300))
        }
        LazyVGrid(columns: [GridItem(.adaptive(minimum: scale(216)), spacing: 14)], spacing: 14) {
          ForEach(s.activities) { a in tile(a) }
        }
      }.padding(scale(30)).frame(maxWidth: scale(1040), alignment: .leading).frame(maxWidth: .infinity)
    }
  }
  private func tile(_ a: Activity) -> some View {
    let look = ActivityLook(a.name)
    return Button {
      s.selection = .activity(a.id)
    } label: {
      VStack(alignment: .leading, spacing: scale(16)) {
        Tile(symbol: look.symbol, tint: look.tint, size: 42)
        VStack(alignment: .leading, spacing: 3) {
          Text(a.name).interfaceFont(.title3, .semibold).lineLimit(1)
          deviceNames(a).interfaceFont(.callout).foregroundStyle(.secondary).lineLimit(1)
        }
      }.padding(scale(16)).frame(maxWidth: .infinity, alignment: .leading)
    }.buttonStyle(CardStyle(radius: 16))
      .overlay(alignment: .topTrailing) {
        Button("Start \(a.name)", systemImage: "play.fill") { Task { await s.perform(.start(a.id)) } }
          .labelStyle(.iconOnly).buttonStyle(PlayStyle()).disabled(!s.canControl).help("Start \(a.name)").padding(scale(16))
      }
  }
  /// As many names as fit, then how many more there are.
  private func deviceNames(_ a: Activity) -> some View {
    let names = s.devices.filter { a.deviceIDs.contains($0.id) }.map(\.name)
    return ViewThatFits(in: .horizontal) {
      Text(names.isEmpty ? "No devices" : names.joined(separator: ", "))
      ForEach(Array(stride(from: min(names.count - 1, 4), to: 0, by: -1)), id: \.self) { shown in
        Text(names.prefix(shown).joined(separator: ", ") + " + \(names.count - shown)")
      }
      Text(names.first ?? "")
    }.accessibilityElement(children: .ignore).accessibilityLabel(names.joined(separator: ", "))
  }
}
/// The round play button of an activity.
private struct PlayStyle: ButtonStyle {
  func makeBody(configuration: Configuration) -> some View { Face(configuration: configuration) }
  private struct Face: View {
    @Environment(\.interfaceScale) private var scale
    @Environment(\.isEnabled) private var enabled
    let configuration: Configuration
    @State private var hovered = false
    var body: some View {
      let filled = enabled && (hovered || configuration.isPressed)
      configuration.label.font(.system(size: scale(13), weight: .semibold))
        .foregroundStyle(filled ? Color.white : .accentColor)
        .frame(width: scale(32), height: scale(32)).contentShape(Circle())
        .background(filled ? Color.accentColor : .accentColor.opacity(0.13), in: Circle())
        .overlay { if configuration.isPressed { Circle().fill(.black.opacity(0.15)) } }
        .contentShape(.focusEffect, Circle()).opacity(enabled ? 1 : 0.4).onHover { hovered = $0 }
        .animation(.easeOut(duration: 0.12), value: filled)
    }
  }
}
struct Console: View {
  @Environment(\.interfaceScale) private var scale
  @Environment(Session.self) var s
  let activity: Activity?
  let device: Device?
  @State var filter = ""
  @State var showSteps = false
  @State private var allCommands = false
  @AppStorage("activitySteps") private var stepsOpen = false
  var running: Bool { activity != nil && activity?.id == s.current?.id }
  var targets: [Device] {
    if let device { return [device] }
    return s.devices.filter { activity?.deviceIDs.contains($0.id) == true }
  }
  var body: some View {
    GeometryReader { room in
      let remote = InterfaceScale(scale.factor * growth(room), window: scale.window)
      ScrollView {
        VStack(alignment: .leading, spacing: scale(24)) {
          header
          HStack(alignment: .top, spacing: scale(28)) {
            VStack(spacing: scale(14)) {
              Pad(activity: activity, device: device).padding(remote(20)).card(26)
                .environment(\.interfaceScale, remote)
              Text(hint).interfaceFont(.callout).foregroundStyle(.secondary).lineLimit(1)
            }.frame(width: remote(344))
            VStack(alignment: .leading, spacing: scale(24)) {
              if let device { commands(device) } else if let activity { setup(activity) }
            }.frame(maxWidth: .infinity, alignment: .leading)
          }
        }.padding(scale(28)).frame(maxWidth: remote(344) + scale(84 + 540)).frame(maxWidth: .infinity)
      }
    }.onAppear { s.feedback = "" }
  }
  /// How much larger the remote gets in a window with room to spare, next to a column that stays wide enough.
  private func growth(_ room: GeometryProxy) -> CGFloat {
    // Counts the space under the toolbar and a message, so the remote keeps its size when one appears.
    let height = (room.size.height + room.safeAreaInsets.top - scale(190) - 52) / scale(364)
    let width = (room.size.width - scale(84) - max(330, scale(270))) / scale(344)
    return min(max(1, min(height, width)), 1.35)
  }
  private var hint: String {
    if s.current?.transitioning == true { return s.progress.isEmpty ? "Switching activities…" : s.progress }
    if device == nil && !running { return "Start this activity to use its remote." }
    if !s.feedback.isEmpty { return s.feedback }
    if device == nil, let slot = s.mappedSlot { 
      let remote = s.remotes.first { $0.id == slot }
      return "Matches " + (remote.map { "your " + $0.title } ?? "the handset in slot \(slot)")
     }
    return "Click a key, or use the arrow keys."
  }
  private var header: some View {
    HStack(spacing: scale(14)) {
      if let device {
        Tile(symbol: deviceIcon(device), tint: .gray, size: 48)
      } else if let activity {
        Tile(symbol: activityIcon(activity.name), tint: ActivityLook(activity.name).tint, size: 48)
      }
      VStack(alignment: .leading, spacing: 3) {
        Text(device?.name ?? activity?.name ?? "").interfaceFont(.title, .bold).lineLimit(2)
          .accessibilityAddTraits(.isHeader)
        if let d = device {
          Text(
            [d.manufacturer, d.model, d.type.hasPrefix("plugin:") ? "" : d.type, s.reported[d.id] ?? ""].filter { !$0.isEmpty }
              .joined(separator: " · ")
          ).foregroundStyle(.secondary).lineLimit(1)
        } else {
          HStack(spacing: 6) {
            if s.current?.transitioning == true {
              ProgressView().controlSize(.mini)
              Text("Switching activities…")
            } else {
              Circle().fill(running && s.online ? Color.green : .secondary.opacity(0.5)).frame(width: 7, height: 7)
                .accessibilityHidden(true)
              Text(!running ? "Off" : s.online ? "On now" : "On when last seen")
            }
          }.foregroundStyle(.secondary)
        }
      }
      Spacer(minLength: 12)
      if s.admin {
        if running, let activity {
          Button("Help") { s.help = ActivityHelp(activity: activity) }.disabled(!s.canHelp)
            .help("Send the start commands again if something isn’t right.")
        }
        Button("Edit") {
          if let device { s.draft = .device(device) } else { s.draft = .activity(activity) }
        }.disabled(s.busy || !s.online || (device == nil && activity?.settings == nil))
        if let device {
          Menu {
            Button("Remove Device…", systemImage: "trash", role: .destructive) { s.removing = device }
          } label: {
            Label("More", systemImage: "ellipsis").labelStyle(.iconOnly).frame(height: 16 * scale.text)
          }.menuStyle(.button).buttonStyle(.bordered).menuIndicator(.hidden).fixedSize().disabled(s.busy || !s.online)
        }
      }
      if let activity, !running {
        Button("Start", systemImage: "play.fill") { Task { await s.perform(.start(activity.id)) } }
          .buttonStyle(.borderedProminent).disabled(!s.canControl)
      } else if running {
        Off()
      }
    }.controlSize(scale.text >= 1.3 ? .extraLarge : .large)
  }
  private func title(_ text: String) -> some View {
    Text(text).interfaceFont(.headline).accessibilityAddTraits(.isHeader)
  }

  // MARK: Device

  @ViewBuilder private func commands(_ device: Device) -> some View {
    let extra = Pad.others(device, s.map)
    let short = filter.isEmpty && !allCommands && !extra.isEmpty && extra.count < device.catalog.count
    let shown = short ? extra : device.catalog.filter {
      filter.isEmpty || $0.name.localizedCaseInsensitiveContains(filter)
        || $0.displayName.localizedCaseInsensitiveContains(filter)
    }
    VStack(alignment: .leading, spacing: scale(12)) {
      HStack {
        title(short ? "More Commands" : "Commands").fixedSize()
        Spacer()
        if device.catalog.count > 8 {
          HStack(spacing: 6) {
            Image(systemName: "magnifyingglass").interfaceFont(.callout).foregroundStyle(.secondary)
              .accessibilityHidden(true)
            TextField("Find a Command", text: $filter).textFieldStyle(.plain)
          }.padding(.horizontal, 9).padding(.vertical, 5).background(.primary.opacity(0.06), in: Capsule())
            .edge(Capsule(), 0.05).frame(maxWidth: scale(190))
        }
      }
      if device.catalog.isEmpty {
        Text("This device has no commands yet.").foregroundStyle(.secondary)
      } else if shown.isEmpty {
        Text("No command matches “\(filter)”.").foregroundStyle(.secondary)
      }
      LazyVGrid(columns: [GridItem(.adaptive(minimum: max(124, 112 * scale.text)), spacing: 8)], spacing: 8) {
        ForEach(Array(shown.enumerated()), id: \.offset) { _, c in
          CommandKey(device: device, command: c)
        }
      }
      if filter.isEmpty, !extra.isEmpty, extra.count < device.catalog.count {
        // Plain, so it doesn’t look like one more command.
        Button(short ? "Show All \(device.catalog.count) Commands" : "Show Fewer") { allCommands.toggle() }
          .buttonStyle(.link)
      }
    }
    DevicePluginSettings(device: device)
    let uses = s.uses(of: device)
    VStack(alignment: .leading, spacing: scale(12)) {
      title("Used In")
      if uses.isEmpty {
        Text("No activities").foregroundStyle(.secondary)
      } else {
        RowGroup(uses) { a in
          link(a.name, "", .activity(a.id)) {
            Tile(symbol: activityIcon(a.name), tint: ActivityLook(a.name).tint)
          }
        }
      }
    }
  }

  // MARK: Activity

  @ViewBuilder private func setup(_ activity: Activity) -> some View {
    VStack(alignment: .leading, spacing: scale(12)) {
      title("Devices")
      if targets.isEmpty {
        Text("No devices").foregroundStyle(.secondary)
      } else {
        RowGroup(targets) { d in
          let maker = [d.manufacturer, d.model].filter { !$0.isEmpty }.joined(separator: " ")
          let sub = [maker, s.reported[d.id] ?? ""].filter { !$0.isEmpty }.joined(separator: " · ")
          link(d.name, sub, .device(d.id)) { Tile(symbol: deviceIcon(d), tint: .gray) }
        }
      }
    }
    if let settings = activity.settings {
      let steps = showSteps ? settings.stop : settings.start
      VStack(alignment: .leading, spacing: scale(12)) {
        HStack {
          Button {
            stepsOpen.toggle()
          } label: {
            HStack(spacing: 6) {
              title("What It Does")
              Image(systemName: "chevron.right").interfaceFont(.callout, .semibold).foregroundStyle(.tertiary)
                .rotationEffect(.degrees(stepsOpen ? 90 : 0)).accessibilityHidden(true)
            }.contentShape(Rectangle())
          }.buttonStyle(.plain).accessibilityValue(stepsOpen ? "Expanded" : "Collapsed")
            .help("The steps the Hub runs when this activity starts and stops")
          Spacer()
          if stepsOpen {
            Picker("Steps", selection: $showSteps) {
              Text("Start").tag(false)
              Text("Stop").tag(true)
            }.labelsHidden().pickerStyle(.segmented).fixedSize()
          }
        }.frame(minHeight: 24)
        if !stepsOpen {
          EmptyView()
        } else if steps.isEmpty {
          Text("No steps").foregroundStyle(.secondary)
        } else {
          RowGroup(Array(steps.enumerated())) { i, step in
            HStack(spacing: 12) {
              Text("\(i + 1)").interfaceFont(.callout, .medium).monospacedDigit().foregroundStyle(.secondary)
                .frame(width: 26 * scale.text)
              Text(step.title).lineLimit(1)
              Spacer(minLength: 8)
              Text(step.type == "Delay" ? "" : s.devices.first { $0.id == step.deviceID }?.name ?? step.deviceID)
                .lineLimit(1).interfaceFont(.callout).foregroundStyle(.secondary)
            }.padding(.horizontal, 12).padding(.vertical, 9).accessibilityElement(children: .combine)
          }
        }
      }
    }
  }
  private func link(
    _ name: String, _ sub: String, _ page: Page, @ViewBuilder icon: () -> some View
  ) -> some View {
    Button {
      s.selection = page
    } label: {
      HStack(spacing: 12) {
        icon()
        VStack(alignment: .leading, spacing: 1) {
          Text(name)
          if !sub.isEmpty { Text(sub).interfaceFont(.callout).foregroundStyle(.secondary).lineLimit(1) }
        }
        Spacer()
        Image(systemName: "chevron.right").interfaceFont(.callout, .semibold).foregroundStyle(.tertiary)
          .accessibilityHidden(true)
      }.padding(.horizontal, 12).padding(.vertical, 9)
    }.buttonStyle(RowStyle())
  }
}
/// One command of a device. Its context menu sets what holding the key does.
private struct CommandKey: View {
  @Environment(\.interfaceScale) private var scale
  @Environment(Session.self) private var s
  let device: Device
  let command: DeviceCommand
  private static let holds = [
    ("auto", "Automatic"), ("repeatable", "Repeat While Held"), ("fire_once", "Send Once"),
  ]
  var body: some View {
    Button {
      Task { await s.perform(.direct(device.id, command)) }
    } label: {
      HStack(spacing: 6) {
        Text(command.displayName).lineLimit(1)
        Spacer(minLength: 0)
        if let badge = command.holdBadge {
          Image(systemName: badge == "Repeats" ? "repeat" : "1.circle").interfaceFont(.callout)
            .foregroundStyle(.secondary).accessibilityLabel(badge)
        }
      }.padding(.horizontal, 11).frame(height: 32 * scale.text)
    }.buttonStyle(CardStyle(radius: 8)).disabled(!s.canControl)
      .help(
        [command.name, command.detail, s.admin && command.transport != "ha" ? "Control-click to choose what holding it does" : ""]
          .filter { !$0.isEmpty }.joined(separator: "\n"))
      .contextMenu {
        if s.admin && command.transport != "ha" {
          Picker("When Held", selection: hold) {
            ForEach(Self.holds, id: \.0) { Text($0.1).tag($0.0) }
          }.pickerStyle(.inline).disabled(!s.online || s.busy)
        }
      }
  }
  private var hold: Binding<String> {
    Binding { command.commandClass ?? "auto" } set: { value in
      Task { await s.setCommandHold(device.id, command, value) }
    }
  }
}
extension DeviceCommand {
  var detail: String { [transport, plugin, id].compactMap { $0 }.joined(separator: " · ") }
}
extension SequenceStep {
  var title: String {
    type == "Delay" ? "Wait \(Self.time(delay ?? 0))" : command.isEmpty ? type : words(command)
  }
  /// "Hold 0.35 s · wait 1 s", or nothing.
  var times: String {
    guard type != "Delay" else { return "" }
    return [
      hold > 0 ? "Hold \(Self.time(hold))" : "",
      delay.map { $0 > 0 ? "wait \(Self.time($0))" : "" } ?? "",
    ].filter { !$0.isEmpty }.joined(separator: " · ")
  }
  /// "0.35 s" or "1.5 s".
  static func time(_ ms: Int) -> String {
    (Double(ms) / 1000).formatted(.number.precision(.fractionLength(0...3))) + " s"
  }
}
extension SequenceStep {
  /// Typed seconds as the milliseconds the Hub takes, and what to say if they had to change.
  func allowed(_ seconds: Double, hold: Bool) -> (Int, String?) {
    let limit = hold ? 10.0 : 120.0
    if seconds > limit {
      return (Int(limit * 1000), "\(hold ? "A key can be held" : "A wait can last") up to \(Int(limit)) seconds.")
    }
    let ms = Int((max(0, seconds) * 1000).rounded())
    // A wait can’t be nothing, so “0”, on the way to “0.5”, leaves it as it was.
    return (type == "Delay" && !hold && ms == 0 ? delay ?? 500 : ms, nil)
  }
  /// What was typed, or nil when it isn’t a time. A comma works too, and nothing means no time.
  static func seconds(_ text: String) -> Double? {
    let text = text.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: ",", with: ".")
    guard !text.isEmpty else { return 0 }
    return Double(text == "." ? "0" : text).flatMap { $0.isFinite && $0 >= 0 ? $0 : nil }
  }
}
struct Pad: View {
  /// The commands of a device that no key of its remote sends.
  static func others(_ device: Device, _ map: RemoteMapping) -> [DeviceCommand] {
    let play = map.deviceCommand(for: "Play", device: device) == nil ? ["PlayPause"] : []
    let sent = (keys + play).compactMap { map.deviceCommand(for: $0, device: device) }
      .filter { $0.deviceID == device.id }.map(\.name)
    return device.catalog.filter { c in
      // Two commands can share a name, one over infrared and one over the network.
      !sent.contains(c.name) || device.catalog.filter { $0.name == c.name }.count > 1
    }
  }
  static let keys = [
    "Back", "Home", "Menu", "Guide", "Info", "VolumeUp", "VolumeDown", "VolumeMute", "ChannelUp", "ChannelDown", "Exit",
    "DirectionUp", "DirectionDown", "DirectionLeft", "DirectionRight", "Select", "Rewind", "Pause", "Play",
    "Stop", "FastForward",
  ]
  @Environment(\.interfaceScale) private var scale
  @Environment(Session.self) var s
  let activity: Activity?
  let device: Device?
  @FocusState var focused: Bool
  /// The key that full keyboard access is on.
  @FocusState private var keyFocus: String?
  var enabled: Bool { s.canControl && (device != nil || s.current?.id == activity?.id) }
  func binding(_ key: String) -> Command? {
    if let device { return s.map.deviceCommand(for: key, device: device) }
    let devices = s.devices.filter { activity?.deviceIDs.contains($0.id) == true }
    return s.map.command(for: key, activityID: activity?.id, devices: devices)
  }
  func press(_ key: String) {
    guard enabled, let c = binding(key) else { return }
    focused = true
    Task { await s.perform(.key(c)) }
  }
  private func ringed(_ name: String) -> Bool {
    #if DEBUG
      if Shots.focus.key == name { return true }
    #endif
    return keyFocus == name
  }
  func key(_ name: String, _ icon: String, _ size: CGFloat = 44, plain: Bool = false) -> some View {
    let cmd = binding(name)
    let lit = s.pressed.values.contains { $0.lowercased() == name.lowercased() }
    let main = icon == "OK"
    let target = cmd.map { c in
      (s.devices.first { $0.id == c.deviceID }?.name ?? c.deviceID) + " · " + words(c.name)
    }
    return Button {
      press(name)
    } label: {
      Group {
        if main {
          Text("OK").font(.system(size: scale(14), weight: .semibold))
        } else if name == "Exit" {
          // Symbols for leaving look like signing out.
          Text("Exit").font(.system(size: scale(12), weight: .semibold))
        } else {
          Image(systemName: icon).font(.system(size: scale(16), weight: .medium))
        }
      }.frame(width: scale(size), height: scale(size)).contentShape(Circle())
    }.buttonStyle(KeyStyle(main: main, plain: plain, lit: lit)).disabled(cmd == nil || !enabled)
      .opacity(cmd == nil ? 0.28 : enabled ? 1 : 0.55)
      .focused($keyFocus, equals: name)
      // The pad draws its own focus, which also turns off the system ring on its keys.
      .overlay {
        if ringed(name) { Circle().strokeBorder(Color.accentColor, lineWidth: 3).padding(-5) }
      }
      .accessibilityLabel(main ? "OK" : words(name))
      .help(words(name) + "\n" + (target ?? "Not assigned"))
  }
  var body: some View {
    VStack(spacing: scale(20)) {
      row {
        key("Back", "arrow.uturn.left")
        key("Home", "house")
        key("Menu", "line.3.horizontal")
        key("Guide", "list.bullet.rectangle")
        key("Info", "info")
      }
      row {
        rocker(true)
        ring
        rocker(false)
      }
      row {
        key("Rewind", "backward.fill")
        key("Pause", "pause.fill")
        key(binding("Play") == nil ? "PlayPause" : "Play", "play.fill", 52)
        key("Stop", "stop.fill")
        key("FastForward", "forward.fill")
      }
    }.focusable().focusEffectDisabled().focused($focused).onKeyPress { p in
      let keys: [KeyEquivalent: String] = [
        .upArrow: "DirectionUp", .downArrow: "DirectionDown", .leftArrow: "DirectionLeft",
        .rightArrow: "DirectionRight", .return: "Select",
        .space: binding("Play") == nil ? "PlayPause" : "Play", "=": "VolumeUp", "-": "VolumeDown",
        "m": "VolumeMute", "p": "Pause", "h": "Home", .delete: "Back",
      ]
      guard p.modifiers.intersection([.command, .control, .option]).isEmpty, let k = keys[p.key],
        enabled
      else { return .ignored }
      press(k)
      return .handled
    }
  }
  private func row(@ViewBuilder _ keys: () -> some View) -> some View {
    EvenRow { keys() }
  }
  private var ring: some View {
    ZStack {
      Circle().fill(.primary.opacity(0.055)).edge(Circle())
        .overlay { Circle().strokeBorder(Color.accentColor.opacity(focused ? 0.55 : 0), lineWidth: 2) }
      VStack {
        key("DirectionUp", "chevron.up", plain: true)
        Spacer()
        key("DirectionDown", "chevron.down", plain: true)
      }.padding(scale(5))
      HStack {
        key("DirectionLeft", "chevron.left", plain: true)
        Spacer()
        key("DirectionRight", "chevron.right", plain: true)
      }.padding(scale(5))
      key("Select", "OK", 64)
    }.frame(width: scale(176), height: scale(176))
  }
  func rocker(_ vol: Bool) -> some View {
    VStack(spacing: 0) {
      key(vol ? "VolumeUp" : "ChannelUp", vol ? "plus" : "chevron.up", plain: true)
      Spacer(minLength: 0)
      key(
        vol ? "VolumeMute" : "Exit", vol ? "speaker.slash.fill" : "rectangle.portrait.and.arrow.right",
        plain: true)
      Spacer(minLength: 0)
      key(vol ? "VolumeDown" : "ChannelDown", vol ? "minus" : "chevron.down", plain: true)
    }.padding(.vertical, scale(3)).frame(width: scale(46), height: scale(176))
      .background(.primary.opacity(0.055), in: Capsule()).edge(Capsule())
  }
}
/// Spreads its views over the full width, the first and last at the edges.
private struct EvenRow: Layout {
  func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
    let sizes = subviews.map { $0.sizeThatFits(.unspecified) }
    let least = sizes.map(\.width).reduce(0, +)
    return CGSize(
      width: max(least, proposal.replacingUnspecifiedDimensions(by: CGSize(width: least, height: 0)).width),
      height: sizes.map(\.height).max() ?? 0)
  }
  func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
    let sizes = subviews.map { $0.sizeThatFits(.unspecified) }
    let gap = (bounds.width - sizes.map(\.width).reduce(0, +)) / CGFloat(max(1, sizes.count - 1))
    var x = bounds.minX
    for (view, size) in zip(subviews, sizes) {
      view.place(at: CGPoint(x: x, y: bounds.midY), anchor: .leading, proposal: .unspecified)
      x += size.width + gap
    }
  }
}
/// A round key. `plain` keys sit on a shared surface, `main` is the one in the middle.
struct KeyStyle: ButtonStyle {
  var main = false
  var plain = false
  /// Held on a real handset right now.
  var lit = false
  func makeBody(configuration: Configuration) -> some View { Face(style: self, configuration: configuration) }
  private struct Face: View {
    @Environment(\.isEnabled) private var enabled
    @Environment(\.accessibilityReduceMotion) private var still
    let style: KeyStyle
    let configuration: Configuration
    @State private var hovered = false
    var body: some View {
      let down = configuration.isPressed || style.lit
      let hover = hovered && enabled
      configuration.label.foregroundStyle(style.main || down ? Color.white : .primary)
        .background {
          Circle().fill(
            style.main || down
              ? Color.accentColor : .primary.opacity((style.plain ? 0 : 0.06) + (hover ? 0.07 : 0)))
          if style.main && (down || hover) {
            Circle().fill(down ? Color.black.opacity(0.18) : .white.opacity(0.12))
          }
        }
        .background { if !style.plain && !style.main { Color.clear.edge(Circle()) } }
        .scaleEffect(configuration.isPressed && !still ? 0.93 : 1)
        .animation(.easeOut(duration: 0.12), value: down).animation(.easeOut(duration: 0.12), value: hover)
        .onHover { hovered = $0 }
    }
  }
}
