import SwiftUI
import AppleHubKit

/// One step with an identity of its own, so that a card can be followed while it moves.
struct Step: Identifiable, Equatable {
    let id: UUID
    var step: SequenceStep
    init(_ step: SequenceStep) { id = UUID(); self.step = step }
}

/// Everything an activity holds, each part on a page of its own, in the place the activity shows.
struct ActivityEditor: View {
    enum Section: String, CaseIterable {
        case overview = "Overview", picture = "Picture", devices = "Devices", start = "Turning on", stop = "Turning off"
    }
    enum Outcome: Equatable { case closed(asked: Bool), created(String?), deleted }
    enum Spot: Hashable {
        case tab(Section), save, name, delete, summary(Section), place(Place), icon(String), device(String)
        case step(UUID), add, tool(StepTools.Tool)
    }

    let original: Activity?
    let isNew: Bool
    @Binding var section: Section
    /// Tells the picture behind to step back.
    @Binding var crowded: Bool
    let leave: (Outcome) -> Void
    @Environment(Session.self) private var model
    @Environment(Room.self) private var room
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var still

    /// The activity as it was when it was opened, or last saved. The Hub's copy can change in between,
    /// and a save has to notice that.
    @State private var base: Activity?
    @State private var name = ""
    @State private var icon = ""
    @State private var chosen: Place?
    @State private var deviceIDs: [String] = []
    @State private var start: [Step] = []
    @State private var stop: [Step] = []
    @State private var loaded = false

    @State private var forward = true
    @State private var picking: Int?
    /// The step whose tools are shown.
    @State private var at: UUID?
    @State private var removing: Device?
    @State private var deleting = false
    @State private var unsaved = false
    @State private var saved = false
    /// The number the Hub gave to a new activity.
    @State private var born: String?
    @FocusState private var spot: Spot?

    // MARK: Draft

