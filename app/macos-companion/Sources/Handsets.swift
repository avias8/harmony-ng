import AppleHubKit
import DeviceLibrary
import SwiftUI

#if HNG_INPUT
  import HNGInput

  func renderInput(_ input: Data) throws -> Data {
    guard let buffer = String(decoding: input, as: UTF8.self).withCString(hng_render_map) else {
      throw HubError.invalidResponse
    }
    defer { free(buffer) }
    return Data(bytes: buffer, count: strlen(buffer))
  }

  private struct PairingIntent {
    let title: String
    let action: Action
    let hub: HubClient
    var adding: Bool {
      if case .radio = action { return true }
      return false
    }
  }
  private struct MappingTarget: Identifiable {
    let id: Int
    let hub: HubClient
  }
#endif

struct Photo: Decodable {
  let width, height: CGFloat
  let keys: [String: [CGFloat]]
  static let all: [String: Photo] = {
    guard let url = Bundle.main.url(forResource: "photos", withExtension: "json"),
      let data = try? Data(contentsOf: url)
    else { return [:] }
    return (try? JSONDecoder().decode([String: Photo].self, from: data)) ?? [:]
  }()
  static func asset(_ model: String) -> String {
    let key = model.lowercased().replacingOccurrences(of: "harmony ", with: "")
      .replacingOccurrences(of: "_", with: "-").replacingOccurrences(of: " ", with: "-")
    if key == "ps3-bd" { return key }
    return "harmony-" + (["ultimate-one": "ultimate", "pro-2400": "elite"][key] ?? key)
  }
  func position(_ key: String) -> [CGFloat]? {
    let k = key.lowercased()
    return keys[k]
      ?? keys[
        [
          "volup": "volumeup", "voldown": "volumedown", "mute": "volumemute", "ok": "select",
          "chup": "channelup", "chdown": "channeldown", "up": "directionup",
          "down": "directiondown", "left": "directionleft", "right": "directionright",
        ][k] ?? ""]
  }
}
enum HandsetSize: String, CaseIterable {
  case fit = "Fit"
  case small = "Small"
  case medium = "Medium"
  case large = "Large"
}
/// Photo height and column count for the handset cards, all in points.
struct HandsetLayout: Equatable {
  static let spacing: CGFloat = 18
  static let heights: ClosedRange<CGFloat> = 318...860
  let photo: CGFloat
  let columns: Int
  var card: CGFloat { Self.card(photo) }
  var text: CGFloat { Self.text(photo) }

  static func card(_ photo: CGFloat) -> CGFloat { max(270, photo * 0.55) }
  static func text(_ photo: CGFloat) -> CGFloat { min(26, max(13, photo / 26)) }
  /// Everything in a card except its photo: three lines of text, buttons and padding.
  static func chrome(_ photo: CGFloat) -> CGFloat { 102 + 3.4 * text(photo) }

