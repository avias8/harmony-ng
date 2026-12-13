// swift-tools-version: 5.10
import PackageDescription

let package = Package(
  name: "HarmonyMac", platforms: [.macOS(.v14)],
  dependencies: [.package(path: "../apple-shared")],
  targets: [
    .executableTarget(
      name: "HarmonyMac", dependencies: [.product(name: "AppleHubKit", package: "apple-shared")],
      path: "Sources"),
    .testTarget(
      name: "HarmonyMacTests", dependencies: ["HarmonyMac"], path: "Tests", exclude: ["fixture.py"]),
  ])
