@testable import DaedalusFeature
import SwiftUI
import Testing
import UIKit

/// The new look, which is off until the build says so (look/native.xcconfig).
struct LookTests {
    @Test func aBuildWithoutTheFontWearsTheOldLook() {
        #expect(Look.font(in: Bundle(for: Marker.self)) == nil)
        #expect(!Look.isNew)
    }

    /// Like every colour of this app, off the main thread (`ThemeThreadingTests`).
    @Test func itsColoursFollowDayAndNightOffTheMainThread() async {
        let reds: [Int] = await Task.detached {
            [UIUserInterfaceStyle.light, .dark].map { style in
                var red: CGFloat = 0, green: CGFloat = 0, blue: CGFloat = 0, alpha: CGFloat = 0
                Look.paper.uiColor.resolvedColor(with: UITraitCollection(userInterfaceStyle: style))
                    .getRed(&red, green: &green, blue: &blue, alpha: &alpha)
                return Int((red * 255).rounded())
            }
        }.value
        #expect(reds == [0xFB, 0x19])
    }

    /// Each page can be laid out with the smallest and the largest text without the font.
    @Test func thePagesLayOutAtEveryTextSize() {
        for size in [DynamicTypeSize.xSmall, .accessibility5] {
            let page = FirstPage { Text("Pair with your home").firstTitle() }.environment(\.dynamicTypeSize, size)
            let shown = UIHostingController(rootView: page).sizeThatFits(in: CGSize(width: 320, height: 568))
            #expect(shown.width <= 320)
        }
    }
}

private final class Marker {}
