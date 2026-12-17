import DeviceLibrary
import Foundation
import Testing

@testable import HarmonyMac

@Test func standardWindowIsUnscaled() {
  for size in DisplaySize.allCases where size != .large && size != .medium {
    #expect(size.scale(in: DisplaySize.standard).factor == 1)
    #expect(size.scale(in: CGSize(width: 920, height: 570)).factor == 1)
  }
  #expect(InterfaceScale().text == 1)
}

@Test func fitFollowsTheTighterSide() {
  let iMac = DisplaySize.fit.scale(in: CGSize(width: 2560, height: 1328))
  #expect(iMac.factor > 1.8 && iMac.factor <= 2)
  #expect(iMac.text > 1.3 && iMac.text < iMac.factor)
  #expect(DisplaySize.fit.scale(in: CGSize(width: 2560, height: 680)).factor == 1)
  #expect(DisplaySize.fit.scale(in: CGSize(width: 6000, height: 4000)).factor == 2)
}

@Test func chosenSizeNeedsRoomForTheRemote() {
  let wide = CGSize(width: 2000, height: 700)
  #expect(DisplaySize.small.scale(in: wide).factor == 1)
  #expect(DisplaySize.medium.scale(in: wide).factor == 1.35)
  #expect(DisplaySize.large.scale(in: wide).factor == 1.7)
  #expect(DisplaySize.large.scale(in: CGSize(width: 920, height: 570)).factor < 1.2)
}

@Test func sheetsStayInsideTheWindow() {
  let big = InterfaceScale(1.9, window: CGSize(width: 2560, height: 1328)).sheet(840, 665)
  #expect(big.width == 840 * 1.9 && big.height <= 1268)
  let tight = InterfaceScale(1.7, window: CGSize(width: 1360, height: 700)).sheet(560, 590)
  #expect(tight.width == 560 * 1.7 && tight.height == 640)
  let small = InterfaceScale(1, window: CGSize(width: 920, height: 570)).sheet(840, 665)
  #expect(small == CGSize(width: 840, height: 665))
}
