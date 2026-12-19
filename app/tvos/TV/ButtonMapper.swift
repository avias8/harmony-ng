import SwiftUI
import AppleHubKit

/// Built-in hotspot coordinates and friendly labels for Harmony RF handsets, matching
/// `app/input-editor/src/photos.rs` pixel-for-pixel.
struct HarmonyRemoteSpec {
    let assetName: String
    let width: Int
    let height: Int
    let spots: [String: [Int]]

    var buttons: [String] { spots.keys.sorted() }

    static func assetName(for model: String) -> String {
        let key = model.lowercased()
            .replacingOccurrences(of: "harmony ", with: "")
            .replacingOccurrences(of: "_", with: "-")
            .replacingOccurrences(of: " ", with: "-")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        switch key {
        case "ps3-bd", "ps3": return "ps3-bd"
        case "elite", "pro-2400", "pro2400": return "harmony-elite"
        case "950": return "harmony-950"
        case "ultimate-home": return "harmony-ultimate-home"
        case "touch": return "harmony-touch"
        case "companion": return "harmony-companion"
        case "smart-control": return "harmony-smart-control"
        case "ultimate", "ultimate-one": return "harmony-ultimate"
        default:
            if key.contains("elite") || key.contains("2400") { return "harmony-elite" }
            if key.contains("950") { return "harmony-950" }
            if key.contains("ultimate") && key.contains("home") { return "harmony-ultimate-home" }
            if key.contains("touch") { return "harmony-touch" }
            if key.contains("companion") { return "harmony-companion" }
            if key.contains("smart") && key.contains("control") { return "harmony-smart-control" }
            return "harmony-ultimate"
        }
    }

    static func forModel(_ model: String) -> HarmonyRemoteSpec {
        let asset = assetName(for: model)
        switch asset {
        case "harmony-elite":
            return HarmonyRemoteSpec(assetName: asset, width: 160, height: 515, spots: eliteSpots)
        case "harmony-950":
            return HarmonyRemoteSpec(assetName: asset, width: 160, height: 515, spots: eliteSpots)
        case "harmony-ultimate-home":
            return HarmonyRemoteSpec(assetName: asset, width: 160, height: 515, spots: ultimateHomeSpots)
        case "harmony-touch":
            return HarmonyRemoteSpec(assetName: asset, width: 154, height: 512, spots: touchSpots)
        case "harmony-companion":
            return HarmonyRemoteSpec(assetName: asset, width: 160, height: 508, spots: companionSpots)
        case "harmony-smart-control":
            return HarmonyRemoteSpec(assetName: asset, width: 250, height: 756, spots: smartControlSpots)
        default:
            return HarmonyRemoteSpec(assetName: "harmony-ultimate", width: 152, height: 503, spots: ultimateSpots)
        }
    }

    static let friendlyLabels: [String: String] = [
        "PowerOffActivity": "Off",
        "MusicActivity": "Music",
        "WatchTVActivity": "Watch TV",
        "MovieActivity": "Movie",
        "DirectionUp": "Up",
        "DirectionDown": "Down",
        "DirectionLeft": "Left",
        "DirectionRight": "Right",
        "Select": "OK / Select",
        "VolumeUp": "Volume Up",
        "VolumeDown": "Volume Down",
        "VolumeMute": "Mute",
        "ChannelUp": "Channel Up",
        "ChannelDown": "Channel Down",
        "FastForward": "Fast Forward",
        "NumberPlus": "Plus (+)",
        "NumberEnter": "Enter",
        "Ha1": "Home Control 1",
        "Ha2": "Home Control 2",
        "Ha3": "Home Control 3",
        "Ha4": "Home Control 4",
        "RockerUp": "Rocker Up",
        "RockerDown": "Rocker Down",
        "Dvr": "DVR",
        "select": "Enter",
        "selectbutton": "Select",
        "home": "PS",
        "back": "Circle",
        "topmenu": "Top menu",
        "popupmenu": "Pop-up menu",
        "previoustrack": "Previous track",
        "nexttrack": "Next track",
        "stepback": "Step back",
        "stepforward": "Step forward"
    ]

    static let defaultCandidates: [String: [String]] = [
        "DirectionUp": ["DirectionUp", "Up"],
        "DirectionDown": ["DirectionDown", "Down"],
        "DirectionLeft": ["DirectionLeft", "Left"],
        "DirectionRight": ["DirectionRight", "Right"],
        "Select": ["Select", "OK", "Enter"],
        "Back": ["Back", "Return", "Menu"],
        "Exit": ["Exit", "Back", "Return", "Home"],
        "Menu": ["Menu", "Home", "TopMenu"],
        "Guide": ["Guide"],
        "Info": ["Info", "Display"],
        "Dvr": ["Dvr", "Recordings"],
        "Play": ["Play", "PlayPause"],
        "Pause": ["Pause", "PlayPause"],
        "Stop": ["Stop"],
        "Rewind": ["Rewind"],
        "FastForward": ["FastForward"],
        "Record": ["Record"],
        "VolumeUp": ["VolumeUp", "VolUp"],
        "VolumeDown": ["VolumeDown", "VolDown"],
        "VolumeMute": ["VolumeMute", "Mute"],
        "ChannelUp": ["ChannelUp", "ChUp"],
        "ChannelDown": ["ChannelDown", "ChDown"],
        "Red": ["Red"],
        "Green": ["Green"],
        "Yellow": ["Yellow"],
        "Blue": ["Blue"],
        "Number0": ["Number0", "0"],
        "Number1": ["Number1", "1"],
        "Number2": ["Number2", "2"],
        "Number3": ["Number3", "3"],
        "Number4": ["Number4", "4"],
        "Number5": ["Number5", "5"],
        "Number6": ["Number6", "6"],
        "Number7": ["Number7", "7"],
        "Number8": ["Number8", "8"],
        "Number9": ["Number9", "9"]
    ]

    static func displayName(for button: String) -> String {
        if let label = friendlyLabels[button] { return label }
        if button.hasPrefix("Number"), button.count > 6 {
            return String(button.dropFirst(6))
        }
        return button
            .replacingOccurrences(of: "_", with: " ")
            .replacingOccurrences(of: "-", with: " ")
            .capitalized
    }

    static func isVolumeButton(_ button: String) -> Bool {
        let lower = button.lowercased()
        return lower.hasPrefix("volume") || lower == "mute" || lower == "volumemute"
    }

    static func isPrimaryButton(_ button: String) -> Bool {
        let lower = button.lowercased()
        return [
            "select", "up", "down", "left", "right",
            "directionup", "directiondown", "directionleft", "directionright",
            "play", "pause", "home", "volumeup", "volumedown"
        ].contains(lower)
    }

    static func zoneTitle(for button: String) -> String {
        let lower = button.lowercased()
        let numberTopExact: Set<String> = [
            "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
            "eject", "audio", "angle", "subtitle", "clear", "time", "display",
            "poweroffactivity"
        ]
        if numberTopExact.contains(lower) || lower.hasPrefix("number") || lower.hasSuffix("activity") {
            return "Numbers & Top"
        }
        let navExact: Set<String> = [
            "up", "down", "left", "right", "select", "back", "return",
            "menu", "exit", "home", "topmenu", "popupmenu",
            "triangle", "square", "cross"
        ]
        if navExact.contains(lower) || lower.hasPrefix("direction") || lower.hasPrefix("volume") || lower.hasPrefix("channel") {
            return "D-Pad & Nav"
        }
        let playbackExact: Set<String> = [
            "play", "pause", "stop", "rewind", "fastforward", "record",
            "previoustrack", "nexttrack", "stepback", "stepforward",
            "dvr", "guide", "info"
        ]
        if playbackExact.contains(lower) {
            return "Playback"
        }
        return "Colors & Extras"
    }

    private static let eliteSpots: [String: [Int]] = [
        "PowerOffActivity": [43, 26],
        "Rewind": [42, 244], "Play": [79, 244], "FastForward": [116, 244],
        "Record": [42, 264], "Pause": [79, 264], "Stop": [116, 264],
        "Exit": [48, 284], "Menu": [110, 284],
        "VolumeUp": [33, 310], "DirectionUp": [79, 303], "ChannelUp": [125, 310],
        "DirectionLeft": [56, 326], "Select": [79, 326], "DirectionRight": [102, 326],
        "VolumeDown": [33, 341], "DirectionDown": [79, 348], "ChannelDown": [125, 341],
        "VolumeMute": [46, 366], "Back": [112, 366],
        "Dvr": [42, 389], "Guide": [79, 389], "Info": [116, 389],
        "Red": [35, 411], "Green": [64, 411], "Yellow": [94, 411], "Blue": [123, 411],
        "Ha1": [43, 429], "RockerUp": [79, 429], "Ha2": [116, 429],
        "Ha3": [43, 450], "RockerDown": [79, 450], "Ha4": [116, 450]
    ]

