import XCTest
@testable import AppleHubKit

final class AppearanceTests: XCTestCase {
    func testCommandTitles() {
        let expected = ["InputHDMI1": "Input HDMI 1", "VolumeUp": "Volume Up", "TVInput": "TV Input",
                        "PlayPause": "Play Pause", "F1": "F1", "3D": "3D", "iPlayer": "iPlayer",
                        "POWER": "POWER", "Button12": "Button 12", "power_on": "power on", "Up": "Up"]
        for (raw, title) in expected { XCTAssertEqual(DeviceCommand.spaced(raw), title) }
        XCTAssertEqual(DeviceCommand(["name": "Button1", "label": "Reading lights"])?.title, "Reading lights")
    }

    func testActivityLooks() {
        let expected: [String: ActivityLook] = [
            "Watch TV": .tv, "Apple TV": .appleTV, "Apple Music": .music, "Listen to music": .music,
            "Play games": .game, "Movie night": .movie, "Watch Roku": .streaming, "Bluetooth": .tv]
        for (name, look) in expected { XCTAssertEqual(ActivityLook(icon: "", name: name), look, name) }
    }
}
