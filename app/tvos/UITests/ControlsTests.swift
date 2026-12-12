import XCTest

final class ControlsTests: XCTestCase {
    @MainActor
    func testSiriRemote() {
        let app = XCUIApplication()
        app.launchArguments = ["-fixture", "Controls"]
        app.launch()
        XCTAssertTrue(app.buttons["Select"].waitForExistence(timeout: 10))
        XCUIRemote.shared.press(.select)
        XCTAssertTrue(app.staticTexts["Select"].waitForExistence(timeout: 5))
        XCUIRemote.shared.press(.playPause)
        XCTAssertTrue(app.staticTexts["Play"].waitForExistence(timeout: 5))
        XCUIRemote.shared.press(.playPause)
        XCTAssertTrue(app.staticTexts["Pause"].waitForExistence(timeout: 5))
        XCUIRemote.shared.press(.menu)
        XCTAssertTrue(app.buttons.matching(NSPredicate(format: "label CONTAINS 'Watch TV'")).firstMatch.waitForExistence(timeout: 5))
    }
}