    private static let ultimateSpots: [String: [Int]] = [
        "PowerOffActivity": [38, 46],
        "Rewind": [39, 68], "Play": [76, 68], "FastForward": [113, 68],
        "Record": [39, 88], "Pause": [76, 88], "Stop": [113, 88],
        "Exit": [44, 296], "Menu": [108, 296],
        "VolumeUp": [29, 322], "DirectionUp": [76, 314], "ChannelUp": [123, 322],
        "DirectionLeft": [53, 338], "Select": [76, 338], "DirectionRight": [99, 338],
        "VolumeDown": [29, 352], "DirectionDown": [76, 361], "ChannelDown": [123, 352],
        "VolumeMute": [44, 378], "Back": [108, 378],
        "Dvr": [39, 404], "Guide": [76, 404], "Info": [113, 404],
        "Red": [32, 427], "Green": [62, 427], "Yellow": [92, 427], "Blue": [122, 427]
    ]

    private static let ultimateHomeSpots: [String: [Int]] = [
        "PowerOffActivity": [43, 52],
        "Rewind": [42, 74], "Play": [80, 74], "FastForward": [118, 74],
        "Record": [42, 95], "Pause": [80, 95], "Stop": [118, 95],
        "Exit": [48, 308], "Menu": [112, 308],
        "VolumeUp": [32, 333], "DirectionUp": [80, 326], "ChannelUp": [128, 333],
        "DirectionLeft": [56, 350], "Select": [80, 350], "DirectionRight": [104, 350],
        "VolumeDown": [32, 365], "DirectionDown": [80, 373], "ChannelDown": [128, 365],
        "VolumeMute": [46, 391], "Back": [114, 391],
        "Dvr": [42, 417], "Guide": [80, 417], "Info": [118, 417],
        "Red": [34, 439], "Green": [65, 439], "Yellow": [95, 439], "Blue": [126, 439]
    ]

    private static let touchSpots: [String: [Int]] = [
        "PowerOffActivity": [39, 47],
        "Rewind": [39, 69], "Play": [77, 69], "FastForward": [114, 69],
        "Record": [39, 90], "Pause": [77, 90], "Stop": [114, 90],
        "Exit": [45, 302], "Menu": [109, 302],
        "VolumeUp": [30, 329], "DirectionUp": [77, 320], "ChannelUp": [124, 329],
        "DirectionLeft": [53, 344], "Select": [77, 344], "DirectionRight": [101, 344],
        "VolumeDown": [30, 359], "DirectionDown": [77, 368], "ChannelDown": [124, 359],
        "VolumeMute": [43, 386], "Back": [110, 386],
        "Dvr": [39, 411], "Guide": [77, 411], "Info": [114, 411],
        "Red": [32, 435], "Green": [62, 435], "Yellow": [92, 435], "Blue": [123, 435]
    ]

    private static let companionSpots: [String: [Int]] = [
        "PowerOffActivity": [42, 66],
        "MusicActivity": [42, 88], "WatchTVActivity": [80, 88], "MovieActivity": [118, 88],
        "Ha1": [42, 113], "RockerUp": [80, 113], "Ha3": [118, 113],
        "Ha2": [42, 134], "RockerDown": [80, 134], "Ha4": [118, 134],
        "Red": [34, 158], "Green": [65, 158], "Yellow": [95, 158], "Blue": [126, 158],
        "Dvr": [42, 181], "Guide": [80, 181], "Info": [118, 181],
        "Exit": [44, 207], "Menu": [116, 207],
        "VolumeUp": [31, 233], "DirectionUp": [80, 225], "ChannelUp": [129, 233],
        "DirectionLeft": [55, 249], "Select": [80, 249], "DirectionRight": [105, 249],
        "VolumeDown": [31, 264], "DirectionDown": [80, 273], "ChannelDown": [129, 264],
        "VolumeMute": [46, 291], "Back": [114, 291],
        "Rewind": [41, 317], "Play": [80, 317], "FastForward": [119, 317],
        "Record": [41, 339], "Pause": [80, 339], "Stop": [119, 339],
        "Number1": [41, 362], "Number2": [80, 362], "Number3": [119, 362],
        "Number4": [41, 379], "Number5": [80, 379], "Number6": [119, 379],
        "Number7": [41, 395], "Number8": [80, 395], "Number9": [119, 395],
        "NumberPlus": [41, 412], "Number0": [80, 412], "NumberEnter": [119, 412]
    ]

    private static let smartControlSpots: [String: [Int]] = [
        "PowerOffActivity": [57, 113],
        "MusicActivity": [57, 150], "WatchTVActivity": [119, 150], "MovieActivity": [182, 150],
        "Rewind": [58, 194], "Play": [120, 194], "FastForward": [183, 194],
        "Record": [58, 228], "Pause": [120, 228], "Stop": [183, 228],
        "Red": [47, 264], "Green": [96, 264], "Yellow": [146, 264], "Blue": [195, 264],
        "Dvr": [58, 304], "Guide": [120, 304], "Info": [183, 304],
        "Exit": [61, 346], "Menu": [181, 346],
        "VolumeUp": [40, 384], "DirectionUp": [123, 373], "ChannelUp": [207, 384],
        "DirectionLeft": [83, 414], "Select": [123, 414], "DirectionRight": [163, 414],
        "VolumeDown": [40, 441], "DirectionDown": [123, 453], "ChannelDown": [207, 441],
        "VolumeMute": [70, 481], "Back": [182, 481],
        "Number1": [59, 518], "Number2": [126, 518], "Number3": [193, 518],
        "Number4": [59, 544], "Number5": [126, 544], "Number6": [193, 544],
        "Number7": [59, 569], "Number8": [126, 569], "Number9": [193, 569],
        "NumberPlus": [59, 595], "Number0": [126, 595], "NumberEnter": [193, 595]
    ]
}

/// Gold-standard visual button mapper for tvOS (designed for Siri Remote focus navigation).
/// Supports both plugin-backed Bluetooth inputs (`slot == 0`) and Harmony RF handsets (`slot 1...6`).
struct ButtonMapper: View {
    enum PressStage: String, CaseIterable, Identifiable {
        case short = "Short"
        case hold = "Hold"
        case double = "Double"
        var id: String { rawValue }

        var indicatorColor: Color {
            switch self {
            case .short: return sky
            case .hold: return .yellow
            case .double: return .purple
            }
        }
    }

    enum ButtonStateKind: Equatable {
        case mapped
        case inherited
        case stale
        case hasDefault
        case unmapped

        var color: Color {
            switch self {
            case .mapped: return sky
            case .inherited: return sky.opacity(0.65)
            case .stale: return .orange
            case .hasDefault: return .mint
            case .unmapped: return .white.opacity(0.55)
            }
        }
    }

    enum ButtonFilter: String, CaseIterable, Identifiable {
        case all = "All"
        case mapped = "Mapped"
        case unmapped = "Unmapped"
        case defaults = "Defaults"
        case issues = "Issues"
        var id: String { rawValue }
    }

    struct RemoteZone: Identifiable, Hashable {
        let id: String
        let title: String
        let buttons: [String]
    }

    private struct LeaderLine: Shape {
        var start: CGPoint
        var knee: CGPoint
        var end: CGPoint

        func path(in rect: CGRect) -> Path {
            var path = Path()
            path.move(to: start)
            path.addLine(to: knee)
            path.addLine(to: end)
            return path
        }
    }

    @Environment(Session.self) private var model
    @Environment(\.dismiss) private var dismiss

    /// Non-nil for plugin-backed inputs such as `"ps3-bd-remote"`; nil for built-in Harmony RF models.
    let pluginID: String?
    let remoteTitle: String
    let remoteModel: String
    let imageName: String
    /// `0` for Bluetooth / PS3 BD remote (`remote-mapping`), `1...6` for RF slots.
    let slot: Int

    @State private var input: RemoteInput?
    @State private var rawMap: [String: Any] = [:]
    @State private var originalData = Data()
    @State private var scopeID = "-1"
    @State private var selectedButton: String?
    @State private var stage: PressStage = .short
    @State private var filter: ButtonFilter = .all
    @State private var focusZoom = false
    @State private var listening = false
    @State private var testing = false
    @State private var lastPressedButton: String?
    @State private var pressPulseID = 0
    @FocusState private var focusedButton: String?

    @State private var showCommandPicker = false
    @State private var showDefaultsPicker = false
    @State private var showDiscardAlert = false
    @State private var loading = true
    @State private var saving = false
    @State private var statusMessage = ""
    @State private var errorMessage: String?

    private var rfSpec: HarmonyRemoteSpec {
        HarmonyRemoteSpec.forModel(remoteModel)
    }

    private var activeButtons: [String] {
        if let input, !input.buttons.isEmpty { return input.buttons }
        return rfSpec.buttons
    }

