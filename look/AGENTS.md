# look: what Uru looks like

One place for the website, the app and the phone: colours, type and the dots. Plain files without
dependencies and without a build: `website/` and `ui/` import them as they are.

- `tokens.css`: colours by day and night, the fonts (Geist, served by us, `fonts/OFL.txt`), the corner.
- `dots.ts`: pictures in dots as text, the name, the bar. `icons/`: menu (20 x 20), computers,
  `part-*`, what stands in or beside one, and `made-base`, what an app is built on (32 x 32). A row that asks for a lucide icon gets ours: `ui/src/look/dotted.ts`.
- `scene/scene.ts`: the place at the river's mouth, with a window for each computer. How to use it is at its top.
  `scene/hour.ts`: which hour it is, from a time zone (`zones.json`: each zone's main city, from the public
  `zone.tab`), and the words for a screen reader.
- `scene/places/`: the painted places, made by `scene/paint/paint.sh`. `home` for Home, `homes` for Home in
  windows from 701 to 1240 wide, `wide` for a first page, `phone` for Home on a phone, `tall` for a first
  page on a phone.
- `icon/`: the app's icon, drawn again for each size, and the lighthouse beside the clock. **`node look/icon/make.ts`
  writes every icon there is** (iPhone, Watch, Mac, Windows, Linux, browser) and the phone's colours from `tokens.css`;
  `--check` says which file is not what the drawing gives, and `look-test` runs it. The files are never edited.
- `scene/native.sh`: the pictures inside the phone and the Watch, taken from the scene. Run it after a change of
  the scene: no test compares them.
- `node --test look/look.test.ts` (`./dev check look-test`).

**An app's picture** is `icon.dots.txt` in that app's folder under `nix/modules/` (`<app>.dots.txt` where
a folder still holds several, `tv` and `monitoring`): 32 lines of 32, `#` ink
and `.` paper, drawn at 2 CSS px a dot. It is found by itself; no list here names an app.

A program that only serves another stands in that one's folder (`immich/valkey.dots.txt`). A file is named after what
runs, not after the folder (`app-db/postgres.dots.txt`): that is the name the pages ask for. One without a folder here
(Avahi, Wealthfolio) and this home's own, `daedalus`, stand with the accounts. The website's front
page names its sixteen itself (`website/src/data/drawn.ts`).

**Every picture has a small one beside it**, 20 lines of 20: `icon.small.dots.txt`, or `<name>.small.dots.txt`.
The pages use it from 20 to 31 px. The large one is never scaled down, and the small one is not the large one made
smaller: it is the idea drawn again, one clear shape in outline, with at most one patch of tone.

**A home's own app** brings both itself, never into this repository: in its folder where it has one, else as
`site/pictures/<id>.dots.txt` and `<id>.small.dots.txt` in the home (`agent/src/controller/pictures.rs`). An own app
never wears one of ours, also when its name is the same: without a picture it has its letter.

**An outside account's picture** (Cloudflare, GitHub, a mail service, who makes a model, a shop) is
`icons/accounts/<id>.dots.txt`, 32 lines of 32, found the same way. One with a folder under `nix/modules/` or
`nix/providers/` keeps it there as `icon.dots.txt`. The page asks for it with `AccountMark`.

**The app** wears it behind a switch that is off: `ui/src/look/on.ts`, and how to write a page in it is in
`.claude/rules/daedalus-ui.md`. **What is not a page** (icons, phone, Watch, desktop window, disk image, what a page shows
before it has loaded) has its switch in `native.xcconfig`, off too. The new files stand in a folder `new/` or
`New.xcassets` beside the old. `LOOK=NEW` in the environment of a build tries them.

## Traps

- **One dot is 2 x 2 CSS px, always**, and an icon's dot 1, 2 or 3. A picture scaled to fit is a grey mush:
  show a part of it (`part`), or paint a place for that size.
- **Gold is a fill, never a text colour** on paper: 1.9 to 1. Its own text is `--on-gold`, by night too.
- The picture is painted at one width with more river at its left. A place shows its right side, so a wide
  screen sees more water, not larger dots.
- `scene/paint/` runs in a browser through `shot` and gives the same bytes each time. Never edit
  `places.json` or `places/` by hand.
- `scene/nearer.json` is read by the painter and the page. A change of it needs every place painted again.

## Decided

- **An app's picture is ours and shows what the app does. Never a project's logo, not in dots either**: most
  owners forbid a changed one. An app that nobody drew has the first letter of its
  name, in Geist 300 at 28 in a 32 x 32 field, without a plate.
- **An account's picture is ours too**: a thing that does what the service does for the person, never the
  owner's mark, nor its shape, nor near it (no cloud for Cloudflare, no whale for Docker Hub, no padlock for
  Let's Encrypt). Two that do the same have two things: Gmail is a letterbox, plain mail a pillar box.
- **A part of a computer is ours too, and what a maker's photo would show is not**: the photo may have the maker's
  name on it. A picture that the person put there stays theirs (`ui/src/components/hardware/part-picture.tsx`).
- **Told apart in one family**: films are a reel, shows a television, subtitles a stage with its caption, written by
  ear a microphone; what searches is a box of cards; torrents a magnet, Usenet a parachute; stuck downloads a plunger,
  what nobody watched a bin.
- **Gold is the one thing to do on a screen.** What stands beside it has an edge and no fill. Ink with paper
  text is only for what cannot be undone, inside a dialog. Vermilion is the sun, `--bad` is a fault; neither
  is a button.
- Movement stops when the page is hidden or the picture is scrolled away, and does not begin for who asked
  for less of it.