    private var draft: ActivitySettings {
        var out = base?.settings ?? ActivitySettings(order: min(99, (model.shown.compactMap { $0.settings?.order }.max() ?? 0) + 1))
        out.name = name
        out.deviceIDs = deviceIDs
        out.start = start.map(\.step)
        out.stop = stop.map(\.step)
        return out
    }
    private var hubDirty: Bool {
        guard loaded else { return false }
        if isNew { return !name.isEmpty || !deviceIDs.isEmpty || !icon.isEmpty }
        return draft != base?.settings || icon != base?.icon
    }
    private var dirty: Bool { hubDirty || (loaded && chosen != base.flatMap { model.scene(of: $0.id) }) }
    private var missing: String? {
        if name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return "Give it a name" }
        return isNew && deviceIDs.isEmpty ? "Choose its devices" : nil
    }
    private var admin: Bool { model.hub?.isAdmin == true }
    private var editable: Bool { admin && !model.busy }
    private var title: String { name.isEmpty ? "New activity" : name }
    private var members: [Device] { deviceIDs.compactMap { id in model.devices.first { $0.id == id } } }

    /// Follows the name and the icon as they change, unless a person picked one.
    private var place: Place {
        let key = base?.id ?? "new"
        var rows = model.shown.map { Place.Subject(id: $0.id, name: $0.name, icon: $0.icon, chosen: model.scene(of: $0.id)) }
        rows.removeAll { $0.id == key }
        rows.insert(.init(id: key, name: name, icon: icon, chosen: chosen), at: model.shown.firstIndex { $0.id == key } ?? rows.count)
        return Place.all(for: rows)[key] ?? .living
    }
    /// The picture under the thumb is tried on at once.
    private var looking: Place {
        if section == .picture, case .place(let place)? = spot { return place }
        return place
    }

    private func load() {
        base = original
        name = original?.name ?? ""
        icon = original?.icon ?? ""
        chosen = original.flatMap { model.scene(of: $0.id) }
        deviceIDs = original?.settings?.deviceIDs ?? []
        start = original?.settings?.start.map(Step.init) ?? []
        stop = original?.settings?.stop.map(Step.init) ?? []
        loaded = true
    }

    // MARK: Page

    var body: some View {
        VStack(spacing: 0) {
            if picking == nil { header.transition(.opacity) }
            Group {
                if let original, original.settings == nil {
                    Notice(symbol: "exclamationmark.arrow.circlepath", title: "Not fully loaded",
                           detail: "The Hub didn’t return this whole activity. Refresh under Settings before editing it.")
                } else if let picking {
                    StepPicker(title: section.rawValue, devices: members) { insert($0, at: picking) } cancel: { closePicker(landing: at) }
                        .transition(.opacity.combined(with: .scale(scale: still ? 1 : 0.985)))
                } else {
                    page.id(section)
                        // The old page only fades: two pages that slide past each other are hard to look at.
                        .transition(.asymmetric(insertion: .opacity.combined(with: .offset(x: still ? 0 : forward ? 70 : -70)),
                                                removal: .opacity.animation(.easeOut(duration: 0.09))))
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
        .animation(.spring(response: 0.30, dampingFraction: 0.90), value: section)
        .animation(.spring(response: 0.30, dampingFraction: 0.90), value: picking)
        .onAppear {
            guard !loaded else { return }
            load()
            focus(isNew ? .name : .summary(.devices))
        }
        .task(id: looking) {
            guard loaded else { return }
            if section == .picture { try? await Task.sleep(for: .milliseconds(110)) }
            if !Task.isCancelled { await room.show(looking, scheme) }
        }
        .onChange(of: picking != nil || (section == .devices && model.devices.count > 8), initial: true) { _, now in crowded = now }
        .onChange(of: spot) { before, now in moved(from: before, to: now) }
        .onExitCommand(perform: back)
        .confirmationDialog("Save your changes?", isPresented: $unsaved, titleVisibility: .visible) {
            if missing == nil { Button(isNew ? "Create activity" : hubDirty ? "Save to Hub" : "Save") { Task { if await save() { leave(isNew ? .created(born) : .closed(asked: true)) } } } }
            Button("Discard changes") { leave(.closed(asked: true)) }
            Button("Keep editing", role: .cancel) {}
        }
        .confirmationDialog("Delete \(title)?", isPresented: $deleting, titleVisibility: .visible) {
            Button("Delete activity") { Task { await delete() } }
        } message: { Text("Its steps and its button layout go too. The devices stay on the Hub.") }
        .confirmationDialog("Remove \(removing?.name ?? "device")?", isPresented: Binding(
            get: { removing != nil }, set: { if !$0 { removing = nil } }), titleVisibility: .visible) {
            if let device = removing {
                Button("Remove with its steps") {
                    withAnimation(Look.settle) {
                        start.removeAll { $0.step.deviceID == device.id }
                        stop.removeAll { $0.step.deviceID == device.id }
                        deviceIDs.removeAll { $0 == device.id }
                    }
                }
            }
        } message: { Text("This activity still uses it for \(count(uses(removing?.id ?? "")))." ) }
    }

    @ViewBuilder private var page: some View {
        switch section {
        case .overview: overview
        case .picture: picture
        case .devices: devices
        case .start: steps($start, "When \(title) turns on",
                           about: "After the Hub has turned its devices on.")
        case .stop: steps($stop, "When \(title) turns off",
                          about: "Before the Hub turns its devices off.")
        }
    }

    private func focus(_ next: Spot?) { Task { @MainActor in spot = next } }

    private func moved(from before: Spot?, to now: Spot?) {
        switch now {
        case .tab(let tab):
            // Coming up from the page lands on whichever tab is above. That must not change the page.
            if case .tab? = before { show(tab) } else if tab != section { spot = .tab(section) }
        case .step(let id): at = id
        case .add: at = nil
        default: break
        }
    }

    private func show(_ next: Section) {
        guard next != section else { return }
        let all = Section.allCases
        forward = (all.firstIndex(of: next) ?? 0) > (all.firstIndex(of: section) ?? 0)
        at = nil
        section = next
    }

    /// Back goes up one level: picker, page, overview, out.
    private func back() {
        guard !model.busy else { return }
        if picking != nil { closePicker(landing: at) }
        else if section != .overview {
            let from = section
            show(.overview)
            focus(from == .picture ? .name : .summary(from))
        } else if dirty { unsaved = true }
        else { leave(.closed(asked: false)) }
    }

    // MARK: Header

    private var header: some View {
        HStack(spacing: 24) {
            HStack(spacing: 18) {
                if section != .overview {
                    SceneTile(place: place, size: 60)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(title).font(.system(size: 29, weight: .semibold)).lineLimit(1)
                        state.font(.system(size: 24, weight: .medium))
                    }.transition(.opacity)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: 4) {
                ForEach(Section.allCases, id: \.self) { item in
                    Button(item.rawValue) { show(item) }
                        .buttonStyle(SetupButton(selected: item == section, compact: true))
                        .focused($spot, equals: .tab(item))
                        .accessibilityAddTraits(item == section ? .isSelected : [])
                }
            }
            .fixedSize().padding(6)
            .background(.ultraThinMaterial, in: Capsule())
            .glassEdge(38, strength: 0.5)
            .focusSection()
            Button { finish() } label: {
                HStack(spacing: 14) {
                    if model.busy { ProgressView().scaleEffect(0.7) }
                    else if saved { Image(systemName: "checkmark").transition(.scale.combined(with: .opacity)) }
                    Text(model.busy ? "Saving…" : saved ? "Saved" : !dirty ? (isNew ? "Cancel" : "Done") : isNew ? "Create" : hubDirty ? "Save to Hub" : "Save")
                        .contentTransition(.opacity)
                }
            }
            .buttonStyle(ActionButton(prominent: dirty))
            .focused($spot, equals: .save)
            .animation(Look.lift, value: dirty).animation(Look.lift, value: saved).animation(Look.lift, value: model.busy)
            .frame(maxWidth: .infinity, alignment: .trailing)
            .focusSection()
        }
        .shadow(color: Look.halo(0.3), radius: 12)
    }

    @ViewBuilder private var state: some View {
        if saved {
            Label("Saved", systemImage: "checkmark.circle.fill").foregroundStyle(Look.live)
        } else if let missing, dirty {
            Label(missing, systemImage: "exclamationmark.circle").foregroundStyle(Look.quiet)
        } else if dirty {
            HStack(spacing: 12) { Circle().fill(.orange).frame(width: 12, height: 12); Text(isNew ? "Not created yet" : "Unsaved changes") }
                .foregroundStyle(Look.quiet)
        } else if let original, model.running?.id == original.id {
            HStack(spacing: 12) { Circle().fill(Look.live).frame(width: 12, height: 12); Text("On now") }
        } else {
            Text(isNew ? "New activity" : "Activity").foregroundStyle(Look.quiet)
        }
    }

    // MARK: Overview

    private var overview: some View {
        VStack(alignment: .leading, spacing: 0) {
            Spacer(minLength: 0)
            VStack(alignment: .leading, spacing: 0) {
                state.font(.system(size: 29, weight: .semibold)).frame(height: 40).padding(.bottom, 8)
                Text(name.isEmpty ? "What’s it called?" : name).font(.system(size: 108, weight: .bold)).tracking(-2.5)
                    .lineLimit(2).minimumScaleFactor(0.55).fixedSize(horizontal: false, vertical: true)
                    .opacity(name.isEmpty ? 0.72 : 1).contentTransition(.opacity)
                if admin {
                    HStack(spacing: 22) {
                        NameButton(title: isNew && name.isEmpty ? "Name" : "Rename", text: $name, focused: spot == .name) {
                            if isNew && deviceIDs.isEmpty && !name.isEmpty { focus(.summary(.devices)) }
                        }
                        .focused($spot, equals: .name)
                        Button { show(.picture); focus(.place(place)) } label: { Label("Picture", systemImage: "photo") }
                        if !isNew {
                            Button { askToDelete() } label: { Label("Delete", systemImage: "trash") }.focused($spot, equals: .delete)
                        }
                    }
                    .buttonStyle(ActionButton(large: true)).padding(.top, 34)
                }
            }
            .frame(maxWidth: 1000, alignment: .leading)
            .shadow(color: Look.halo(0.35), radius: 18)
            .frame(maxWidth: .infinity, alignment: .leading)
            .animation(.easeOut(duration: 0.2), value: name)
            .focusSection()
            HStack(spacing: 28) {
                summary(.devices, members.isEmpty ? "Choose devices" : count(members.count, "device")) {
                    HStack(spacing: 24) {
                        ForEach(members.prefix(6)) { Image(systemName: deviceIcon($0.type + " " + $0.name)).font(.system(size: 38, weight: .medium)) }
                        if members.isEmpty { Image(systemName: "plus").font(.system(size: 38, weight: .medium)) }
                    }
                } detail: { members.map(\.name).joined(separator: " · ") }
                summary(.start, "When it turns on") { chain(start) } detail: { outline(start) }
                summary(.stop, "When it turns off") { chain(stop) } detail: { outline(stop) }
            }
            .padding(.top, 46).padding(.bottom, 14)
            .focusSection()
        }
    }

    private func summary(_ target: Section, _ title: String, @ViewBuilder drawing: () -> some View, detail: () -> String) -> some View {
        let drawing = drawing(), detail = detail()
        return Button { show(target); focus(first(of: target)) } label: {
            VStack(alignment: .leading, spacing: 6) {
                drawing.frame(height: 52)
                Spacer(minLength: 0)
                Text(title).font(.system(size: 31, weight: .semibold))
                Text(detail).font(.system(size: 25)).opacity(0.7).lineLimit(1)
            }
            .padding(.horizontal, 32).padding(.vertical, 26)
            .frame(maxWidth: .infinity, alignment: .leading).frame(height: 206)
        }
        .buttonStyle(PaneButton())
        .focused($spot, equals: .summary(target))
        .accessibilityLabel(target.rawValue)
        .accessibilityValue(title + ", " + detail)
    }

    /// The steps as a small drawing.
    private func chain(_ list: [Step]) -> some View {
        HStack(spacing: 8) {
            ForEach(Array(list.prefix(7).enumerated()), id: \.element.id) { index, item in
                if index > 0 { Capsule().frame(width: 18, height: 3).opacity(0.35) }
                Image(systemName: item.step.symbol).font(.system(size: 32, weight: .medium)).frame(minWidth: 40)
            }
            if list.isEmpty { Image(systemName: "minus").font(.system(size: 32, weight: .medium)).opacity(0.5) }
        }
    }

    private func first(of section: Section) -> Spot {
        switch section {
        case .devices: model.devices.first.map { .device($0.id) } ?? .tab(.devices)
        case .start: start.first.map { .step($0.id) } ?? .add
        case .stop: stop.first.map { .step($0.id) } ?? .add
        case .picture: .place(place)
        case .overview: .summary(.devices)
        }
    }

    // MARK: Picture

    private var picture: some View {
        VStack(alignment: .leading, spacing: 0) {
            Spacer(minLength: 0)
            Text(looking.title).font(.system(size: 84, weight: .bold)).tracking(-2).contentTransition(.opacity)
                .animation(.easeOut(duration: 0.18), value: looking)
            Text(looking != place ? "Press to use this picture, just on this Apple TV."
                 : chosen == nil ? "Picked to go with the name. Choose another, just for this Apple TV."
                               : "Your choice, on this Apple TV. Press it again to go back to the automatic one.")
                .font(.system(size: 30, weight: .medium)).foregroundStyle(Look.quiet).lineLimit(2, reservesSpace: true).padding(.top, 8)
                .frame(maxWidth: 700, alignment: .leading).fixedSize(horizontal: false, vertical: true)
            ScrollView(.horizontal) {
                HStack(spacing: 34) {
                    ForEach(Place.allCases, id: \.self) { item in
                        Button { withAnimation(Look.lift) { chosen = chosen == item ? nil : item } } label: {
                            SceneCard(name: item.title, place: item)
                                .overlay(alignment: .topTrailing) {
                                    if place == item {
                                        Image(systemName: chosen == nil ? "sparkles" : "checkmark").font(.system(size: 24, weight: .bold))
                                            .frame(width: 52, height: 52).background(Look.scrim(0.75), in: Circle()).padding(14)
                                            .transition(.scale.combined(with: .opacity))
                                    }
                                }
                        }
                        .buttonStyle(CardButton())
                        .focused($spot, equals: .place(item))
                        .accessibilityLabel(item.title)
                        .accessibilityValue(place == item ? "Selected" : "")
                    }
                }.frame(height: 216)
            }
            .scrollIndicators(.hidden).scrollClipDisabled().padding(.top, 38)
            .focusSection()
            if admin {
                Text("Icon on your Harmony remotes").font(.system(size: 27, weight: .semibold)).foregroundStyle(Look.quiet).padding(.top, 30)
                ScrollView(.horizontal) {
                    HStack(spacing: 14) {
                        ForEach(RemoteIcon.all) { item in
                            Button { icon = item.file } label: { Label(item.title, systemImage: item.symbol) }
                                .buttonStyle(ChipButton(selected: item.matches(icon)))
                                .focused($spot, equals: .icon(item.file))
                                .accessibilityAddTraits(item.matches(icon) ? .isSelected : [])
                        }
                    }.frame(height: 70)
                }
                .scrollIndicators(.hidden).scrollClipDisabled().padding(.top, 6)
                .focusSection()
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    // MARK: Devices

    private var devices: some View {
        // Low on the page like the cards elsewhere, as long as they fit.
        ViewThatFits(in: .vertical) {
            VStack(alignment: .leading, spacing: 0) {
                Spacer(minLength: 0)
                devicesHeading
                deviceCards.padding(.top, 38).padding(.bottom, 14)
            }
            VStack(alignment: .leading, spacing: 0) {
                devicesHeading.padding(.top, 40)
                ScrollView { deviceCards.padding(.horizontal, 80).padding(.vertical, 38) }
                    .scrollIndicators(.hidden).padding(.horizontal, -80)
            }
        }
        .animation(Look.lift, value: deviceIDs)
        .focusSection()
    }

    private var devicesHeading: some View {
        heading("Which devices does it use?", "The Hub turns them on and off with it.")
    }

    private var deviceCards: some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 28), count: 4), spacing: 28) {
            ForEach(model.devices) { device in
                let on = deviceIDs.contains(device.id), steps = uses(device.id)
                Button { toggle(device) } label: {
                    VStack(alignment: .leading, spacing: 4) {
                        HStack(alignment: .top) {
                            Image(systemName: deviceIcon(device.type + " " + device.name)).font(.system(size: 48, weight: .medium))
                            Spacer()
                            Image(systemName: on ? "checkmark.circle.fill" : "circle").font(.system(size: 38, weight: .medium))
                                .contentTransition(.symbolEffect(.replace)).opacity(on ? 1 : 0.45)
                        }
                        Spacer(minLength: 0)
                        Text(device.name).font(.system(size: 31, weight: .semibold)).lineLimit(1).minimumScaleFactor(0.75)
                        Text(on && steps > 0 ? count(steps) : device.type.isEmpty ? count(device.commands.count, "command") : device.type)
                            .font(.system(size: 25)).opacity(0.7).lineLimit(1)
                    }
                    .padding(30).frame(height: 214).opacity(on || spot == .device(device.id) ? 1 : 0.62)
                }
                .buttonStyle(PaneButton())
                .focused($spot, equals: .device(device.id))
                .accessibilityLabel(device.name)
                .accessibilityValue(on ? "Included" : "Not included")
            }
        }
    }

    private func toggle(_ device: Device) {
        guard editable else { return }
        if !deviceIDs.contains(device.id) { deviceIDs.append(device.id) }
        else if uses(device.id) > 0 { removing = device }
        else { deviceIDs.removeAll { $0 == device.id } }
    }

    // MARK: Steps

    private func steps(_ list: Binding<[Step]>, _ title: String, about: String) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Spacer(minLength: 0)
            heading(title, about)
            Text(members.isEmpty ? "Choose devices first. Their buttons can then be used as steps." : outline(list.wrappedValue))
                .font(.system(size: 29, weight: .semibold)).contentTransition(.numericText())
                .animation(Look.lift, value: list.wrappedValue).padding(.top, 14)
            Timeline(steps: list.wrappedValue, devices: model.devices, at: at, spot: $spot, canAdd: admin && members.contains { !$0.commands.isEmpty }) {
                picking = list.wrappedValue.count
            }
            .padding(.top, 34).padding(.bottom, 40)
            if admin, let at, let index = list.wrappedValue.firstIndex(where: { $0.id == at }) {
                StepTools(step: list.wrappedValue[index], first: index == 0, last: index == list.wrappedValue.count - 1, spot: $spot,
                          change: { list.wrappedValue[index].step = $0 },
                          move: { by in withAnimation(Look.settle) { list.wrappedValue.swapAt(index, index + by) } },
                          insert: { picking = index + 1 }, send: send) {
                    let next = index + 1 < list.wrappedValue.count ? list.wrappedValue[index + 1].id : index > 0 ? list.wrappedValue[index - 1].id : nil
                    spot = next.map(Spot.step) ?? .add
                    withAnimation(Look.settle) { _ = list.wrappedValue.remove(at: index) }
                }
                .transition(.opacity.combined(with: .offset(y: still ? 0 : 24)))
            } else {
                // Holds the place of the tools, so that the steps stay where they are.
                Color.clear.frame(height: StepTools.height)
            }
        }
        .animation(Look.lift, value: at == nil)
    }

    private func insert(_ step: SequenceStep, at index: Int) {
        let item = Step(step)
        withAnimation(Look.settle) {
            if section == .start { start.insert(item, at: min(index, start.count)) } else { stop.insert(item, at: min(index, stop.count)) }
        }
        closePicker(landing: item.id)
    }

    private func closePicker(landing id: UUID?) {
        picking = nil
        focus(id.map(Spot.step) ?? .add)
    }

    /// Sends one step for real, to hear or see what it does.
    private func send(_ step: SequenceStep) async -> Bool {
        guard let api = model.client, let device = model.devices.first(where: { $0.id == step.deviceID }),
              let entry = device.catalog.first(where: { $0.name == step.command && (step.commandID == nil || $0.id == step.commandID) })
        else { model.message = "The Hub doesn’t have this command any more."; return false }
        do { try await api.send(deviceID: device.id, entry: entry); return true }
        catch { model.handle(error, from: api); return false }
    }

    // MARK: Words

    private func heading(_ title: String, _ detail: String) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.system(size: 56, weight: .bold)).tracking(-0.8).lineLimit(2).minimumScaleFactor(0.7)
            Text(detail).font(.system(size: 29, weight: .medium)).foregroundStyle(Look.quiet).lineLimit(3)
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: 860, alignment: .leading)
        .shadow(color: Look.halo(0.35), radius: 18)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func uses(_ id: String) -> Int { (start + stop).filter { $0.step.deviceID == id }.count }
    private func count(_ n: Int, _ what: String = "step") -> String { n == 1 ? "1 \(what)" : "\(n) \(what)s" }
    private func outline(_ list: [Step]) -> String {
        guard !list.isEmpty else { return "No steps" }
        let wait = list.reduce(0) { $0 + ($1.step.type == "Delay" ? $1.step.pause : $1.step.delay ?? 0) }
        return count(list.count) + (wait > 0 ? ", \(seconds(wait)) of waiting" : "")
    }

    // MARK: Saving

    private func finish() {
        guard !model.busy else { return }
        if !dirty { leave(.closed(asked: false)); return }
        if let missing {
            // Take the person to what is missing.
            let target: Section = missing.hasPrefix("Give") ? .overview : .devices
            show(target)
            focus(target == .overview ? .name : first(of: .devices))
            return
        }
        Task {
            guard await save() else { return }
            if isNew { leave(.created(born)); return }
            saved = true
            try? await Task.sleep(for: .seconds(1.6))
            saved = false
        }
    }

    private func save() async -> Bool {
        guard missing == nil else { return false }
        name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        if hubDirty {
            let draft = draft, icon = icon, known = Set(model.activities.map(\.id))
            guard await model.save({ try await $0.saveActivity(draft, icon: icon.isEmpty ? nil : icon, original: base) }) else { return false }
            model.savedMessage = nil
            if isNew { born = model.activities.first { !known.contains($0.id) }?.id }
        }
        if let id = base?.id ?? born { model.setScene(chosen, of: id) }
        // The Hub may store a step in another form than it was sent.
        if !isNew { reload() }
        return true
    }

    private func reload() {
        guard let fresh = model.shown.first(where: { $0.id == base?.id }), let now = fresh.settings else { return }
        base = fresh
        icon = fresh.icon
        name = now.name
        deviceIDs = now.deviceIDs
        if start.map(\.step) != now.start { start = now.start.map(Step.init); at = nil }
        if stop.map(\.step) != now.stop { stop = now.stop.map(Step.init); at = nil }
    }

    private func askToDelete() {
        guard editable, let original else { return }
        if model.current?.id == original.id, model.current?.state != 0 {
            model.message = "\(original.name) is on. Power it off first, then delete it."
        } else { deleting = true }
    }

    private func delete() async {
        guard let base, await model.save({ try await $0.deleteActivity(base) }) else { return }
        model.savedMessage = nil
        leave(.deleted)
    }
}

