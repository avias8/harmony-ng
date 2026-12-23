import Foundation

private let moved = HubError.rejected("The configuration changed on the Hub. Discard your draft and refresh before editing again.")

extension HubClient {
    /// Saves an activity together with the icon that the Hub's remotes show. Nil keeps the stored icon.
    public func saveActivity(_ draft: ActivitySettings, icon: String?, original: Activity?) async throws {
        guard let icon, icon != original?.icon else { return try await saveActivity(draft, original: original) }
        guard let rows = try await request("activities")["activities"] as? [Object] else { throw HubError.invalidResponse }
        var body = try draft.body(original: original, latest: rows)
        if let original, body["icon"] as? String ?? "" != original.icon { throw moved }
        body["icon"] = icon
        _ = try await request("activity-save", body)
    }

    /// Deletes an activity. It must still be exactly what the person saw. Its devices stay.
    public func deleteActivity(_ original: Activity) async throws {
        guard original.id != "-1", try await activities().first(where: { $0.id == original.id }) == original else { throw moved }
        try Task.checkCancellation()
        do { _ = try await request("activity-delete", ["id": original.id]) } catch HubError.http(409) {
            throw HubError.rejected("This activity is on. Power it off first, then delete it.")
        }
    }

    /// Lists the activities in this order, on the Hub and on its remotes. Writes only those that move.
    public func arrangeActivities(_ wanted: [Activity]) async throws {
        guard wanted.count <= 99 else { throw HubError.rejected("The Hub can order up to 99 activities.") }
        guard wanted.allSatisfy({ $0.settings != nil }) else { throw moved }
        for (index, item) in wanted.enumerated() {
            guard var draft = item.settings, draft.order != index + 1 else { continue }
            draft.order = index + 1
            try await saveActivity(draft, original: item)
        }
    }
}