    private var canvasSize: (width: Int, height: Int, spots: [String: [Int]]) {
        if let input, let layout = input.layout {
            return (layout.width, layout.height, layout.spots)
        }
        return (rfSpec.width, rfSpec.height, rfSpec.spots)
    }

    private var remoteZones: [RemoteZone] {
        let spots = canvasSize.spots
        var buckets: [String: [String]] = [:]
        for btn in activeButtons {
            let title = HarmonyRemoteSpec.zoneTitle(for: btn)
            buckets[title, default: []].append(btn)
        }
        return buckets
            .filter { !$0.value.isEmpty }
            .map { title, buttons in
                RemoteZone(id: title, title: title, buttons: buttons)
            }
            .sorted { a, b in
                avgY(for: a.buttons, in: spots) < avgY(for: b.buttons, in: spots)
            }
    }

    private func avgY(for buttons: [String], in spots: [String: [Int]]) -> Double {
        let ys = buttons.compactMap { spots[$0].flatMap { $0.count == 2 ? Double($0[1]) : nil } }
        guard !ys.isEmpty else { return 0 }
        return ys.reduce(0, +) / Double(ys.count)
    }

    private func primaryButton(in zone: RemoteZone) -> String? {
        let spots = canvasSize.spots
        let preferred = ["select", "play", "5", "number5"]
        for candidate in preferred {
            if let hit = zone.buttons.first(where: { $0.caseInsensitiveCompare(candidate) == .orderedSame }) {
                return hit
            }
        }
        let sorted = zone.buttons.sorted { a, b in
            let ya = spots[a]?[safe: 1] ?? 0
            let yb = spots[b]?[safe: 1] ?? 0
            return ya < yb
        }
        guard !sorted.isEmpty else { return nil }
        return sorted[sorted.count / 2]
    }

    private var filteredButtons: [String] {
        let spots = canvasSize.spots
        return activeButtons
            .filter { matchesFilter($0) }
            .sorted { a, b in
                let xa = spots[a]?[safe: 0] ?? 0
                let ya = spots[a]?[safe: 1] ?? 0
                let xb = spots[b]?[safe: 0] ?? 0
                let yb = spots[b]?[safe: 1] ?? 0
                let rowA = ya / 14
                let rowB = yb / 14
                if rowA != rowB { return rowA < rowB }
                return xa < xb
            }
    }

    private func displayName(for button: String) -> String {
        if let input { return input.displayName(for: button) }
        return HarmonyRemoteSpec.displayName(for: button)
    }

    private func defaultCandidates(for button: String) -> [String]? {
        if let input { return input.defaultBindings[button] }
        return HarmonyRemoteSpec.defaultCandidates[button]
    }

    private func defaultDeviceCommand(for button: String, on device: Device) -> DeviceCommand? {
        guard let candidates = defaultCandidates(for: button) else { return nil }
        for candidate in candidates {
            if let match = device.catalog.first(where: { $0.name.caseInsensitiveCompare(candidate) == .orderedSame }) {
                return match
            }
        }
        return nil
    }

    private func makeDeviceBinding(device: Device, entry: DeviceCommand) -> [String: Any] {
        var binding: [String: Any] = [
            "action": "device_cmd",
            "type": "command",
            "deviceId": device.id,
            "command": entry.name
        ]
        if let id = entry.id { binding["commandId"] = id }
        if let transport = entry.transport { binding["transport"] = transport }
        if let plugin = entry.plugin { binding["plugin"] = plugin }
        return binding
    }

    private func suggestedDefault(for button: String) -> (device: Device, entry: DeviceCommand)? {
        let pool: [Device]
        if let act = activeActivity {
            let inAct = act.deviceIDs.compactMap { id in model.devices.first(where: { $0.id == id }) }
            pool = inAct.isEmpty ? model.devices : inAct
        } else {
            pool = model.devices
        }
        guard !pool.isEmpty else { return nil }

        let audioRanked = pool.sorted(by: { rankAudioDevice($0) < rankAudioDevice($1) })
        let audioDevice = audioRanked.first!
        let sourceDevice = pool.first(where: { rankAudioDevice($0) == 2 }) ?? pool.first!
        let primary = HarmonyRemoteSpec.isVolumeButton(button) ? audioDevice : sourceDevice

        var ordered = [primary]
        if audioDevice.id != primary.id { ordered.append(audioDevice) }
        for device in pool where !ordered.contains(where: { $0.id == device.id }) {
            ordered.append(device)
        }
        for device in ordered {
            if let entry = defaultDeviceCommand(for: button, on: device) {
                return (device, entry)
            }
        }
        return nil
    }

    private var activitiesRoot: [String: Any] {
        (rawMap["activities"] as? [String: Any]) ?? rawMap
    }

    private var activeActivity: Activity? {
        guard scopeID != "-1" else { return nil }
        return model.activities.first(where: { $0.id == scopeID })
    }

    private var isDirty: Bool {
        guard let current = try? JSONSerialization.data(withJSONObject: rawMap, options: [.sortedKeys]) else {
            return false
        }
        return current != originalData
    }

    private var diffStats: (added: Int, modified: Int, cleared: Int) {
        guard isDirty,
              let orig = try? JSONSerialization.jsonObject(with: originalData) as? [String: Any]
        else { return (0, 0, 0) }
        let origActs = (orig["activities"] as? [String: Any]) ?? orig
        var added = 0
        var modified = 0
        var cleared = 0
        for s in Set(activitiesRoot.keys).union(origActs.keys) {
            let a = (activitiesRoot[s] as? [String: Any]) ?? [:]
            let b = (origActs[s] as? [String: Any]) ?? [:]
            for k in Set(a.keys).union(b.keys) {
                let va = a[k]
                let vb = b[k]
                if va == nil && vb == nil { continue }
                if vb == nil && va != nil { added += 1; continue }
                if va == nil && vb != nil { cleared += 1; continue }
                let da = (try? JSONSerialization.data(withJSONObject: ["v": va!], options: [.sortedKeys])) ?? Data()
                let db = (try? JSONSerialization.data(withJSONObject: ["v": vb!], options: [.sortedKeys])) ?? Data()
                if da != db { modified += 1 }
            }
        }
        return (added, modified, cleared)
    }

    private var diffSummaryText: String {
        let d = diffStats
        var parts: [String] = []
        if d.added > 0 { parts.append("+\(d.added) mapped") }
        if d.modified > 0 { parts.append("\(d.modified) updated") }
        if d.cleared > 0 { parts.append("\(d.cleared) cleared") }
        return parts.isEmpty ? "Unsaved changes" : parts.joined(separator: " · ")
    }

    private func mapKey(for button: String) -> String {
        slot == 0 ? "ps3:\(button)" : button
    }

    private func rootEntry(for button: String, in scope: String? = nil) -> [String: Any]? {
        let targetScope = scope ?? scopeID
        let page = (activitiesRoot[targetScope] as? [String: Any]) ?? [:]
        return page[mapKey(for: button)] as? [String: Any]
    }

    private func hasShortAction(_ root: [String: Any]?) -> Bool {
        guard let root else { return false }
        if let action = root["action"] as? String ?? root["type"] as? String {
            if action == "activity_stop" || action == "activity_start" { return true }
        }
        if let cmd = root["command"] as? String, !cmd.isEmpty { return true }
        return false
    }

    private func stageEntry(for button: String, stage: PressStage, in scope: String? = nil) -> [String: Any]? {
        guard let root = rootEntry(for: button, in: scope) else { return nil }
        switch stage {
        case .short:
            return hasShortAction(root) ? root : nil
        case .hold:
            return root["longPress"] as? [String: Any]
        case .double:
            return root["doublePress"] as? [String: Any]
        }
    }

    private func hasHoldOrDouble(for button: String) -> (hold: Bool, double: Bool) {
        let root = rootEntry(for: button) ?? inheritedRoot(for: button)
        return (
            hold: (root?["longPress"] as? [String: Any]) != nil,
            double: (root?["doublePress"] as? [String: Any]) != nil
        )
    }

    private func inheritedRoot(for button: String) -> [String: Any]? {
        guard scopeID != "-1" else { return nil }
        return rootEntry(for: button, in: "-1")
    }

    private func inheritedEntry(for button: String, stage: PressStage) -> [String: Any]? {
        guard scopeID != "-1" else { return nil }
        return stageEntry(for: button, stage: stage, in: "-1")
    }

    private func isStaleBinding(_ entry: [String: Any]?) -> Bool {
        guard let entry else { return false }
        let action = (entry["action"] as? String) ?? (entry["type"] as? String) ?? "device_cmd"
        if action == "activity_stop" { return false }
        if action == "activity_start" {
            guard let id = entry["activityId"] as? String else { return true }
            return !model.activities.contains(where: { $0.id == id })
        }
        guard let cmd = entry["command"] as? String, !cmd.isEmpty else { return true }
        guard let devID = entry["deviceId"] as? String,
              let dev = model.devices.first(where: { $0.id == devID })
        else { return true }
        return !dev.catalog.contains(where: { $0.name.caseInsensitiveCompare(cmd) == .orderedSame })
    }

