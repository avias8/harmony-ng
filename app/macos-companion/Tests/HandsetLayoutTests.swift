import Foundation
import Testing

@testable import HarmonyMac

private func fit(_ count: Int, _ width: CGFloat, _ height: CGFloat) -> HandsetLayout {
  HandsetLayout(.fit, count: count, in: CGSize(width: width, height: height))
}

@Test func handsetsGrowWithTheWindow() {
  let small = fit(1, 640, 400)
  let medium = fit(1, 1200, 800)
  let large = fit(1, 2200, 1150)
  #expect(small.photo == HandsetLayout.heights.lowerBound)
  #expect(medium.photo > 550 && medium.photo < large.photo)
  #expect(large.photo == HandsetLayout.heights.upperBound)
}

@Test func fitShowsEveryHandset() {
  for count in 1...5 {
    for width in stride(from: CGFloat(900), through: 2300, by: 100) {
      for height in stride(from: CGFloat(500), through: 1200, by: 50) {
        let layout = fit(count, width, height)
        let columns = CGFloat(layout.columns)
        let rows = CGFloat((count + layout.columns - 1) / layout.columns)
        #expect(HandsetLayout.heights.contains(layout.photo))
        #expect(layout.columns <= count)
        #expect(columns * (layout.card + 18) - 18 <= width)
        if layout.photo > HandsetLayout.heights.lowerBound {
          #expect(rows * (layout.photo + HandsetLayout.chrome(layout.photo) + 18) - 18 <= height)
        }
      }
    }
  }
}

@Test func chosenSizeIgnoresTheWindow() {
  for size in [CGSize(width: 600, height: 400), CGSize(width: 2300, height: 1200)] {
    #expect(HandsetLayout(.small, count: 2, in: size).photo == 318)
    #expect(HandsetLayout(.medium, count: 2, in: size).photo == 480)
    #expect(HandsetLayout(.large, count: 2, in: size).photo == 680)
  }
  #expect(HandsetLayout(.large, count: 2, in: CGSize(width: 600, height: 400)).columns == 1)
}

// GeometryReader briefly proposes nothing while a window opens.
@Test func emptySpaceIsSafe() {
  #expect(fit(0, -56, -200) == fit(1, 0, 0))
}