/// Looks like the buttons beside it and opens the keyboard. Only a real text field can do that,
/// so one lies over the label without being seen.
private struct NameButton: View {
    let title: String
    @Binding var text: String
    let focused: Bool
    let submit: () -> Void
    var body: some View {
        Label(title, systemImage: "pencil").font(.system(size: 31, weight: .semibold)).lineLimit(1)
            .padding(.horizontal, 38).frame(height: 78)
            .foregroundStyle(focused ? Look.onPlate : Look.ink)
            .plate(focused ? Look.plate : Look.glass(0.15), radius: 39, lifted: focused)
            .glassEdge(39, strength: focused ? 0 : 0.6)
            .scaleEffect(focused ? 1.06 : 1)
            .animation(Look.lift, value: focused)
            .accessibilityHidden(true)
            .overlay {
                TextField("Activity name", text: $text).autocorrectionDisabled().submitLabel(.done).onSubmit(submit)
                    .opacity(0.02).mask(alignment: .trailing) { Color.black.frame(width: 2) }
            }
    }
}

/// The icons that a Harmony remote can draw for an activity, by the names the Hub uses.
struct RemoteIcon: Identifiable {
    let file, title, symbol: String
    var id: String { file }

    func matches(_ stored: String) -> Bool {
        let stored = stored.lowercased()
        return stored == file || stored + ".png" == file
    }