    private func buttonState(for button: String) -> ButtonStateKind {
        if let explicit = stageEntry(for: button, stage: .short) {
            return isStaleBinding(explicit) ? .stale : .mapped
        }
        if let inherited = inheritedEntry(for: button, stage: .short) {
            return isStaleBinding(inherited) ? .stale : .inherited
        }
        if defaultCandidates(for: button) != nil {
            return .hasDefault
        }
        return .unmapped
    }

    private func matchesFilter(_ button: String, _ targetFilter: ButtonFilter? = nil) -> Bool {
        let state = buttonState(for: button)
        switch targetFilter ?? filter {
        case .all: return true
        case .mapped: return state == .mapped || state == .inherited
        case .unmapped: return state == .unmapped || state == .hasDefault
        case .defaults: return state == .hasDefault
        case .issues: return state == .stale
        }
    }

    private func filterCount(_ item: ButtonFilter) -> Int {
        activeButtons.filter { matchesFilter($0, item) }.count
    }

    private var coverageStats: (mapped: Int, total: Int, issues: Int) {
        let total = activeButtons.count
        var mapped = 0
        var issues = 0
        for b in activeButtons {
            switch buttonState(for: b) {
            case .mapped, .inherited: mapped += 1
            case .stale: issues += 1
            default: break
            }
        }
        return (mapped, total, issues)
    }

    private var focusedStateColor: Color {
        guard let btn = selectedButton else { return sky }
        return buttonState(for: btn).color
    }

    private func describeBinding(_ entry: [String: Any]?) -> String? {
        guard let entry else { return nil }
        let action = (entry["action"] as? String) ?? (entry["type"] as? String) ?? "device_cmd"
        switch action {
        case "activity_stop":
            return "Stop activity"
        case "activity_start":
            if let id = entry["activityId"] as? String,
               let act = model.activities.first(where: { $0.id == id }) {
                return "Start \(act.name)"
            }
            return "Missing activity"
        default:
            guard let cmd = entry["command"] as? String, !cmd.isEmpty else { return nil }
            if let devID = entry["deviceId"] as? String,
               let dev = model.devices.first(where: { $0.id == devID }) {
                return "\(dev.name) · \(cmd)"
            }
            return "Missing device · \(cmd)"
        }
    }

    private func shortSummary(for entry: [String: Any]?) -> String {
        guard let entry else { return "Unmapped" }
        let action = (entry["action"] as? String) ?? (entry["type"] as? String) ?? "device_cmd"
        if action == "activity_stop" { return "Off" }
        if action == "activity_start" {
            if let id = entry["activityId"] as? String,
               let act = model.activities.first(where: { $0.id == id }) {
                return act.name
            }
            return "Start"
        }
        return (entry["command"] as? String) ?? "Mapped"
    }

    private func testableCommand(for entry: [String: Any]?) -> (device: Device, entry: DeviceCommand?, command: String)? {
        guard let entry, !isStaleBinding(entry) else { return nil }
        let action = (entry["action"] as? String) ?? (entry["type"] as? String) ?? "device_cmd"
        guard action == "device_cmd" || action == "command",
              let devID = entry["deviceId"] as? String,
              let cmd = entry["command"] as? String, !cmd.isEmpty,
              let dev = model.devices.first(where: { $0.id == devID })
        else { return nil }
        let cmdID = entry["commandId"] as? String
        let matched = dev.catalog.first(where: {
            if let cmdID, let eid = $0.id { return eid == cmdID }
            return $0.name.caseInsensitiveCompare(cmd) == .orderedSame
        })
        return (dev, matched, matched?.name ?? cmd)
    }

    private func setBinding(_ value: [String: Any]?, for button: String, stage targetStage: PressStage) {
        let key = mapKey(for: button)
        var acts = activitiesRoot
        var page = (acts[scopeID] as? [String: Any]) ?? [:]
        var root = (page[key] as? [String: Any]) ?? [:]

        switch targetStage {
        case .short:
            let keptHold = root["longPress"]
            let keptDouble = root["doublePress"]
            let keptLongMs = root["longPressMs"]
            let keptDoubleMs = root["doublePressMs"]
            root = value ?? [:]
            if let keptHold { root["longPress"] = keptHold }
            if let keptDouble { root["doublePress"] = keptDouble }
            if let keptLongMs { root["longPressMs"] = keptLongMs }
            if let keptDoubleMs { root["doublePressMs"] = keptDoubleMs }
        case .hold:
            if let value { root["longPress"] = value }
            else { root.removeValue(forKey: "longPress") }
        case .double:
            if let value { root["doublePress"] = value }
            else { root.removeValue(forKey: "doublePress") }
        }

        let stillHasContent = hasShortAction(root)
            || root["longPress"] != nil
            || root["doublePress"] != nil
        if stillHasContent {
            page[key] = root
        } else {
            page.removeValue(forKey: key)
        }

        acts[scopeID] = page
        if rawMap["activities"] is [String: Any] {
            rawMap["activities"] = acts
        } else {
            rawMap = acts
        }
        statusMessage = ""
    }

    private func stepFiltered(_ delta: Int) {
        let list = filteredButtons
        guard !list.isEmpty else { return }
        let next: String
        if let current = selectedButton, let idx = list.firstIndex(of: current) {
            next = list[(idx + delta + list.count) % list.count]
        } else {
            next = delta >= 0 ? list[0] : list[list.count - 1]
        }
        withAnimation(.spring(response: 0.32, dampingFraction: 0.86)) {
            selectedButton = next
            focusedButton = next
        }
    }

    private func applyDefaults(using device: Device) {
        var applied = 0
        for btn in activeButtons where stageEntry(for: btn, stage: .short) == nil {
            guard let entry = defaultDeviceCommand(for: btn, on: device) else { continue }
            setBinding(makeDeviceBinding(device: device, entry: entry), for: btn, stage: .short)
            applied += 1
        }
        statusMessage = applied > 0
            ? "Mapped \(applied) default button\(applied == 1 ? "" : "s") to \(device.name)."
            : "All matching buttons for \(device.name) are already mapped."
    }

    private func rankAudioDevice(_ device: Device) -> Int {
        let label = (device.type + " " + device.name).lowercased()
        if ["receiver", "audio", "soundbar", "amplifier", "avr"].contains(where: label.contains) { return 0 }
        if label.contains("television") || device.type.lowercased() == "tv" { return 1 }
        return 2
    }

    private func applySmartActivityDefaults() {
        let pool: [Device]
        if let act = activeActivity {
            let inAct = act.deviceIDs.compactMap { id in model.devices.first(where: { $0.id == id }) }
            pool = inAct.isEmpty ? model.devices : inAct
        } else {
            pool = model.devices
        }
        guard !pool.isEmpty else { return }

        let audioDevice = pool.sorted(by: { rankAudioDevice($0) < rankAudioDevice($1) }).first!
        let sourceDevice = pool.first(where: { rankAudioDevice($0) == 2 }) ?? pool.first!

        var applied = 0
        for btn in activeButtons where stageEntry(for: btn, stage: .short) == nil {
            let target = HarmonyRemoteSpec.isVolumeButton(btn) ? audioDevice : sourceDevice
            if let entry = defaultDeviceCommand(for: btn, on: target) {
                setBinding(makeDeviceBinding(device: target, entry: entry), for: btn, stage: .short)
                applied += 1
            } else if target.id != audioDevice.id, let entry = defaultDeviceCommand(for: btn, on: audioDevice) {
                setBinding(makeDeviceBinding(device: audioDevice, entry: entry), for: btn, stage: .short)
                applied += 1
            }
        }
        let scopeName = activeActivity?.name ?? "Default"
        statusMessage = applied > 0
            ? "Smart-filled \(applied) keys for \(scopeName) (\(sourceDevice.name) + \(audioDevice.name) volume)."
            : "All matching default keys for \(scopeName) are already mapped."
    }

    private func testFocusedButton() async {
        guard !testing, let btn = selectedButton, let api = model.client else { return }
        let entry = stageEntry(for: btn, stage: stage) ?? inheritedEntry(for: btn, stage: stage)
        guard let target = testableCommand(for: entry) else {
            statusMessage = "No testable device command on \(displayName(for: btn))."
            return
        }
        testing = true
        defer { testing = false }
        do {
            if let catalogEntry = target.entry {
                try await api.send(deviceID: target.device.id, entry: catalogEntry)
            } else {
                try await api.send(deviceID: target.device.id, command: target.command)
            }
            lastPressedButton = btn
            pressPulseID += 1
            statusMessage = "Sent \(target.device.name) · \(target.entry?.label ?? target.command)"
        } catch {
            statusMessage = HubError.message(for: error)
        }
    }

    private func requestClose() {
        if isDirty {
            showDiscardAlert = true
        } else {
            dismiss()
        }
    }

