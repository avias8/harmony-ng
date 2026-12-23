import XCTest

/// Walks through every page and keeps a picture of each, for reviewing the look of a change.
@MainActor
class TourTests: XCTestCase {
    var look: String { "day" }
    private let remote = XCUIRemote.shared
    private let app = XCUIApplication()

    private func open(_ arguments: String..., until button: String) {
        app.terminate()
        app.launchArguments = arguments + ["-" + look]
        app.launch()
        XCTAssertTrue(app.buttons[button].waitForExistence(timeout: 15), button)
        settle()
    }

    private func settle() { Thread.sleep(forTimeInterval: 1.2) }

    private func keep(_ name: String) {
        settle()
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = look + "-" + name
        shot.lifetime = .keepAlways
        add(shot)
    }

    private func press(_ button: XCUIRemote.Button, _ times: Int = 1) {
        for _ in 0..<times { remote.press(button) }
        // Back closes a page with an animation, and presses during it are lost.
        if button == .menu { settle() }
    }

    private func post(_ route: String, _ body: [String: String]) {
        var request = URLRequest(url: URL(string: "http://127.0.0.1:18089/api/" + route)!)
        request.httpMethod = "POST"
        request.httpBody = try? JSONSerialization.data(withJSONObject: body)
        let done = expectation(description: route)
        URLSession.shared.dataTask(with: request) { _, _, _ in done.fulfill() }.resume()
        wait(for: [done], timeout: 5)
    }

    func testHome() {
        open("-fixture", until: "Open remote")
        keep("home")
        press(.up)
        keep("home-buttons")
        press(.right)
        press(.select)
        keep("home-power-off")
        press(.menu)
        press(.down)
        let running = app.buttons["Apple TV"]
        for _ in 0..<4 where !running.hasFocus { press(.left) }
        for at in 1...3 {
            press(.right)
            keep("home-activity-\(at)")
        }
        for _ in 0..<4 where !running.hasFocus { press(.left) }
        press(.select)
        XCTAssertTrue(app.buttons["VolumeUp"].waitForExistence(timeout: 5))
        keep("remote")
        press(.right, 2)
        keep("remote-volume")
        press(.menu)
        post("poweroff", [:])
        addTeardownBlock { await self.post("activity", ["activity": "2"]) }
        open("-fixture", until: "Watch TV")
        Thread.sleep(forTimeInterval: 2)
        keep("home-off")
    }

    func testDevice() {
        open("-fixture", "Devices", until: "Living Room TV")
        press(.down)
        keep("devices")
        open("-fixture", "-direct", until: "All commands")
        keep("device")
        let all = app.buttons["All commands"]
        press(.left, 3)
        for _ in 0..<3 where !all.hasFocus { press(.down) }
        press(.select)
        keep("device-commands")
    }

    func testSettings() {
        open("-fixture", "EditDevices", until: "Done")
        keep("edit-devices")
        press(.select)
        press(.down)
        press(.select)
        keep("edit-devices-unsaved")
    }

    func testActivities() {
        open("-fixture", "EditActivities", until: "New activity")
        keep("activities")
        press(.right)
        press(.select)
        XCTAssertTrue(app.buttons["Overview"].waitForExistence(timeout: 5))
        keep("activity")
        press(.select)
        keep("activity-devices")
        press(.menu)
        press(.right)
        press(.select)
        keep("activity-steps")
        press(.down)
        keep("activity-steps-tools")
        let after = app.buttons["Add after"]
        for _ in 0..<6 where !after.hasFocus { press(.left) }
        for _ in 0..<3 where !after.hasFocus { press(.right) }
        press(.select)
        keep("activity-add-step")
        press(.right)
        keep("activity-add-step-command")
        press(.menu)
        press(.menu)
        press(.up)
        let picture = app.buttons["Picture"].firstMatch
        for _ in 0..<3 where !picture.hasFocus { press(.right) }
        press(.up)
        for _ in 0..<2 { press(.right) }
        keep("activity-tabs")
    }

