import AppleHubKit
import DeviceLibrary
import SwiftUI

/// Help for the running activity. Nothing is sent before a click.
struct ActivityHelp: Equatable, Identifiable {
  enum Stage: Equatable {
    case review
    case ask([HelpQuestion])
    case done
    /// The reply to an answer was lost, so the toggle may or may not have been sent.
    case unsure
  }
  let activity: Activity
  var stage = Stage.review
  var problem: String?
  /// The reply to Send Again was lost, not the reply to an answer.
  var resent = false
  var id: String { activity.id }
}

extension Session {
  /// The Hub only accepts Help from administrators.
  var canHelp: Bool { admin && canControl && active != nil }

  func sendAgain() async {
    guard let api, canHelp, let open = help, open.stage == .review, active?.id == open.id else { return }
    busy = true
    defer { busy = false }
    help?.problem = nil
    do {
      let questions = try await api.sendAgain(activityID: open.id)
      guard api === self.api, help?.id == open.id else { return }
      help?.stage = questions.isEmpty ? .done : .ask(questions)
    } catch {
      guard api === self.api else { return }
      if !refused(error) {
        help?.stage = .unsure
        help?.resent = true
      }
      helpFailed(error)
    }
  }
  /// Only a refusal from the Hub means that nothing was sent.
  private func refused(_ error: Error) -> Bool {
    switch error as? HubError {
    case .unauthorized, .http, .rejected: true
    default: false
    }
  }

  func answerHelp(_ question: HelpQuestion, isOn: Bool) async {
    guard let api, canHelp, let open = help, case .ask(let questions) = open.stage,
      questions.contains(question)
    else { return }
    busy = true
    defer { busy = false }
    help?.problem = nil
    do {
      let accepted = try await api.answerHelp(deviceID: question.id, isOn: isOn)
      guard api === self.api, help?.id == open.id else { return }
      guard accepted else {
        help?.stage = .review
        help?.problem = "That question expired. Send the commands again if you still need to."
        return
      }
      let rest = questions.filter { $0 != question }
      help?.stage = rest.isEmpty ? .done : .ask(rest)
    } catch {
      guard api === self.api else { return }
      // A toggle must never be sent twice by accident.
      if !refused(error) { help?.stage = .unsure }
      helpFailed(error)
    }
  }

  private func helpFailed(_ error: Error) {
    if case .rejected(let reason) = error as? HubError {
      help?.problem = reason
      return
    }
    failure(error)
    if help != nil, help?.stage != .unsure {
      help?.problem = message
      message = nil
    }
  }

  /// The activities that must let go of a device before the Hub deletes it.
  func uses(of device: Device) -> [Activity] {
    activities.filter {
      $0.deviceIDs.contains(device.id) || $0.settings?.requiresDevice(device.id) == true
    }
  }

  func remove(_ device: Device) async {
    guard let api, admin, online, !busy, draft == nil, uses(of: device).isEmpty else { return }
    busy = true
    defer { busy = false }
    do {
      try await api.deleteDevice(device)
      guard api === self.api else { return }
      try await reload(api)
      message = "\(device.name) was removed."
    } catch { if api === self.api { failure(error) } }
  }
}

struct HelpSheet: View {
  @Environment(Session.self) private var s
  @Environment(\.interfaceScale) private var scale
  var body: some View {
    if let help = s.help {
      VStack(alignment: .leading, spacing: 16) {
        HStack(alignment: .top, spacing: 14) {
          Image(systemName: symbol(help.stage)).font(.system(size: 26 * scale.text))
            .foregroundStyle(help.stage == .unsure ? Color.orange : .accentColor)
            .frame(width: 34 * scale.text).accessibilityHidden(true)
          VStack(alignment: .leading, spacing: 5) {
            Text(title(help)).interfaceFont(.title3, .semibold).accessibilityAddTraits(.isHeader)
            Text(detail(help)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
          }
        }
        if case .ask(let questions) = help.stage {
          VStack(spacing: 0) {
            ForEach(questions) { question in
              if question != questions.first { Divider() }
              HStack {
                Text("Is \(question.name) on?")
                Spacer()
                Button("No, Turn It On") { Task { await s.answerHelp(question, isOn: false) } }
                  .help("Sends the power command once.")
                Button("Yes") { Task { await s.answerHelp(question, isOn: true) } }
              }.padding(.vertical, 9).padding(.horizontal, 12).disabled(!s.canHelp)
                .accessibilityElement(children: .contain).accessibilityLabel(question.name)
            }
          }.background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 10))
        }
        if let problem = help.problem {
          Label(problem, systemImage: "exclamationmark.triangle.fill").foregroundStyle(.orange)
            .interfaceFont(.callout)
        }
        HStack {
          if s.busy { ProgressView().controlSize(.small) }
          Spacer()
          if help.stage == .review {
            Button("Cancel", role: .cancel) { s.help = nil }.keyboardShortcut(.cancelAction)
              .disabled(s.busy)
            Button("Send Again") { Task { await s.sendAgain() } }.keyboardShortcut(.defaultAction)
              .disabled(!s.canHelp)
          } else {
            Button("Done") { s.help = nil }.keyboardShortcut(.defaultAction).disabled(s.busy)
          }
        }
      }.padding(22).frame(width: 440 * scale.text)
    }
  }
  private func symbol(_ stage: ActivityHelp.Stage) -> String {
    switch stage {
    case .review: "lifepreserver"
    case .ask: "questionmark.circle"
    case .done: "checkmark.circle"
    case .unsure: "exclamationmark.triangle"
    }
  }
  private func title(_ help: ActivityHelp) -> String {
    switch help.stage {
    case .review: "Something not right?"
    case .ask: "Check these devices"
    case .done: "Commands sent"
    case .unsure: help.resent ? "Check your devices first" : "Check the device before you try again"
    }
  }
  private func detail(_ help: ActivityHelp) -> String {
    switch help.stage {
    case .review:
      "The Hub can send the start commands for \(help.activity.name) again. It won’t send power commands that could turn a device off."
    case .ask: "The Hub can’t tell whether these are on."
    case .done: "If a device still isn’t right, use its own remote page."
    case .unsure where help.resent:
      "The Hub didn’t answer. It may be sending the start commands now. See what happens before you send them again."
    case .unsure: "The Hub didn’t confirm the last command. The device may have received it."
    }
  }
}
