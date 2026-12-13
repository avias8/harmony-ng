import XCTest

@MainActor final class RemoteTests: XCTestCase {
    private let demo = URL(string: "http://127.0.0.1:18289/test/")!

    private func capture(_ name: String) {
        let image = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        image.name = name
        image.lifetime = .keepAlways
        add(image)
    }

    private func resetHub() async throws {
        continueAfterFailure = false
        var request = URLRequest(url: demo.appendingPathComponent("reset"))
        request.httpMethod = "POST"
        _ = try await URLSession.shared.data(for: request)
    }

    private func launch() async throws -> XCUIApplication {
        try await resetHub()
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", "-resetFixture"]
        app.launch()
        XCTAssertTrue(app.buttons["key-Select"].waitForExistence(timeout: 12))
        return app
    }

    private func events() async throws -> [[String]] {
        let (data, _) = try await URLSession.shared.data(from: demo.appendingPathComponent("events"))
        return try JSONDecoder().decode([[String]].self, from: data)
    }

    private func showActivities(_ app: XCUIApplication) -> Bool {
        let back = app.navigationBars.buttons["BackButton"]
        let activity = app.buttons["Start Watch TV"]
        guard back.waitForExistence(timeout: 6), back.isHittable else { return false }
        back.tap()
        if activity.waitForExistence(timeout: 4) { return true }
        // A cold watchOS simulator can drop its first tap. Only retry navigation
        // if the original remote is still visible. Never replay a Hub command.
        guard app.buttons["key-Select"].exists, back.exists, back.isHittable else { return false }
        back.tap()
        return activity.waitForExistence(timeout: 6)
    }

