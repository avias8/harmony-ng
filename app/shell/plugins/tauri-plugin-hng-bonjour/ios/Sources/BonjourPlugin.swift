import Foundation
import Network
import SwiftRs
import Tauri

class BrowseArgs: Decodable {
  let timeoutMs: Int?
}

/// Browses `_harmony-ng._tcp` with NWBrowser, then opens a TCP connection to each service to
/// learn its IPv4 address and port. Needs `NSBonjourServices` and `NSLocalNetworkUsageDescription`
/// in Info.plist; no multicast entitlement.
class BonjourPlugin: Plugin {
  @objc public func browse(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(BrowseArgs.self)
    let timeout = Double(min(max(args.timeoutMs ?? 2500, 200), 10_000)) / 1000
    let queue = DispatchQueue(label: "hng.bonjour")

    let browser = NWBrowser(
      for: .bonjourWithTXTRecord(type: "_harmony-ng._tcp", domain: nil), using: NWParameters())
    var results: [NWBrowser.Result] = []
    var problem: String?
    browser.browseResultsChangedHandler = { found, _ in results = Array(found) }
    browser.stateUpdateHandler = { state in
      switch state {
      case .failed(let error), .waiting(let error): problem = "\(error)"
      default: break
      }
    }
    browser.start(queue: queue)

    queue.asyncAfter(deadline: .now() + timeout * 0.6) {
      browser.cancel()
      var hubs: [[String: Any]] = []
      let group = DispatchGroup()

      for result in results {
        guard case let .service(name, _, _, _) = result.endpoint else { continue }
        var txt: [String: String] = [:]
        if case let .bonjour(record) = result.metadata {
          for (key, value) in record.dictionary { txt[key.lowercased()] = value }
        }

        let params = NWParameters.tcp
        if let ip = params.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options {
          ip.version = .v4
        }
        let connection = NWConnection(to: result.endpoint, using: params)
        var finished = false
        group.enter()
        let finish: (String?) -> Void = { origin in
          if finished { return }
          finished = true
          connection.cancel()
          if let origin { hubs.append(["instance": name, "origin": origin, "txt": txt]) }
          group.leave()
        }
        connection.stateUpdateHandler = { state in
          switch state {
          case .ready:
            if case let .hostPort(host, port)? = connection.currentPath?.remoteEndpoint {
              var text = "\(host)"
              if let percent = text.firstIndex(of: "%") { text = String(text[..<percent]) }
              if text.contains(":") { text = "[\(text)]" }
              finish("http://\(text):\(port.rawValue)")
            } else {
              finish(nil)
            }
          case .failed, .cancelled:
            finish(nil)
          default:
            break
          }
        }
        connection.start(queue: queue)
        queue.asyncAfter(deadline: .now() + timeout * 0.4) { finish(nil) }
      }

      group.notify(queue: queue) {
        if hubs.isEmpty, let problem {
          invoke.reject(problem)
        } else {
          invoke.resolve(["hubs": hubs])
        }
      }
    }
  }
}

@_cdecl("init_plugin_hng_bonjour")
public func initPlugin() -> Plugin {
  return BonjourPlugin()
}