    var body: some View {
        ZStack {
            RadialGradient(
                colors: [
                    Color(red: 0.06, green: 0.16, blue: 0.26),
                    Color(red: 0.03, green: 0.04, blue: 0.08)
                ],
                center: .topLeading,
                startRadius: 0,
                endRadius: 1700
            )
            .ignoresSafeArea()

            VStack(spacing: 18) {
                headerBar
                if loading {
                    Spacer()
                    ProgressView("Loading remote layout…")
                    Spacer()
                } else if let errorMessage {
                    Spacer()
                    VStack(spacing: 18) {
                        Image(systemName: "exclamationmark.triangle")
                            .font(.system(size: 46))
                            .foregroundStyle(.orange)
                        Text(errorMessage).multilineTextAlignment(.center)
                        Button("Close") { dismiss() }
                    }
                    Spacer()
                } else {
                    HStack(alignment: .center, spacing: 52) {
                        VStack(spacing: 12) {
                            HStack(spacing: 12) {
                                Button {
                                    withAnimation(.spring(response: 0.35, dampingFraction: 0.85)) {
                                        focusZoom.toggle()
                                    }
                                } label: {
                                    Label(focusZoom ? "Zoom 1.55×" : "Focus zoom",
                                          systemImage: focusZoom ? "minus.magnifyingglass" : "plus.magnifyingglass")
                                        .font(.caption.weight(.semibold))
                                }
                                .buttonStyle(.bordered)
                                .tint(focusZoom ? sky : .white)

                                Button {
                                    listening.toggle()
                                } label: {
                                    Label(listening ? "Listening…" : "Listen",
                                          systemImage: "antenna.radiowaves.left.and.right")
                                        .font(.caption.weight(.semibold))
                                }
                                .buttonStyle(.bordered)
                                .tint(listening ? .mint : .white)
                            }
                            zoneQuickJumps
                            remoteCanvas
                        }
                        .focusSection()

                        inspectorPanel
                            .focusSection()
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)

                    Text("Move focus to inspect · Click to map · Play/Pause to test · Menu to close")
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(.white.opacity(0.45))
                        .tracking(0.4)
                }
            }
            .padding(.horizontal, 64)
            .padding(.vertical, 28)
        }
        .onExitCommand { requestClose() }
        .onPlayPauseCommand { Task { await testFocusedButton() } }
        .alert("Discard unsaved changes?", isPresented: $showDiscardAlert) {
            Button("Keep editing", role: .cancel) {}
            Button("Discard", role: .destructive) { dismiss() }
        } message: {
            Text("\(diffSummaryText) will be lost.")
        }
        .task { await load() }
        .task(id: listening) { await listenForPresses() }
        .sheet(isPresented: $showCommandPicker) {
            CommandPickerSheet(
                buttonLabel: "\(selectedLabel) · \(stage.rawValue)",
                activities: model.activities,
                activeActivity: activeActivity,
                devices: model.devices,
                onPickCommand: { device, entry in
                    if let btn = selectedButton {
                        setBinding(makeDeviceBinding(device: device, entry: entry), for: btn, stage: stage)
                    }
                },
                onPickActivityAction: { payload in
                    if let btn = selectedButton {
                        setBinding(payload, for: btn, stage: stage)
                    }
                }
            )
        }
        .sheet(isPresented: $showDefaultsPicker) {
            DefaultsDeviceSheet(
                activity: activeActivity,
                devices: model.devices,
                matchCounter: { device in
                    activeButtons.filter { defaultDeviceCommand(for: $0, on: device) != nil }.count
                },
                onSmartFill: { applySmartActivityDefaults() },
                onPick: { device in applyDefaults(using: device) }
            )
        }
    }

    private var selectedLabel: String {
        guard let btn = selectedButton else { return "Select a button" }
        return displayName(for: btn)
    }

    private var headerBar: some View {
        HStack(spacing: 20) {
            VStack(alignment: .leading, spacing: 5) {
                HStack(spacing: 14) {
                    Text(remoteTitle)
                        .font(.system(size: 36, weight: .bold, design: .rounded))
                    if listening {
                        Label("Live", systemImage: "dot.radiowaves.left.and.right")
                            .font(.caption.weight(.bold))
                            .foregroundStyle(.mint)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 5)
                            .background(.mint.opacity(0.16), in: Capsule())
                    }
                }
                Text("Visual button mapper · Focus any glowing dot, or toggle Listen and press a physical key")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            if isDirty {
                Text(diffSummaryText)
                    .font(.callout.weight(.semibold))
                    .foregroundStyle(.yellow)
                    .padding(.horizontal, 18)
                    .padding(.vertical, 10)
                    .background(.yellow.opacity(0.14), in: Capsule())
                Button("Discard") {
                    if let restored = try? JSONSerialization.jsonObject(with: originalData) as? [String: Any] {
                        rawMap = restored
                        statusMessage = "Changes discarded."
                    }
                }
                Button(saving ? "Saving…" : "Save map") {
                    Task { await save() }
                }
                .disabled(saving)
                .buttonStyle(.borderedProminent)
            }
            Button("Done") { requestClose() }
        }
    }

