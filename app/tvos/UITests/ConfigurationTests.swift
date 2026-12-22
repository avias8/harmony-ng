import XCTest

@MainActor
final class ConfigurationTests: XCTestCase {
    private let remote = XCUIRemote.shared

    override func setUp() async throws {
        var reset = URLRequest(url: URL(string: "http://127.0.0.1:18089/api/fixture-reset")!)
        reset.httpMethod = "POST"
        reset.httpBody = Data("{}".utf8)
        _ = try await URLSession.shared.data(for: reset)
    }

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

    private func press(_ button: XCUIRemote.Button, until element: XCUIElement, _ limit: Int = 8) {
        for _ in 0..<limit where !element.hasFocus { remote.press(button) }
        XCTAssertTrue(element.wait(for: \.hasFocus, toEqual: true, timeout: 3), element.debugDescription)
    }

    /// Opens "Movie night" out of its card.
    private func openActivity() -> XCUIApplication {
        let app = launch("EditActivities")
        XCTAssertTrue(app.buttons["Apple TV"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
        press(.right, until: app.buttons["Movie night"], 1)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Overview"].waitForExistence(timeout: 4))
        XCTAssertTrue(app.buttons["Devices"].firstMatch.exists)
        return app
    }

    /// The tab, not the pane of the same name on the first page.
    private func tab(_ name: String, in app: XCUIApplication) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label == %@ AND value == ''", name)).firstMatch
    }

    func testActivityDevicesSave() {
        continueAfterFailure = false
        let app = openActivity()
        remote.press(.select)
        let player = app.buttons["Media player"]
        XCTAssertTrue(player.waitForExistence(timeout: 4))
        press(.right, until: player, 3)
        XCTAssertEqual(player.value as? String, "Not included")
        remote.press(.select)
        XCTAssertEqual(player.value as? String, "Included")
        // Back goes to the first page, then asks about the change.
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Rename"].waitForExistence(timeout: 4) || app.textFields.firstMatch.waitForExistence(timeout: 2))
        Thread.sleep(forTimeInterval: 0.6)
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Keep editing"].waitForExistence(timeout: 4))
        // The question starts on its own Save to Hub. The page behind it has a button of that name too.
        let answer = app.buttons.matching(NSPredicate(format: "label == 'Save to Hub' AND hasFocus == true")).firstMatch
        XCTAssertTrue(answer.waitForExistence(timeout: 4))
        remote.press(.select)
        XCTAssertTrue(app.buttons["Movie night"].wait(for: \.hasFocus, toEqual: true, timeout: 6))
    }

    func testActivityUsedDeviceAsksBeforeItsStepsGo() {
        continueAfterFailure = false
        let app = openActivity()
        remote.press(.select)
        let television = app.buttons["Living Room TV"]
        XCTAssertTrue(television.wait(for: \.hasFocus, toEqual: true, timeout: 4))
        remote.press(.select)
        XCTAssertTrue(app.buttons["Remove with its steps"].waitForExistence(timeout: 4))
        remote.press(.menu)
        XCTAssertTrue(television.waitForExistence(timeout: 4))
        XCTAssertEqual(television.value as? String, "Included")
    }

    func testActivitySteps() {
        continueAfterFailure = false
        let app = openActivity()
        // The pane, not the tab of the same name.
        press(.right, until: app.buttons.matching(NSPredicate(format: "label == 'Turning on' AND value != ''")).firstMatch, 1)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Step 1, Power On"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
        // The tools of the step are below it.
        remote.press(.down)
        XCTAssertTrue(app.buttons["Move later"].waitForExistence(timeout: 4))
        press(.left, until: app.buttons["Move earlier"], 6)
        press(.right, until: app.buttons["Move later"], 1)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Step 2, Power On"].waitForExistence(timeout: 4))
        XCTAssertTrue(app.buttons["Move later"].hasFocus)
        press(.right, until: app.buttons["Add after"], 1)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Living Room TV"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
        let input = app.buttons["Input HDMI 1"]
        XCTAssertTrue(input.waitForExistence(timeout: 4))
        press(.right, until: input, 3)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Step 3, Input HDMI 1"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
        remote.press(.down)
        press(.right, until: app.buttons["Remove step"], 9)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Step 3, Input HDMI 1"].waitForNonExistence(timeout: 4))
        XCTAssertTrue(app.buttons["Save to Hub"].exists)
    }

    func testActivityOrder() {
        continueAfterFailure = false
        let app = launch("EditActivities")
        let running = app.buttons["Apple TV"]
        XCTAssertTrue(running.wait(for: \.hasFocus, toEqual: true, timeout: 4))
        press(.up, until: app.buttons["Change order"], 2)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Watch TV"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
        let before = app.buttons["Watch TV"].frame.minX
        remote.press(.select)
        XCTAssertEqual(app.buttons["Watch TV"].value as? String, "Picked up")
        remote.press(.right)
        Thread.sleep(forTimeInterval: 0.8)
        XCTAssertTrue(app.buttons["Watch TV"].hasFocus)
        XCTAssertGreaterThan(app.buttons["Watch TV"].frame.minX, before + 200)
        // Back puts it down, and then leaves the order as it was.
        remote.press(.menu)
        remote.press(.menu)
        XCTAssertTrue(app.buttons["Change order"].waitForExistence(timeout: 4))
    }

    func testNewActivityAndDelete() {
        continueAfterFailure = false
        let app = launch("EditActivities")
        let new = app.buttons["New activity"]
        XCTAssertTrue(app.buttons["Apple TV"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
        // Alone in the last row, but down reaches it from every column.
        press(.down, until: new, 3)
        remote.press(.select)
        let field = app.textFields.firstMatch
        XCTAssertTrue(field.wait(for: \.hasFocus, toEqual: true, timeout: 4))
        remote.press(.select)
        let entry = app.textFields.firstMatch
        XCTAssertTrue(entry.waitForExistence(timeout: 4))
        entry.typeText("Morning radio")
        remote.press(.menu)
        XCTAssertTrue(app.staticTexts["Morning radio"].firstMatch.waitForExistence(timeout: 5))
        for _ in 0..<3 where !app.buttons["Devices"].firstMatch.hasFocus && field.hasFocus { remote.press(.down) }
        remote.press(.select)
        let receiver = app.buttons["Receiver"]
        XCTAssertTrue(receiver.waitForExistence(timeout: 4))
        press(.right, until: receiver, 2)
        remote.press(.select)
        XCTAssertEqual(receiver.value as? String, "Included")
        press(.up, until: tab("Devices", in: app), 2)
        press(.right, until: app.buttons["Create"], 4)
        remote.press(.select)
        let card = app.buttons["Morning radio"]
        XCTAssertTrue(card.wait(for: \.hasFocus, toEqual: true, timeout: 6))
        remote.press(.select)
        XCTAssertTrue(field.waitForExistence(timeout: 4))
        Thread.sleep(forTimeInterval: 0.6)
        remote.press(.up)
        press(.right, until: app.buttons["Delete"], 3)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Delete activity"].waitForExistence(timeout: 4))
        remote.press(.select)
        XCTAssertTrue(card.waitForNonExistence(timeout: 6))
        XCTAssertTrue(app.buttons["Watch TV"].wait(for: \.hasFocus, toEqual: true, timeout: 4))
    }

    func testEditFromHomeComesBackThere() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-fixture"]
        app.launch()
        XCTAssertTrue(app.buttons["Apple TV"].wait(for: \.hasFocus, toEqual: true, timeout: 10))
        remote.press(.up)
        let edit = app.buttons["Edit"]
        press(.right, until: edit, 3)
        remote.press(.select)
        XCTAssertTrue(app.buttons["Overview"].waitForExistence(timeout: 4))
        Thread.sleep(forTimeInterval: 0.6)
        remote.press(.menu)
        XCTAssertTrue(edit.wait(for: \.hasFocus, toEqual: true, timeout: 5))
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
}
