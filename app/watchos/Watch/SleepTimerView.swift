import SwiftUI

struct SleepTimerView: View {
    let activityID: String
    @Environment(WatchSession.self) private var model
    @State private var state: SleepTimerState = .loading
    @State private var changing = false

    var body: some View {
        List {
            if model.offline {
                RetryConnection()
            } else {
                switch state {
                case .loading:
                    ProgressView("Checking timer…")
                case .unsupported:
                    Text("This Hub’s firmware doesn’t support sleep timers.")
                case .failed:
                    Text("Couldn’t check the timer. Refresh before changing it.")
                    Button("Refresh", systemImage: "arrow.clockwise") { update() }
                case .off, .running:
                    if case .running(let end) = state {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Power off in").font(.footnote)
                            let now = Date.now
                            Text(timerInterval: now...max(now, end), countsDown: true)
                                .font(.title3.monospacedDigit()).foregroundStyle(Color.sky)
                        }
                        Button("Cancel timer", role: .destructive) { update(0) }.tint(.red)
                    }
                    Section("Turn off " + (model.running?.name ?? "activity") + " after") {
                        ForEach([15, 30, 45, 60, 90, 120, 180, 240], id: \.self) { minutes in
                            Button("\(minutes) min") { update(minutes) }
                        }
                    }
                }
            }
        }
        .disabled(changing || (!model.ready && !model.offline))
        .overlay { if changing { ProgressView() } }
        .navigationTitle("Sleep timer")
        .task(id: [model.ready, changing]) {
            // Refresh the time left when the watch wakes or a second remote changes it.
            while model.ready && !changing && !Task.isCancelled {
                let result = await model.sleepTimer(for: activityID)
                guard !Task.isCancelled, !changing else { return }
                state = result
                if state == .unsupported || state == .failed { return }
                try? await Task.sleep(for: .seconds(15))
            }
        }
    }

    private func update(_ minutes: Int? = nil) {
        guard !changing else { return }
        changing = true
        Task {
            state = await model.sleepTimer(for: activityID, minutes: minutes)
            changing = false
        }
    }
}
