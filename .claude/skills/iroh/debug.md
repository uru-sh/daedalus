# A bad line

First find out which of these it is. Do not change anything before.

| You see | Likely | Look at |
|---|---|---|
| Never comes up, near or far | A pass that ended or was refused; no relay | `Line::refused`, the relay's `/healthz`, the clock of both computers |
| Never comes up, only on one network | UDP one way; a sign-in page; a proxy | Call with the relay alone. Does it work now? |
| Up, always relayed | A strict router, no UDP, or no outside address | Does the note's `direct` hold a public address? If not, UDP 7842 is not answered |
| Comes and goes every minute | A phone network or router that forgets quickly | The times between `path::abandoned` events |
| "Connected", and nothing answers for over 15 s | The program at the other end hangs, or the line's room is full (trap "One talk does not hold up another") | `daedalus-agent line`: is it up? Does a new talk open? Then it is not the line |
| Slow only beside a copy | The queue in the router | Round trip with and without the copy |
| Slow always | Loss, or a far relay | Lost packets of the path; relayed or direct |

## Hear what the line did
`daedalus-agent line`, on either computer: the last 200 events of its lines, in memory, without addresses: called, up and with whom, which way, slept, over and why. The page of a computer says how it stands now: direct, by relay, calling, or away and why.

## Hear what iroh did
iroh tells the story of each connection as `tracing` events under `iroh::_events`. This filter gives the story and nothing else:

```
RUST_LOG=iroh::_events=debug
```

| Event | Means |
|---|---|
| `relay::connected`, `relay::home_changed` | It is at this relay |
| `direct_addrs` | The addresses it believes it has. A public one must be there |
| `conn::connecting`, `conn::connected`, `conn::closed` | The line. `closed` has the reason |
| `qnt::init` | Punching begins |
| `path::open`, `path::selected`, `path::abandoned` | The ways. `abandoned` has the reason |
| `link_change` | The computer's own network changed |

More: `RUST_LOG=iroh=debug,noq_proto=debug`. One line there is the mark of a dead line: `failed closing path err=LastOpenPath`.

**These logs hold network addresses.** Ask before you take them from somebody, and never put them in a public report.

## In a program
On a connection: `paths()` (which is selected, relayed or not), `path_events()`, `stats()` (lost packets, bytes), `rtt(path)`. On the endpoint: `addr()`, `home_relay_status()`, `net_report()`.

## With n0's tool
`iroh-doctor report` prints what a network allows. **By default it talks to n0's relays**: name ours, and do not run it on somebody's computer without saying so.

## Then
Can you make it happen in [the lab](lab.md)? Then it can be repaired and stays repaired. If not, write down what the lab lacks (real Wi-Fi, a phone network), and what the events said.
