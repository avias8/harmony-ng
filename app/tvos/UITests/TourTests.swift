import XCTest

/// Walks through every page and keeps a picture of each, for reviewing the look of a change.
@MainActor
final class TourTests: XCTestCase {
    private let remote = XCUIRemote.shared
    private let app = XCUIApplication()

    private func open(_ arguments: String..., until button: String) {
        app.terminate()
        app.launchArguments = arguments
        app.launch()
        XCTAssertTrue(app.buttons[button].waitForExistence(timeout: 15), button)
        settle()
    }

    private func settle() { Thread.sleep(forTimeInterval: 1.2) }

    private func keep(_ name: String) {
        settle()
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = name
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

    func testControl() {
        open("-fixture", "Control", until: "Power off")
        keep("control-launch")
        press(.down)
        keep("control-below")
        press(.right)
        keep("control-tile")
        press(.down)
        keep("control-device")
        post("poweroff", [:])
        addTeardownBlock { await self.post("activity", ["activity": "2"]) }
        open("-fixture", "Control", until: "Watch TV")
        Thread.sleep(forTimeInterval: 2)
        keep("control-off")
    }

    func testDevice() {
        open("-fixture", "Control", "-direct", until: "All activities")
        keep("device")
        press(.down, 4)
        keep("device-list")
    }

    func testSettings() {
        open("-fixture", "Activities", until: "Watch TV")
        keep("activities")
        press(.select)
        press(.down)
        keep("activities-row")
        press(.select)
        keep("order")
        press(.menu)
        press(.down)
        press(.select)
        keep("included-devices")
        press(.menu)
        press(.down)
        press(.select)
        keep("sequence")
        press(.menu)
        open("-fixture", "Devices", until: "Living Room TV")
        keep("devices")
        press(.select)
        press(.down)
        press(.select)
        keep("devices-unsaved")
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

    func testHubPages() {
        open("-fixture", "Hub", until: "Switch Hub")
        press(.down)
        keep("hub")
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