    static let all: [RemoteIcon] = [
        ("watchtv", "TV", "tv.fill"), ("movie", "Movies", "popcorn.fill"), ("music", "Music", "music.note"),
        ("game", "Games", "gamecontroller.fill"), ("smarttv", "Smart TV", "play.tv.fill"), ("projector", "Projector", "videoprojector.fill"),
        ("bluray", "Blu-ray", "opticaldisc.fill"), ("receiver", "Receiver", "hifireceiver.fill"), ("soundbar", "Soundbar", "hifispeaker.fill"),
        ("hifi", "Hi-fi", "hifispeaker.2.fill"), ("satellite", "Satellite", "antenna.radiowaves.left.and.right"),
        ("pc", "Computer", "desktopcomputer"), ("light", "Lights", "lightbulb.fill"), ("night", "Night", "moon.fill"),
        ("sunrise", "Morning", "sunrise.fill"), ("fireplace", "Fireplace", "flame.fill"), ("fan", "Fan", "fan.fill"),
        ("power", "Power", "power"), ("apple", "Apple TV", "appletv.fill"), ("roku", "Roku", "play.rectangle.fill"),
        ("firetv", "Fire TV", "play.rectangle.fill"), ("shield", "NVIDIA Shield", "play.rectangle.fill"), ("netflix", "Netflix", "play.rectangle.fill"),
        ("ps", "PlayStation", "gamecontroller.fill"), ("xbox", "Xbox", "gamecontroller.fill"), ("switch", "Nintendo Switch", "gamecontroller.fill"),
        ("sonos", "Sonos", "hifispeaker.fill"), ("generic", "From the name", "textformat"),
    ].map { RemoteIcon(file: $0.0 + ".png", title: $0.1, symbol: $0.2) }
}
