import XCTest

/// Drives the app on an iPad as a person would. GPUI draws its own controls, which UIKit does not
/// know, so taps go to places on the screen and the simulated Hub says what reached it.
final class PadTests: XCTestCase {
    let app = XCUIApplication(bundleIdentifier: "com.harmony.hubcontrol.gpui")
    let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
    let awake = "/tmp/hng-awake"
    let keys = "/tmp/hng-keys"

    override func setUp() {
        continueAfterFailure = true
        XCUIDevice.shared.orientation = .landscapeLeft
        get("test/reset")
        post("now-playing", ["state": "playing", "title": "Big Buck Bunny", "app": "VLC",
                             "elapsed_s": 214, "duration_s": 596])
        try? FileManager.default.removeItem(atPath: awake)
        try? FileManager.default.removeItem(atPath: keys)
        app.launchEnvironment["HNG_AWAKE_FILE"] = awake
        app.launchEnvironment["HNG_KEYS_FILE"] = keys
        app.launch()
        pause(4)
    }

    // MARK: Tests

    func testScreens() {
        shot("01 hubs")
        openHub()
        shot("02 now playing")
        toRemote()
        shot("03 remote")
        side(.favorites); shot("04 favorites")
        side(.overview); shot("05 overview")
        // The carousel covers the sidebar, so the settings open from its top right corner.
        tapPoint(x: app.frame.width - 50, fromTop: 58)
        pause(2)
        shot("06 settings")
        side(.activity)
        shot("07 remote again")
        XCUIDevice.shared.orientation = .portrait
        pause(2)
        shot("08 remote upright")
        XCUIDevice.shared.orientation = .landscapeLeft
        pause(2)
        shot("09 remote after turning back")
    }

    func testHardwareKeys() {
        openHub()
        // Full screen, then the remote itself.
        press(.rightArrow, sends: "DirectionRight", "full screen")
        toRemote()
        shot("10 remote for keys")
        // The simulated Hub maps this activity's Up arrow to its own command.
        press(.upArrow, sends: "Up", "remote")
        press(.downArrow, sends: "DirectionDown", "remote")
        press(.leftArrow, sends: "DirectionLeft", "remote")
        press(.rightArrow, sends: "DirectionRight", "remote")
        // XCTest's own `.return` sends the simulator nothing at all; a newline is the Return key.
        // It cannot send Delete or Escape either (see `testWhichKeysArrive`), so those two need a
        // person with a keyboard.
        press(XCUIKeyboardKey("\n"), sends: "Select", "remote")
        press(XCUIKeyboardKey("m"), sends: "Mute", "remote")
    }

    /// Notes which ways of sending a key reach the app at all; the full-screen view and the remote
    /// may differ. Fails nothing: it shows which keys a test can
    /// send, as XCTest silently drops some.
    func testWhichKeysArrive() {
        openHub()
        var report = ""
        for place in ["full screen", "remote"] {
            if place == "remote" { toRemote() }
            let ways: [(String, () -> Void)] = [
                ("return", { self.app.typeKey(.return, modifierFlags: []) }),
                ("newline", { self.app.typeKey("\n", modifierFlags: []) }),
                ("delete", { self.app.typeKey(.delete, modifierFlags: []) }),
                ("backspace character", { self.app.typeKey("\u{8}", modifierFlags: []) }),
                ("rubout character", { self.app.typeKey("\u{7f}", modifierFlags: []) }),
                ("escape", { self.app.typeKey(.escape, modifierFlags: []) }),
                ("escape character", { self.app.typeKey("\u{1b}", modifierFlags: []) }),
                ("page up", { self.app.typeKey(.pageUp, modifierFlags: []) }),
                ("tab", { self.app.typeKey(.tab, modifierFlags: []) }),
            ]
            for (name, send) in ways {
                let before = keysSeen().count
                send()
                pause(1.5)
                let new = keysSeen().dropFirst(before).joined(separator: ", ")
                report += "\(place): \(name) -> \(new.isEmpty ? "nothing" : new)\n"
            }
        }
        print("KEYS ARRIVED\n" + report)
        let text = XCTAttachment(string: report)
        text.name = "which keys arrive"
        text.lifetime = .keepAlways
        add(text)
    }

    func testKeysAfterLeavingTheApp() {
        openHub()
        toRemote()
        press(.rightArrow, sends: "DirectionRight", "before leaving")
        for (way, back) in [("activated", { self.app.activate() }), ("icon", { self.tapIcon() })] {
            XCUIDevice.shared.press(.home)
            pause(3)
            back()
            pause(4)
            shot("11 back, \(way)")
            press(.rightArrow, sends: "DirectionRight", "after coming back, \(way)")
            press(.upArrow, sends: "Up", "after coming back, \(way)")
        }
    }

