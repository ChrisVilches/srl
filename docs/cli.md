# The command line

The CLI is the only interface to a store. People, scripts, frontends and
every other program use the same commands. There is no separate API.

Every command reads or changes the store's data: the items of its
sources, the log and the configuration. One of them, `srl next --json`, is
also the frontend contract: the mapping from that data to what a frontend
shows (see [frontends.md](frontends.md)). `srl cards --json` prints cards
in the same format, the one a frontend requires (see [cards.md](cards.md)),
without what `srl next --json` adds around them; frontends rely on
`srl next` only. No command shows cards
interactively or runs other programs for you, except the kind programs of
`[kinds]`, which commands that read items run for the items whose answers
aren't kept (see [cards.md](cards.md), "Kind programs").

## Conventions

- **`--json` for data.** Every command that reads data out of the store
  (`find`, `show`, `cards`, `collections`, `notes`, `sources`, `kinds`,
  `next`, `stats`, `log`) can print JSON instead (JSONL for lists). The
  default output is for people. Commands that change the store print the
  IDs they changed, one per line, and `srl create` the collection it
  created; they have no `--json`.
- **Never interactive.** No command asks questions or waits for a person.
  Studying is up to frontends (see [frontends.md](frontends.md)), and
  writing items by hand is up to your editor, or to whatever keeps the
  items of a source.
- **Standard output carries results only.** Errors and warnings go to standard
  error, as one plain message each, saying what to do about it.
- **Exit codes:** 0 success (or something found), 1 nothing found or nothing
  left, 2 error. Stopped by a signal, `srl` first stops the programs it
  runs, then ends by that signal, with no exit code (see
  [cards.md](cards.md), "Stopping a program"). When standard output or
  standard error can't be written, `srl` stops the programs it runs and
  ends with exit code 2: quietly when whoever reads it closed it, as
  `head` does in `srl find | head -1`, and otherwise saying why on
  standard error, if it can.
- **Errors in sources stop every command that reads items** (see
  [items.md](items.md), "Errors"), except `srl check`, which reports
  them.
- **`--dry-run`** on every command that writes: show what would change, change
  nothing.
- **`--dir DIR`** on every command, to choose the store (see
  [store.md](store.md)).
- **The time and the random numbers can be fixed**, for tests and
  scripts. `SRL_NOW`, a time such as `2026-01-05T09:00:00Z`, is the
  current time for every command: the time that reviews are recorded
  with, that `srl add` gives new items as `created`, and the time today's
  study day is worked out from. The time zone
  is still the system's, or `TZ`. `SRL_SEED`, a whole number from 0 to
  18446744073709551615, replaces the random numbers that new IDs are made
  from and that `srl next` uses to pick a card, so the same store gives
  the same results. An empty variable counts as unset. A value that can't
  be read is an error (exit code 2).
- **IDs** given to commands are card IDs or item IDs. An item ID stands for
  every card of the item, as in the selector `id:`.
- **Platform independence.** `srl` behaves the same on Linux, macOS and
  Windows. Where it can't, the document says so in a note marked
  **TODO (platform)** (see [overview.md](overview.md), "Open questions").
