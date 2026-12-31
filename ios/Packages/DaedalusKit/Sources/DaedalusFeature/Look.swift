import CoreText
import SwiftUI
import UIKit

/// The new look's colours, type and controls, for the few screens this app draws itself. The colours are
/// those of `look/tokens.css`; `look/look.test.ts` compares them.
nonisolated enum Look {
    /// Whether this build wears it: its font is only in an app built with `LOOK = NEW` (look/native.xcconfig).
    static let isNew = font(in: .main) != nil

    static func font(in bundle: Bundle) -> URL? { bundle.url(forResource: "Geist", withExtension: "ttf") }

    /// Once, before anything is drawn.
    static func registerFont() {
        guard let url = font(in: .main) else { return }
        CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
    }

    /// The app's name, from the one place that has it (Config/App.xcconfig).
    static var appName: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleDisplayName") as? String ?? ""
    }

    static let paper = Pair(0xFBFAF6, 0x191A1F)
    static let ink = Pair(0x1B1916, 0xF1EEE6)
    static let muted = Pair(0x6B675E, 0xA19D94)
    static let edge = Pair(0xCFCABD, 0x4A4B54)
    static let bad = Pair(0xC8380C, 0xFF7D55)
    static let gold = Pair(0xF7A900, 0xF7A900)
    static let goldDown = Pair(0xE39B00, 0xE39B00)
    static let onGold = Pair(0x1B1916, 0x1B1916)

    /// A colour by day and by night.
    nonisolated struct Pair: Sendable, Hashable {
        let day: UInt32
        let night: UInt32
        init(_ day: UInt32, _ night: UInt32) {
            self.day = day
            self.night = night
        }
        var color: Color { Color(light: day, dark: night) }
        var uiColor: UIColor { UIColor(light: day, dark: night) }
    }
}

/// One size of type: Geist at a weight, on lines of a height, that grows with the person's text size.
struct Typed: ViewModifier {
    let size: CGFloat
    let line: CGFloat
    let weight: CGFloat
    let tracking: CGFloat
    @ScaledMetric private var scale: CGFloat

    init(_ size: CGFloat, _ line: CGFloat, weight: CGFloat = 400, tracking: CGFloat = 0, like style: Font.TextStyle = .body) {
        self.size = size
        self.line = line
        self.weight = weight
        self.tracking = tracking
        _scale = ScaledMetric(wrappedValue: 1, relativeTo: style)
    }

    func body(content: Content) -> some View {
        content
            .font(Font(Typed.font(size * scale, weight: weight)))
            .tracking(size * scale * tracking)
            .lineHeight(.exact(points: line * scale))
    }

    /// Geist is one file with every weight in it: the weight is asked for by its axis, `wght`.
    static func font(_ size: CGFloat, weight: CGFloat) -> CTFont {
        let axis = 0x77676874
        let wanted = [
            kCTFontNameAttribute: "Geist-Regular",
            kCTFontVariationAttribute: [axis: weight],
        ] as [CFString: Any]
        return CTFontCreateWithFontDescriptor(CTFontDescriptorCreateWithAttributes(wanted as CFDictionary), size, nil)
    }
}

extension View {
    /// The first page's title, and a page's.
    func firstTitle() -> some View { modifier(Typed(44, 48, weight: 300, tracking: -0.04, like: .largeTitle)) }
    func pageTitle() -> some View { modifier(Typed(36, 40, weight: 300, tracking: -0.04, like: .largeTitle)) }
    func lead() -> some View { modifier(Typed(16, 24)) }
    func strong() -> some View { modifier(Typed(17, 22, weight: 500, like: .headline)) }
}

/// The one thing to do: gold, and at most once on a screen. While it works its word says so, and it
/// cannot be pressed.
struct GoldButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .modifier(Typed(16, 20, weight: 500))
            .foregroundStyle(Look.onGold.color)
            .padding(.horizontal, 20)
            .padding(.vertical, 12)
            .background((configuration.isPressed ? Look.goldDown : Look.gold).color, in: .rect(cornerRadius: 8))
            .contentShape(.rect)
    }
}

