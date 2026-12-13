import XCTest

@MainActor
final class ConfigurationTests: XCTestCase {
    private let remote = XCUIRemote.shared

    private func launch(_ section: String) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", section]
        app.launch()
        XCTAssertTrue(app.buttons["Switch Hub"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.buttons["Power off"].exists)
        XCTAssertFalse(app.buttons["Controls"].exists)
        return app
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
        for _ in 0..<4 { remote.press(.down) }
        XCTAssertTrue(app.buttons["Show in web Devices tab"].hasFocus)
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
