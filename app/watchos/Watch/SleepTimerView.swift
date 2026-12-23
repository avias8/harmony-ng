import SwiftUI

struct SleepTimerView: View {
    let activityID: String
    @Environment(WatchSession.self) private var model
    @State private var state: SleepTimerState = .loading
    @State private var changing = false
    /// The duration last chosen here. The Hub reports only the time left.
    @State private var chosen: Int?
    private static let presets = [15, 30, 45, 60, 90, 120, 180, 240]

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
                        countdown(end)
                            .listRowBackground(Color.clear)
                        Button("Cancel timer", systemImage: "xmark", role: .destructive) { update(0) }
                            .tint(.red)
                            .font(.footnote.weight(.semibold))
                    }
                    Section {
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 5), count: 2), spacing: 5) {
                            ForEach(Self.presets, id: \.self) { minutes in
                                Button { update(minutes) } label: {
                                    Text(Self.short(minutes))
                                        .font(.system(.title3, design: .rounded, weight: .semibold))
                                        .lineLimit(1).minimumScaleFactor(0.6)
                                        .padding(.horizontal, 6)
                                        .frame(maxWidth: .infinity, minHeight: 44)
                                        .background(Self.night.opacity(0.24),
                                                    in: RoundedRectangle(cornerRadius: 18, style: .continuous))
                                }
                                .buttonStyle(PressableStyle())
                                .accessibilityLabel("\(minutes) min")
                            }
                        }
                        .listRowInsets(EdgeInsets())
                        .listRowBackground(Color.clear)
                    } header: {
                        Text("Turn off " + (model.running?.name ?? "activity") + " after")
                    }
                }
            }
        }
        .disabled(changing || (!model.ready && !model.offline))
        .overlay { if changing { ProgressView() } }
        .watchTitle("Sleep timer")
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

    private static let night = Color(red: 0.65, green: 0.62, blue: 1)

    private static func short(_ minutes: Int) -> String {
        minutes < 60 ? "\(minutes) min" : minutes == 90 ? "1½ hr" : "\(minutes / 60) hr"
    }

    private func countdown(_ end: Date) -> some View {
        TimelineView(.periodic(from: .now, by: 15)) { context in
            let left = max(0, end.timeIntervalSince(context.date))
            // A timer set elsewhere has no known length, so measure it against the next preset up.
            let full = Self.presets.first { Double($0 * 60) >= left - 1 } ?? 240
            let total = Double(max(chosen ?? 0, full) * 60)
            ZStack {
                Circle().stroke(Self.night.opacity(0.22), lineWidth: 7)
                Circle().trim(from: 0, to: min(1, left / total))
                    .stroke(Self.night.gradient, style: StrokeStyle(lineWidth: 7, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                VStack(spacing: 1) {
                    Image(systemName: "moon.fill").font(.footnote).foregroundStyle(Self.night)
                    Text(timerInterval: context.date...max(context.date, end), countsDown: true)
                        .font(.system(.title3, design: .rounded, weight: .semibold).monospacedDigit())
                        .lineLimit(1).minimumScaleFactor(0.6)
                        .multilineTextAlignment(.center)
                }
                .padding(12)
            }
            .frame(width: 104, height: 104)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 4)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text("Power off in \(Text(timerInterval: Date.now...max(.now, end), countsDown: true))"))
    }

    private func update(_ minutes: Int? = nil) {
        guard !changing else { return }
        changing = true
        Task {
            state = await model.sleepTimer(for: activityID, minutes: minutes)
            if case .running = state { chosen = minutes ?? chosen }
            else if state == .off { chosen = nil }
            changing = false
        }
    }
}