    private var zoneQuickJumps: some View {
        let zones = remoteZones
        return ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(zones) { zone in
                    let isActive = selectedButton.map { zone.buttons.contains($0) } ?? false
                    Button {
                        if let target = primaryButton(in: zone) {
                            withAnimation(.spring(response: 0.34, dampingFraction: 0.86)) {
                                selectedButton = target
                                focusedButton = target
                            }
                        }
                    } label: {
                        Text(zone.title)
                            .font(.caption2.weight(isActive ? .bold : .medium))
                            .foregroundStyle(isActive ? .black : .white.opacity(0.82))
                            .padding(.horizontal, 12)
                            .padding(.vertical, 6)
                            .background(isActive ? sky : .white.opacity(0.08), in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 4)
        }
        .frame(maxWidth: 520)
    }

    private var remoteCanvas: some View {
        let layout = canvasSize
        let spotlightColor = listening ? Color.mint : focusedStateColor
        return ZStack {
            RoundedRectangle(cornerRadius: 36, style: .continuous)
                .fill(.white.opacity(0.05))
                .overlay(
                    RadialGradient(
                        colors: [spotlightColor.opacity(0.22), spotlightColor.opacity(0.0)],
                        center: .center,
                        startRadius: 20,
                        endRadius: 290
                    )
                    .clipShape(RoundedRectangle(cornerRadius: 36, style: .continuous))
                    .animation(.easeInOut(duration: 0.35), value: spotlightColor)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 36, style: .continuous)
                        .strokeBorder(
                            listening
                                ? LinearGradient(
                                    colors: [Color.mint.opacity(0.65), Color.mint.opacity(0.25)],
                                    startPoint: .top,
                                    endPoint: .bottom
                                )
                                : LinearGradient(
                                    colors: [Color.white.opacity(0.22), Color.white.opacity(0.06)],
                                    startPoint: .top,
                                    endPoint: .bottom
                                ),
                            lineWidth: 1.5
                        )
                )

            GeometryReader { geo in
                let pad: CGFloat = 24
                let innerW = max(1, geo.size.width - pad * 2)
                let innerH = max(1, geo.size.height - pad * 2)
                let baseScale = min(innerW / CGFloat(layout.width), innerH / CGFloat(layout.height))
                let imgW = CGFloat(layout.width) * baseScale
                let imgH = CGFloat(layout.height) * baseScale
                let offX = pad + (innerW - imgW) / 2
                let offY = pad + (innerH - imgH) / 2
                let zoom: CGFloat = focusZoom ? 1.55 : 1.0
                let cx = geo.size.width / 2
                let cy = geo.size.height / 2

                let selectedPoint: CGPoint? = selectedButton.flatMap { btn in
                    guard let xy = layout.spots[btn], xy.count == 2 else { return nil }
                    return CGPoint(x: offX + CGFloat(xy[0]) * baseScale, y: offY + CGFloat(xy[1]) * baseScale)
                }

                let panX: CGFloat = {
                    guard focusZoom, let pt = selectedPoint else { return 0 }
                    return (cx - pt.x) * (zoom - 1.0) * 0.65
                }()
                let panY: CGFloat = {
                    guard focusZoom, let pt = selectedPoint else { return 0 }
                    return (cy - pt.y) * (zoom - 1.0) * 0.85
                }()

                let screenPoint: CGPoint? = selectedPoint.map { pt in
                    CGPoint(
                        x: cx + (pt.x - cx) * zoom + panX,
                        y: cy + (pt.y - cy) * zoom + panY
                    )
                }

                ZStack {
                    ZStack {
                        Image(imageName)
                            .resizable()
                            .scaledToFit()
                            .frame(width: innerW, height: innerH)
                            .shadow(color: .black.opacity(0.75), radius: 26, x: 0, y: 14)
                            .position(x: cx, y: cy)

                        ForEach(activeButtons, id: \.self) { btn in
                            if let xy = layout.spots[btn], xy.count == 2 {
                                hotspot(
                                    for: btn,
                                    at: CGPoint(
                                        x: offX + CGFloat(xy[0]) * baseScale,
                                        y: offY + CGFloat(xy[1]) * baseScale
                                    )
                                )
                            }
                        }
                    }
                    .scaleEffect(zoom, anchor: .center)
                    .offset(x: panX, y: panY)
                    .animation(.spring(response: 0.34, dampingFraction: 0.86), value: selectedButton)
                    .animation(.spring(response: 0.34, dampingFraction: 0.86), value: focusZoom)

                    // Un-scaled HUD callout overlay so text stays crisp at 1× and never clips off-stage.
                    if let btn = selectedButton, let pt = screenPoint {
                        calloutOverlay(for: btn, at: pt, containerSize: geo.size)
                            .frame(width: geo.size.width, height: geo.size.height)
                            .allowsHitTesting(false)
                            .animation(.spring(response: 0.34, dampingFraction: 0.86), value: selectedButton)
                            .animation(.spring(response: 0.34, dampingFraction: 0.86), value: focusZoom)
                    }

                    // Stage hardware badge (top-left)
                    HStack(spacing: 6) {
                        Circle().fill(spotlightColor).frame(width: 6, height: 6)
                        Text("\(remoteModel) · \(activeButtons.count) keys")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(.white.opacity(0.85))
                            .lineLimit(1)
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .background(.ultraThinMaterial, in: Capsule())
                    .overlay(Capsule().strokeBorder(.white.opacity(0.14), lineWidth: 1))
                    .position(x: 112, y: 26)
                    .allowsHitTesting(false)

                    // Active zoom indicator (bottom-center)
                    if focusZoom {
                        Text("1.55× Zoom · \(selectedLabel)")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(.white)
                            .lineLimit(1)
                            .padding(.horizontal, 14)
                            .padding(.vertical, 6)
                            .background(.ultraThinMaterial, in: Capsule())
                            .overlay(Capsule().strokeBorder(sky.opacity(0.45), lineWidth: 1))
                            .position(x: cx, y: geo.size.height - 26)
                            .allowsHitTesting(false)
                    }
                }
                .frame(width: geo.size.width, height: geo.size.height)
                .clipped()
                .clipShape(RoundedRectangle(cornerRadius: 34, style: .continuous))
            }
        }
        .frame(width: 520, height: 660)
    }

    /// Un-scaled elbow leader line + floating frosted pill clamped cleanly within the stage bounds.
    private func calloutOverlay(for btn: String, at point: CGPoint, containerSize: CGSize) -> some View {
        let state = buttonState(for: btn)
        let entry = stageEntry(for: btn, stage: stage) ?? inheritedEntry(for: btn, stage: stage)
        let summary = shortSummary(for: entry)
        let pillRight = point.x < containerSize.width * 0.52

        let halfW: CGFloat = 128
        let targetX: CGFloat = pillRight
            ? min(containerSize.width - halfW, max(halfW, containerSize.width - halfW - 6))
            : max(halfW, min(containerSize.width - halfW, halfW + 6))
        let targetY: CGFloat = min(containerSize.height - 68, max(68, point.y))
        let shelfEdgeX: CGFloat = pillRight ? targetX - 112 : targetX + 112
        let kneeX: CGFloat = pillRight
            ? min(shelfEdgeX, max(point.x + 14, shelfEdgeX - 24))
            : max(shelfEdgeX, min(point.x - 14, shelfEdgeX + 24))

        return ZStack {
            LeaderLine(
                start: point,
                knee: CGPoint(x: kneeX, y: targetY),
                end: CGPoint(x: shelfEdgeX, y: targetY)
            )
            .stroke(state.color.opacity(0.9), style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))

            Circle()
                .fill(state.color)
                .frame(width: 8, height: 8)
                .shadow(color: state.color.opacity(0.9), radius: 6)
                .position(point)

            HStack(spacing: 8) {
                Circle().fill(state.color).frame(width: 7, height: 7)
                VStack(alignment: .leading, spacing: 1) {
                    Text(displayName(for: btn))
                        .font(.system(size: 19, weight: .bold, design: .rounded))
                        .foregroundStyle(.white)
                        .lineLimit(1)
                        .truncationMode(.tail)
                    Text("→ \(summary)")
                        .font(.system(size: 17, weight: .medium))
                        .foregroundStyle(state == .stale ? .orange : .white.opacity(0.84))
                        .lineLimit(1)
                        .truncationMode(.tail)
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .frame(maxWidth: 240, alignment: .leading)
            .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .strokeBorder(state.color.opacity(0.65), lineWidth: 1.25)
            )
            .position(x: targetX, y: targetY)
        }
    }

    private func hotspot(for btn: String, at point: CGPoint) -> some View {
        let isSelected = selectedButton == btn
        let isFocused = focusedButton == btn
        let state = buttonState(for: btn)
        let extras = hasHoldOrDouble(for: btn)
        let isPrimary = HarmonyRemoteSpec.isPrimaryButton(btn)
        let matches = matchesFilter(btn)
        let isPulsing = lastPressedButton == btn
        let dotSize: CGFloat = {
            if isFocused || isSelected { return isPrimary ? 24 : 19 }
            return isPrimary ? 18 : 13
        }()

        return Button {
            selectedButton = btn
            showCommandPicker = true
        } label: {
            ZStack {
                if isPulsing {
                    Circle()
                        .strokeBorder(Color.mint, lineWidth: 2.5)
                        .frame(width: dotSize + 24, height: dotSize + 24)
                        .opacity(0.75)
                }
                if isFocused || isSelected {
                    Circle()
                        .fill(state.color.opacity(0.28))
                        .frame(width: dotSize + 18, height: dotSize + 18)
                }
                Circle()
                    .fill(state == .mapped ? state.color : .black.opacity(0.62))
                    .frame(width: dotSize, height: dotSize)
                    .overlay(
                        Circle()
                            .strokeBorder(state.color, lineWidth: (isFocused || isSelected) ? 2.75 : 2)
                    )
                if extras.hold || extras.double {
                    Circle()
                        .fill(extras.hold ? Color.yellow : Color.purple)
                        .frame(width: 6, height: 6)
                        .offset(x: dotSize * 0.45, y: -dotSize * 0.45)
                }
            }
        }
        .buttonStyle(.plain)
        .opacity(matches || isSelected || isFocused ? 1.0 : 0.18)
        .focused($focusedButton, equals: btn)
        .onChange(of: focusedButton) { _, newValue in
            if newValue == btn { selectedButton = btn }
        }
        .position(point)
        .animation(.easeOut(duration: 0.14), value: isFocused)
        .animation(.easeOut(duration: 0.18), value: pressPulseID)
        .accessibilityLabel(displayName(for: btn))
    }

    private var inspectorPanel: some View {
        let stats = coverageStats
        let fraction = stats.total > 0 ? Double(stats.mapped) / Double(stats.total) : 0
        let listCount = filteredButtons.count

        return VStack(alignment: .leading, spacing: 18) {
            // Activity scope selector
            VStack(alignment: .leading, spacing: 10) {
                Text("ACTIVITY SCOPE")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)
                    .tracking(1.4)
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 12) {
                        scopeChip(id: "-1", title: "All activities (Default)")
                        ForEach(model.activities) { act in
                            scopeChip(id: act.id, title: act.name)
                        }
                    }
                }
            }