    func testAddFirstHub() async throws {
        try await resetHub()
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", "-resetFixture", "-emptyFixture"]
        app.launch()
        let field = app.textFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 8))
        capture("Connect")
        XCTAssertFalse(app.buttons["Connect"].isEnabled)
        field.tap()
        app.typeText("127.0.0.1:18289")
        if app.buttons["Done"].exists { app.buttons["Done"].tap() }
        let connect = app.buttons["Connect"]
        XCTAssertTrue(connect.waitForExistence(timeout: 6))
        XCTAssertTrue(connect.isEnabled)
        connect.tap()
        XCTAssertTrue(app.buttons["key-Select"].waitForExistence(timeout: 10))
    }

    func testNavigationVolumePlaybackAndCommands() async throws {
        let app = try await launch()
        capture("Navigation")
        app.buttons["key-Select"].tap()
        XCUIDevice.shared.rotateDigitalCrown(delta: 0.4)
        try await Task.sleep(for: .milliseconds(750))
        let first = try await events()
        XCTAssertEqual(first.first, ["player", "Select"])
        XCTAssertTrue(first.contains(["sound", "VolumeUp"]), "\(first)")
        app.swipeLeft()
        XCTAssertTrue(app.buttons["key-PlayPause"].waitForExistence(timeout: 4))
        capture("Playback")
        app.buttons["key-PlayPause"].tap()
        app.buttons["key-VolumeDown"].tap()
        app.swipeLeft()
        let commands = app.buttons["All commands"]
        XCTAssertTrue(commands.waitForExistence(timeout: 4))
        capture("More")
        commands.tap()
        XCTAssertTrue(app.buttons["Up"].waitForExistence(timeout: 4))
        capture("Commands")
        app.buttons["Up"].tap()
        try await Task.sleep(for: .milliseconds(300))
        let sent = try await events()
        XCTAssertEqual(Array(sent.suffix(3)), [["player", "PlayPause"], ["sound", "VolumeDown"], ["player", "Up"]])
    }

    func testProtectedHubForm() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-loginFixture", "-resetFixture"]
        app.launch()
        let recent = app.buttons.containing(NSPredicate(format: "label CONTAINS 'Living Room'")).firstMatch
        XCTAssertTrue(recent.waitForExistence(timeout: 10))
        recent.tap()
        XCTAssertTrue(app.buttons["AutoFill"].waitForExistence(timeout: 6))
        XCTAssertTrue(app.staticTexts["http://127.0.0.1:18290"].exists)
        capture("SignIn")
        app.swipeUp()
        XCTAssertTrue(app.secureTextFields.firstMatch.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Sign in once"].isEnabled)
        app.swipeUp()
        app.buttons["Change Hub"].tap()
        XCTAssertTrue(recent.waitForExistence(timeout: 4))
    }

    func testManualSignInRelaunchAndSignOut() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-loginFixture", "-resetFixture"]
        app.launch()
        let recent = app.buttons.containing(NSPredicate(format: "label CONTAINS 'Living Room'")).firstMatch
        XCTAssertTrue(recent.waitForExistence(timeout: 10))
        recent.tap()
        XCTAssertTrue(app.buttons["AutoFill"].waitForExistence(timeout: 6))
        app.swipeUp()
        let password = app.secureTextFields.firstMatch
        XCTAssertTrue(password.waitForExistence(timeout: 4))
        password.tap()
        app.typeText("demo")
        if app.buttons["Done"].exists { app.buttons["Done"].tap() }
        let remember = app.buttons["Sign in & remember"]
        XCTAssertTrue(remember.waitForExistence(timeout: 6))
        XCTAssertTrue(remember.isEnabled)
        remember.tap()
        XCTAssertTrue(app.buttons["key-Select"].waitForExistence(timeout: 8))
        app.terminate()
        app.launchArguments = ["-loginFixture"]
        app.launch()
        XCTAssertTrue(app.buttons["key-Select"].waitForExistence(timeout: 10))
        guard showActivities(app) else { return XCTFail("Could not return to Activities after relaunch") }
        let settings = app.buttons["hub-settings"]
        for _ in 0..<3 where !settings.isHittable { app.swipeUp() }
        XCTAssertTrue(settings.isHittable)
        settings.tap()
        let signOut = app.buttons["Sign out"]
        if !signOut.isHittable { app.swipeUp() }
        XCTAssertTrue(signOut.waitForExistence(timeout: 4))
        signOut.tap()
        // The settings list behind the confirmation also has a Sign out cell.
        app.tables.cells["Sign out"].tap()
        XCTAssertTrue(recent.waitForExistence(timeout: 6))
        recent.tap()
        XCTAssertTrue(app.buttons["AutoFill"].waitForExistence(timeout: 6))
    }

    func testForgetHub() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-loginFixture", "-resetFixture"]
        app.launch()
        let recent = app.buttons.containing(NSPredicate(format: "label CONTAINS 'Living Room'")).firstMatch
        XCTAssertTrue(recent.waitForExistence(timeout: 10))
        recent.swipeLeft()
        app.buttons["Forget"].tap()
        app.cells["Forget Hub"].tap()
        XCTAssertTrue(app.textFields.firstMatch.waitForExistence(timeout: 6))
        XCTAssertFalse(recent.exists)
    }

    func testActivityAndPower() async throws {
        let app = try await launch()
        guard showActivities(app) else { return XCTFail("Could not return to Activities from the remote") }
        let start = app.buttons["Start Watch TV"]
        capture("Activities")
        start.tap()
        XCTAssertTrue(app.buttons["key-Select"].waitForExistence(timeout: 8))
        app.buttons["key-Select"].tap()
        app.swipeLeft()
        app.swipeLeft()
        let off = app.buttons["Power off"]
        XCTAssertTrue(off.waitForExistence(timeout: 5))
        off.tap()
        XCTAssertTrue(app.staticTexts["Stop Watch TV?"].waitForExistence(timeout: 4))
        capture("Power")
        app.cells["Power off"].tap()
        XCTAssertTrue(start.waitForExistence(timeout: 8))
        app.swipeUp()
        let devices = app.buttons["Devices"]
        if !devices.isHittable { app.swipeUp() }
        XCTAssertTrue(devices.waitForExistence(timeout: 4))
        devices.tap()
        let sound = app.buttons.containing(NSPredicate(format: "label CONTAINS 'Soundbar'")).firstMatch
        XCTAssertTrue(sound.waitForExistence(timeout: 4))
        sound.tap()
        XCTAssertTrue(app.buttons["key-VolumeUp"].waitForExistence(timeout: 4))
        capture("Soundbar")
        app.buttons["key-VolumeUp"].tap()
        try await Task.sleep(for: .milliseconds(300))
        let sent = try await events()
        XCTAssertEqual(sent, [["tv", "Select"], ["sound", "VolumeUp"]])
    }

    func testSleepTimer() async throws {
        let app = try await launch()
        app.swipeLeft()
        app.swipeLeft()
        let timer = app.buttons["Sleep timer"]
        XCTAssertTrue(timer.waitForExistence(timeout: 4))
        timer.tap()
        let duration = app.buttons["30 min"]
        XCTAssertTrue(duration.waitForExistence(timeout: 4))
        duration.tap()
        let cancel = app.buttons["Cancel timer"]
        XCTAssertTrue(cancel.waitForExistence(timeout: 4))
        capture("Timer")
        cancel.tap()
        XCTAssertTrue(cancel.waitForNonExistence(timeout: 4))
        XCTAssertTrue(duration.exists)
    }
}
