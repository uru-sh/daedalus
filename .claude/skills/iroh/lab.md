# The lab

`agent/lab`: whole networks inside one Linux container. Routers, loss, a relay that dies, a computer that sleeps, moves or loses power. Built on n0's [`patchbay`](https://github.com/n0-computer/patchbay), which iroh tests itself with. It runs our real line and our real relay; each computer is a process of its own in its own network. The commands and the sets: [its README](../../../agent/lab/README.md).

```
cd agent/lab
./lab.sh build
./lab.sh run short > short.jsonl
./show.sh short.jsonl
```

A line of the result:

```
ok  lid, same network 0  back=479 first=203 lines=2 way=direct ended=["slept"]
```
The first answer 203 ms after the first call; it slept, the line was hung up for that reason, and 479 ms after waking something said was answered.

## To measure well
- **Before and after, in the same hour**: `LAB_BEFORE=1` runs the same cases with the older line. Compare nothing else.
- **At most 8 cases at once** on 16 threads. When first calls fail everywhere, the computer is too busy, not the line.
- **Faults that come now and then need at least 20 cases.** Write "4 of 12", never "sometimes".
- **Two runs with the same numbers are one run.** Look at what was measured before you believe it.
- **Speed on a slow, a fast and a lossy link**, and in the agent's own tests, which are a slow build. A sender that is good on one crawled on another.
- **What could be read on the way**: `clear` and `phone` record every packet at both computers and at the relay. A word is sent in the clear on purpose, and has to be found.
- A stopped process is not a sleeping computer: its clock runs on. `lid` stops the clock too, as Linux and Mac do; `paused` is Windows. Only a real lid proves a real lid.

## To add a case
A case is a name, two routers, what happens (`Then::…`) and what is wanted, in `src/cases.rs`; what each computer does is in `src/peer.rs`, a phone in `src/phone.rs` and its home in `src/home.rs`. Give it a limit that fails. Then break the code on purpose and see it fail.

## What it cannot show
Wi-Fi, phone networks, real sleep, batteries, Windows and Mac. Keep those as a list for a person with devices, once for each release.