            // Coverage bar + Filter pills + Prev/Next filtered stepper
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text("\(stats.mapped) / \(stats.total) mapped")
                        .font(.callout.weight(.semibold).monospacedDigit())
                    if stats.issues > 0 {
                        Label("\(stats.issues) issue\(stats.issues == 1 ? "" : "s")", systemImage: "exclamationmark.triangle.fill")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.orange)
                    }
                    Spacer()
                    HStack(spacing: 16) {
                        legendDot(color: sky, label: "Mapped")
                        legendDot(color: .mint, label: "Default")
                        legendDot(color: .orange, label: "Stale")
                        legendDot(color: .white.opacity(0.55), label: "Unmapped")
                    }
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                }
                GeometryReader { bar in
                    ZStack(alignment: .leading) {
                        Capsule().fill(.white.opacity(0.10))
                        Capsule()
                            .fill(sky)
                            .frame(width: max(0, bar.size.width * fraction))
                            .animation(.easeOut(duration: 0.25), value: fraction)
                    }
                }
                .frame(height: 6)

                HStack(spacing: 10) {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(ButtonFilter.allCases) { item in
                                filterPill(item)
                            }
                        }
                    }
                    Spacer(minLength: 8)
                    HStack(spacing: 6) {
                        Button {
                            stepFiltered(-1)
                        } label: {
                            Label("Prev", systemImage: "chevron.left")
                                .font(.caption.weight(.semibold))
                        }
                        .buttonStyle(.bordered)
                        .disabled(listCount == 0)

                        Button {
                            stepFiltered(1)
                        } label: {
                            HStack(spacing: 4) {
                                Text("Next")
                                Image(systemName: "chevron.right")
                            }
                            .font(.caption.weight(.semibold))
                        }
                        .buttonStyle(.bordered)
                        .disabled(listCount == 0)
                    }
                }
            }

            // Selected button inspector card with 3-stage overview tiles, Quick-bind, and Live Test
            VStack(alignment: .leading, spacing: 16) {
                if let btn = selectedButton {
                    let explicit = stageEntry(for: btn, stage: stage)
                    let inherited = inheritedEntry(for: btn, stage: stage)
                    let explicitText = describeBinding(explicit)
                    let inheritedText = describeBinding(inherited)
                    let stale = isStaleBinding(explicit ?? inherited)
                    let canTest = testableCommand(for: explicit ?? inherited) != nil
                    let suggestion = (stage == .short && explicit == nil) ? suggestedDefault(for: btn) : nil
                    let ctaTitle = (scopeID != "-1" && explicit == nil && inherited != nil)
                        ? "Override for \(activeActivity?.name ?? "activity")…"
                        : "Choose command…"

                    HStack(alignment: .firstTextBaseline) {
                        Text(selectedLabel)
                            .font(.system(size: 34, weight: .bold, design: .rounded))
                        Spacer()
                        Text(btn)
                            .font(.caption.monospaced())
                            .foregroundStyle(.secondary)
                    }

                    // 3-Stage Overview Tiles (Short · Hold · Double)
                    HStack(spacing: 12) {
                        ForEach(PressStage.allCases) { s in
                            stageTile(for: btn, targetStage: s)
                        }
                    }

                    if slot == 0 && stage != .short {
                        Text("Saved in map · RF remotes execute Hold & Double natively.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }

                    if let explicitText {
                        Label(
                            stale ? "Stale · \(explicitText)" : explicitText,
                            systemImage: stale ? "exclamationmark.triangle.fill" : "checkmark.circle.fill"
                        )
                        .font(.title3.weight(.medium))
                        .foregroundStyle(stale ? .orange : sky)
                    } else if let inheritedText {
                        Label(
                            stale ? "Inherited (stale) · \(inheritedText)" : "Inherited · \(inheritedText)",
                            systemImage: stale ? "exclamationmark.triangle.fill" : "arrow.turn.down.right"
                        )
                        .font(.title3)
                        .foregroundStyle(stale ? .orange : .secondary)
                    } else if stage == .short, let candidates = defaultCandidates(for: btn) {
                        Label("Unmapped · Suggests \(candidates.joined(separator: " / "))", systemImage: "sparkles")
                            .font(.callout)
                            .foregroundStyle(.mint)
                    } else {
                        Label("No \(stage.rawValue.lowercased()) action", systemImage: "circle.dashed")
                            .font(.title3)
                            .foregroundStyle(.secondary)
                    }

                    if let suggestion {
                        Button {
                            setBinding(makeDeviceBinding(device: suggestion.device, entry: suggestion.entry), for: btn, stage: .short)
                            statusMessage = "Quick-bound \(displayName(for: btn)) → \(suggestion.device.name) · \(suggestion.entry.label ?? suggestion.entry.name)"
                        } label: {
                            Label(
                                "Quick bind: \(suggestion.device.name) · \(suggestion.entry.label ?? suggestion.entry.name)",
                                systemImage: "sparkles"
                            )
                            .font(.callout.weight(.semibold))
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(.mint)
                    }

                    HStack(spacing: 14) {
                        Button(ctaTitle) { showCommandPicker = true }
                            .buttonStyle(.borderedProminent)
                        if canTest {
                            Button {
                                Task { await testFocusedButton() }
                            } label: {
                                Label(testing ? "Sending…" : "Test", systemImage: "paperplane.fill")
                            }
                            .buttonStyle(.bordered)
                            .disabled(testing)
                        }
                        if explicitText != nil {
                            Button("Clear") { setBinding(nil, for: btn, stage: stage) }
                        }
                    }
                    .padding(.top, 2)
                } else {
                    Text("Move focus onto any button dot on the remote to view or change its command.")
                        .foregroundStyle(.secondary)
                }
            }
            .padding(26)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 28, style: .continuous)
                    .fill(.white.opacity(0.06))
                    .overlay(
                        RoundedRectangle(cornerRadius: 28, style: .continuous)
                            .strokeBorder(.white.opacity(0.12), lineWidth: 1)
                    )
            )

            // One-click Smart Activity Fill + device defaults picker
            HStack(spacing: 14) {
                if activeActivity != nil {
                    Button {
                        applySmartActivityDefaults()
                    } label: {
                        Label("Smart fill activity", systemImage: "sparkles")
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(.mint)
                }
                Button {
                    showDefaultsPicker = true
                } label: {
                    Label("Apply default mappings…", systemImage: "wand.and.stars")
                }
            }

            if !statusMessage.isEmpty {
                Text(statusMessage)
                    .font(.callout.weight(.medium))
                    .foregroundStyle(sky)
            }
            Spacer()
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func stageTile(for btn: String, targetStage: PressStage) -> some View {
        let explicit = stageEntry(for: btn, stage: targetStage)
        let inherited = inheritedEntry(for: btn, stage: targetStage)
        let entry = explicit ?? inherited
        let isActive = stage == targetStage
        let stale = isStaleBinding(entry)
        let summaryText: String = {
            guard let entry else { return "—" }
            let raw = shortSummary(for: entry)
            return explicit == nil ? "Inherited · \(raw)" : raw
        }()

        return Button {
            stage = targetStage
        } label: {
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 7) {
                    Circle()
                        .fill(entry == nil ? .white.opacity(0.25) : (stale ? .orange : targetStage.indicatorColor))
                        .frame(width: 8, height: 8)
                    Text(targetStage.rawValue)
                        .font(.caption.weight(isActive ? .bold : .semibold))
                        .foregroundStyle(isActive ? .white : .white.opacity(0.78))
                }
                Text(summaryText)
                    .font(.caption2.weight(.medium))
                    .foregroundStyle(stale ? .orange : (entry == nil ? .white.opacity(0.4) : .white.opacity(0.88)))
                    .lineLimit(1)
                    .truncationMode(.tail)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(isActive ? targetStage.indicatorColor.opacity(0.18) : .white.opacity(0.05))
                    .overlay(
                        RoundedRectangle(cornerRadius: 16, style: .continuous)
                            .strokeBorder(
                                isActive ? targetStage.indicatorColor.opacity(0.8) : .white.opacity(0.10),
                                lineWidth: isActive ? 1.5 : 1
                            )
                    )
            )
        }
        .buttonStyle(.plain)
    }

    private func scopeChip(id: String, title: String) -> some View {
        let active = scopeID == id
        return Button {
            scopeID = id
        } label: {
            Text(title)
                .font(.callout.weight(active ? .bold : .regular))
                .foregroundStyle(active ? .black : .white)
                .padding(.horizontal, 18)
                .padding(.vertical, 9)
                .background(active ? sky : .white.opacity(0.09), in: Capsule())
        }
        .buttonStyle(.plain)
    }

    private func filterPill(_ item: ButtonFilter) -> some View {
        let active = filter == item
        let count = filterCount(item)
        let isIssuesWarning = item == .issues && count > 0
        return Button {
            filter = item
        } label: {
            HStack(spacing: 6) {
                Text(item.rawValue)
                Text("\(count)")
                    .font(.caption2.weight(.bold).monospacedDigit())
                    .foregroundStyle(
                        active
                            ? (isIssuesWarning ? .orange : .black.opacity(0.7))
                            : (isIssuesWarning ? .orange : .white.opacity(0.6))
                    )
            }
            .font(.caption.weight(active ? .bold : .medium))
            .foregroundStyle(active ? .black : (isIssuesWarning ? .orange : .white.opacity(0.85)))
            .padding(.horizontal, 13)
            .padding(.vertical, 6)
            .background(
                active
                    ? Color.white
                    : (isIssuesWarning ? Color.orange.opacity(0.16) : Color.white.opacity(0.08)),
                in: Capsule()
            )
        }
        .buttonStyle(.plain)
    }

    private func legendDot(color: Color, label: String) -> some View {
        HStack(spacing: 5) {
            Circle().fill(color).frame(width: 8, height: 8)
            Text(label)
        }
    }

    private func listenForPresses() async {
        guard listening, let api = model.client else { return }
        let socket: URLSessionWebSocketTask
        do {
            socket = try await api.eventSocket()
        } catch {
            statusMessage = "Live listen unavailable: \(HubError.message(for: error))"
            listening = false
            return
        }
        socket.resume()
        defer {
            socket.cancel(with: .goingAway, reason: nil)
        }
        statusMessage = "Listening for a physical button press…"
        while !Task.isCancelled && listening {
            do {
                let message = try await socket.receive()
                let data: Data
                switch message {
                case .string(let text): data = Data(text.utf8)
                case .data(let raw): data = raw
                @unknown default: continue
                }
                guard let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                      json["type"] as? String == "button",
                      json["action"] as? String == "press",
                      let btnName = json["button"] as? String
                else { continue }

                let evSlot = json["slot"] as? Int ?? 0
                let evSource = json["source"] as? String ?? ""
                if slot == 0 {
                    guard evSource == "bt_remote" || evSlot == 0 else { continue }
                } else {
                    guard evSlot == slot else { continue }
                }

                if let matched = activeButtons.first(where: { $0.caseInsensitiveCompare(btnName) == .orderedSame }) {
                    selectedButton = matched
                    focusedButton = matched
                    lastPressedButton = matched
                    pressPulseID += 1
                    statusMessage = "Pressed: \(displayName(for: matched))"
                }
            } catch {
                if !Task.isCancelled {
                    statusMessage = "Listen stopped."
                    listening = false
                }
                break
            }
        }
    }

    private func load() async {
        loading = true
        errorMessage = nil
        defer { loading = false }
        guard let api = model.client else {
            errorMessage = "Not connected to a Hub."
            return
        }
        do {
            let readRoute = slot == 0 ? "remote-mapping" : "rf-mapping?slot=\(slot)"
            async let mapDataTask = api.mapperRequest(readRoute, slot: slot, payload: nil)
            if let pluginID {
                async let profileTask = api.remoteInput(pluginID)
                let (profile, mapData) = try await (profileTask, mapDataTask)
                input = profile
                if let obj = try JSONSerialization.jsonObject(with: mapData) as? [String: Any] {
                    rawMap = obj
                    originalData = try JSONSerialization.data(withJSONObject: obj, options: [.sortedKeys])
                }
            } else {
                let mapData = try await mapDataTask
                if let obj = try JSONSerialization.jsonObject(with: mapData) as? [String: Any] {
                    rawMap = obj
                    originalData = try JSONSerialization.data(withJSONObject: obj, options: [.sortedKeys])
                }
            }
            if let running = model.running {
                scopeID = running.id
            }
            selectedButton = activeButtons.first(where: { $0.caseInsensitiveCompare("select") == .orderedSame }) ?? activeButtons.first
            focusedButton = selectedButton
        } catch {
            errorMessage = HubError.message(for: error)
        }
    }

    private func save() async {
        guard let api = model.client else { return }
        saving = true
        defer { saving = false }
        do {
            let writeRoute = slot == 0 ? "remote-mapping-save" : "rf-mapping-save?slot=\(slot)"
            let payload = try JSONSerialization.data(withJSONObject: rawMap, options: [.sortedKeys])
            _ = try await api.mapperRequest(writeRoute, slot: slot, payload: payload)
            originalData = payload
            statusMessage = "Button map saved to Hub."
        } catch {
            statusMessage = HubError.message(for: error)
        }
    }
}

