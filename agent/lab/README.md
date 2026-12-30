# The line's lab

Real routers, sleep, loss and a relay that dies, in one Linux container. Each computer is a process in its own network. It runs the line of this tree (`../core/src/net/line.rs` and `line/`) and our relay (`../meet`), on n0's [patchbay](https://github.com/n0-computer/patchbay). Its own workspace: nothing here reaches our programs.

```
./lab.sh build
./lab.sh run short > short.jsonl     # five minutes
./show.sh short.jsonl                # one line a case, the broken ones first
```

Every case has a limit. One that breaks it runs once more alone, and the run fails when it breaks it again. The cases and limits: `src/cases.rs`. What a computer does: `src/peer.rs`, a phone: `src/phone.rs`, its home: `src/home.rs`; what the older line says differently: `src/wire.rs`.

| Set | Shows |
|---|---|
| `short` | One or two of each that matters. Runs on every change of the line |
| `lid`, `elsewhere` | Sleep where the clock stands still, 20 times: same network, another network |
| `paused` | A pause where the clock goes on, 20 times |
| `power` | The other computer loses power while talks wait, 30 times |
| `stall` | A program that stands still for 3 to 7 s, at home and at the computer: nobody is hung up on |
| `half` | A line that is dead one way: both ends are told |
| `weak` | A copy by relay on 300 to 1000 kbit/s |
| `talks` | 7, 50 and as many paused talks as may be, and a small message |
| `fast` | One copy on 200 Mbit/s. How much of one talk may wait decides it |
| `moves` | Another network while awake; the home sleeps; the home starts again |
| `oneway` | A network that lets UDP out one way only |
| `copy` | A small message beside copies: slow, lossy, by relay |
| `relay` | The relay is gone, or starts again |
| `grow` | A note with a way nobody knows; two relays, the first dead, or dying on the way |
| `routers`, `six` | Every pair of routers; IPv6 |
| `phone` | A phone leaves its home for mobile data, awake or in a pocket, and opens an app there: no domain, nothing forwarded. Every network is recorded: what was said is in none |
| `clear` | The same recording of a question between two computers |
| `phone-idle` | What a phone costs that only has the app open |
| `older` | This line with an older one, both ways: first `git fetch --tags`, then `./lab.sh older agent-v0.51.0` or `agent-v0.50.0` |
| `idle` | What doing nothing costs |
| `long` | All but `older` |

`LAB_BEFORE=1 ./lab.sh run <set>` runs the same cases with the older line on both sides: before and after, in the same hour.

Not more than 8 cases at once on 16 threads (`LAB_AT_ONCE`). On a busy computer the numbers are the computer's.

A recording is in the folder of its case: `tcpdump -r out/<run>/<case>/node.pcap`.

It cannot show Wi-Fi, phone networks, real sleep, batteries, Windows and Mac.