- **Only built-in commands.** Any other command name is a usage error.
  `srl` doesn't launch other programs: a frontend or tool runs under its
  own name (`srl-web`), and your shell's aliases and scripts give it any
  other (see [rationale.md](rationale.md), "Why a data layer and one
  mapping, and nothing else").

## Commands

### Store

| Command | Does |
|---|---|
| `srl init [DIR]` | Create a store in `DIR`, `--dir`, `SRL_DIR` or the current directory (see [store.md](store.md)). |
| `srl check` | Check the sources, the configuration and the log, and look for likely mistakes in the items; report each on standard error and exit with 2 if there are problems (see "Checking" below). |
| `srl collections [--json]` | List the collections of the store, of every source (see [sources.md](sources.md)): one collection per line, by its name, the value `collection:` takes (see [selectors.md](selectors.md)), in the order of their names, as `srl find` sorts them. With `--json`, one object per collection, with its name, its source and its `in` names, the values of `in:` that select it (see [selectors.md](selectors.md)): `{"collection": "japanese/grammar.jsonl", "source": "items", "in": ["japanese", "grammar.jsonl", "grammar"]}`. It doesn't read any item, so errors in them don't stop it, but a collection that breaks a rule of collections, such as a name two sources give, does, as it stops `srl find` (see [sources.md](sources.md), "Collections"): every such collection is reported, and nothing is listed. Exit 1 if the store has none. |
| `srl notes [--json]` | List the notes of the store: the files `[context]` allows, which items may name with `see` (see [items.md](items.md), "Context"). One path per line, relative to the store's folder, in the order of their paths in NFC. With `--json`, one object per note: `{"path": "japanese/grammar/wo.md"}`. It reads no item and no note. Exit 1 if the store has none. |
| `srl sources [--json]` | Describe the sources of the store, in the order of their names (see [sources.md](sources.md)): for each, a line with its name and description, then lines, indented by two spaces, for its driver (`filesystem`, or `program` for a source program) and for each of its settings, in order, each name and value separated by two spaces. A setting's text is shown as it is, a list of texts joined by one space, and any other value as JSON. The settings are those the source shows of itself (see [sources.md](sources.md), "What a source does"): for `filesystem`, its `include`, and its `exclude` if it has some; for a source program, those its `describe` gives. With `--json`, one object per source: `{"name": "items", "driver": "filesystem", "description": "…", "settings": {"include": ["**/*.jsonl", "**/*.xml"]}}`. It doesn't read any item. |
| `srl config [--json]` | Print the configuration in use (see [store.md](store.md), "Configuration"): every key of `.srl/config.toml`, with the default value of each the file leaves out, as TOML in the file's own layout, which srl reads as a configuration that does the same. `weights` is always the 21 weights FSRS schedules with: FSRS's default weights when the file has none, the file's 21 as they are, and the file's 19 or 17, of an older FSRS, as FSRS fills them in and changes them (see [scheduling.md](scheduling.md), "FSRS, computed from the log"), so they may differ from the file's. A source is written as in the file: a `filesystem` source with its `driver`, `include` and `exclude`, a source program with its `program` and its own keys. With `--json`, the same as one object: `{"sources": {"items": {"driver": "filesystem", "include": […], "exclude": []}}, "context": {…}, "schedule": {"desired_retention": 0.9, …, "weights": […]}, "kinds": {…}, "kind_programs": {"card_timeout": 60}}`. It reads no source and no item. |
| `srl kinds [--json]` | Describe the kinds of the store: `qa`, then the kind programs of `[kinds]` sorted by name (see [cards.md](cards.md), "Describing a kind"). For each, a line with its name and description, then a line per field, indented by two spaces, with its name, its label in parentheses if it has one, and its description: `  Q (Question)  The question. …`; names and descriptions are separated by two spaces. With `--json`, one object per kind: `{"name": "qa", "description": "…", "fields": [{"name": "Q", "label": "Question", "description": "…"}, …]}`, a field's `label` being `null` when its kind gives none. It doesn't read any item. If a kind program can't describe its kind, it fails at once with the reason, and prints nothing. |

### Items and cards

| Command | Does |
|---|---|
| `srl find [SELECTOR] [--json]` | List matching cards, in the order they are written (by collection, the order of items in the collection, then card ID): one line each with the card ID, the collection and the first line of the item's first field, separated by two spaces. With `--json`, one object per card (see below). Exit 1 if none matches. |
| `srl show ID… [--no-context] [--json]` | Print the item of each ID, with its context (see below). Unknown IDs are reported, and make the exit code 2. |
| `srl cards ID… [--json]` | Print cards by ID, as a frontend requires them: a card ID gives that card, an item ID all of its cards (see below). |
| `srl create COLLECTION` | Create the collection `COLLECTION`, such as a file's path, without items, in the one source that accepts its name (see "Creating collections" below). Prints the collection and its source. |
| `srl add COLLECTION --stdin` | Add new items to the collection `COLLECTION`, which must exist (see "Adding items" below). Prints the new item IDs. |
| `srl edit --stdin` | Replace items, in any source, with the item objects of standard input, one per line, each naming the item it replaces by its `id` (see "Editing items" below). Nothing else of their collections changes. Prints the IDs of the items. |
| `srl move ID… COLLECTION` | Move the items of the IDs, from any source, to the collection `COLLECTION`, which must exist (see "Moving items" below). Prints the IDs of the items moved. |
| `srl accept SELECTOR` | Remove `draft` from the items of matching draft cards. |
| `srl suspend SELECTOR [--reason TEXT] [--days N]` | Suspend matching cards, saying why if `--reason` is given, and for N study days if `--days` is given (see below). |
| `srl unsuspend SELECTOR` | Make matching suspended cards active again. |

`srl find --json` prints one object per card:

```json
{"id": "k3m9q1.2", "item": "k3m9q1", "kind": "qa", "see": "japanese/grammar/wo.md",
 "created": "2026-10-20", "collection": "japanese/grammar.jsonl", "source": "items",
 "status": "active",
 "schedule": "due", "leech": false, "due": "2026-10-24", "suspend_reason": null,
 "suspend_end": null}
```

`kind` is the item's kind, `see` the path of its note, or `null`, and
`created` when the item was created, as written, or `null` when it is not
known, as in `srl show --json` (see [cards.md](cards.md), "Kinds", and
[items.md](items.md), "Context" and "Creation"); `srl find` doesn't read
the note. `status` says whether the card is studied (see [items.md](items.md),
"Status"), `schedule` where it is in its schedule, and `leech` whether it
keeps being forgotten (see [scheduling.md](scheduling.md), "Schedule" and
"Leeches"). `due` is the study day the card is due, or `null` for a new card.
`suspend_reason` is why the card is suspended, the `reason` of its last
`suspend` event (see [log.md](log.md)), or `null` if the card is not
suspended or was suspended without one. `suspend_end` is the study day
the card is active again, when its last `suspend` was for a number of
days, or `null` if the card is not suspended or is suspended until it is
unsuspended. `srl show
--json` prints one item object per item, with every entry and the keys
only `srl` gives (see [items.md](items.md), "The item object").
`--no-context` leaves the context out, without reading the note (see
[items.md](items.md), "Context").

**Without `--json`**, `srl show` prints the same keys, in the same
order, as prose: one line `KEY: value` each, the same for every item
whatever its source and format. `null` is printed as nothing after the
colon, `true` and `false` as words, and `cards` as its IDs separated by
`, `. A value of several lines, such as a field or the context, is
printed as `KEY:` on its own line, then each of its lines indented by two
spaces. Items are separated by blank lines:

```
id: p4n8d2
kind: qa
see: japanese/grammar/wo-mono-tomo-sezu.md
draft: false
Q:
  嵐を{{c1::ものともせず}}、
  漁師たちは海へ出た。
A: The fishermen went out to sea, braving the storm.
collection: japanese/grammar.jsonl
source: items
cards: p4n8d2.1
context:
  # 〜をものともせず

  Undeterred by (adversity), braving. …
```

It is for people to read, not for programs to parse: `--json` is the
form to read or change items with.

### Editing items

```sh
srl show x7k2m9 --json > item.jsonl
$EDITOR item.jsonl
srl edit --stdin < item.jsonl
```

Standard input holds one item object per line (see [items.md](items.md),
"The item object"), each with the `id` of the item it replaces, which can
be in any collection, of any source. Blank lines are ignored. What `srl show
--json` prints is such input: its keys `collection`, `source`, `cards` and
`context` are ignored. Each object is the whole new item, not a
change to the old one: an entry left out takes its default, and a field
left out is gone. So an item given without `created` no longer says when
it was created: start from what `srl show --json` prints to keep it.

- **Every line is checked before anything is written**: if any line is not
  a valid item object, names no item, names an item another line names
  too, or makes an item that is not valid (a `see` that doesn't name a
  note, an unknown kind, fields the kind doesn't accept),
  `srl edit` reports the first such line and changes nothing. The lines
  are checked together, so each kind program is asked once about all of
  them (see [cards.md](cards.md), "How srl calls them"); a kind program
  that fails as a whole is reported as itself, not as a line.
- **Each item is written by its source** (see [items.md](items.md), "How
  srl changes items"): a source program its own way (see
  [sources.md](sources.md), "Calls"), and the `filesystem` driver in the
  format of the item's collection, keeping the rest of the file as it
  can (see [formats.md](formats.md), "How srl writes to collections"). An
  item given unchanged is left as it is.

It prints the IDs of the items, one per line, in the order given, and
exits with 1 if standard input held none. With `--dry-run` it prints the
same and writes nothing.

### Moving items

```sh
srl move x7k2m9 k3m9q1 japanese/grammar/archive.jsonl
```

moves each item, named by its item ID, to the collection named last, as
`srl collections` lists it. Collections' names are unique across sources
(see [sources.md](sources.md), "Collections"), so the name alone says
where; an item may come from any source. The item keeps its ID, so its
cards keep their history and their suspension.

- **The collection must exist.** `srl move` never creates one; `srl
  create` does.
- **Nothing is written** if an ID is not an item's or is given twice,
  if the collection doesn't exist, or if the collection's source refuses
  an item, such as a text that XML can't hold. An item already in the
  collection is left as it is.
- **An item is added before it is removed**, so it is never in neither
  place. The collection's source is written first: it gets the items
  added to the collection, and those removed from its own collections, in
  one change, so a move within a source is all or nothing. Then every
  other source gets the items removed from it. In the `filesystem`
  driver, a file items are added to is written before the files they are
  removed from. If a removal fails after the items were added, for
  example because a file changed meanwhile, the command says which
  items were added; each that is still in its old collection too has its
  ID twice, which every command reports (see [items.md](items.md),
  "Errors"), until you delete the copy outside `COLLECTION`.
- An item is written by each source in its own way: the `filesystem`
  driver adds it as its format adds items, and removes it keeping the
  rest of the file as it can (see [formats.md](formats.md), "How srl
  writes to collections"), and a source program gets `add` and `remove`
  changes (see [sources.md](sources.md), "Calls").

It prints the IDs of the items moved, one per line, in the order given,
and exits with 1 if none moved. With `--dry-run` it prints the same and
writes nothing.

`srl cards` prints cards in the format of [cards.md](cards.md) with
`--json`, one per line. Without it, each card is printed for people: a line
with its ID, the prompt, a line `---`, the revealed prompt, and, if the
answer is not `null`, a line `---` and the answer. The revealed prompt is
printed even when it is the prompt again, because `prompt_revealed` is
`null` (see [cards.md](cards.md), "Format"). Cards are separated by blank
lines:

```
k3m9q1.1
==[...]==を==[...]==、彼女は起業した。
---
==周囲の反対==を==ものともせず==、彼女は起業した。
---
Despite everyone's opposition, she started a company.
```

The cards of a kind program are made when `srl cards` prints them, all
the cards of a kind program in one call (see [cards.md](cards.md), "How
srl calls them"). If one can't be made, `srl cards` fails at once with
the reason, exit 2, and prints no card at all.

`srl accept`, `srl suspend` and `srl unsuspend` apply the selector exactly
as written, and change only matching cards that have the status they start
from: `srl suspend in:x` doesn't touch drafts. One exception: `srl
suspend` also suspends matching cards that are already suspended again,
since the last suspension replaces the ones before, reason and days alike
(see [log.md](log.md), "`suspend` and `unsuspend`"). Only without
`--reason` and `--days` does it leave alone the cards already suspended
until they are unsuspended. So `srl suspend --days 3` on a card
suspended until it is unsuspended makes it active again in 3 days, and
a plain `srl suspend` on a card suspended for days keeps it suspended
until it is unsuspended, without a reason. Every card it changes gets the
same reason and days. An empty `TEXT` is no reason; `N` is 1 to 36500. `srl accept` prints the item
IDs it changed, the others the card IDs, one per line in the order they are
written, and each exits with 1 if it changed nothing. `srl accept` changes
items (see [items.md](items.md), "How srl changes items"); the others
only append to the log.

### Creating collections

```sh
srl create generated/japanese.jsonl
```

creates the collection, without items, and prints its name and the
source it was created in, separated by two spaces:

```
generated/japanese.jsonl  items
```

Creating a collection is always its own step: `srl add` and `srl move`
only write to collections that exist, so a mistyped name is an error
instead of a new collection.

- `COLLECTION` is the name the new collection will have (see
  [sources.md](sources.md), "Collections"): parts joined by `/`, none
  empty, `.`, `..` or starting with `.`, without `\` or `:`. For the
  `filesystem` source, it is a path relative to the store's folder.
- **It is created in the one source that accepts its name**: for
  `filesystem`, a file whose path its `include` matches and its
  `exclude` doesn't, in a format it knows by its extension (see
  [formats.md](formats.md), "Which files are collections"); for a source
  program, a name its `accepts` takes (see [sources.md](sources.md),
  "Calls"). No source accepting it, or more than one, is an error, which
  lists every source with its reason, or the sources that accept it (see
  [sources.md](sources.md), "Collections").
- **A collection that exists, in any source, is an error**, which names
  its source.
- The `filesystem` driver creates the file with its folders, empty as
  its format writes an empty collection (see [formats.md](formats.md),
  "How srl writes to collections"). A source program creates it its own
  way, and must list it afterwards (see [sources.md](sources.md),
  "Calls").

With `--dry-run` it asks the sources the same and prints the same, and
creates nothing.

### Adding items

```sh
srl add COLLECTION --stdin
```

The items come from standard input, one item object per line (see
[items.md](items.md), "The item object"): its header entries and its
fields. Each item has its own, so items about different collections, of
different kinds, or drafts and not, can be added at once.

```sh
srl add generated/japanese.jsonl --stdin <<'JSONL'
{"see": "japanese/grammar/wo-mono-tomo-sezu.md", "draft": true, "Q": "Make a sentence with 〜をものともせず about a football team.", "A": "…"}
{"see": "japanese/grammar/wo-mono-tomo-sezu.md", "draft": true, "Q": "{{c1::嵐}}をものともせず、漁師たちは海へ出た。"}
{"see": "japanese/grammar/ni-mo-kakawarazu.md", "draft": true, "Q": "What does 〜にもかかわらず express?", "A": "Despite, in spite of."}
JSONL
```

- **The lowercase keys `id`, `kind`, `see`, `draft` and `created` are
  header entries** (see [items.md](items.md), "Header entries"). Each may
  be left out: the item then gets a new ID, is `qa`, has no context, is
  not a draft, and was created now, the current time to the second with
  the local offset, such as `2026-12-27T14:03:00+09:00` (see
  [items.md](items.md), "Creation"). An `id` given is kept, and must not
  be used by an item of the store or another line; a `created` given is
  kept, so that an import keeps the dates of what it imports. A `see`
  names a note, never the collection the items are added to (see
  [items.md](items.md), "Context").
- **Uppercase keys are field names, and their values the fields' text**,
  in the order given. Which fields are accepted is up to the kind, so `srl
  add` works the same for every kind there is; `srl kinds` describes them.
- `COLLECTION` is the name of a collection, as `srl collections` lists
  it (see [sources.md](sources.md), "Collections"): for the `filesystem`
  source, its path relative to the store's folder, such as
  `japanese/grammar.jsonl`. **The collection must exist**: `srl add`
  never creates one, and a name no collection has is an error that says
  to create it with `srl create` (see "Creating collections" above). A
  note is no collection: `srl add` never adds to a note.
- A source program adds the items its own way (see
  [sources.md](sources.md), "Calls"). In a collection of the
  `filesystem` source, they are added in its format, following the rules
  of [formats.md](formats.md), "How srl writes to collections": a line
  each in JSONL, an element each before `</items>` in XML, and an element
  each at the end of the array in JSON.
- Every line is checked before anything is written: if any line is not a
  valid item (not a valid item object, an ID already used, an unknown
  kind, a `see` that doesn't name a note, fields the kind
  doesn't accept), `srl add` reports the first such line and adds nothing.
  Blank lines are ignored. The lines are checked together, so each kind
  program is asked once about all of its items (see [cards.md](cards.md),
  "How srl calls them"); a kind program that fails as a whole is reported
  as itself, not as a line.

It prints the new item IDs, one per line. With `--dry-run` it prints the
items as their source would add them, and writes nothing: in a
collection file, as they would be written in it; for a source program,
the preview it gives.

### Studying

| Command | Does |
|---|---|
| `srl next [SELECTOR] [--no-context] [--json]` | Give a frontend the next card to show (see [scheduling.md](scheduling.md)): with `--json`, the card and what a frontend requires around it (see below); without, the card for people, in the format of `srl cards`. Exit 1 if there is none; exit 2 if the card it picks can't be made. |
| `srl review ID --rating N` | Record a review: the rating `N` (1 to 4) for the card `ID`. Prints nothing. |
| `srl reset SELECTOR` | Make matching cards new again. Only cards that are not new get a `reset` event. Prints their IDs; exit 1 if there were none. |

The rating is always given by whoever records the review (see
[scheduling.md](scheduling.md), "Ratings"); `srl` never judges an answer.
A review is about one card, so `srl review` takes exactly one.

`srl next --json` is the frontend contract: what it prints, one object
with the card, where it is in its schedule, whether it is a leech, and its
item's kind, collection and context, is
specified in [frontends.md](frontends.md), "What a frontend gets".
`--no-context` leaves the context out, without reading its note. Only the
JSON output has a context, so without `--json` the flag changes nothing.

`srl next` picks one card and makes it. If the card can't be made, because
its kind program fails (see [cards.md](cards.md), "Kind programs") or its
note can't be read, `srl next` fails with the reason and exit 2, prints no
card, and tries no other card in its place. It writes nothing, so it fails
the same way every time it picks that card, until what failed is fixed, the
card is suspended (`srl suspend id:ID`), or the study day changes and
another card is picked. With `max_skip` above 0 (see
[scheduling.md](scheduling.md), "Choosing the next card"), another call
may pick another card, but the broken one stays among the first and keeps
coming back.

> **TODO (design):** being this strict can get in the way of studying,
> as when a web service a kind program needs is down. Ways to make it less annoying without ever
> working with broken data are wanted, and still undecided (see
> [overview.md](overview.md), "Open questions").

The card given to `srl review` must be a card of the store; an item ID
is not enough, because a review is about one card. With `--dry-run`,
`srl review` prints the event it would write, as one JSON line, and
`srl reset` prints the IDs it would reset; neither writes to the log.

### Analysis

| Command | Does |
|---|---|
| `srl stats [SELECTOR] [--days N] [--json]` | Cards per place in the schedule, leeches, reviews today with the new cards and Again ratings among them, retention over the last 30 days (share of non-Again ratings on cards that were not new), and with `--days`, the same counts as today's for each of the last N study days, for the matching cards (see below). Exit 1 if none matches. |
| `srl log [SELECTOR] [--json]` | Print the log events of matching cards, in log order (see below); with `--json`, the events as stored. Exit 1 if there are none. |

`srl stats` applies the selector as written, so it counts drafts and
suspended cards too unless the selector says otherwise. It prints one
`NAME  VALUE` line each:

```
cards  120
new  30
due  12
young  41
mature  37
leech  2
reviews today  25
new today  8
again today  3
retention  88.5% of 400 reviews in 30 days
```

- `new`, `due`, `young` and `mature` add up to `cards`. `leech` counts
  the leeches among them (see [scheduling.md](scheduling.md), "Schedule" and
  "Leeches").
- `reviews today` counts the reviews of the matching cards on today's study
  day. Among them, `new today` counts the first reviews of cards that were
  new (since their last reset), and `again today` those rated Again. They
  are the day's whole study, whatever recorded it: a frontend can show them
  as its counts, the same after a reload.
- `retention` looks at the last 30 study days, today included. It counts
  the reviews of matching cards that were not new at the time, and gives
  the share that were not Again. Without such reviews it is `-`.
- `--days N`, from 1 to 36500, adds a line for each of the last N study
  days, today included, oldest first, with the day's counts as `reviews
  today`, `new today` and `again today` count today's, zeros for a day
  without reviews: `2026-10-27  reviews 25  new 8  again 3`. A frontend
  can draw a calendar of study from them.

Even the counts of today need every log file: whether a review today was
a card's first since its last reset depends on its whole history, and the
schedule counts do too. Each run reads and hashes every log file, and
replays only the lines the index cache hasn't seen (see
[store.md](store.md), "The index cache"). A frontend may run it after
every review.

> **TODO (design):** reading every log file on each run is fast for
> years of reviews, but a log large enough could make it impractical,
> for a frontend running it after every review above all. How to read
> less without trusting modification times is undecided.

With `--json` it prints one object:
`{"cards": N, "schedule": {"new": N, "due": N, "young": N, "mature": N},
"leech": N, "reviews_today": N, "new_today": N, "again_today": N,
"retention": R, "retention_reviews": N, "days": D}`,
where `retention` is a number from 0 to 1, or `null`, and `days` is
`null` without `--days`, or else the days' counts in the same order:
`[{"day": "2026-10-27", "reviews": N, "new": N, "again": N}, …]`.

`srl log` prints one line per event, its fields separated by two spaces:
the time, the card, and then `review` and the rating;
`reset`; `suspend`, its days as `N days` (`1 day`) if it has them, and
the first line of its reason, if it has one; or `unsuspend`.

## Checking

`srl check` reads every source, the configuration and the log, and reports:

- every error in the store's sources, such as an error in a collection
  or a source program that fails (see [items.md](items.md), "Errors");
- an invalid configuration;
- log lines that are not valid events;
- orphans (see [scheduling.md](scheduling.md), "Orphans");
- likely mistakes in the items, as warnings (see below).

Each problem is reported on standard error, one per line. Orphans and
warnings are notices: the exit code is 2 if there is any other problem,
and 0 otherwise.

`srl check` asks kind programs about every item, rather than using the
answers kept in the index cache, and keeps their new answers (see
[cards.md](cards.md), "How srl calls them").

The configuration is read first, because the sources and the log can't be
read without it (it names the sources, and the study day). So an
invalid configuration is reported alone, and `srl check` stops there; run
it again once the configuration is fixed to see the other problems.

`srl check` checks only what `srl` needs. Whether other programs can open
the store's files, for example paths too long for some programs on Windows, is not
its concern.

**Warnings** are likely mistakes `srl check` can't call errors: items that
are valid but probably not what you meant. A collection's format is
structured enough that a mistake in it is an error, so the warnings are
those of the `qa` kind, the same in every source: in the `Q` of a valid
`qa` item, something that was probably meant to be a cloze deletion
(`{{C1::…}}`, or `{{c1:…}}` with one colon), and a deletion whose hint is
the text it hides. Each is reported once per item, as `srl: warning:
COLLECTION: item ID: message`, in the order of the items. `srl check` knows
only the `qa` kind: it doesn't look at the fields of items of kind
programs, and a source program reports what it finds as problems of
`read` (see [sources.md](sources.md), "Source programs").