    /// An activity turned off from elsewhere, while the settings page is open, must not keep the
    /// iPad awake once the clock takes over that page.
    func testMayLockOverSettings() {
        openHub()
        pause(2)
        XCTAssertEqual(awakeState(), "awake", "an activity's own screen stays lit")
        toRemote()
        tapSettings()
        shot("12 settings")
        post("poweroff", [:])
        pause(330)
        shot("13 clock over settings")
        XCTAssertEqual(awakeState(), "may lock", "the clock over settings")
        tap(0.5, 0.3)
        pause(2)
        shot("14 settings after the clock")
    }

    // MARK: Steps

    enum Row { case overview, favorites, activity }

    func openHub() {
        // The saved Hub's card, in the middle column. A busy test machine may answer too late the
        // first time; the error then moves the card down.
        for y in [0.36, 0.46, 0.46] {
            tap(0.45, y)
            pause(5)
            let before = sent("DirectionLeft")
            app.typeKey(.leftArrow, modifierFlags: [])
            pause(2)
            if sent("DirectionLeft") > before { return }
            shot("the Hub did not open")
        }
        XCTFail("the simulated Hub did not open")
    }

    func toRemote() {
        // The first touch only brings the keys back.
        tap(0.5, 0.06)
        pause(1)
        shot("keys of now playing")
        tapPoint(x: 156, fromBottom: 64 + 20)
        pause(2)
    }

    func side(_ row: Row) {
        // The Hub's row, then rows 50 points apart, under a status bar.
        let y: CGFloat = switch row { case .overview: 108; case .favorites: 158; case .activity: 305 }
        tapPoint(x: 90, fromTop: y + 24)
        pause(2)
    }

    func tapSettings() {
        tapPoint(x: 90, fromBottom: 36 + 20)
        pause(2)
    }

    func tapIcon() {
        let icon = springboard.icons["Harmony-NG"].firstMatch
        XCTAssert(icon.waitForExistence(timeout: 10), "the app's icon")
        icon.tap()
    }

    func press(_ key: XCUIKeyboardKey, sends command: String, _ place: String,
               file: StaticString = #filePath, line: UInt = #line) {
        let before = sent(command)
        app.typeKey(key, modifierFlags: [])
        let deadline = Date().addingTimeInterval(5)
        while sent(command) == before && Date() < deadline { pause(0.3) }
        let count = sent(command) - before
        let seen = keysSeen().suffix(6).joined(separator: ", ")
        if count == 0 { shot("no \(command), \(place)") }
        XCTAssertGreaterThan(count, 0, "\(command) on \(place). Keys the app saw: \(seen). Hub log: \(get("log").suffix(300))",
                             file: file, line: line)
    }

    /// What the app noted of its hardware keys, oldest first.
    func keysSeen() -> [Substring] {
        (try? String(contentsOfFile: keys, encoding: .utf8))?.split(separator: "\n") ?? []
    }

    func tap(_ x: CGFloat, _ y: CGFloat) {
        app.coordinate(withNormalizedOffset: CGVector(dx: x, dy: y)).tap()
    }

    func tapPoint(x: CGFloat, fromTop: CGFloat? = nil, fromBottom: CGFloat? = nil) {
        let y = fromTop ?? app.frame.height - fromBottom!
        app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: x, dy: y)).tap()
    }

    func shot(_ name: String) {
        let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        picture.name = name
        picture.lifetime = .keepAlways
        add(picture)
    }

    func pause(_ seconds: TimeInterval) { Thread.sleep(forTimeInterval: seconds) }

    func awakeState() -> String? { try? String(contentsOfFile: awake, encoding: .utf8) }

    // MARK: The simulated Hub

    func sent(_ command: String) -> Int {
        get("log").components(separatedBy: "\"\(command)\"").count - 1
    }

    @discardableResult func get(_ path: String) -> String { ask(path, nil) }

    func post(_ path: String, _ body: [String: Any]) {
        _ = ask(path, try! JSONSerialization.data(withJSONObject: body))
    }

    private func ask(_ path: String, _ body: Data?) -> String {
        var request = URLRequest(url: URL(string: "http://127.0.0.1:18189/api/\(path)")!)
        if let body {
            request.httpMethod = "POST"
            request.httpBody = body
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        }
        var answer = ""
        let done = expectation(description: path)
        URLSession.shared.dataTask(with: request) { data, _, error in
            answer = data.flatMap { String(data: $0, encoding: .utf8) } ?? "\(String(describing: error))"
            done.fulfill()
        }.resume()
        wait(for: [done], timeout: 10)
        return answer
    }
}