  /// `space` is the room for the whole grid. Fit picks the tallest photo that shows every
  /// card without scrolling, and scrolls once that would be smaller than the minimum.
  init(_ size: HandsetSize, count: Int, in space: CGSize) {
    let count = max(1, count)
    func across(_ card: CGFloat) -> Int {
      min(count, max(1, Int((space.width + Self.spacing) / (card + Self.spacing))))
    }
    func fits(_ photo: CGFloat) -> Bool {
      let card = Self.card(photo)
      let rows = CGFloat((count + across(card) - 1) / across(card))
      return card <= space.width
        && rows * (photo + Self.chrome(photo) + Self.spacing) - Self.spacing <= space.height
    }
    switch size {
    case .small: photo = Self.heights.lowerBound
    case .medium: photo = 480
    case .large: photo = 680
    case .fit:
      photo =
        stride(from: Self.heights.upperBound, to: Self.heights.lowerBound, by: -2)
        .first(where: fits) ?? Self.heights.lowerBound
    }
    columns = across(Self.card(photo))
  }
}
struct Handsets: View {
  @Environment(Session.self) var s
  @AppStorage("handsetSize") private var size = HandsetSize.fit
  @State private var header: CGFloat = 0
  @State private var footer: CGFloat = 0
  #if HNG_INPUT
    @State private var target: MappingTarget?
    @State private var intent: PairingIntent?
  #endif
  @State var confirm = false
  var body: some View {
    GeometryReader { window in
      let layout = HandsetLayout(
        size, count: cards,
        in: CGSize(
          width: window.size.width - 56,
          height: window.size.height - 56 - header - footer - 2 * HandsetLayout.spacing))
      ScrollView {
        VStack(alignment: .leading, spacing: HandsetLayout.spacing) {
          heading.onGeometryChange(for: CGFloat.self, of: \.size.height) { header = $0 }
          if s.admin {
            LazyVGrid(
              columns: Array(
                repeating: GridItem(.fixed(layout.card), spacing: HandsetLayout.spacing),
                count: layout.columns),
              spacing: HandsetLayout.spacing
            ) {
              ForEach(s.remotes) { r in
                card(
                  r.id, r.model,
                  r.name == r.model
                    ? r.model.replacingOccurrences(of: "_", with: " ").capitalized : r.name,
                  "Slot \(r.id) • \(r.linkSummary)"
                    + (r.battery.map { "   •   \($0)% battery" } ?? ""), layout)
              }
              if let bt = s.bluetooth {
                if bt.paired {
                  card(
                    0, "ps3-bd", "PS3 Blu-ray remote", bt.connected ? "Connected" : "Paired",
                    layout)
                } else if bt.hasHandset {
                  card(
                    0, "", "Bluetooth handset", bt.handsetConnected ? "Connected" : "Paired",
                    layout)
                }
              }
            }
            VStack { pairing }
              .onGeometryChange(for: CGFloat.self, of: \.size.height) { footer = $0 }
          }
        }.padding(28)
      }
    }
    #if HNG_INPUT
      .alert(
        intent?.title ?? "",
        isPresented: Binding(get: { intent != nil }, set: { if !$0 { intent = nil } }),
        presenting: intent
      ) { item in
        Button("Cancel", role: .cancel) {}
        Button(item.adding ? "Pair" : "Unpair", role: item.adding ? nil : .destructive) {
          Task { if s.api === item.hub { await s.perform(item.action) } }
        }
      } message: { item in
        Text(
          item.adding
            ? "Hold Menu and Mute together or open RF Pairing on the remote."
            : "This removes the handset from this Hub. You’ll need to pair it again to use it.")
      }
      .sheet(item: $target) { item in
        InputMapper(
          slot: item.id,
          request: { route, body in
            guard s.api === item.hub else { throw CancellationError() }
            if route == "input-preview", let body {
              return try await Task.detached { try renderInput(body) }.value
            }
            return try await item.hub.mapperRequest(route, slot: item.id, payload: body)
          }, close: { target = nil }
        ).frame(width: 840, height: 665)
      }
    #endif
    .alert("Pair a PS3 remote with this Hub?", isPresented: $confirm) {
      Button("Cancel", role: .cancel) {}
      Button("Pair") { Task { await s.perform(.pair) } }
    }
  }
  private var cards: Int {
    s.remotes.count + (s.bluetooth.map { $0.paired || $0.hasHandset } == true ? 1 : 0)
  }
  private var heading: some View {
    VStack(alignment: .leading, spacing: HandsetLayout.spacing) {
      HStack(spacing: 14) {
        Text("Handsets").font(.largeTitle.bold())
        Spacer()
        if s.admin {
          Picker("Size", selection: $size) {
            ForEach(HandsetSize.allCases, id: \.self) { Text($0.rawValue) }
          }.pickerStyle(.segmented).fixedSize()
            .help("Fit scales the remotes with the window.")
          #if HNG_INPUT
            if let api = s.api {
              Button("Add Harmony remote…") {
                intent = PairingIntent(title: "Pair a Harmony remote?", action: .radio, hub: api)
              }.disabled(!s.canControl || s.bluetooth?.pairing == true)
            }
          #endif
        }
      }
      if s.admin {
        Label(
          s.listening
            ? "Press a physical button to highlight it here." : "Waiting for live button events…",
          systemImage: "wave.3.right"
        ).foregroundStyle(.secondary)
        if let problem = s.rfProblem { Text("RF • " + problem) }
        if let problem = s.btProblem { Text("Bluetooth • " + problem) }
      } else {
        Text("Sign in as an administrator to manage handsets.")
      }
    }
  }
  @ViewBuilder private var pairing: some View {
    if let bt = s.bluetooth, !bt.paired {
      HStack(spacing: 18) {
        product("ps3-bd").resizable().scaledToFit().frame(height: 92)
        VStack(alignment: .leading, spacing: 6) {
          Text("PS3 Blu-ray remote").font(.headline)
          Text(
            bt.enabled
              ? "Hold START and ENTER until the light blinks. Keep holding while pairing."
              : "Enable Bluetooth on the Hub first."
          ).foregroundStyle(.secondary)
        }
        Spacer()
        Button(bt.pairing ? "Searching…" : "Pair…") { confirm = true }.disabled(
          !bt.enabled || bt.pairing || !s.canControl)
      }.padding().background(
        .quaternary.opacity(0.45), in: RoundedRectangle(cornerRadius: 16))
    }
  }
  private func card(
    _ slot: Int, _ model: String, _ title: String, _ detail: String, _ layout: HandsetLayout
  ) -> some View {
    let asset = Photo.asset(model)
    let key = s.pressed[slot] ?? ""
    let last = s.lastButton[slot] ?? ""
    let names = [
      "ha1": "Light 1", "ha2": "Light 2", "ha3": "Plug 1", "ha4": "Plug 2", "rockerup": "Dimmer +",
      "rockerdown": "Dimmer −",
    ]
    return VStack(spacing: 9) {
      Text(title).font(.system(size: layout.text + 2, weight: .bold)).lineLimit(1)
        .minimumScaleFactor(0.6)
      Text(detail).font(.system(size: min(17, layout.text))).foregroundStyle(.secondary)
        .lineLimit(1).minimumScaleFactor(0.7)
      if let p = Photo.all[asset] {
        let scale = layout.photo / p.height
        let dot = 13 * layout.photo / HandsetLayout.heights.lowerBound
        product(asset).resizable().interpolation(.high).frame(
          width: p.width * scale, height: layout.photo
        ).overlay(alignment: .topLeading) {
          if let xy = p.position(key) {
            Circle().fill(ice.opacity(0.45)).stroke(ice, lineWidth: 2).frame(width: dot, height: dot)
              .shadow(color: ice, radius: dot / 2.6).position(x: xy[0] * scale, y: xy[1] * scale)
          }
        }
      } else {
        Image(systemName: "av.remote").font(.system(size: layout.photo / 4))
          .frame(height: layout.photo)
      }
      Text(
        names[last.lowercased()].map { $0 + " • " + last.uppercased() }
          ?? (last.isEmpty ? "Waiting for a press" : last)
      ).font(.system(size: layout.text, weight: .medium)).foregroundStyle(ice).lineLimit(1)
        .minimumScaleFactor(0.7)
      #if HNG_INPUT
        HStack {
          if let api = s.api, slot > 0 || model == "ps3-bd" {
            Button("Unpair…", role: .destructive) {
              if let r = s.remotes.first(where: { $0.id == slot && $0.removable }) {
                intent = PairingIntent(title: "Unpair \(title)?", action: .removeRadio(r), hub: api)
              } else if slot == 0, let bt = s.bluetooth, bt.paired {
                intent = PairingIntent(title: "Unpair \(title)?", action: .removePS3(bt), hub: api)
              }
            }.disabled(
              !s.canControl
                || (slot > 0 && !s.remotes.contains(where: { $0.id == slot && $0.removable })))
          }
          if Photo.all[asset] != nil, let api = s.api, slot > 0 || model == "ps3-bd" {
            Button("Map buttons") { target = MappingTarget(id: slot, hub: api) }
              .buttonStyle(.borderedProminent).disabled(!s.canControl)
          }
        }
      #endif
    }.padding(18).frame(maxWidth: .infinity).background(
      ink.gradient, in: RoundedRectangle(cornerRadius: 20)
    ).environment(\.colorScheme, .dark)
  }
}

func product(_ name: String) -> Image {
  if let url = Bundle.main.url(forResource: name, withExtension: "png"),
    let image = NSImage(contentsOf: url)
  {
    return Image(nsImage: image)
  }
  return Image(systemName: "av.remote")
}
