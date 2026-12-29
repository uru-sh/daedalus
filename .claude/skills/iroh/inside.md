# How iroh behaves

Read in iroh and noq 1.7.0. Places are in their repositories. Check again after a move.

## The pieces
- **Endpoint**: a key, UDP sockets for IPv4 and IPv6, and one *home relay* (the nearest of those it was given). One per program.
- **Connection**: QUIC, by `noq`, their own library. TLS 1.3 with a post-quantum key exchange (`tls-ring-ml-kem`). Both ends prove their iroh key.
- **Path**: one way of a connection. The relay is a path like the others. At most 8. The best open one is *selected*; the rest wait, warm.
- **Stream**: its own order, its own limits, its own priority. Opening one costs nothing on the wire until the first byte, and **the other side does not know of it until then**.

## How a call goes
1. Send to every address in the call, and through the relay. The relay usually answers first: 0.08 to 0.17 s in the lab.
2. The two tell each other the addresses they know, inside the connection.
3. The *caller* starts the punching; again every 5 s until it works. A better way is looked for every 60 s.
4. The direct path is selected, about 0.1 s later. The relay stays as the spare.

Direct needs both outside addresses. An endpoint asks a relay for its own, over UDP 7842 ("QAD"). No answer means no outside address, and two home routers then stay relayed.

## Which routers
| | public | home | strict | double | no UDP |
|---|---|---|---|---|---|
| **home, double** | direct | direct | relay | direct | relay |
| **strict** (another port for each destination) | direct | relay | relay | relay | relay |

With IPv6 on both sides even strict with strict was direct.

## Timers
| What | Value | Where |
|---|---|---|
| Beat on a path | ours, at most 5 s | `iroh/src/socket.rs:109-145` |
| A direct path is given up after | ours, at most 15 s | the same |
| A relay path is given up after | 30 s, or ours if set shorter | the same |
| A connection ends after | the longer of ours and 3 × PTO, at most 60 s | `noq-proto/src/connection/mod.rs`, `reset_idle_timeout` |
| Ping to the relay | 15 s | the relay actor |
| Calling the relay again | up to 16 s apart | the relay actor |
| Looking at the network | a part every 20 to 26 s, all of it every 5 min | net report |

The last open path is never closed for silence (noq #518). That is how a line could live on without a way; our `watch.rs` ends it.

The wait before the relay is called again cannot be cut short from outside. With no line open we start a new endpoint as soon as the relay answers; with one open, iroh's wait stays.

With several relays each computer is at the nearest that answers, and a call goes to all those of the note that the caller has a pass for. In the lab (`grow`): the first dead from the start, a first answer after 1.2 s; the first dies under a relayed line, 17 s until the line is back by the second.

## Limits
| What | Default |
|---|---|
| Waiting to be read, one stream | 1.25 MB. **Ours: 1 MB.** It is also the speed of one copy: 1 MB is 176 Mbit/s over 40 ms, 512 KB 89, 256 KB 46. It cannot be changed on a line that is up |
| Waiting to be read, the whole connection | none. **Ours: 146 MB**, room for every talk both sides may open, and 16 KB until the caller has proved itself. The other side is told of new room only when an eighth of it is free |
| Waiting to be sent | 10 MB, what is written and not yet confirmed. Full, every talk waits. **Ours: as much as may wait to be read** |
| Talks open at once | 100. **Ours: 64** of each side. The place of one that is over comes back by eights |
| Sending speed | CUBIC, also ours: fills the router's queue. BBR3 is in `noq-proto`, and iroh does not re-export it: name the crate directly, same version. Why not yet: trap in SKILL.md |
| Through the relay | 64 KB a packet, 512 packets waiting |

## What it costs to do nothing
At the relay only: 3,000 packets and 1.4 MB an hour. With a line: 20,000 to 29,000 packets and 3.6 to 4.6 MB, of which our beat is about two fifths. Without our beat (agent 0.50) 14,000 and 2.8 MB. Leaving out iroh's own keep-alive beside our beat saves nothing.

A phone with the app open, in both directions: 8,450 packets and 2.1 MB an hour on the direct way, 10,000 and 2.2 MB by relay (the lab: `phone-idle`). It is nearly all iroh looking after its paths, at the slowest it takes. The app of 0.50, through its tunnel: 3,450 and 0.7 MB, without what WireGuard adds. With the app closed nothing is sent.

## What others can see
- **The relay**: both iroh keys, both addresses, when, how much.
- **The network**: UDP packets, or an ordinary HTTPS connection to the relay's name.
- **Networks need**: TCP 443 with WebSocket. Better: UDP 7842 and any UDP out, with a router that remembers for at least 30 s. A company proxy must be given to iroh by hand (`proxy_url`).
