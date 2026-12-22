import XCTest

@MainActor
final class ConfigurationTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ section: String) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", section]
        app.launch()
        XCTAssertTrue(app.buttons["Done"].waitForExistence(timeout: 10))
        return app
    }

    /// Back climbs to the tabs, and moving along them opens each page.
    private func openSettings(in app: XCUIApplication) {
        let tab = app.buttons["Settings"]
        XCTAssertTrue(tab.waitForExistence(timeout: 10))
        // The first focus comes with the Hub's first answer.
        let ready = app.descendants(matching: .button).matching(NSPredicate(format: "hasFocus == true")).firstMatch
        XCTAssertTrue(ready.waitForExistence(timeout: 5))
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Home"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
        for _ in 0..<6 where !tab.hasFocus { remote.press(.right) }
        XCTAssertTrue(tab.hasFocus)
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
        XCTAssertTrue(app.buttons["Settings"].waitForExistence(timeout: 5))
        app.terminate()
        app.launchArguments = ["-loginFixture"]
        app.launch()
        let signOut = app.buttons["Sign Out"]
        openSettings(in: app)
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

    /// The app opens on the running activity, one press from its remote.
    private func openRemote() -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-fixture"]
        app.launch()
        let card = app.buttons["Apple TV"]
        XCTAssertTrue(app.buttons["Open remote"].waitForExistence(timeout: 10))
        XCTAssertTrue(card.wait(for: \.hasFocus, toEqual: true, timeout: 5))
        remote.press(.select)
        XCTAssertTrue(app.buttons["Select"].wait(for: \.hasFocus, toEqual: true, timeout: 5))
        return app
    }

    func testRemoteOfRunningActivity() {
        continueAfterFailure = false
        let app = openRemote()
        XCTAssertTrue(app.buttons["Power off"].exists)
        XCTAssertTrue(app.buttons["VolumeUp"].isEnabled)
        XCTAssertTrue(app.buttons["Play"].isEnabled)
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Apple TV"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Home"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
    }

    func testLookingAtAnotherActivityHidesTheRunningOnesButtons() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-fixture"]
        app.launch()
        let open = app.buttons["Open remote"]
        XCTAssertTrue(open.waitForExistence(timeout: 10))
        XCTAssertTrue(app.buttons["Apple TV"].wait(for: \.hasFocus, toEqual: true, timeout: 5))
        remote.press(.right)
        XCTAssertTrue(app.buttons["Movie night"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
        XCTAssertTrue(open.waitForNonExistence(timeout: 4))
        XCTAssertTrue(app.buttons["Start"].exists)
        remote.press(.left)
        XCTAssertTrue(open.waitForExistence(timeout: 4))
        remote.press(.up)
        XCTAssertTrue(open.wait(for: \.hasFocus, toEqual: true, timeout: 4))
        remote.press(.right)
        XCTAssertTrue(app.buttons["Power off"].firstMatch.wait(for: \.hasFocus, toEqual: true, timeout: 4))
        remote.press(.select)
        // Asks first. Back leaves the activity on.
        let question = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'turns off its devices'")).firstMatch
        XCTAssertTrue(question.waitForExistence(timeout: 4))
        remote.press(.menu)
        XCTAssertTrue(open.waitForExistence(timeout: 4))
    }

    func testPluginStatusFromSettings() {
        let app = XCUIApplication()
        app.launchArguments = ["-fixture"]
        app.launch()
        continueAfterFailure = false
        let plugins = app.buttons["Plugin status"]
        openSettings(in: app)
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

    func testDeviceClosesToItsCardAndBackReturnsToTabs() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", "Devices"]
        app.launch()
        let device = app.buttons["Living Room TV"]
        XCTAssertTrue(device.waitForExistence(timeout: 10))
        for _ in 0..<3 where !device.hasFocus { remote.press(.down); if !device.hasFocus { remote.press(.left) } }
        XCTAssertTrue(device.hasFocus)
        remote.press(.select)
        let all = app.buttons["All commands"]
        XCTAssertTrue(all.waitForExistence(timeout: 4))
        for _ in 0..<3 { remote.press(.left) }
        for _ in 0..<3 where !all.hasFocus { remote.press(.down) }
        XCTAssertTrue(all.hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Input HDMI 1"].waitForExistence(timeout: 4))
        remote.press(.menu)
        XCTAssertTrue(all.wait(for: \.hasFocus, toEqual: true, timeout: 4))
        remote.press(.menu)
        XCTAssertTrue(device.wait(for: \.hasFocus, toEqual: true, timeout: 4))
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Devices"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
    }

    func testEditingOpensFromSettings() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-fixture"]
        app.launch()
        openSettings(in: app)
        let edit = app.buttons["Edit activities"]
        for _ in 0..<3 where !edit.hasFocus { remote.press(.down) }
        XCTAssertTrue(edit.hasFocus)
        remote.press(.select)
        XCTAssertTrue(app.buttons["New activity"].waitForExistence(timeout: 4))
        remote.press(.menu)
        XCTAssertTrue(edit.wait(for: \.hasFocus, toEqual: true, timeout: 4))
    }

    func testKeyKeepsFocusWhileSending() {
        continueAfterFailure = false
        let app = openRemote()
        let volume = app.buttons["VolumeDown"]
        // Past the pad and the round keys, then to the lower end of the rocker.
        for _ in 0..<4 where !["VolumeUp", "VolumeMute", "Mute", "VolumeDown"].contains(where: { app.buttons[$0].exists && app.buttons[$0].hasFocus }) {
            remote.press(.right)
        }
        for _ in 0..<3 where !volume.hasFocus { remote.press(.down) }
        XCTAssertTrue(volume.hasFocus)
        for _ in 0..<5 { remote.press(.select) }
        XCTAssertTrue(volume.hasFocus)
    }

    func testActivitySettings() {
        let app = launch("EditActivities")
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
        let app = launch("EditDevices")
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
        let app = launch("EditDevices")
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
        let app = launch("EditActivities")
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
