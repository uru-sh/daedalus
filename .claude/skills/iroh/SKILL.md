---
name: iroh
description: Work on the line — the direct connection between two computers, built on iroh (agent/core/src/net/line.rs, agent/meet, agent/src/line.rs and its two ends). What iroh gives us and what it does not, our rules, the traps, how to debug a bad line, how to test in virtual networks, and how to move to a new iroh. Use before changing anything that dials, answers, opens a talk, touches an address note, a relay or a pass, before moving the iroh version, and when a line is slow, relayed, silent or will not come up.
argument-hint: "[change | debug | upgrade <version>]"
---

# /iroh — the line between two computers

One line joins two computers. Everything they say goes over it, each thing in a **talk** of its own. iroh finds the way: direct through both routers, or sealed through our relay.

| File beside this one | Read it when |
|---|---|
| [inside.md](inside.md) | You need to know how iroh behaves: paths, punching, relay, timers, limits |
| [debug.md](debug.md) | A line is slow, relayed, silent, or does not come up |
| [upgrade.md](upgrade.md) | You move the iroh version, or 2.0 is out |
| [lab.md](lab.md) | You need to try something: virtual routers, loss, sleep, a relay that dies |

## 1. The map

| What | Where |
|---|---|
| The line. **The only place that may name iroh** | `agent/core/src/net/line.rs`, `agent/core/src/net/line/` |
| Is it over / did we sleep / the last 200 events | in that folder: `watch.rs` / `wake.rs` / `story.rs` |
| Who may come in / our end, made and made again / one line, how much may wait | there too: `door.rs` / `end.rs`, `relay.rs` / `held.rs` |
| How a talk begins and is answered | there too: `about.rs` |
| A light node: the conversation of a phone, and what it opens at home / the way home, kept and asked for | `agent/core/src/link/light.rs` / `agent/core/src/net/home/node.rs` (a computer uses this one too) |
| What agents 0.50 and 0.51 say differently on the line, and nothing else does | four `before.rs`: beside `address.rs`, in `net/line/`, in `net/home/`, in `agent/src/line/` |
| The virtual networks | `agent/lab/` |
| The signed address note | `agent/core/src/meeting/address.rs` |
| A home's pass to its relay | `agent/core/src/meeting/pass.rs` |
| The names of the talks, and what is kept | `agent/src/line.rs` |
| A computer's end / the home's end | `agent/src/node/link.rs`, `net/home/node.rs` / `agent/src/controller/line.rs`, `controller/link/` |
| The relay and the meeting server | `agent/meet/`, `nix/modules/meeting/` |
| The format on the wire. **Change it here first** | `agent/core/src/net/SPEC.md`: the note, the protocol, the talks. `agent/core/src/meeting/SPEC.md`: the code, signed texts, passes |

**When a line is over.** We slept (`wake.rs`): once a second a look at both clocks, and they differ by 3 s. Then every line is hung up, our end of iroh starts again (it may trust a dead connection to the relay for 20 s), and the call is made again. A program that only stood still, for up to 8 s, did **not** sleep. No path in three looks (`watch.rs`). A beat of our own, one byte, is out unanswered, and nothing comes for 8 s, or things come and nothing of ours is confirmed for 30 s; nobody has to listen for the beat. The talks end with an error at that moment.

## 2. The rules

1. **Our key is the computer. iroh's key is only an address.** Never keep, compare or show an iroh key as somebody's identity. A new one must never mean joining again.
2. **Nothing is read before two questions**: did the caller prove our kind of key, on *this* connection? May that key speak here? Ask the second again while the line is open.
3. **iroh stays in its folder.** Outside it nobody knows what a relay, a path or an iroh key is.
4. **Never iroh's defaults for servers.** Start from `presets::Minimal`. Its makers' relays and address book are never used.
5. **One line for two computers, many talks.** Never a second connection to be faster: it fills the same router queue.
6. **No encryption, heartbeat or numbered requests on top of a talk.** A talk has the first two from the line, and is itself the third.
7. **Every wait has an end, and "asleep" is an ordinary answer.** Say which computer did not answer.
8. **Updates never travel over the line.** They come over HTTPS, so two versions that cannot talk can still both update.
9. **Anything signed refuses fields it does not know.** So its next shape has to be possible *before* it is needed: a list, of which each skips what it does not know. A new way is one more in the note, a new protocol one more name in `PROTOCOLS`, a new thing to say a new talk. What each side does with an unknown one is in the tables of `net/SPEC.md`.
10. **The relay and the logs say how much, never who with whom.**

