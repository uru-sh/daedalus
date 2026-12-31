# The line

How two computers of a home reach each other and begin to talk: the bytes on the
wire, and the note on their disks. Other programs depend on it. The meeting by a
code, signed texts, `lv` and the pass to a relay are in
[meeting/SPEC.md](../meeting/SPEC.md). Change this file before the code.

Three things here grow without all computers changing on one day: the **ways** in
a note, the **protocols** of a line, and the **talks** on it. The rule is the same
for all three: *what a computer does not know, it skips or refuses as a whole. It
never uses half of it, and never takes it for a yes.*

## The address note

Our key says where its computer is today. A signed text for `address/2`, bound to
nothing. This version writes at most 4096 bytes and reads up to 16384, so that a way
with a longer key has room beside the one of today. In the card of a meeting the
meeting's own limit counts:

    {"v": 2, "key": …, "number": 7, "ways": [
      {"kind": "iroh/1", "address": …, "relays": ["https://…", …], "direct": ["ip:port", …]},
      {"kind": …}]}

- `number` rises with every note a computer signs. Of two notes by one key the
  higher counts, and a note that is not higher changes nothing.
- `ways` holds each way to that computer once, the one it likes best first. A way
  is an object with a `kind`; what else is in it, the kind says.
- `iroh/1`: `address` is iroh's key, 64 hexadecimal digits; `relays` are the relays
  it listens at; `direct` are addresses that may work without one.
- `home/1`, in the card of a meeting: a home on its own network. `address` is its
  web address, `direct` the `host:port`s of its computers' link. No `relays`.

| The reader finds | It does |
|---|---|
| a way of a kind it does not know | skips that way |
| a field it does not know in a way whose kind it knows | skips that way: the field may say when *not* to use it |
| a second way of one kind | skips the second |
| more than 8 ways, 4 relays or 16 `direct` | uses the first ones |
| a relay or an address it cannot read | skips that one |
| no way it knows | says that one of the two computers needs an update |
| another `v`, or a field it does not know beside `ways` | refuses the note |

So a new kind of way is one more way in the list, beside the old one, and `v` need
not change for it. A way only says where to call. On every way the computer that
answers has to prove its key, so none is a weaker door than the others, and who
forces a caller from one to the other by blocking it has won nothing.

A caller goes only to those relays of a note for which its own home gave it a pass.

## The home says how it is called

