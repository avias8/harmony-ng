import XCTest

@MainActor
final class ConfigurationTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ section: String) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", section]
        app.launch()
        XCTAssertTrue(app.buttons["Hub"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.buttons["Power off"].exists)
        XCTAssertFalse(app.buttons["Controls"].exists)
        return app
    }

    /// Back climbs to the tabs, and moving along them opens each page.
    private func openHubPage(in app: XCUIApplication) {
        let hub = app.buttons["Hub"]
        XCTAssertTrue(hub.waitForExistence(timeout: 10))
        remote.press(.menu)
        for _ in 0..<6 where !hub.hasFocus { remote.press(.right) }
        XCTAssertTrue(hub.hasFocus)
        XCTAssertTrue(app.buttons["Switch Hub"].waitForExistence(timeout: 4))
    }

    private func enterPassword(_ text: String, in app: XCUIApplication) {
        remote.press(.select)
        // tvOS presents its own secure text input when the full-screen keyboard opens.
        let entry = app.secureTextFields.matching(NSPredicate(format: "placeholderValue != %@", "Password")).firstMatch
        XCTAssertTrue(entry.waitForExistence(timeout: 4))
        entry.typeText(text)
        remote.press(.menu)
        XCTAssertTrue(app.secureTextFields["Password"].waitForExistence(timeout: 4))
    }

    func testRememberedLoginAcrossLaunches() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-loginFixture", "-resetFixture"]
        app.launch()
        let hub = app.buttons["http://127.0.0.1:18090"]
        XCTAssertTrue(hub.waitForExistence(timeout: 10))
        XCTAssertTrue(hub.hasFocus)
        remote.press(.select)
        let remember = app.buttons["Sign in and remember"]
        XCTAssertTrue(remember.waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["Sign in once"].exists)
        XCTAssertTrue(app.buttons["AutoFill with iPhone"].exists)
        XCTAssertEqual(app.textFields["Username"].value as? String, "admin")
        let password = app.secureTextFields["Password"]
        XCTAssertTrue(password.wait(for: \.hasFocus, toEqual: true, timeout: 3))
        XCTAssertFalse(remember.isEnabled)
        enterPassword("test123", in: app)
        XCTAssertTrue(remember.wait(for: \.isEnabled, toEqual: true, timeout: 3))
        for _ in 0..<4 where !remember.hasFocus { remote.press(.down) }
        let screen = XCTAttachment(screenshot: app.screenshot())
        screen.name = "Remember Hub"
        screen.lifetime = .keepAlways
        add(screen)
        XCTAssertTrue(remember.hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Hub"].waitForExistence(timeout: 5))
        app.terminate()
        app.launchArguments = ["-loginFixture"]
        app.launch()
        let signOut = app.buttons["Sign Out"]
        openHubPage(in: app)
        XCTAssertFalse(remember.exists)
        XCTAssertTrue(signOut.exists)
        for _ in 0..<8 where !signOut.hasFocus { remote.press(.down) }
        XCTAssertTrue(signOut.hasFocus)
        remote.press(.select)
        XCTAssertTrue(hub.waitForExistence(timeout: 5))
        app.terminate()
        app.launch()
        XCTAssertTrue(hub.waitForExistence(timeout: 10))
        XCTAssertFalse(signOut.exists)
    }

    func testRemoteCanChangeAccountOrLeaveWithoutSaving() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-loginFixture", "-resetFixture"]
        app.launch()
        let hub = app.buttons["http://127.0.0.1:18090"]
        XCTAssertTrue(hub.waitForExistence(timeout: 10))
        remote.press(.select)
        let password = app.secureTextFields["Password"]
        XCTAssertTrue(password.wait(for: \.hasFocus, toEqual: true, timeout: 5))
        let screen = XCTAttachment(screenshot: app.screenshot())
        screen.name = "Password ready for Remote"
        screen.lifetime = .keepAlways
        add(screen)
        remote.press(.up)
        XCTAssertTrue(app.textFields["Username"].hasFocus)
        remote.press(.up)
        XCTAssertTrue(app.buttons["AutoFill with iPhone"].hasFocus)
        remote.press(.down)
        remote.press(.down)
        XCTAssertTrue(password.hasFocus)
        enterPassword("example", in: app)
        let back = app.buttons["Choose another Hub"]
        // Wait for the native keyboard's dismissal before driving focus again.
        XCTAssertTrue(app.buttons["Sign in once"].wait(for: \.isEnabled, toEqual: true, timeout: 3))
        for _ in 0..<4 where !back.hasFocus {
            remote.press(app.buttons["Sign in once"].hasFocus ? .right : .down)
            if back.wait(for: \.hasFocus, toEqual: true, timeout: 1) { break }
        }
        XCTAssertTrue(back.hasFocus)
        remote.press(.select)
        XCTAssertTrue(hub.waitForExistence(timeout: 5))
        remote.press(.select)
        XCTAssertTrue(password.wait(for: \.hasFocus, toEqual: true, timeout: 5))
        XCTAssertFalse(app.buttons["Sign in once"].isEnabled)
        XCTAssertFalse(app.buttons["Sign in and remember"].isEnabled)
    }

    func testControlDashboard() {
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", "Control"]
        app.launch()
        XCTAssertTrue(app.buttons["Power off"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.buttons["Select"].isEnabled)
        XCTAssertTrue(app.buttons["VolumeUp"].isEnabled)
        XCTAssertTrue(app.buttons["Play"].isEnabled)
        XCTAssertTrue(app.buttons["Activities"].exists)
    }

    func testPluginStatusFromHubPage() {
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", "Control"]
        app.launch()
        continueAfterFailure = false
        XCTAssertTrue(app.buttons["Power off"].waitForExistence(timeout: 10))
        let plugins = app.buttons["Plugin status"]
        openHubPage(in: app)
        for _ in 0..<6 where !plugins.hasFocus { remote.press(.down) }
        XCTAssertTrue(plugins.hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Refresh"].waitForExistence(timeout: 5))
        let bridge = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'Matter bridge'")).firstMatch
        XCTAssertTrue(bridge.waitForExistence(timeout: 4))
        XCTAssertTrue(bridge.isHittable)
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = "Apple TV plugin status"
        shot.lifetime = .keepAlways
        add(shot)
        remote.press(.menu)
        XCTAssertTrue(plugins.waitForExistence(timeout: 4))
    }

    func testBackReturnsToTabsAndDeviceClosesToItsTile() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", "Control"]
        app.launch()
        XCTAssertTrue(app.buttons["Power off"].waitForExistence(timeout: 10))
        let device = app.buttons["Living Room TV"]
        for _ in 0..<4 where !device.hasFocus { remote.press(.down); if !device.hasFocus { remote.press(.left) } }
        XCTAssertTrue(device.hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.buttons["All activities"].waitForExistence(timeout: 4))
        XCTAssertTrue(app.buttons["Input HDMI 1"].exists)
        remote.press(.menu)
        XCTAssertTrue(device.wait(for: \.hasFocus, toEqual: true, timeout: 4))
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Control"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
    }

    func testKeyKeepsFocusWhileSending() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", "Control"]
        app.launch()
        let volume = app.buttons["VolumeUp"]
        XCTAssertTrue(volume.waitForExistence(timeout: 10))
        XCTAssertTrue(app.buttons["Select"].wait(for: \.hasFocus, toEqual: true, timeout: 5))
        remote.press(.left, forDuration: 0.05)
        remote.press(.left, forDuration: 0.05)
        for _ in 0..<3 where !app.buttons["VolumeDown"].hasFocus { remote.press(.down) }
        XCTAssertTrue(app.buttons["VolumeDown"].hasFocus)
        for _ in 0..<5 { remote.press(.select) }
        XCTAssertTrue(app.buttons["VolumeDown"].hasFocus)
    }

    func testActivitySettings() {
        let app = launch("Activities")
        XCTAssertTrue(app.buttons["Watch TV"].hasFocus)
        remote.press(.down)
        XCTAssertTrue(app.buttons["Apple TV"].hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.textFields.firstMatch.hasFocus)
        remote.press(.down)
        XCTAssertTrue(app.buttons["Display order"].hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Done"].waitForExistence(timeout: 4))
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Included devices"].waitForExistence(timeout: 4))
        remote.press(.down)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Done"].waitForExistence(timeout: 4))
        let player = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Media player'")).firstMatch
        XCTAssertTrue(player.exists)
        for _ in 0..<3 where !player.hasFocus { remote.press(.down) }
        XCTAssertTrue(player.hasFocus)
        remote.press(.select)
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Save to Hub"].waitForExistence(timeout: 4))
        XCTAssertTrue(app.staticTexts["Apple TV"].exists)
        for _ in 0..<4 where !app.buttons["Save to Hub"].hasFocus { remote.press(.down) }
        if !app.buttons["Save to Hub"].hasFocus { remote.press(.right) }
        XCTAssertTrue(app.buttons["Save to Hub"].hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Saved to Hub"].waitForExistence(timeout: 5))
    }

    func testDeviceDraft() {
        let app = launch("Devices")
        XCTAssertTrue(app.buttons["Living Room TV"].hasFocus)
        remote.press(.select)
        remote.press(.down)
        XCTAssertTrue(app.buttons["Power management"].hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Save to Hub"].waitForExistence(timeout: 4))
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Keep editing"].waitForExistence(timeout: 4))
    }

    func testDeviceSave() {
        let app = launch("Devices")
        remote.press(.select)
        let web = app.buttons["Show in web Devices tab"]
        // The number of rows depends on whether the Hub reports emitters.
        for _ in 0..<7 where !web.hasFocus { remote.press(.down) }
        XCTAssertTrue(web.hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Save to Hub"].waitForExistence(timeout: 3))
        remote.press(.down)
        if !app.buttons["Save to Hub"].hasFocus { remote.press(.right) }
        XCTAssertTrue(app.buttons["Save to Hub"].hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.staticTexts["Saved to Hub"].waitForExistence(timeout: 5))
    }

    func testActivitySequence() {
        let app = launch("Activities")
        remote.press(.select)
        for _ in 0..<3 { remote.press(.down) }
        XCTAssertTrue(app.buttons["Start sequence"].hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Add command"].waitForExistence(timeout: 5))
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Start sequence"].waitForExistence(timeout: 4))
        XCTAssertFalse(app.buttons["Save to Hub"].exists)
    }
}
