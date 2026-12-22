#if os(macOS)
import SwiftUI
import CoreImage
import Matter

/// The user supplies the commissioning payload. It never enters a Hub request, log or preference.
struct HomeCode: Equatable {
  let manual: String
  let qr: String?

  private static func formatted(_ raw: String) -> String? {
    let digits = raw.filter { $0 != " " && $0 != "-" }
    guard digits.utf8.count == 11, digits.utf8.allSatisfy({ (48...57).contains($0) }) else { return nil }
    return "\(digits.prefix(4))-\(digits.dropFirst(4).prefix(3))-\(digits.suffix(4))"
  }

  static func decode(_ raw: String) -> Self? {
    guard raw.utf8.count <= 256 else { return nil }
    let text = raw.trimmed
    if let manual = formatted(text) { return Self(manual: manual, qr: nil) }
    guard #available(macOS 14.6, *), text.hasPrefix("MT:"), !text.contains("*"),
          let payload = MTRSetupPayload(payload: text),
          let code = payload.manualEntryCode(), let manual = formatted(code) else { return nil }
    return Self(manual: manual, qr: payload.qrCodeString())
  }

  var image: NSImage? {
    guard let qr, let filter = CIFilter(name: "CIQRCodeGenerator") else { return nil }
    filter.setValue(Data(qr.utf8), forKey: "inputMessage")
    guard let output = filter.outputImage else { return nil }
    let scaled = output.transformed(by: CGAffineTransform(scaleX: 8, y: 8))
    guard let cg = CIContext().createCGImage(scaled, from: scaled.extent) else { return nil }
    return NSImage(cgImage: cg, size: scaled.extent.size)
  }
}

struct BridgeCheck: Equatable {
  let unit, version: String
  let running: Bool
  private struct Status: Decodable {
    let hub_id, role: String
    let auth_enabled: Bool
  }
  private struct Plugin: Decodable {
    let id: String
    let version: String?
    let running, enabled, compatible, update_pending: Bool?
  }
  private struct Inventory: Decodable { let plugins: [Plugin] }

  static func read(_ request: LibraryRequest) async throws -> Self {
    let decoder = JSONDecoder()
    let entries = try decoder.decode(Inventory.self, from: await request("plugins", nil))
      .plugins.filter { $0.id == "harmony-matter" }
    guard entries.count == 1, let row = entries.first, row.compatible != false,
          row.enabled == true, let version = row.version, !version.trimmed.isEmpty,
          row.update_pending != true, let running = row.running else {
      throw LibraryError("Check the Matter bridge in the Plugin Library. It must be installed and enabled.")
    }
    let status = try decoder.decode(Status.self, from: await request("status", nil))
    let unit = status.hub_id
    guard status.auth_enabled, status.role == "admin", unit == unit.trimmed,
          !unit.isEmpty, unit.lowercased() != "unknown" else {
      throw LibraryError("Confirm the Hub and sign in as an administrator.")
    }
    return Self(unit: unit, version: version, running: running)
  }

