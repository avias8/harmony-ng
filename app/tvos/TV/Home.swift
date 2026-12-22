import SwiftUI
import AppleHubKit

/// The first screen. The activity under the thumb fills the television with its place, and the
/// others wait along the bottom.
struct Home: View {
    /// Only when the app opens here. Coming back along the tabs must leave focus on the tabs.
    @Binding var opening: Bool
    /// The remote or a device covers the place, so the page behind it goes out of focus.
    @Binding var remote: Bool
    /// The activity is being edited on top of this page.
    let away: Bool
    let edit: (String) -> Void
    @Environment(Session.self) private var model
    @Environment(Room.self) private var room
    @Environment(\.colorScheme) private var scheme
    @State private var looking: String?
    @State private var device: Device?
    @State private var stopping: ActivityState?
    @State private var launching: String?
    @State private var line = KeyLine()
    @FocusState private var spot: Spot?

    enum Spot: Hashable { case activity(String), remote, power, start, edit }

    private var activities: [Activity] { model.shown }
    private var places: [String: Place] { model.places }
    private var looked: Activity? {
        activities.first { $0.id == looking } ?? model.running ?? activities.first
    }

    /// Right after opening, before the Hub has said what is on. Showing an activity then would be a guess.
    private var unsure: Bool { model.current == nil && looking == nil && !model.disconnected }

    var body: some View {
        ZStack {
            if let device {
                DevicePage(device: device) { self.device = nil }
                    .transition(.opacity.combined(with: .scale(scale: 0.985)))
            } else if remote, let running = model.running {
                RemotePage(activity: running, line: line, open: { device = $0 }, stop: { stopping = model.current }) { leaveRemote() }
                    .transition(.opacity.combined(with: .scale(scale: 0.985)))
            } else {
                stage.transition(.opacity)
            }
        }
        .animation(Look.settle, value: remote)
        .animation(Look.settle, value: device)
        .onPlayPauseCommand {
            if device == nil, model.route("PlayPause") != nil { line.add(.key("PlayPause"), to: model) }
        }
        .confirmationDialog("Turn everything off?", isPresented: Binding(
            get: { stopping != nil }, set: { if !$0 { stopping = nil } }), titleVisibility: .visible) {
            if let expected = stopping {
                Button("Power off") {
                    launching = nil
                    Task { await model.perform(.stop, expected: expected) }
                }
            }
        } message: { Text("This ends \(model.running?.name ?? "the activity") and turns off its devices.") }
        .onChange(of: model.current) { before, now in settled(from: before, to: now) }
        .onChange(of: away) { _, now in
            guard !now, let looked else { return }
            Task { @MainActor in spot = model.hub?.isAdmin == true && launching == nil ? .edit : .activity(looked.id) }
        }
        .onChange(of: model.disconnected) { _, lost in if lost { launching = nil } }
        .onChange(of: spot) { before, value in
            // Going up from a card lands on whatever is nearest. The way in is the remote, never the power.
            if value == .power, case .activity? = before { spot = .remote }
            guard !unsure, case .activity(let id)? = value else { return }
            looking = id
        }
        // The words change at once. The place waits a moment, so running along the row doesn't flicker.
        .task(id: scene) {
            guard let place = looked.flatMap({ places[$0.id] }), scene != nil, place != room.place else { return }
            if looking != nil { try? await Task.sleep(for: .milliseconds(130)) }
            if !Task.isCancelled { await room.show(place, scheme) }
        }
    }

    /// Changes whenever the place may have to. While an activity is edited, that page decides it.
    private var scene: String? {
        guard !unsure, !away, let looked else { return nil }
        return looked.id + " " + (places[looked.id]?.rawValue ?? "")
    }

    private func settled(from before: ActivityState?, to now: ActivityState?) {
        guard let now, !now.transitioning else { return }
        if now.state == 2, launching == now.id {
            // Whoever started it wants its remote next.
            remote = true
        } else if now.state == 0, remote {
            remote = false
            device = nil
            focus(looked?.id)
        } else if opening {
            focus(model.running?.id ?? activities.first?.id)
        }
        opening = false
        launching = nil
    }

    private func focus(_ id: String?) {
        guard let id else { return }
        looking = id
        // The card exists again only after this update.
        Task { @MainActor in spot = .activity(id) }
    }

    private func leaveRemote() {
        remote = false
        focus(model.running?.id)
    }

    // MARK: Stage

    private var stage: some View {
        VStack(alignment: .leading, spacing: 0) {
            Spacer(minLength: 0)
            if let looked {
                words(looked).frame(maxWidth: 1000, alignment: .leading).focusSection()
                cards.padding(.top, 46)
            } else {
                Notice(symbol: "square.stack.3d.up", title: "No activities yet",
                       detail: model.hub?.isAdmin == true ? "Make the first one under Settings, then start it from here."
                                                          : "Ask the Hub’s administrator to add one.")
            }
        }
    }