    func testActivityPicture() {
        open("-fixture", "EditActivity", until: "Overview")
        keep("activity-from-home")
        // Up from the devices lands on Picture, the closest one.
        press(.up)
        press(.select)
        keep("activity-picture")
        press(.right)
        keep("activity-picture-next")
        press(.select)
        press(.down)
        keep("activity-picture-icons")
        press(.menu)
        press(.menu)
        keep("activity-save-question")
        app.terminate()
        open("-fixture", "EditActivities", until: "Change order")
        press(.up)
        press(.select)
        press(.select)
        press(.right)
        keep("activities-order")
        press(.menu)
        press(.menu)
        let new = app.buttons["New activity"]
        for _ in 0..<3 where !new.hasFocus { press(.down) }
        for _ in 0..<3 where !new.hasFocus { press(.left) }
        press(.select)
        keep("activity-new")
    }

    /// At the pace of a person, for recording how the pages follow each other.
    func testActivityFilm() {
        func pause(_ time: TimeInterval = 0.9) { Thread.sleep(forTimeInterval: time) }
        open("-fixture", "EditActivities", until: "Change order")
        pause()
        for _ in 0..<2 { press(.right); pause(0.5) }
        press(.select)
        pause(1.4)
        press(.select)
        pause()
        for _ in 0..<2 { press(.right); pause(0.4) }
        press(.select)
        pause()
        press(.menu)
        press(.right)
        pause(0.4)
        press(.select)
        pause()
        press(.down)
        pause()
        let later = app.buttons["Move later"]
        for _ in 0..<6 where !later.hasFocus { press(.left) }
        for _ in 0..<2 where !later.hasFocus { press(.right) }
        press(.select)
        pause()
        press(.right)
        press(.select)
        pause()
        press(.right)
        pause(0.5)
        press(.select)
        pause(1.2)
        press(.menu)
        press(.up)
        // Up from the steps lands on Delete. Its neighbour is Picture.
        press(.left)
        press(.select)
        pause()
        for _ in 0..<2 { press(.right); pause(1.1) }
        press(.menu)
        pause()
        press(.menu)
        press(.down)
        press(.select)
        pause(1.5)
        XCTAssertTrue(app.buttons["Listen to music"].hasFocus)
    }

    func testRemotesAndMapper() {
        open("-fixture", "Remotes", until: "Map buttons")
        keep("remotes")
        let map = app.buttons["Map buttons"].firstMatch
        for _ in 0..<3 where !map.hasFocus { press(.down) }
        for _ in 0..<3 where !map.hasFocus { press(.left) }
        press(.select)
        XCTAssertTrue(app.buttons["More tools"].waitForExistence(timeout: 10))
        keep("mapper")
        press(.right)
        keep("mapper-card")
        press(.left)
        press(.select)
        keep("mapper-after-select")
        press(.menu)
        let more = app.buttons["More tools"]
        press(.right, 3)
        for _ in 0..<5 where !more.hasFocus { press(.down) }
        for _ in 0..<4 where !more.hasFocus { press(.right) }
        press(.select)
        keep("mapper-tools")
        let fill = app.buttons["Fill from a device…"]
        // Going down from the last row leaves for the remote, so stop on either button of it.
        let smart = app.buttons["Fill for Apple TV"]
        for _ in 0..<4 where !fill.hasFocus && !smart.hasFocus { press(.down) }
        for _ in 0..<3 where !fill.hasFocus { press(.right) }
        press(.select)
        XCTAssertTrue(app.buttons["Cancel"].waitForExistence(timeout: 5))
        keep("mapper-defaults")
    }

    func testSettingsPage() {
        open("-fixture", "Settings", until: "Switch Hub")
        press(.down)
        keep("settings")
        let plugins = app.buttons["Plugin status"]
        for _ in 0..<5 where !plugins.hasFocus { press(.down) }
        press(.select)
        XCTAssertTrue(app.buttons["Refresh"].waitForExistence(timeout: 5))
        keep("plugins")
    }

    func testPicker() {
        open("-loginFixture", "-resetFixture", until: "http://127.0.0.1:18090")
        keep("picker")
        press(.select)
        XCTAssertTrue(app.buttons["Sign in and remember"].waitForExistence(timeout: 5))
        keep("sign-in")
        open("-fixture", "Picker", until: "Connect")
        keep("picker-empty")
    }
}

/// The same walk with the Apple TV in dark mode.
final class NightTourTests: TourTests {
    override var look: String { "night" }
}