A computer asks over its link (`line`), the home answers; both keep it on disk:

    ask     {"address": <the asker's note>}
    answer  {"address": <the home's note>, "relays": [{"url": "https://…", "pass": <pass>}, …]}

Each pass is for that relay and the asker's `iroh/1` address. Without that way in
the note, or where the home cannot read the note, there are no passes. An answer
without a note: the home has no line.

Fields that are not known are ignored. An entry of `relays` that cannot be read is
skipped, on the wire and on disk, and of the others the first 4 count. So another way
to be let in comes as a new field beside `pass`, or as an entry of its own.

## The protocol of a line

A protocol is a name: `line/3`. The caller offers all it knows, in the ALPN list of
the TLS handshake (RFC 7301). The answering side takes the first of *its own* list,
best first, that was offered. Without one in common there is no line, and the
caller says that one of the two needs an update. A name that a released agent spoke keeps
its meaning: what is said differently needs a new one.

Nobody in the middle can choose for them. The offer and the choice are part of the
handshake, so changing either breaks it. And the two proofs that follow name the
protocol and are bound to a value of that very connection, which both offers went
into. A caller never tries again with a shorter list.

## The proof

The transport's handshake proves the transport's key, which is only an address. Then
each side, the caller first, opens the line's first stream with two bytes of length
(big endian) and a signed text `{"key": …}`, at most 1024 bytes, for the name of the
protocol, bound to `lv(part, value)`: `part` is `dials` or `answers`, `value` is 32
bytes exported from that TLS connection (RFC 8446 7.5; the label is the name of the
protocol, no context). The answering side says nothing until it knows the caller. A
proof with another field is refused: a new shape of proof is a new protocol.

## Every talk begins the same

After the proofs either side opens streams, each a talk of its own. Its first bytes
are two of length (big endian) and that much JSON, 1 to 4096 bytes, an `About`:

    {"talk": "visit", "to": "app/photos", "from": "app/notes", "at": "3f…"}

- `talk`: what the talk is, 1 to 32 of `a-z 0-9 - /`.
- `to`: the thing it is for. `from`: the thing that asks, in the word of the computer
  it runs on. `at`: the computer `to` is on, where that is not the one asked. Each may
  be missing, and is at most 256 bytes. What they name, the talk says.

The other side answers in the same form, two bytes of length and an object:

    {"ok": true}                         go on: what follows is the talk's own
    {"no": "not_here", "why": "…"}       it is over; `why` is a sentence for a person, or missing
    {"wait": true}                       heard; whoever knows is being asked. Another answer follows

| `no` | |
|---|---|
| `unknown` | I do not know this talk |
| `not_here` | what `to` names is not here, or not for you |
| `not_allowed` | its owner does not allow it |
| `asleep` | the computer it is on does not answer |
| `busy` | too many at once |

| Who meets | does |
|---|---|
| a talk it does not know, or an `About` it cannot read | answers `unknown` |
| a field it does not know in an `About` or an answer | ignores it. So a field that has to be understood never comes to an old talk: that is a new talk, `visit/2` |
| a `no` it does not know | takes it for a no |
| an answer that says more than one of `ok`, `no` and `wait`, or none | takes it for a no |
| no answer | after the time its caller has, takes it for silence. After a `wait`, for `asleep` |

`unknown` says that the other side did not even look. Every other no is the last word,
and so is this one: nothing that a talk carries is sent another way instead.
The one exception is agent 0.50 (What still goes in the clear).

A caller waits for `ok` before it says anything that not everybody may hear. The
rest it may send without waiting. More than 8 `wait`s are a no.

A stream that begins with the length 0 is a beat: no talk, and it has no answer.

| `talk` | from | `to`, `from`, `at` | after `ok` |
|---|---|---|---|
| `link` | computer, phone, home | `to` the link and the number of the message in it | one message of the link (below) |
| `sessions` | computer | | the session host's own connection |
| `apps` | computer | | from the home: a line with the apps elsewhere, and again when it changes |
| `visit` | computer, phone, home | `to` the app; `at` its computer, none when that one is asked. From a phone neither: its request names the app | the visitor's request |
| `ask` | computer | `from` the app | a request to the home's models |
| `model` | home | `to` the kind of model server | a request to it |
| `list` | home | | the signed list of what it wants on that computer, and how each line stands |
| `run` | home | | the same for a computer that answers `unknown` to `list`: a signed order for one app, and how it stands |

### The link

What a computer and its home tell each other all day. Each message is a talk of its own,
with no encryption and no framing beside the line's:

    About    {"talk": "link", "to": "9f3c…/7"}
    after it {"m": "hello", "p": {…}}   or   {"e": "status", "p": {…}}, and the end
    answer   `ok`, then to an `m`: {"ok": …} or {"err": {"code", "msg"}}, and the end

- `to` is the link, 16 hexadecimal digits the computer drew, a `/`, and the number of the
  message, counted from 0 by each side for what it says itself. Messages are read in that
  order, whatever order they come in. The message follows the `About` without waiting.
- Only the computer or the phone begins a link, with its message 0: `hello` or `who`. It says the next
  one after the answer to that. A line carries 4 links at most; one more is `busy`.
- A message of a link that is not there, or no longer, is answered `not_here`. Whoever hears
  any no takes the link for over.
- `{"e": "bye"}` ends it: nothing comes after it. So does the end of the line.
- There are no heartbeats: the line's beat says that the other side is there.
- What is neither an `m` nor an `e` is skipped. A message is at most 1 MB, and one number
  twice ends the link.

### A phone

A phone of the home calls it as a computer does: the same note, passes and proof. It
offers `line/3` alone, for no home of before let a phone in. Three things differ:

- It may begin a `link`, where it has a phone's rights and no computer's, and a `visit`.
  Everything else is `not_allowed`. The home asks it for nothing but the link's messages.
- It is quiet (below).
- It asks for its home's note only where the `hello` was answered with `phone_line`: a
  home of before ends a phone's link at a message it does not know.

A phone that only waits to be let in has no line. It joins on the home's own network.

## Who may speak, and when it is over

The answering side asks whether the caller may speak, and as what, a computer or a
phone, before it reads a stream, and again twice a second while the line is open. When
the answer is another one than at first it reads nothing more and closes.

Every 3 seconds each side opens a stream with a beat. The other side drops it; that
the bytes were received is the answer, whether or not anybody listens there. While
it is missing, the line is over once nothing came from the other side for 8 seconds,
or things came and none of them confirmed anything for 30. It is over too after 3
seconds without any path, and when this computer slept: the clock that runs on in
sleep went 3 seconds further than the one that stands still, or both went 9 seconds
without a look. All this whatever the transport says; whoever called calls again.

A phone beats every 15 seconds, and its home does not beat to it: that a phone is gone
it learns after 30 seconds of silence. Each path is kept open by the caller alone, a
computer every 3 seconds and a phone every 4; the answering side would after 5.

Of one talk 1 MB may wait unread, and of the line what all talks that both sides may
open can hold. So a talk nobody reads holds up no other. Before a caller has proved
itself it may send 16 KB and open one stream.

## Agents 0.50 and 0.51

Both were released. Each is spoken to in its own words until none is left. All
that is for them goes in one release: `GOES_IN` in `link/before.rs`, which lists it.

**0.51** differs on the line in one thing. It speaks `line/2`: all of this but the link. There `link`
is one talk that carries the whole link as over TCP, with its TLS, its lines and its
heartbeats. It lets no phone in.

Both also have other **words** for what a computer offers and for a home's duties, in
`hello`, in the status document and in `config.toml`. `link/before.rs` holds them, and
what is said goes out in both words: it is the same over TCP and on a line.

**0.50** knows one shape of each:

| | 0.50 | how the two meet |
|---|---|---|
| note | `address/1`: `{"v": 1, "key", "number", "reach": <one way>}`, a second relay not said | both notes are said, the old one in `note`, with `relay` and `pass`; a reader takes the new one. The old one is signed first, so the new one is always the higher |
| on disk | `note`, `relay`, `pass` | kept beside the new ones, so an agent that goes back to 0.50 still finds its home |
| card of a meeting | `address/1` with `home/1` | still written, both are read |
| protocol | `line/1` | offered last and accepted last: two newer agents never speak it |
| talk | `link` and `sessions`: one byte of length and the name, and no answer | on such a line these two alone, and `link` there is the whole link, as with 0.51. Any other is answered `unknown` here, at once, and nothing of it is sent; one that comes is dropped |
| phone | has no line, and its link ends at a message that is new | a home says `phone_line` in its answer to `hello`; a phone asks for the note only then. An app of before never asks, and goes on as it did. So with 0.51 |

### What still goes in the clear

Agent 0.50 knows no talk by which a home could ask for its models. So a home **on a
server** asks them, the question and the answer, at that computer's address on the home's
network, over plain HTTP, as every version before did. Nothing else goes that way, and a
home that a computer keeps itself never asks so.

It ends for each computer by itself, with its update: 0.51 says `line_beats` in the
link's `hello`, a newer one `line_talks`, and both have `model` on their line. The home
writes the key of each approved computer that did either into `line-talks.json`, and from
then on asks it over its line or not at all, also when it says otherwise later or its line
is down. A file that cannot be read counts for all of them. So a computer that goes back to 0.50 answers no models until it is
updated again.

A home that is itself still 0.51 asks every computer so that has no line at that moment,
also a newer one: it ends with that home's own update.

The server also ran revisions between 0.50 and 0.51, and those had the other talks on
`line/1`, each with a beginning of its own. No released agent had them, and nothing
here reads them. So a computer that is updated before such a server has no visits, no
questions of its apps and no orders until the server follows.

**When it goes:** in the first release after every computer of the homes we know, and
the phone's app, runs 0.52 or newer. An old agent still finds its update over HTTPS.
These files hold it, and go whole, their tests in them. All but two are called `before.rs`:

| | is called by |
|---|---|
| `core/src/meeting/` | `address.rs` (`open`), `mod.rs`; `net/home.rs` (`Mine`) and `controller/meeting.rs` (the card) |
| `core/src/net/line/` | `net/line.rs` (`PROTOCOLS`), `about.rs` (`Asked::say`), `held.rs` (`old`, `whole_link`, `open`, `hear`) |
| `core/src/net/home/` | `net/home.rs` (`Ask`, `Told`, `Known`, `Mine`, `Kept::load`), `node.rs`; the agent's `controller/line.rs` (`tell`) |
| the agent's `src/line/` | `controller/link/registry.rs` and `service/web/nodes/answers.rs` (`or_in_the_clear`) |
| `core/src/link/` | `wire.rs` (`Hello::offering`, `heard`; `Hello::capabilities` goes too), the agent's `node/link.rs` (the status document), `controller/link/` and the next two |
| the agent's `src/list/` | `node/list.rs` (`talk_before`, one order at a time) and `controller/placed/say.rs` (`say_before`); `node/moved.rs` (the files) |
| the agent's `src/node/moved.rs` | the start of the agent, `install`, `pair`, and `update/` when an update goes back |
| the agent's `src/service/web/`, and `ui/src/lib/before.ts` | the answers for the pages inside an app that was not updated, and those pages' own half |

With them go the `line_beats` that `Hello::line_talks` also reads, `src/controller/line/tests/before.rs`,
`src/controller/link/tests/clear.rs` and `older.rs`, the two tests of 0.50 in `src/controller/line/tests/notes.rs`, and what
the lab has for it: `older` in `lab.sh` and `src/`, and its step in
`.github/workflows/line.yml`.
