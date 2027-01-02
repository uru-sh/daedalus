#if os(watchOS)
import DaedalusShared
import SwiftUI
import WatchKit

/// The glance in the new look: a sentence, and the lighthouse with its lamp lit, or out when something
/// needs a look. The words say all that the picture does, and wrap at any text size.
struct GlancePage: View {
    /// Whether this build wears it: its pictures are only in an app built with `LOOK = NEW`
    /// (look/native.xcconfig).
    static let isBuilt = UIImage(named: "Lit") != nil

    @State private var session = WatchSession.shared
    private static let name = Bundle.main.object(forInfoDictionaryKey: "CFBundleDisplayName") as? String ?? ""

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if let glance = session.glance {
                    Text(sentence(glance.troubles.count))
                        .font(.title3.weight(.medium))
                        .accessibilityAddTraits(.isHeader)
                    ForEach(glance.troubles, id: \.self) { trouble in
                        Text(trouble).font(.body).padding(.top, 6)
                    }
                    picture(glance.troubles.isEmpty ? "Lit" : "Out")
                    Text("\(glance.box), as the iPhone saw it \(glance.at, format: .relative(presentation: .named)).")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                } else {
                    Text("Open \(Self.name) on the iPhone once, and your home shows here.")
                        .font(.body)
                    picture("Lit")
                }
                watch
            }
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 6)
        }
        .task {
            session.report()
            WatchApp.scheduleRefresh()
        }
    }

    private func sentence(_ troubles: Int) -> String {
        switch troubles {
        case 0: "Everything is fine"
        case 1: "One thing needs a look"
        default: "\(troubles) things need a look"
        }
    }

    /// A dot is two points and never another size: a small watch sees less of the river.
    private func picture(_ name: String) -> some View {
        Color.clear
            .frame(height: 160)
            .overlay {
                Image(name)
                    .resizable()
                    .interpolation(.none)
                    .frame(width: 216, height: 160)
            }
            .clipped()
            .padding(.vertical, 8)
            .accessibilityHidden(true)
    }

    @ViewBuilder private var watch: some View {
        let facts = WatchReading.now()
        Text("This watch")
            .font(.headline)
            .padding(.top, 16)
            .accessibilityAddTraits(.isHeader)
        if let percent = facts.batteryPercent { fact("Battery", "\(Int(percent.rounded()))%") }
        fact("watchOS", facts.osVersion)
        fact("Reported", session.lastReport.map { $0.formatted(.relative(presentation: .named)) } ?? "Not yet")
    }

    /// Side by side, or one under the other when the text is large.
    private func fact(_ what: String, _ value: String) -> some View {
        ViewThatFits(in: .horizontal) {
            HStack {
                Text(what)
                Spacer(minLength: 8)
                Text(value).foregroundStyle(.secondary).monospacedDigit()
            }
            .lineLimit(1)
            VStack(alignment: .leading, spacing: 0) {
                Text(what)
                Text(value).foregroundStyle(.secondary).monospacedDigit()
            }
        }
        .font(.body)
        .padding(.top, 6)
        .accessibilityElement(children: .combine)
    }
}
#endif
