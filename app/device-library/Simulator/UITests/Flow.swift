import XCTest

// Opt-in live archive smoke test. Run with a fresh loopback fixture only.
final class Flow: XCTestCase {
  let app = XCUIApplication(bundleIdentifier: "com.harmony.hubcontrol.gpui")
  func snap(_ name: String) {
    let a = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
    a.name = name
    a.lifetime = .keepAlways
    add(a)
  }
  func click(_ label: String) {
    let b = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", label)).firstMatch
    guard b.waitForExistence(timeout: 24) else {
      snap("missing")
      XCTFail(label)
      return
    }
    b.tap()
  }
  func search(_ q: String) {
    let t = app.textFields.firstMatch
    XCTAssert(t.waitForExistence(timeout: 24))
    t.tap()
    t.typeText(q + "\n")
    sleep(1)
  }
  func testFlow() {
    continueAfterFailure = false
    app.launchEnvironment = ["HNG_LIBRARY_PREVIEW": "1"]
    app.launch()
    sleep(2)
    snap("home")
    click("ReadyWare")
    snap("finder")
    click("Back")
    click("Harmony IR Archive")
    search("Sony")
    click("Sony")
    search("CDP222ES")
    snap("models")
    click("CDP222ES")
    XCTAssert(app.staticTexts["Review commands"].waitForExistence(timeout: 24))
    snap("commands")
    click("Activities")
    snap("activities")
    click("Movie night")
    click("Review changes")
    snap("review")
    click("Add to Hub")
    XCTAssert(app.staticTexts["Saved to Hub"].waitForExistence(timeout: 10))
    snap("success")
    click("Done")
    app.terminate()
    app.launch()
    sleep(2)
    app.swipeUp()
    click("Check for new buttons")
    click("Sony CDP222ES")
    snap("update")
    click("Check Harmony archive")
    click("CDP222ES")
    XCTAssert(app.staticTexts["Review commands"].waitForExistence(timeout: 24))
    snap("compare")
    XCTAssert(app.staticTexts["This device already has every button in the profile."].exists)
    click("Cancel")
    app.terminate()
    app.launch()
    sleep(2)
    click("Manage activities")
    click("Sony CDP222ES")
    click("Movie night")
    click("Review changes")
    snap("remove")
    click("Save changes")
    XCTAssert(app.staticTexts["Saved to Hub"].waitForExistence(timeout: 10))
  }
}
