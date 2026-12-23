import Foundation

/// A device that only has a power toggle. The Hub can't tell whether it is on, so a person must.
public struct HelpQuestion: Identifiable, Sendable, Hashable {
    public let id, name: String
    public init?(payload: [String: Any]) {
        guard let key = (payload["id"] as? String) ?? (payload["id"] as? Int).map(String.init), !key.isEmpty else { return nil }
        id = key
        let label = payload["name"] as? String ?? ""
        name = label.isEmpty ? key : label
    }
}

public extension HubClient {
    /// Sends the running activity's start commands again, except power toggles. The reply lists the
    /// devices to ask about.
    func sendAgain(activityID: String) async throws -> [HelpQuestion] {
        do {
            let reply = try await request("activity/help", ["activity": activityID])
            guard let rows = reply["toggleDevices"] as? [Object] else { throw HubError.invalidResponse }
            return rows.compactMap(HelpQuestion.init(payload:))
        } catch HubError.http(409) {
            throw HubError.rejected("The Hub is busy, or this activity stopped. Wait a moment and try again.")
        }
    }

    /// Answers one question. `isOn: false` sends the device's power toggle, once.
    /// Returns false when the question expired. Never repeat this after a lost reply.
    func answerHelp(deviceID: String, isOn: Bool) async throws -> Bool {
        do {
            // The Hub also refuses with 409 and 503 when it can't send the command. The question then stays open.
            _ = try await request("activity/help/answer", ["device": deviceID, "on": isOn]) { code, reason in
                guard code == 409 || code == 503, let reason, !reason.contains("no longer valid") else { return nil }
                return .rejected("The Hub didn’t send the command: \(reason).")
            }
            return true
        } catch HubError.http(let code) where code == 404 || code == 409 { return false }
    }

    /// Deletes a device and its commands. It must still be exactly what the person saw.
    func deleteDevice(_ original: Device) async throws {
        guard try await devices().first(where: { $0.id == original.id }) == original else {
            throw HubError.rejected("This device changed on the Hub. Refresh and try again.")
        }
        try Task.checkCancellation()
        do { _ = try await request("device-delete", ["deviceId": original.id]) } catch HubError.http(409) {
            throw HubError.rejected("The Hub kept this device because something still uses it, such as an activity, a key or Home Assistant.")
        }
        guard try await !devices().contains(where: { $0.id == original.id }) else {
            throw HubError.rejected("The Hub didn’t confirm that this device was removed.")
        }
    }
}