    private func words(_ item: Activity) -> some View {
        let on = model.running?.id == item.id
        let names = item.deviceIDs.compactMap { id in model.devices.first { $0.id == id }?.name }
        return VStack(alignment: .leading, spacing: 0) {
            status(item, on: on).font(.system(size: 29, weight: .semibold)).frame(height: 40).padding(.bottom, 8)
            Group {
                Text(item.name).font(.system(size: 108, weight: .bold)).tracking(-2.5)
                    .lineLimit(2).minimumScaleFactor(0.6).fixedSize(horizontal: false, vertical: true)
                    .contentTransition(.opacity)
                if !names.isEmpty {
                    Text(names.joined(separator: " · ")).font(.system(size: 32, weight: .medium)).foregroundStyle(Look.quiet)
                        .lineLimit(1).padding(.top, 14)
                }
                // One row for every activity, so the name stays where it is on the way along the cards.
                HStack(spacing: 22) {
                    if on, launching == nil {
                        Button { remote = true } label: { Label("Open remote", systemImage: "av.remote.fill") }
                            .focused($spot, equals: .remote)
                        Button { stopping = model.current } label: { Label("Power off", systemImage: "power") }
                            .focused($spot, equals: .power)
                    } else {
                        Button { choose(item) } label: { Label("Start", systemImage: "play.fill") }
                            .focused($spot, equals: .start)
                            .disabled(launching != nil || model.current?.transitioning == true)
                    }
                    if model.hub?.isAdmin == true, launching == nil {
                        Button { edit(item.id) } label: { Label("Edit", systemImage: "slider.horizontal.3") }
                            .focused($spot, equals: .edit)
                    }
                }
                .buttonStyle(ActionButton(large: true)).padding(.top, 34)
            }.opacity(unsure ? 0 : 1).disabled(unsure)
        }
        .shadow(color: Look.halo(0.35), radius: 18)
        .animation(.easeOut(duration: 0.22), value: item.id)
    }

    @ViewBuilder private func status(_ item: Activity, on: Bool) -> some View {
        if model.disconnected {
            Label("Can’t reach \(model.hub?.name ?? "the Hub"). Trying again…", systemImage: "wifi.exclamationmark").foregroundStyle(.orange)
        } else if launching == item.id {
            waiting("Starting")
        } else if model.current?.transitioning == true || launching != nil {
            waiting(model.current?.state == 3 ? "Turning off" : "Switching activity")
        } else if model.current == nil {
            waiting("Checking what’s on")
        } else if on {
            HStack(spacing: 14) { Circle().fill(Look.live).frame(width: 13, height: 13); Text("On now") }
        } else if model.running == nil {
            Text(greeting).foregroundStyle(Look.quiet)
        }
    }

    private func waiting(_ text: String) -> some View {
        HStack(spacing: 18) { ProgressView().scaleEffect(0.8); Text(text) }
    }

    private var greeting: String {
        switch Calendar.current.component(.hour, from: .now) {
        case 5..<12: "Good morning"
        case 12..<18: "Good afternoon"
        default: "Good evening"
        }
    }

    private var cards: some View {
        ScrollView(.horizontal) {
            LazyHStack(spacing: 34) {
                ForEach(activities) { item in
                    Button { choose(item) } label: {
                        SceneCard(name: item.name, place: places[item.id] ?? .living,
                                  on: model.running?.id == item.id, starting: launching == item.id)
                    }
                    .buttonStyle(CardButton())
                    .focused($spot, equals: .activity(item.id))
                    .accessibilityLabel(item.name)
                    .accessibilityValue(model.running?.id == item.id ? "On" : "")
                }
            }.frame(height: 216)
        }
        .scrollIndicators(.hidden)
        .scrollClipDisabled()
        .frame(height: 216)
        .padding(.bottom, 14)
        .defaultFocus($spot, (looked?.id).map(Spot.activity))
        .focusSection()
    }

    private func choose(_ item: Activity) {
        guard model.running?.id != item.id else { remote = true; return }
        guard model.ready else { return }
        launching = item.id
        line.add(.start(item.id), to: model)
    }
}

struct SceneCard: View {
    let name: String
    let place: Place
    var on = false
    var starting = false
    var width: CGFloat = 330

    var body: some View {
        Image(decorative: place.rawValue + "-card").resizable().scaledToFill()
            .frame(width: width, height: (width * 0.624).rounded())
            .overlay(alignment: .bottomLeading) {
                Text(name).font(.system(size: 28, weight: .semibold)).lineLimit(1).minimumScaleFactor(0.75)
                    .foregroundStyle(Look.ink)
                    .padding(.horizontal, 22).padding(.bottom, 18).padding(.top, 54)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(LinearGradient(colors: [Look.scrim(0), Look.scrim(0.78), Look.scrim(0.95)], startPoint: .top, endPoint: .bottom))
            }
            .overlay(alignment: .topTrailing) {
                Group {
                    if starting { ProgressView().scaleEffect(0.7) }
                    else if on { Circle().fill(Look.live).frame(width: 16, height: 16).padding(9).background(Look.scrim(0.6), in: Circle()) }
                }.padding(14)
            }
    }
}

struct CardButton: ButtonStyle {
    @Environment(\.isFocused) private var focused
    @Environment(\.accessibilityReduceMotion) private var still
    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: 30, style: .continuous)
        configuration.label
            .clipShape(shape)
            .glassEdge(30, strength: focused ? 0 : 1)
            .overlay(shape.inset(by: -5).strokeBorder(Look.plate.opacity(focused ? 1 : 0), lineWidth: 5))
            .background(shape.fill(Look.base).shadow(color: Look.shadow(focused ? 0.6 : 0.35), radius: focused ? 34 : 16, y: focused ? 20 : 8))
            .scaleEffect(still ? 1 : configuration.isPressed ? 1.04 : focused ? 1.10 : 1)
            .animation(Look.lift, value: focused)
            .animation(Look.lift, value: configuration.isPressed)
    }
}
