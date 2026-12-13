import AppleHubKit
import SwiftUI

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
struct Handsets: View {
  @Environment(Session.self) var s
  @State var confirm = false
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 18) {
        Text("Handsets").font(.largeTitle.bold())
        if s.admin {
          Label(
            s.listening
              ? "Press a physical button to highlight it here." : "Waiting for live button events…",
            systemImage: "wave.3.right"
          ).foregroundStyle(.secondary)
          if let problem = s.rfProblem { Text("RF • " + problem) }
          if let problem = s.btProblem { Text("Bluetooth • " + problem) }
          LazyVGrid(columns: [GridItem(.adaptive(minimum: 270), spacing: 18)], spacing: 18) {
            ForEach(s.remotes) { r in
              card(
                r.id, r.model,
                r.name == r.model
                  ? r.model.replacingOccurrences(of: "_", with: " ").capitalized : r.name,
                "Slot \(r.id)" + (r.battery.map { "   •   \($0)% battery" } ?? ""))
            }
            if let bt = s.bluetooth {
              if bt.paired {
                card(0, "ps3-bd", "PS3 Blu-ray remote", bt.connected ? "Connected" : "Paired")
              } else if bt.hasHandset {
                card(0, "", "Bluetooth handset", bt.handsetConnected ? "Connected" : "Paired")
              }
            }
          }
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
        } else {
          Text("Sign in as an administrator to manage handsets.")
        }
      }.padding(28)
    }.alert("Pair a PS3 remote with this Hub?", isPresented: $confirm) {
      Button("Cancel", role: .cancel) {}
      Button("Pair") { Task { await s.perform(.pair) } }
    }
  }
  func card(_ slot: Int, _ model: String, _ title: String, _ detail: String) -> some View {
    let asset = Photo.asset(model)
    let key = s.pressed[slot] ?? ""
    let last = s.lastButton[slot] ?? ""
    let names = [
      "ha1": "Light 1", "ha2": "Light 2", "ha3": "Plug 1", "ha4": "Plug 2", "rockerup": "Dimmer +",
      "rockerdown": "Dimmer −",
    ]
    return VStack(spacing: 9) {
      Text(title).font(.title3.bold())
      Text(detail).foregroundStyle(.secondary)
      if let p = Photo.all[asset] {
        let scale = 318 / p.height
        product(asset).resizable().frame(width: p.width * scale, height: 318).overlay(
          alignment: .topLeading
        ) {
          if let xy = p.position(key) {
            Circle().fill(ice.opacity(0.45)).stroke(ice, lineWidth: 2).frame(width: 13, height: 13)
              .shadow(color: ice, radius: 5).position(x: xy[0] * scale, y: xy[1] * scale)
          }
        }
      } else {
        Image(systemName: "av.remote").font(.system(size: 82)).frame(height: 318)
      }
      Text(
        names[last.lowercased()].map { $0 + " • " + last.uppercased() }
          ?? (last.isEmpty ? "Waiting for a press" : last)
      ).foregroundStyle(ice).fontWeight(.medium)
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
