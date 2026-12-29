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
| Is it over, did we sleep / the last 200 events | `agent/core/src/net/line/` `wake.rs`, `story.rs` |
| The virtual networks | `agent/lab/` |
| The signed address note | `agent/core/src/meeting/address.rs` |
| A home's pass to its relay | `agent/core/src/meeting/pass.rs` |
| The names of the talks, and what is kept | `agent/src/line.rs` |
| A computer's end / the home's end | `agent/src/node/line.rs` / `agent/src/controller/line.rs` |
| The relay and the meeting server | `agent/meet/`, `nix/modules/meeting/` |
| The format on the wire. **Change it here first** | `agent/core/src/meeting/SPEC.md` |

> **Not all of it is true in the code yet** (2026-12-28). The link still has its own encryption inside a talk (rule 6; its heartbeat stays for the TCP link and for agents of 0.50), and the note still holds one way (rule 9). When you finish one of them, delete it here.

**When a line is over** (`wake.rs`): a look at both clocks once a second, and a look 3 s late means we slept: every line is hung up, our end of iroh starts again (it may trust a dead connection to the relay for 20 s), and the call is made again. No path for 3 s. A beat of our own, one byte, whose receipt does not come back within 8 s; nobody has to listen for it. The talks on it end with an error at that moment.

## 2. The rules

1. **Our key is the computer. iroh's key is only an address.** Never keep, compare or show an iroh key as somebody's identity. A new one must never mean joining again.
2. **Nothing is read before two questions**: did the caller prove our kind of key, on *this* connection? May that key speak here? Ask the second again while the line is open.
3. **iroh stays in its file.** Outside it nobody knows what a relay, a path or an iroh key is.
4. **Never iroh's defaults for servers.** Start from `presets::Minimal`. Its makers' relays and address book are never used.
5. **One line for two computers, many talks.** Never a second connection to be faster: it fills the same router queue.
6. **No encryption, heartbeat or numbered requests on top of a talk.** A talk has the first two from the line, and is itself the third.
7. **Every wait has an end, and "asleep" is an ordinary answer.** Say which computer did not answer.
8. **Updates never travel over the line.** They come over HTTPS, so two versions that cannot talk can still both update.
9. **Anything signed refuses fields it does not know.** So its next shape has to be possible *before* it is needed: lists instead of single things.
10. **The relay and the logs say how much, never who with whom.**

## 3. Before you change it

1. Read the part of `inside.md` that you touch. Do not trust a comment about a timer; read the code of the version we pin.
2. Does it change bytes on the wire or on a disk? Then SPEC.md first, and answer: what does yesterday's version do with this?
3. Run the lab scenario nearest to your change **before and after** ([lab.md](lab.md)). If there is none, write one.
4. A thing that happens now and then needs numbers: run it 20 times. The worst fault we found showed up in one of three tries.
5. In the unit tests two lines on one computer meet over loopback. That proves the talks and the rules. It says nothing about routers, sleep or moving.

## 4. The traps

| It looks like | It is |
|---|---|
| "Silence ends the line after 8 s" | The wait is the *longer* of ours and 3 × a value from the measured round trip, up to 60 s. After a pause it is 60 s |
| "The line is up, it says direct" | A line can be dead and not know it. Only an answer to a beat proves it. `how()` is `None` between two paths, **and may stay so** |
| "iroh notices sleep" | Not where the clock stands still in sleep (Linux, Mac). `wake.rs` does |
| "Tell iroh the network changed" | Harmless, and it did not shorten the silence after waking in another network (8.4 s). Hanging up did (0.4 s), and in 1 of 40 iroh went on with its old connection to the relay (9.6 s). So we hang up **and** start our end again: 81 of 81 under 1.7 s |
| "More addresses in a call are better" | On a network that lets UDP out one way only, the full list made **every call fail**. First the relay and the near addresses, then the rest |
| "Give the small message priority" | It orders only what leaves *us*. The wait is in the router's queue, which CUBIC fills: 0.45 s beside a copy on 20 Mbit/s. Not solved |
| "BBR3 is the better CUBIC" | On 20 Mbit/s, yes: 85 ms. On a fast path it crawled, down to nothing (noq #882), and by relay at 50 KB/s on a busy computer. Only its amount, without its rate, still got stuck in 1 of 20. So: CUBIC, until those reports are closed |
| "One talk does not hold up another" | Up to 8 MB for the line. What is written and not sent yet counts, 1.25 MB a talk: beside more than six full copies the others wait |
| "It works without the relay's UDP port" | It works *relayed*. Two home routers never go direct then. UDP 7842 must be open on a real relay |
| "A new pass is given to the relay" | iroh comes back with the first one it had. `old_pass` says when a new start is needed |
| "Two of ours in one test" | One runtime for the whole process. Two computers in two networks need two processes |
| "A stranger learns nothing" | Who knows a computer's iroh key and relay can learn its network addresses by calling (iroh #4807) |

## 5. What to say when asked

- **Is it as good as a VPN?** For our programs, yes, without router ports or administrator rights. It does not carry other programs' traffic.
- **Can the relay read it?** No. It sees two iroh keys, two network addresses, times and amounts.
- **Is it always direct?** No. Hotels, some offices, and two strict routers stay on the relay for good.
- **Can we use iroh-blobs, -gossip, -docs?** Not without a written reason. blobs says itself that it is not production quality. gossip and docs join the writes of many; a home has one writer.
