# The line's lab

Real routers, sleep, loss and a relay that dies, in one Linux container. Each computer is a process in its own network. It runs the line of this tree (`../core/src/net/line.rs`) and our relay (`../meet`), on n0's [patchbay](https://github.com/n0-computer/patchbay). Its own workspace: nothing here reaches our programs.

```
./lab.sh build
./lab.sh run short > short.jsonl     # two minutes
./show.sh short.jsonl                # one line a case, the broken ones first
```

Every case has a limit, and the run fails when one breaks it. The cases and limits: `src/cases.rs`. What a computer does: `src/peer.rs`.

| Set | Shows |
|---|---|
| `short` | One or two of each that matters. Runs on every change of the line |
| `lid`, `elsewhere` | Sleep where the clock stands still, 20 times: same network, another network |
| `paused` | A pause where the clock goes on, 20 times |
| `power` | The other computer loses power while talks wait, 30 times |
| `moves` | Another network while awake; the home sleeps; the home starts again |
| `oneway` | A network that lets UDP out one way only |
| `copy` | A small message beside copies: slow, fast, lossy, by relay |
| `relay` | The relay is gone, or starts again |
| `routers`, `six` | Every pair of routers; IPv6 |
| `older` | This line with that of agent 0.50, both ways. First `./lab.sh older` |
| `idle` | What doing nothing costs |
| `long` | All but `older` |

`LAB_BEFORE=1 ./lab.sh run <set>` runs the same cases with the older line on both sides: before and after, in the same hour.

Not more than 8 cases at once on 16 threads (`LAB_AT_ONCE`). On a busy computer the numbers are the computer's.

It cannot show Wi-Fi, phone networks, real sleep, batteries, Windows and Mac.