  func restart(_ request: LibraryRequest) async throws {
    guard try await Self.read(request) == self else {
      throw LibraryError("The Hub or plugin changed. Close this guide and check again.")
    }
    try Task.checkCancellation()
    let data = try await request("plugins/action", Data(#"{"id":"harmony-matter","action":"restart"}"#.utf8))
    guard let row = try JSONSerialization.jsonObject(with: data) as? [String: Any],
          row["error"] == nil, row["ok"] as? Bool != false, row["success"] as? Bool != false else {
      throw LibraryError("Restart unconfirmed.")
    }
    let after = try await Self.read(request)
    guard after.unit == unit, after.version == version, after.running else {
      throw LibraryError("The bridge is not yet confirmed running.")
    }
  }
}

public struct MatterGuide: View {
  @Environment(\.interfaceScale) private var scale
  private let request: LibraryRequest
  private let close: () -> Void
  @State private var home = 0
  @State private var text = ""
  @State private var code: HomeCode?
  @State private var invalid = false
  @State private var bridge: BridgeCheck?
  @State private var busy = false
  @State private var confirm = false
  @State private var notice: String?

  public init(request: @escaping LibraryRequest, close: @escaping () -> Void) {
    self.request = request
    self.close = close
  }

  private var steps: [String] {
    home == 0 ? [
      "On iPhone or iPad, open Home and choose + › Add Accessory.",
      "Scan the QR code or choose More Options to enter the setup code.",
      "Choose a room. Each activity appears as a switch. To use a mapped Matter button, open its settings in Home and choose a scene or accessory for the press."
    ] : [
      "Open Google Home on the same network and add a device.",
      "Choose a Matter-enabled device. Scan the QR code or enter the setup code.",
      "Choose a home and room, then check the switches for your activities."
    ]
  }

  @MainActor private func check(restart: BridgeCheck? = nil) async {
    guard !busy else { return }
    busy = true
    notice = nil
    bridge = nil
    defer { busy = false }
    do {
      if let restart {
        try await restart.restart(request)
        bridge = BridgeCheck(unit: restart.unit, version: restart.version, running: true)
        notice = "Bridge running. If this is its first home, try pairing now."
      } else {
        bridge = try await BridgeCheck.read(request)
      }
    } catch {
      notice = restart == nil ? "Couldn’t verify an enabled bridge. Check the plugin and your administrator access."
        : "Restart unconfirmed. Refresh the plugin status before trying again."
    }
  }

  private var hint: String {
    var hint = "Enter the 11-digit code from Harmony-NG Setup › Matter."
    if #available(macOS 14.6, *) { hint += " Paste the text that starts with MT: to get a QR code." }
    return hint + " It stays on this Mac."
  }
  private func show() {
    guard !text.isEmpty else { return }
    code = HomeCode.decode(text)
    invalid = code == nil
    text = ""
  }
  public var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      LibraryHeader(title: "Pair a Home", info: "Apple Home and Google Home", symbol: "house.fill")
        .padding(.horizontal, 20).padding(.top, 20).padding(.bottom, 14)
      ScrollView {
        VStack(alignment: .leading, spacing: 15) {
          Picker("Home app", selection: $home) {
            Text("Apple Home").tag(0)
            Text("Google Home").tag(1)
          }.pickerStyle(.segmented).labelsHidden().accessibilityLabel("Home app")
          VStack(alignment: .leading, spacing: 10) {
            Text("Your pairing code").interfaceFont(.headline)
            Text(hint)
              .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            if let code {
              HStack(spacing: 18) {
                if let image = code.image {
                  Image(nsImage: image).interpolation(.none).resizable().frame(width: scale(150), height: scale(150))
                    .padding(15).background(.white, in: RoundedRectangle(cornerRadius: 10))
                    .accessibilityLabel("Matter setup QR code")
                }
                VStack(alignment: .leading, spacing: 10) {
                  Text(code.manual).interfaceFont(.title2).monospacedDigit().privacySensitive()
                  Button("Hide and Clear") { self.code = nil }
                }
              }
            } else {
              HStack {
                SecureField("Setup code", text: $text).textFieldStyle(.roundedBorder)
                  .onSubmit(show)
                Button("Show Code", action: show).disabled(text.isEmpty)
              }
              if invalid { Text("Check the code or enter all 11 digits.").foregroundStyle(.orange) }
            }
          }.padding(14).modifier(RowCard())
          ForEach(steps.indices, id: \.self) { i in
            HStack(alignment: .top, spacing: 10) {
              Text(String(i + 1)).interfaceFont(.callout, .medium).monospacedDigit().foregroundStyle(.secondary)
                .frame(width: 22 * scale.text, height: 22 * scale.text).background(.primary.opacity(0.07), in: Circle())
              Text(steps[i]).fixedSize(horizontal: false, vertical: true)
            }
          }
          DisclosureGroup("Trouble pairing?") {
            VStack(alignment: .leading, spacing: 12) {
              Text("To add another home, use pairing mode in the home app that already has it. Restarting doesn’t bring the first code back.")
              Text("The first home must join within 15 minutes after the bridge starts. Restart it to try again.")
              if let notice { Text(notice).foregroundStyle(.secondary) }
              if busy { ProgressView().controlSize(.small) }
              else if let bridge {
                HStack {
                  Label(bridge.running ? "Bridge running" : "Bridge stopped", systemImage: "dot.radiowaves.left.and.right")
                  Spacer()
                  Button("Restart Bridge…") { confirm = true }
                }
              } else { Button("Check Bridge") { Task { await check() } } }
            }.frame(maxWidth: .infinity, alignment: .leading).fixedSize(horizontal: false, vertical: true).padding(.top, 8)
          }.interfaceFont(.body)
        }.frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 20).padding(.bottom, 20)
      }
      Divider()
      HStack {
        Spacer()
        Button("Done", action: close).keyboardShortcut(.cancelAction).disabled(busy)
      }.padding(16)
    }
    .interfaceSheet(width: 560, height: 590)
    .interactiveDismissDisabled(busy)
    .task { await check() }
    .onDisappear { code = nil; text = "" }
    .alert("Restart the Matter bridge?", isPresented: $confirm) {
      Button("Cancel", role: .cancel) {}
      Button("Restart") { if let bridge { Task { await check(restart: bridge) } } }
    } message: { Text("Home control may be unavailable briefly. Existing pairings are kept.") }
  }
}
#endif
