# Daedalus on iPhone, iPad and watch

What the control plane's interface needs around it on a phone. How it works, and how to
build and test it: `README.md`. The contract with the server is `docs/api.md`.

## Traps

- **A closure or method that UIKit or SwiftUI may call off the main thread is `@Sendable` or
  `nonisolated` and takes plain values.** Isolation here is MainActor by default, so anything
  else is compiled as main-actor code, and Swift 6 stops the app when it runs elsewhere
  (`_dispatch_assert_queue_fail`). Nothing warns when it compiles. Known cases:
  `UIColor { traits in … }`, `Canvas` renderers, `Shape.path(in:)`. `ThemeThreadingTests`
  holds the ones here. For the same reason a type that crosses actors is
  `nonisolated struct …: Codable, Sendable`, and WatchConnectivity delegates are `nonisolated`.
- **A WebKit delegate method with a wrong signature compiles and is never called.** List each
  one of `PageShell` in `PageShellTests.webKitFindsEveryMethod`.
- **One colour, in three places**: `LaunchBackground` in the assets, `UIColor.canvas`,
  `--background` in `ui/src/theme.css`. Change them together.
- **Do not edit `project.pbxproj` to add a file.** `Daedalus/` is a synchronized folder, and
  the package finds its own.
- The package's tests build every target for iOS, so `WatchFeature` is wrapped in
  `#if os(watchOS)`.
- A watch app must carry its iPhone app's version: both read `Config/Shared.xcconfig`. What
  names the apps is only in `Config/App.xcconfig` and `Config/Watch.xcconfig`.
- After a change in Rust, `./dev check phone ios-phone`.

## Decided

- **No native screens but pairing.** All a person sees is `ui/` in one web view, so a screen is
  changed there. What only the app can do is a named message with a place on the page
  `/this-computer`.
- **The page is treated as hostile.** `Core/PageDoor.swift` reads each message whole, takes only
  the names in `Core/PageAction.swift` (made by `agent/controller-core/tests/generated.rs`,
  never edited) and builds the request; `Box.carry` adds the token. The page chooses no
  address, header or key, and never gets the token. A new kind of message is a case there,
  with its refusals in `CorePageDoorTests`; the page's half is `ui/src/lib/client/phone.ts`.
- **What an answer may be kept for is said in Rust** (`.keep()`), never here. `Keeper` keeps
  what `PageAction.kept` names, and `CoreKeptTests` holds when it goes. The page keeps nothing
  itself: its data store is not persistent.
- **A light node**: `core/` runs the tunnel, the link and the loopback proxy in the app's own
  process, over `agent/core`. Only `NodeCore.swift` calls it, through
  `core/include/daedalus_ios.h`.
- The server's side is pairing, `agent/src/service/web/access/enrollment.rs`. A change to
  either side changes `docs/api.md` in the same commit. Of `/api/v1` the app uses the overview
  alone, for the watch.
- **In the background it only reports** (`Box.reportInBackground`: one sample, then the core
  stops), when iOS grants a refresh or the watch hands over a reading. The page's calls are
  refused then. The Keychain items are after-first-unlock, so it works with the screen locked.
- **The watch app is not a node**: no key, no tunnel. It talks only to the iPhone app, through
  the two Codable values of `DaedalusShared`, and never depends on `DaedalusFeature` or the
  Rust core, which is built for iOS only.
- The app targets stay thin; the code is in `Packages/DaedalusKit`. What can be pure goes to
  `Sources/DaedalusFeature/Core/` (Foundation alone) with a test: only that compiles off a Mac.
- `@Observable`, not ObservableObject. Swift Testing (`@Test`, `#expect`), not XCTest.