private extension Array {
    subscript(safe index: Int) -> Element? {
        indices.contains(index) ? self[index] : nil
    }
}

private struct CommandPickerSheet: View {
    private enum PickerTab: Hashable {
        case all
        case activityActions
        case device(String)
    }

    @Environment(\.dismiss) private var dismiss
    let buttonLabel: String
    let activities: [Activity]
    let activeActivity: Activity?
    let devices: [Device]
    let onPickCommand: (Device, DeviceCommand) -> Void
    let onPickActivityAction: ([String: Any]) -> Void

    @State private var selectedTab: PickerTab = .all

    private var sortedDevices: [Device] {
        guard let ids = activeActivity?.deviceIDs else { return devices }
        let set = Set(ids)
        return devices.sorted { a, b in
            let aIn = set.contains(a.id)
            let bIn = set.contains(b.id)
            if aIn != bIn { return aIn }
            return a.name < b.name
        }
    }

    private func transportBadge(_ raw: String?) -> String? {
        guard let raw, !raw.isEmpty else { return nil }
        switch raw.lowercased() {
        case "ir": return "IR"
        case "network", "net", "ip", "plugin": return "Net"
        case "ble", "bluetooth": return "BT"
        default: return raw.capitalized
        }
    }

    private var showActivityActions: Bool {
        selectedTab == .all || selectedTab == .activityActions
    }

    private var visibleDevices: [Device] {
        switch selectedTab {
        case .all: return sortedDevices
        case .activityActions: return []
        case .device(let id): return sortedDevices.filter { $0.id == id }
        }
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 12) {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 10) {
                        tabChip(.all, title: "All", highlightDot: false)
                        tabChip(.activityActions, title: "Activity actions", highlightDot: false)
                        ForEach(sortedDevices) { device in
                            let inAct = activeActivity?.deviceIDs.contains(device.id) ?? false
                            tabChip(.device(device.id), title: device.name, highlightDot: inAct)
                        }
                    }
                    .padding(.horizontal, 40)
                }

                List {
                    if showActivityActions {
                        Section("Activity actions") {
                            Button {
                                onPickActivityAction([
                                    "action": "activity_stop",
                                    "type": "activity_stop"
                                ])
                                dismiss()
                            } label: {
                                Label("Power Off (Stop current activity)", systemImage: "power")
                                    .foregroundStyle(.red)
                            }
                            ForEach(activities.filter { $0.id != "-1" }) { act in
                                Button {
                                    onPickActivityAction([
                                        "action": "activity_start",
                                        "type": "activity_start",
                                        "activityId": act.id
                                    ])
                                    dismiss()
                                } label: {
                                    Label("Start \(act.name)", systemImage: "play.circle.fill")
                                }
                            }
                        }
                    }

                    ForEach(visibleDevices) { device in
                        Section(device.name) {
                            ForEach(Array(device.catalog.enumerated()), id: \.offset) { _, entry in
                                Button {
                                    onPickCommand(device, entry)
                                    dismiss()
                                } label: {
                                    HStack(spacing: 10) {
                                        Text(entry.label ?? entry.name)
                                        Spacer()
                                        if let transport = transportBadge(entry.transport) {
                                            Text(transport)
                                                .font(.caption2.weight(.semibold))
                                                .foregroundStyle(sky)
                                                .padding(.horizontal, 10)
                                                .padding(.vertical, 3)
                                                .background(sky.opacity(0.14), in: Capsule())
                                        }
                                        if let badge = entry.holdBadge {
                                            Text(badge)
                                                .font(.caption2.weight(.semibold))
                                                .foregroundStyle(.white.opacity(0.75))
                                                .padding(.horizontal, 10)
                                                .padding(.vertical, 3)
                                                .background(.white.opacity(0.10), in: Capsule())
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            .navigationTitle("Map \(buttonLabel)")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
        }
    }

    private func tabChip(_ tab: PickerTab, title: String, highlightDot: Bool) -> some View {
        let active = selectedTab == tab
        return Button {
            selectedTab = tab
        } label: {
            HStack(spacing: 6) {
                if highlightDot {
                    Circle().fill(active ? .black : sky).frame(width: 7, height: 7)
                }
                Text(title)
            }
            .font(.caption.weight(active ? .bold : .medium))
            .foregroundStyle(active ? .black : .white.opacity(0.88))
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
            .background(active ? Color.white : Color.white.opacity(0.10), in: Capsule())
        }
        .buttonStyle(.plain)
    }
}

private struct DefaultsDeviceSheet: View {
    @Environment(\.dismiss) private var dismiss
    let activity: Activity?
    let devices: [Device]
    let matchCounter: (Device) -> Int
    let onSmartFill: () -> Void
    let onPick: (Device) -> Void

    private var sortedDevices: [Device] {
        guard let ids = activity?.deviceIDs else { return devices }
        let set = Set(ids)
        return devices.sorted { a, b in
            let aIn = set.contains(a.id)
            let bIn = set.contains(b.id)
            if aIn != bIn { return aIn }
            return a.name < b.name
        }
    }

    var body: some View {
        NavigationStack {
            List {
                if let activity {
                    Section("Recommended") {
                        Button {
                            onSmartFill()
                            dismiss()
                        } label: {
                            Label("Smart activity fill · \(activity.name)", systemImage: "sparkles")
                                .foregroundStyle(.mint)
                        }
                    }
                }
                Section("Single device") {
                    ForEach(sortedDevices) { device in
                        let matchCount = matchCounter(device)
                        Button {
                            onPick(device)
                            dismiss()
                        } label: {
                            HStack {
                                Text(device.name)
                                if let ids = activity?.deviceIDs, ids.contains(device.id) {
                                    Text("In activity")
                                        .font(.caption)
                                        .foregroundStyle(sky)
                                }
                                Spacer()
                                Text("\(matchCount) matching key\(matchCount == 1 ? "" : "s")")
                                    .font(.callout)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }
            .navigationTitle("Apply defaults")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
        }
    }
}
