# League of Legends

## Traps

- An item's `price` in the live client is only its last combining cost (150 for an item of 3300).
  The totals come from Data Dragon.
- The times of the objectives are rules of one season, written in `RULES`. The board in the game is
  right when they differ.

## Decided

- **One call answers everything** (`league.now`, a picture on the same call). A coach has no time to
  call five tools. Do not split it.
- **It reads, and it leaves things out.** Riot forbids tracking enemy cooldowns, enemy gold and who
  hides behind a name in champion select. Nothing here writes to the client or its chat.
- Which champion or item is best is not ours to guess: that is a source like OP.GG's.
- **Its page is code** (`code/page/`). No board of a `page.json` draws a scoreboard that moves, a
  champion select or a timeline of one game.
- **`code.json` says its connector's name and its place in the menu**, because assistants and people
  know both, and neither follows from `app.json`: its name would make `LeagueofLegends`.
