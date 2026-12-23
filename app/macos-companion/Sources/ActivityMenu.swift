import AppleHubKit
import SwiftUI

struct ActivityMenu: View {
  let session: Session
  let openMain: () -> Void
  let openCompact: () -> Void

  private var status: String {
    if !session.online { return "Offline • Retrying…" }
    if session.draft != nil { return "Editing • Controls paused" }
    if session.current?.transitioning == true { return "Switching activities…" }
    if session.busy { return "Working…" }
    return session.active.map { "Playing • " + $0.name } ?? "Everything’s off"
  }

  var body: some View {
    if let hub = session.hub {
      Text(hub.name)
      Text(status)
      Divider()
      if session.activities.isEmpty { Text("No activities") }
      ForEach(session.activities) { activity in
        let running = activity.id == session.current?.id
        Button {
          Task { await session.perform(.start(activity.id)) }
        } label: {
          Label(
            running ? activity.name : "Start “" + activity.name + "”",
            systemImage: running ? "checkmark.circle.fill" : activityIcon(activity.name))
        }.disabled(running || !session.canControl)
      }
      Divider()
      Button("All Off", systemImage: "power") {
        Task { await session.perform(.off) }
      }.disabled(session.active == nil || !session.canControl)
      Button("Compact Remote", systemImage: "pip.enter") { openCompact() }

    } else {
      if session.busy { Text("Connecting…") }
      Button(session.login ? "Sign In to Hub…" : "Connect to Hub…", systemImage: "network") {
        openMain()
      }
    }
  }
}
struct HubsMenu: View {
  let session: Session
  let openMain: () -> Void
  var body: some View {
    if !session.recent.isEmpty {
      Menu("Hubs", systemImage: "network") {
        ForEach(session.recent, id: \.self) { origin in
          Toggle(
            session.label(for: origin),
            isOn: Binding(
              get: { session.hub != nil && session.address == origin },
              set: { _ in
                Task {
                  await session.change(to: origin)
                  if session.login { openMain() }
                }
              }))
        }
      }.disabled(session.busy || session.draft != nil)
    }
  }
}
