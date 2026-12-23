import XCTest

/// Drives the app on an iPhone 17 Pro (402 x 874 points) with real touches. GPUI draws its own
/// controls, which UIKit does not know, so taps go to places on the screen and the simulated Hub
/// says what reached it.
final class PhoneTests: XCTestCase {
    let app = XCUIApplication(bundleIdentifier: "com.harmony.hubcontrol.gpui")

    override func setUp() {
        continueAfterFailure = true
        ask("test/reset")
        app.launch()
        pause(4)
    }

    // MARK: Tests

    func testScreens() {
        shot("01 hubs")
        openHub()
        shot("02 overview")
        tap(173, 147); shot("03 devices")
        tap(277, 147); pause(1); shot("04 remotes")
        tap(40, 88); pause(1)
        tap(370, 88); pause(1); shot("05 hub page")
        tap(40, 88); pause(1)
        tap(70, 147)
        toRemote()
        shot("06 remote")
        // The simulated Hub tells of it between its button presses.
        play("Big Buck Bunny"); pause(8); shot("06 remote, playing")
        tap(345, 433); shot("07 more keys")
        drag(from: (201, 140), to: (201, 700)); shot("08 more keys pulled down")
        tap(200, 146); shot("09 switch activity")
        drag(from: (201, 390), to: (201, 800))
        tap(200, 822); shot("10 favorites")
        tap(335, 822); shot("11 device list")
    }

    func testKeysReachTheHub() {
        openHub()
        toRemote()
        // The simulated Hub maps this activity's Up arrow to its own command.
        for (x, y, command) in [(202, 513, "Up"), (202, 663, "DirectionDown"),
                                (126, 588, "DirectionLeft"), (276, 588, "DirectionRight"),
                                (202, 588, "Select"), (48, 545, "VolumeUp"), (48, 631, "Mute"),
                                (354, 545, "ChannelUp"), (201, 433, "Play"), (142, 746, "Back")] {
            tap(CGFloat(x), CGFloat(y))
            XCTAssertGreaterThan(count(command), 0, "\(command). Hub log: \(log().suffix(3))")
        }
    }

    func testHoldingRepeatsAndStops() {
        openHub()
        toRemote()
        place(48, 545).press(forDuration: 2)
        pause(1)
        let steps = log().filter { $0.command == "VolumeUp" }.map(\.step)
        XCTAssertEqual(steps.first, "press")
        XCTAssertGreaterThan(steps.filter { $0 == "hold" }.count, 2)
        XCTAssertEqual(steps.last, "release")
    }

    func testTouchpad() {
        openHub()
        toRemote()
        tap(359, 88); shot("12 touchpad")
        tap(200, 400)
        XCTAssertGreaterThan(count("Select"), 0, "a tap is OK")
        drag(from: (200, 300), to: (200, 480))
        XCTAssertGreaterThan(count("DirectionDown"), 0, "a swipe moves")
    }

    func testEdgeSwipeGoesBack() {
        openHub()
        tap(370, 88); pause(1)
        drag(from: (1, 450), to: (300, 450))
        pause(1)
        shot("13 after the edge swipe")
        // Back on the overview, with the running activity's card in the middle.
        toRemote()
        tap(202, 588)
        XCTAssertGreaterThan(count("Select"), 0, "the remote opens from the overview")
    }

    // MARK: Steps

    func openHub() { tap(200, 290); pause(3) }

    /// The button on the running activity's card, in the middle of the carousel.
    func toRemote() { tap(201, 662); pause(2) }

    func place(_ x: CGFloat, _ y: CGFloat) -> XCUICoordinate {
        app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: x, dy: y))
    }

    func tap(_ x: CGFloat, _ y: CGFloat) { place(x, y).tap(); pause(1) }

    func drag(from: (CGFloat, CGFloat), to: (CGFloat, CGFloat)) {
        place(from.0, from.1).press(forDuration: 0.05, thenDragTo: place(to.0, to.1))
        pause(1)
    }

    func shot(_ name: String) {
        let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        picture.name = name
        picture.lifetime = .keepAlways
        add(picture)
    }

    func pause(_ seconds: TimeInterval) { Thread.sleep(forTimeInterval: seconds) }

    // MARK: The simulated Hub

    struct Sent { let command: String, step: String }

    func log() -> [Sent] {
        let rows = (try? JSONSerialization.jsonObject(with: ask("log"))) as? [[Any]] ?? []
        return rows.compactMap { row in
            guard row.count == 2, let sent = row[1] as? [String: Any],
                  let command = sent["command"] as? String else { return nil }
            return Sent(command: command, step: sent["cmdAction"] as? String ?? "tap")
        }
    }

    func count(_ command: String) -> Int { log().filter { $0.command == command }.count }

    func play(_ title: String) {
        ask("now-playing", ["state": "playing", "title": title, "app": "VLC",
                            "elapsed_s": 214, "duration_s": 596])
    }

    @discardableResult func ask(_ path: String, _ body: [String: Any]? = nil) -> Data {
        var request = URLRequest(url: URL(string: "http://127.0.0.1:18189/api/\(path)")!)
        if let body {
            request.httpMethod = "POST"
            request.httpBody = try? JSONSerialization.data(withJSONObject: body)
        }
        var answer = Data()
        let done = expectation(description: path)
        URLSession.shared.dataTask(with: request) { data, _, _ in
            answer = data ?? Data()
            done.fulfill()
        }.resume()
        wait(for: [done], timeout: 10)
        return answer
    }
}