## 3. Before you change it

1. Read the part of `inside.md` that you touch. Do not trust a comment about a timer; read the code of the version we pin.
2. Does it change bytes on the wire or on a disk? Then `net/SPEC.md` first, and answer: what does yesterday's version do with this?
3. Run the lab scenario nearest to your change **before and after** ([lab.md](lab.md)). If there is none, write one.
4. A thing that happens now and then needs numbers: run it 20 times. The worst fault we found showed up in one of three tries.
5. In the unit tests two lines on one computer meet over loopback. That proves the talks and the rules. It says nothing about routers, sleep or moving.

## 4. The traps

| It looks like | It is |
|---|---|
| "Silence ends the line after 8 s" | The wait is the *longer* of ours and 3 × a value from the measured round trip, up to 60 s. After a pause it is 60 s |
| "The line is up, it says direct" | A line can be dead and not know it. Only an answer to a beat proves it. `how()` is `None` between two paths, **and may stay so** |
| "iroh notices sleep" | Not where the clock stands still in sleep (Linux, Mac). `wake.rs` does |
| "A late look at the clock is a sleep" | A home that was too busy to run for 5 s hung up on everybody. Awake, both clocks go on together. On Windows both go on in sleep too, so there only 9 s count |
| "The beat is late, so the line is dead" | On 300 kbit/s it waits 8 s and more behind an upload that moves. So anything that comes counts. A line dead one way is still seen: the side that hears nothing hangs up, 14 s in all. We tried to count confirmations alone (9 s): they wait behind the upload too, and one of four was cut |
| "It has a path open, so `how()` says which" | iroh keeps one chosen path for each *computer*, not for each line. After a line died and the next one came, the choice could stay with the dead path, and the new line had none: `watch.rs` hung up a line that worked, every 3 s. So the first open path counts too |
| "This request got no answer: tell the line" | Never. `failed()` is for a call that did not come up. Told from a visit, it ended a new line and made the next call wait up to 60 s: a phone that left home with an app open never came back |
| "Tell iroh the network changed" | Harmless, and it did not shorten the silence after waking in another network (8.4 s). Hanging up did (0.4 s), and in 1 of 40 iroh went on with its old connection to the relay (9.6 s). So we hang up **and** start our end again: 81 of 81 under 1.7 s |
| "More addresses in a call are better" | On a network that lets UDP out one way only, the full list made **every call fail**. First the relay and the near addresses, then the rest |
| "Give the small message priority" | It orders only what leaves *us*. The wait is in the router's queue, which CUBIC fills: 0.45 s beside a copy on 20 Mbit/s. Not solved |
| "BBR3 is the better CUBIC" | On 20 Mbit/s, yes: 85 ms. On a fast path it crawled, down to nothing (noq #882), and by relay at 50 KB/s on a busy computer. Only its amount, without its rate, still got stuck in 1 of 20. So: CUBIC, until those reports are closed |
| "One talk does not hold up another" | Only while the line has room for all of them. What nobody reads stays where it is, for good: with 8 MB for the line and 1.25 MB a talk, seven paused talks stopped everything, and the line still said "direct". So the line's limit is counted from the talks' (`WAITING`). Change one only with the other, and `TALKS` too |
| "It works without the relay's UDP port" | It works *relayed*. Two home routers never go direct then. UDP 7842 must be open on a real relay |
| "A new pass is given to the relay" | iroh comes back with the first one it had. `old_pass` says when a new start is needed |
| "A talk opened is a talk" | `open` waits for the answer. In a test the other side has to answer on a thread of its own, or both wait |
| "Two of ours in one test" | One runtime for the whole process. Two computers in two networks need two processes |
| "A stranger learns nothing" | Who knows a computer's iroh key and relay can learn its network addresses by calling (iroh #4807) |

## 5. What to say when asked

- **Is it as good as a VPN?** For our programs, yes, without router ports or administrator rights. It does not carry other programs' traffic.
- **Can the relay read it?** No. It sees two iroh keys, two network addresses, times and amounts.
- **Is it always direct?** No. Hotels, some offices, and two strict routers stay on the relay for good.
- **Can we use iroh-blobs, -gossip, -docs?** Not without a written reason. blobs says itself that it is not production quality. gossip and docs join the writes of many; a home has one writer.