/// Beside or instead of gold: an edge and no fill.
struct PlainButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .modifier(Typed(16, 20, weight: 500))
            .foregroundStyle(Look.ink.color)
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .overlay { RoundedRectangle(cornerRadius: 8).strokeBorder(Look.edge.color, lineWidth: 1) }
            .opacity(configuration.isPressed ? 0.6 : 1)
            .contentShape(.rect)
    }
}

/// The second way, in words with a line under them. It takes a finger's room.
struct WordsButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .lead()
            .foregroundStyle(Look.muted.color)
            .overlay(alignment: .bottom) { Rectangle().fill(Look.edge.color).frame(height: 1) }
            .opacity(configuration.isPressed ? 0.6 : 1)
            .padding(.vertical, 10)
            .contentShape(.rect)
    }
}

/// A page before there is a home: the name, what to do, and the place at the river below it. With large
/// text, or a phone on its side, the words take the page and it scrolls.
struct FirstPage<Words: View>: View {
    @ViewBuilder let words: Words

    var body: some View {
        ViewThatFits(in: .vertical) {
            VStack(spacing: 0) {
                // The words keep their own height and the picture takes the rest: without this it cut them.
                page.fixedSize(horizontal: false, vertical: true)
                PlacePicture()
            }
            ScrollView { page.padding(.bottom, 32) }
                .scrollBounceBehavior(.basedOnSize)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .ignoresSafeArea(edges: .bottom)
    }

    private var page: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(Look.appName)
                .strong()
                .padding(.bottom, 36)
            words
        }
        .foregroundStyle(Look.ink.color)
        .multilineTextAlignment(.leading)
        .frame(maxWidth: 480, alignment: .leading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 24)
        .padding(.top, 20)
        .padding(.bottom, 12)
    }
}

/// The lighthouse and the house, day or night as the phone is: a dot is two points and never another
/// size, so what does not fit is cut. Made by look/scene/native.sh.
private struct PlacePicture: View {
    var body: some View {
        GeometryReader { room in
            let wide = room.size.width > 480
            let size = wide ? CGSize(width: 1400, height: 700) : CGSize(width: 480, height: 452)
            Image(wide ? "PlaceWide" : "PlaceTall")
                .resizable()
                .interpolation(.none)
                .frame(width: size.width, height: size.height)
                .offset(x: (room.size.width - size.width).rounded(), y: max(0, room.size.height - size.height).rounded())
        }
        .frame(minHeight: 230, idealHeight: 230, maxHeight: .infinity)
        .clipped()
        .accessibilityHidden(true)
    }
}

/// Something is in the way: what, what it means, and the one thing to do. No picture.
struct PlainPage<Actions: View>: View {
    let title: String
    let text: String
    @ViewBuilder let actions: Actions

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Text(title).pageTitle().foregroundStyle(Look.ink.color)
                    .accessibilityAddTraits(.isHeader)
                Text(text).lead().foregroundStyle(Look.muted.color)
                    .padding(.top, 20)
                actions.padding(.top, 28)
            }
            .multilineTextAlignment(.leading)
            .frame(maxWidth: 560, alignment: .leading)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 20)
            .padding(.vertical, 40)
        }
        .scrollBounceBehavior(.basedOnSize)
        .background(Look.paper.color, ignoresSafeAreaEdges: .all)
    }
}

/// What is being waited for, in words, and only when the wait is long enough to be seen.
struct WaitingWords: View {
    let words: String
    @State private var long = false

    var body: some View {
        Text(words)
            .lead()
            .foregroundStyle(Look.muted.color)
            .opacity(long ? 1 : 0)
            .padding(.horizontal, 20)
            .padding(.vertical, 40)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background(Look.paper.color, ignoresSafeAreaEdges: .all)
            .task {
                try? await Task.sleep(for: .milliseconds(400))
                long = true
            }
    }
}
