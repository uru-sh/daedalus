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

    /// The picture beside the words takes any height it is offered: the words keep theirs, whole.
    @Test(arguments: [CGSize(width: 402, height: 874), CGSize(width: 375, height: 667), CGSize(width: 874, height: 402),
                      CGSize(width: 820, height: 1180), CGSize(width: 1180, height: 820)],
          [DynamicTypeSize.large, .accessibility5])
    func theFirstPageCutsNoWords(screen: CGSize, text: DynamicTypeSize) async throws {
        let shown = Heights(), whole = Heights()
        let page = UIHostingController(rootView: FirstPage { Words(heights: shown) }.environment(\.dynamicTypeSize, text))
        // The same words at the same width with all the height they want.
        let alone = UIHostingController(rootView: ScrollView { Words(heights: whole).frame(maxWidth: 480).padding(.horizontal, 24) }
            .environment(\.dynamicTypeSize, text))
        for controller in [page, alone] as [UIViewController] {
            let window = UIWindow(frame: CGRect(origin: .zero, size: screen))
            window.rootViewController = controller
            window.isHidden = false
            window.layoutIfNeeded()
            for _ in 0..<100 where (controller === page ? shown : whole).of.count < Words.texts.count {
                try await Task.sleep(for: .milliseconds(20))
            }
            window.isHidden = true
        }
        try #require(whole.of.count == Words.texts.count)
        #expect(shown.of == whole.of)
    }
}

/// The height each text of the first page was given.
private final class Heights { var of: [Int: CGFloat] = [:] }

/// The first page's words, as `PairPages` has them.
private struct Words: View {
    static let texts = [
        "Pair with your home",
        "In Uru on another phone or computer, open Computers, then Add. Then scan the code it shows.",
        "This first time, be on your home’s Wi-Fi or its VPN. After that, any network will do.",
    ]
    let heights: Heights

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            measured(0, Text(Self.texts[0]).firstTitle())
            measured(1, Text(Self.texts[1]).lead()).padding(.top, 16)
            measured(2, Text(Self.texts[2]).lead()).padding(.top, 12)
            Button("Scan the code") {}.buttonStyle(GoldButton()).padding(.top, 24)
            Button("Paste a pairing link") {}.buttonStyle(WordsButton()).padding(.top, 10)
        }
    }

    private func measured(_ index: Int, _ text: some View) -> some View {
        text.onGeometryChange(for: CGFloat.self) { $0.size.height.rounded() } action: { heights.of[index] = $0 }
    }
}

private final class Marker {}
