# What is new

A change that a person can notice comes with its note, in the same commit: one file in
`next/`, named after the change.

```json
{ "kind": "fixed", "text": "A Mac that was asleep is no longer shown as gone." }
```

| `kind` | It is |
|---|---|
| `new` | Something that was not there, or works better. |
| `fixed` | Something that was wrong. |
| `before` | What a person has to know before they update. Always shown, and first. |

`text` is one or two sentences for somebody who has never seen the code, at most 160
characters. What it says is so in this very release. No name of a file, a card or a function.

`./dev release` makes one file of them, `<build>.json`, and from it come the release page and
the text on the update screen (in `about.json`, which the signed manifest names). Nobody writes
either by hand. The screen has room for four and says how many there are: the first four by
the name of their file, `new` before `fixed`.
