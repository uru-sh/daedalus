import SwiftUI
import UIKit

/// What little this app draws itself (pairing, and the words for a page that will not start) has the pages'
/// own look: their paper and their ink.
enum DS {
    static let brand = Look.ink.color
    static let canvas = Color(uiColor: .canvas)
}

extension UIColor {
    /// The pages' background (`--paper` in look/tokens.css), and the launch screen's (`LaunchBackground` in
    /// the app's assets): the three are one colour, so nothing flashes between them.
    nonisolated static var canvas: UIColor {
        Look.paper.uiColor
    }

    /// A colour that follows the light/dark appearance, from two `0xRRGGBB` values.
    ///
    /// The provider must stay `@Sendable` (nonisolated). SwiftUI resolves colors on its async render thread
    /// while something animates; a provider inferred as main-actor code (this package's default isolation)
    /// traps there with `_dispatch_assert_queue_fail`. `ThemeThreadingTests` guards it.
    nonisolated convenience init(light: UInt32, dark: UInt32) {
        self.init { @Sendable traits in
            let hex = traits.userInterfaceStyle == .dark ? dark : light
            return UIColor(red: CGFloat((hex >> 16) & 0xFF) / 255,
                           green: CGFloat((hex >> 8) & 0xFF) / 255,
                           blue: CGFloat(hex & 0xFF) / 255,
                           alpha: 1)
        }
    }
}

extension Color {
    nonisolated init(light: UInt32, dark: UInt32) { self.init(uiColor: UIColor(light: light, dark: dark)) }
}
