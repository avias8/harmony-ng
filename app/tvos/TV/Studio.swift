import SwiftUI
import AppleHubKit

/// Every activity as a picture. The picture of the one that is chosen grows to the whole screen,
/// and that is where it is edited.
struct Studio: View {
    enum Entry: Hashable {
        case all
        /// From the activity's own page. Leaving goes back there, not to the list.
        case one(String)
    }

    let entry: Entry
    let hub: HubStatus
    let close: () -> Void
    @Environment(Session.self) private var model
    @Environment(Room.self) private var room
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var still
    @State private var opened: Opened?
    @State private var section = ActivityEditor.Section.overview
    /// The order while it is being changed.
    @State private var order: [String]?
    /// The card that moves with the remote.
    @State private var held: String?
    /// Opened before the Hub has said what is on.
    @State private var unsure = false
    /// The open page has too much on it for a sharp picture behind.
    @State private var crowded = false
    @State private var frames = Frames()
    /// The card that is about to take focus.
    @State private var landing: Spot?
    @FocusState private var spot: Spot?

    private struct Opened: Equatable {
        /// Nil makes a new one.
        let id: String?
        /// The card it grows out of and shrinks back into.
        var card: CGRect?
    }
    private enum Spot: Hashable { case card(String), new, arrange, done }
    /// Where the cards are. Not state: a page that scrolls must not be drawn again for it.
    private final class Frames { var of: [String: CGRect] = [:] }

    private static let columns = 4
    private static let gap: CGFloat = 34
    private static let width: CGFloat = 414

    private var activities: [Activity] {
        guard let order else { return model.shown }
        return order.compactMap { id in model.shown.first { $0.id == id } }
    }

