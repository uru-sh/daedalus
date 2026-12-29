# A new iroh

`iroh`, `iroh-relay` and `iroh-base` have **one exact version**: `agent/core/Cargo.toml`, `agent/meet/Cargo.toml`, and four lock files beside `agent/Cargo.lock`: `agent/lab`, `ios/core`, `session-host`, `session-host/interop`. n0 repairs only the newest minor version, so staying behind means no security repairs.

**How fast:** a security notice about the relay, within a day. Everything else, with our next release.

## A small one (1.7 → 1.8)
1. **Read, for every version in between:** the changelogs of [iroh](https://github.com/n0-computer/iroh/blob/main/CHANGELOG.md) and [noq](https://github.com/n0-computer/noq/blob/main/CHANGELOG.md) (many repairs are only in the second), the [blog post](https://www.iroh.computer/blog), and the [notices](https://github.com/n0-computer/iroh/security/advisories).
2. **Search them for our words:** relay protocol, access or token, `presets`, idle, keep alive, path, `close`, `Minimal`, BBR, window, `RelayConfig`.
3. **Look at the reports we wait for.** Is one closed? Then remove our way around it, and only then:
   | Report | Our way around it |
   |---|---|
   | noq #518, a line without a way lives on | the three looks without a path in `watch.rs` |
   | noq #882, BBR3 crawls | CUBIC. Closed? Try BBR3 on the set `copy`, 20 times, on a busy computer too |
   | iroh #4642, #4799, a renewed pass | `old_pass` |
   | iroh #4691, UDP one way | relay and near addresses first |
   | noq #939, BBR3 on Windows | the same |
4. **Read the timers again** in `inside.md`, in the new source. Correct the table.
5. **The lab, all of it** (`long`), and these pairs: old line with new line, both ways (`lab.sh older <commit of the last release>`, set `older`); old line at the new relay; new line at the old relay.
6. **Order:** the relay may go first if the pairs passed. Computers follow with the release. Never the other way round for a change of the relay's protocol.
7. On real devices: a laptop's lid at home, and opened elsewhere; a phone on mobile data; an evening with a copy running.

**Stop and ask when:** a pair of old and new does not connect; an address or a key changes its form; a default server is contacted (watch the names it looks up); the lab is green once but not 20 times.

## 2.0
The makers' [policy](https://docs.iroh.computer/about/release-policy) promises that 2.x talks to 1.x. Their [1.7.0 post](https://www.iroh.computer/blog/iroh-1-7-0) says they are unsure. **Step 5 above decides, not the text.**

If the two do not talk:
1. Every computer in use reads the note with a **list** of ways (0.51 and newer; `net/SPEC.md`). One that does not skips nothing and refuses the note, so it has to be updated first.
2. The new relay under a second name, beside the old one.
3. A release with both versions in one program: two address keys, one note with `iroh/1` and `iroh/2`. The pass for the new address is fetched over the old line. A caller takes the newest kind that both have.
4. A home turns the old way off when every computer on its signed list says it has the new one.
5. A later release removes the old version.

Nobody joins again, because the signed list holds our keys and not iroh's. If a step needs somebody to join again, the step is wrong.
