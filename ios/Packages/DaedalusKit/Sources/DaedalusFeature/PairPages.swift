import AVFoundation
import SwiftUI
import UIKit
import VisionKit

/// Pairing in the new look: `PairView`'s steps, one page each.
struct PairPages: View {
    @State private var box = Box.shared
    @State private var scanning = false
    @State private var nothingCopied = false

    var body: some View {
        if let digits = box.pairDigits {
            approval(digits)
        } else if let home = box.metHome {
            met(home)
        } else {
            start
        }
    }

    private var start: some View {
        FirstPage {
            Text("Pair with your home").firstTitle().accessibilityAddTraits(.isHeader)
            Text("In \(Look.appName) on another phone or computer, open Computers, then Add. Then scan the code it shows.")
                .lead()
                .padding(.top, 16)
            Text("This first time, be on your home’s Wi-Fi or its VPN. After that, any network will do.")
                .lead()
                .foregroundStyle(Look.muted.color)
                .padding(.top, 12)
            if let error = box.pairError ?? (nothingCopied ? "There is no pairing link to paste. Copy it at your home first." : nil) {
                Text(error)
                    .lead()
                    .foregroundStyle(Look.bad.color)
                    .padding(.top, 20)
            }
            Button(box.isPairing ? "Pairing…" : "Scan the code") {
                forget()
                scanning = true
            }
            .buttonStyle(GoldButton())
            .disabled(box.isPairing)
            .padding(.top, 24)
            Button("Paste a pairing link") {
                forget()
                guard let text = UIPasteboard.general.string, let link = PairLink(string: text) else {
                    nothingCopied = true
                    return
                }
                box.pair(link)
            }
            .buttonStyle(WordsButton())
            .disabled(box.isPairing)
            .padding(.top, 10)
        }
        .fullScreenCover(isPresented: $scanning) {
            ScannerPage { link in
                scanning = false
                box.pair(link)
            } onCancel: {
                scanning = false
            }
        }
    }

    private func forget() {
        box.clearPairError()
        nothingCopied = false
    }

    /// The home the code led to, before this device joins it.
    private func met(_ home: String) -> some View {
        FirstPage {
            Text("Is “\(home)” your home?").firstTitle().accessibilityAddTraits(.isHeader)
            Text("It shows this device’s name, and asks the same there. In this version every computer belongs to you.")
                .lead()
                .padding(.top, 16)
            Button("It is mine") { box.answerMet(mine: true) }
                .buttonStyle(GoldButton())
                .padding(.top, 24)
            Button("I do not know it", role: .cancel) { box.answerMet(mine: false) }
                .buttonStyle(WordsButton())
                .padding(.top, 10)
        }
    }

    /// The digits, while the owner compares them at home and approves.
    private func approval(_ digits: String) -> some View {
        FirstPage {
            Text(digits)
                .modifier(Typed(60, 64, weight: 300, tracking: 0.02, like: .largeTitle))
                .monospacedDigit()
                .lineLimit(1)
                .minimumScaleFactor(0.5)
                .accessibilityLabel(digits.map(String.init).joined(separator: " "))
            Text("Your home shows the same digits. Check that they match, then approve there with your password.")
                .lead()
                .padding(.top, 16)
            Text("Waiting for approval")
                .lead()
                .foregroundStyle(Look.muted.color)
                .padding(.top, 12)
            Button("Cancel", role: .cancel) { box.cancelPairing() }
                .buttonStyle(PlainButton())
                .padding(.top, 24)
        }
    }
}

/// The camera, and under it on paper what it looks for and the way back.
private struct ScannerPage: View {
    let onFound: (PairLink) -> Void
    let onCancel: () -> Void
    @State private var message = "Point the camera at the code at your home."
    /// Asked for on appear: the scanner reports itself unavailable until it is granted.
    @State private var cameraAllowed: Bool?
    @Environment(\.openURL) private var openURL
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        if cameraAllowed == false {
            PlainPage(title: "The camera is off",
                      text: "Allow it in Settings, or paste a pairing link.") {
                HStack(spacing: 10) {
                    Button("Open Settings") {
                        if let settings = URL(string: UIApplication.openSettingsURLString) { openURL(settings) }
                    }
                    .buttonStyle(GoldButton())
                    Button("Cancel", action: onCancel).buttonStyle(PlainButton())
                }
            }
        } else if cameraAllowed == true, !(DataScannerViewController.isSupported && DataScannerViewController.isAvailable) {
            PlainPage(title: "There is no scanner here", text: "Paste a pairing link instead.") {
                Button("Back", action: onCancel).buttonStyle(PlainButton())
            }
        } else {
            VStack(spacing: 0) {
                camera.frame(maxWidth: .infinity, maxHeight: .infinity).clipped()
                row {
                    Text(message)
                        .lead()
                        .foregroundStyle(Look.ink.color)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Button("Cancel", action: onCancel).buttonStyle(PlainButton())
                }
                .padding(20)
                // Its own height, and the camera takes the rest: without this large text was cut.
                .fixedSize(horizontal: false, vertical: true)
                .background(Look.paper.color, ignoresSafeAreaEdges: .bottom)
            }
            .background(.black)
            .ignoresSafeArea(edges: .top)
            .task { cameraAllowed = await AVCaptureDevice.requestAccess(for: .video) }
        }
    }

    /// Side by side, or with large text one under the other, which leaves the camera more room.
    private var row: AnyLayout {
        textSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 16))
            : AnyLayout(HStackLayout(alignment: .center, spacing: 16))
    }

    @ViewBuilder private var camera: some View {
        if cameraAllowed == true {
            QRScanner { payload in
                if let link = PairLink(string: payload) {
                    onFound(link)
                } else {
                    message = "That is not a pairing code of \(Look.appName). Add this device at your home."
                }
            }
        } else {
            Color.black
        }
    }
}