    var body: some View {
        ZStack {
            if entry == .all {
                Backdrop(dim: 0.12)
                list.opacity(opened == nil ? 1 : 0).disabled(opened != nil).accessibilityHidden(opened != nil)
            }
            if let opened {
                Backdrop(sharp: !crowded, dim: crowded ? 0.14 : 0)
                    .overlay {
                        // By day the words need more help than on the home screen: there are more of them.
                        LinearGradient(stops: [.init(color: Look.veil(0.62), location: 0), .init(color: Look.veil(0.5), location: 0.36),
                                               .init(color: Look.veil(0), location: 0.72)], startPoint: .leading, endPoint: .trailing)
                            .ignoresSafeArea()
                    }
                    .transition(still || opened.card == nil ? .opacity : grow(opened.card))
                    // A view that is leaving goes behind the others unless it says where it is, and the list covers it.
                    .zIndex(1)
                ActivityEditor(original: model.shown.first { $0.id == opened.id }, isNew: opened.id == nil, section: $section, crowded: $crowded, leave: leave)
                    .id(opened.id)
                    .transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.24).delay(still ? 0 : 0.14)),
                                            removal: .opacity.animation(.easeOut(duration: 0.10))))
                    .zIndex(2)
            }
        }
        .onAppear {
            guard opened == nil else { return }
            switch entry {
            case .one(let id): opened = Opened(id: id)
            case .all:
                unsure = model.current == nil
                land(model.running?.id ?? model.shown.first?.id)
            }
        }
        // Go to the running one when the Hub names it, unless the person has moved.
        .onChange(of: model.current == nil) { _, unknown in
            guard unsure, !unknown else { return }
            unsure = false
            guard opened == nil, order == nil, let running = model.running?.id, atStart else { return }
            land(running)
        }
        // The room follows the card under the thumb, so its picture is ready when it opens.
        .task(id: spot) {
            guard opened == nil, case .card(let id)? = spot, let place = model.places[id] else { return }
            try? await Task.sleep(for: .milliseconds(130))
            if !Task.isCancelled { await room.show(place, scheme) }
        }
    }

    // MARK: Opening and closing

    /// The card shows a closer cut of the same picture, so the two blend where they meet.
    private func grow(_ card: CGRect?) -> AnyTransition {
        let move = AnyTransition.modifier(active: Grow(card: card, open: false), identity: Grow(card: card, open: true))
        return .asymmetric(insertion: move.combined(with: .opacity.animation(.easeOut(duration: 0.08))),
                           removal: move.combined(with: .opacity.animation(.easeOut(duration: 0.16).delay(0.24))))
    }

    private func open(_ id: String?) {
        model.savedMessage = nil
        // The card under the thumb is drawn larger than its place in the grid.
        let lift: CGFloat = still ? 0 : id == nil ? 0.0225 : 0.05
        let card = frames.of[id ?? "new"].map { $0.insetBy(dx: -$0.width * lift, dy: -$0.height * lift) }
        let place = id.map { model.places[$0] ?? .living } ?? Place.allCases.first { !model.places.values.contains($0) } ?? .living
        Task {
            await room.show(place, scheme)
            section = .overview
            crowded = false
            withAnimation(still ? .easeOut(duration: 0.15) : .spring(response: 0.42, dampingFraction: 0.90)) {
                opened = Opened(id: id, card: card)
            }
        }
    }

    private func leave(_ why: ActivityEditor.Outcome) {
        guard case .all = entry else { close(); return }
        let before = opened?.id
        // A deleted card isn't there any more, so its picture fades instead.
        if why == .deleted { opened?.card = nil }
        Task { @MainActor in
            section = .overview
            withAnimation(still ? .easeOut(duration: 0.15) : .spring(response: 0.38, dampingFraction: 0.92)) { opened = nil }
            switch why {
            // A question that is still closing takes focus back, and the system then picks a card itself.
            case .closed(let asked): land(before, holding: asked ? 450 : 120)
            case .created(let id): land(id, holding: 450)
            case .deleted: land(model.shown.first?.id, holding: 450)
            }
        }
    }

    /// Until `holding` milliseconds are over, this card is the only one that focus can go to.
    private func land(_ id: String?, holding: Int = 0) {
        let wanted = id.map(Spot.card) ?? .new
        landing = holding > 0 ? wanted : nil
        // The card takes focus again only after this update.
        Task { @MainActor in
            spot = wanted
            try? await Task.sleep(for: .milliseconds(holding > 0 ? holding : 450))
            if holding > 0, landing != wanted { return }
            if opened == nil, spot != wanted, atStart { spot = wanted }
            if holding > 0 { landing = nil }
        }
    }

    /// Where the system puts focus by itself.
    private var atStart: Bool { spot == nil || spot == activities.first.map { .card($0.id) } }

    // MARK: List

    private var list: some View {
        VStack(alignment: .leading, spacing: 20) {
            HStack(spacing: 22) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(advice ?? hub.name).font(.system(size: 28, weight: .semibold)).foregroundStyle(Look.quiet).contentTransition(.opacity)
                    Text(order == nil ? "Activities" : "Change the order").font(.system(size: 56, weight: .bold)).tracking(-0.8)
                        .contentTransition(.opacity)
                }
                Spacer()
                if order != nil {
                    Button("Cancel") { stopArranging() }.disabled(held != nil)
                    Button(model.busy ? "Saving…" : "Save order") { Task { await saveOrder() } }
                        .buttonStyle(ActionButton(prominent: true)).disabled(held != nil)
                } else {
                    if hub.isAdmin, model.shown.count > 1 {
                        Button { order = model.shown.map(\.id); land(model.shown.first?.id) } label: { Label("Change order", systemImage: "arrow.up.arrow.down") }
                            .focused($spot, equals: .arrange)
                    }
                    Button("Done", action: close).focused($spot, equals: .done)
                }
            }
            .buttonStyle(ActionButton())
            .animation(.easeOut(duration: 0.18), value: order == nil)
            .disabled(landing != nil)
            .focusSection()
            if model.shown.isEmpty && !canAdd {
                Notice(symbol: "square.stack.3d.up", title: "No activities yet",
                       detail: hub.isAdmin ? "Add devices in Harmony-NG Setup, then refresh under Settings."
                                           : "Ask the Hub’s administrator to add one.")
            } else {
                ScrollView {
                    LazyVGrid(columns: Array(repeating: GridItem(.fixed(Self.width), spacing: Self.gap), count: Self.columns),
                              alignment: .leading, spacing: Self.gap) {
                        ForEach(activities) { card($0) }
                        if canAdd, order == nil { newCard.transition(.opacity) }
                    }
                    .padding(.vertical, 28).padding(.horizontal, 80)
                    .animation(Look.settle, value: activities.map(\.id))
                }
                .scrollIndicators(.hidden)
                .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .white, location: 0.02)],
                                     startPoint: .top, endPoint: .bottom).padding(.bottom, -60))
                .padding(.horizontal, -80)
                .focusSection()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .onExitCommand {
            if held != nil { held = nil } else if order != nil { stopArranging() } else { close() }
        }
    }

    private var canAdd: Bool { hub.isAdmin && !model.devices.isEmpty }

    private var advice: String? {
        guard order != nil else { return nil }
        return held == nil ? "Choose a card to pick it up" : "Move it with the remote, then press to put it down"
    }

    private func card(_ item: Activity) -> some View {
        let carried = held == item.id
        return Button {
            if order == nil { open(item.id) } else { withAnimation(Look.lift) { held = carried ? nil : item.id } }
        } label: {
            SceneCard(name: item.name, place: model.places[item.id] ?? .living, on: model.running?.id == item.id, width: Self.width)
                .overlay(alignment: .topLeading) {
                    if order != nil {
                        Image(systemName: carried ? "arrow.up.and.down.and.arrow.left.and.right" : "line.3.horizontal")
                            .font(.system(size: 26, weight: .bold)).frame(width: 56, height: 56)
                            .background(Look.scrim(0.7), in: Circle()).padding(14)
                            .contentTransition(.symbolEffect(.replace)).transition(.opacity)
                    }
                }
        }
        .buttonStyle(CardButton())
        .scaleEffect(carried ? 1.05 : 1)
        .opacity(held == nil || carried ? 1 : 0.55)
        .zIndex(carried ? 1 : 0)
        // With only this card to go to, the remote moves it instead of the focus.
        .disabled((held != nil && !carried) || (landing != nil && landing != .card(item.id)))
        .focused($spot, equals: .card(item.id))
        .onMoveCommand { if carried { carry(item.id, $0) } else if $0 == .down { fall(from: item.id) } }
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { frames.of[item.id] = $0 }
        .accessibilityLabel(item.name)
        .accessibilityValue(carried ? "Picked up" : model.running?.id == item.id ? "On" : "")
    }

    private var newCard: some View {
        Button { open(nil) } label: {
            VStack(spacing: 14) {
                Image(systemName: "plus").font(.system(size: 52, weight: .medium))
                Text("New activity").font(.system(size: 28, weight: .semibold))
            }.frame(width: Self.width, height: (Self.width * 0.624).rounded())
        }
        .buttonStyle(PaneButton())
        .disabled(landing != nil && landing != .new)
        .focused($spot, equals: .new)
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { frames.of["new"] = $0 }
        .accessibilityLabel("New activity")
    }

    /// The last row can be short, and the focus doesn't go down where nothing is right below.
    private func fall(from id: String) {
        guard order == nil, canAdd, let index = activities.firstIndex(where: { $0.id == id }) else { return }
        let last = activities.count
        if index + Self.columns > last, index / Self.columns < last / Self.columns { spot = .new }
    }

    // MARK: Order

    private func carry(_ id: String, _ way: MoveCommandDirection) {
        guard var list = order, let from = list.firstIndex(of: id) else { return }
        let step = switch way {
        case .left: -1
        case .right: 1
        case .up: -Self.columns
        case .down: Self.columns
        @unknown default: 0
        }
        // Down from the row above a short last row goes to its end.
        let to = way == .down ? min(from + step, list.count - 1) : from + step
        guard list.indices.contains(to), way != .down || to / Self.columns > from / Self.columns else { return }
        list.remove(at: from)
        list.insert(id, at: to)
        withAnimation(Look.settle) { order = list }
    }

    private func stopArranging() {
        held = nil
        order = nil
        land(model.shown.first?.id)
    }

    private func saveOrder() async {
        guard !model.busy else { return }
        let wanted = activities
        if wanted.map(\.id) != model.shown.map(\.id) {
            // After a failure some may have moved already, so show what the Hub has now.
            guard await model.save({ try await $0.arrangeActivities(wanted) }) else {
                let problem = model.message
                await model.refresh()
                if model.message == nil { model.message = problem }
                return stopArranging()
            }
        }
        stopArranging()
    }
}

/// Shows a full-screen view through its card, and lets it grow out of there. Only the drawn result
/// is moved, so nothing is laid out again on the way.
private struct Grow: ViewModifier {
    let card: CGRect?
    let open: Bool
    private static let screen = CGSize(width: 1920, height: 1080)

    func body(content: Content) -> some View {
        let card = card ?? CGRect(origin: .zero, size: Self.screen)
        let scale = open ? 1 : max(card.width / Self.screen.width, card.height / Self.screen.height)
        content
            .clipShape(Window(width: open ? Self.screen.width : card.width / scale,
                              height: open ? Self.screen.height : card.height / scale,
                              radius: open ? 0 : 30 / scale))
            .scaleEffect(scale)
            .offset(x: open ? 0 : card.midX - Self.screen.width / 2, y: open ? 0 : card.midY - Self.screen.height / 2)
    }

    /// Around the middle, and free to be larger than the safe area that the view is laid out in.
    private struct Window: Shape {
        var width, height, radius: CGFloat
        var animatableData: AnimatablePair<CGFloat, AnimatablePair<CGFloat, CGFloat>> {
            get { .init(width, .init(height, radius)) }
            set { width = newValue.first; height = newValue.second.first; radius = newValue.second.second }
        }
        func path(in rect: CGRect) -> Path {
            Path(roundedRect: CGRect(x: rect.midX - width / 2, y: rect.midY - height / 2, width: width, height: height),
                 cornerRadius: max(0, radius), style: .continuous)
        }
    }
}
