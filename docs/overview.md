# srl — overview

`srl` is a spaced repetition system for the command line. Questions and
answers are kept as data, in structured files of the store (JSONL, JSON or
XML) or by programs of your choice, each naming the study notes it asks
about; `srl` turns them into **cards**, records how well you answered, and
schedules each card for review with the FSRS algorithm.

This document explains the main ideas. Each area has its own detailed
document, listed at the end.

## The idea

`srl` is two things, and nothing else:

1. **A data layer, and a CLI to work with it.** A store is your items,
   your study notes, and a log of reviews. Every command reads or changes that
   data: adding, finding and editing items, accepting drafts, suspending,
   resetting, checking, analyzing. Scheduling is part of the data layer
   too: a card's memory state is computed from the log.
2. **One fixed mapping from that data to frontends.** `srl next --json`
   turns the store into one card ready to show, with its schedule, kind and
   context. This is the **frontend contract** (see
   [frontends.md](frontends.md)), which every frontend reads. The rating
   goes back with `srl review`, an ordinary command of the data layer: it
   takes a card ID and a rating, nothing that belongs to frontends.

Studying happens in a **frontend**: a separate program of your choice that
reads the frontend contract and records ratings, such as the web viewer or
the terminal frontend in this repository's `examples/`. Frontends,
scripts and every other tool are built on top of the CLI, outside `srl`.
No part of `srl` depends on a frontend, on any program built on it, or on
any particular note-taking app.

## Goals

- **Long-term retention.** Spacing and repetition are the point; everything
  else serves them.
- **Questions are data, notes are notes.** Items are kept in structured
  collections, written by frontends, agents, importers and generators, or
  by hand in a format made for it. Your study notes hold no items: each
  item names the note it asks about with `see`, and that note is its
  context. A note is any file, usually Markdown, and `srl` never changes
  it.
- **Plain text.** All data can be read with `cat`, searched with `grep`,
  edited in any editor and versioned with git, unless you choose a source
  program that keeps it otherwise.
- **All of the data through the CLI.** A person can read and change
  everything in a store with the CLI. Studying goes through a frontend,
  which is a separate program; frontends, scripts and other tools build
  on the same commands.
- **Predictable behaviour.** Every rule is simple enough to state in one
  sentence. Where a smarter rule would be possible, `srl` picks the simple one
  and accepts the trade-off.

## Non-goals

- `srl` is not tied to Obsidian or any other app. Notes are files of any
  format, which `srl` reads only to give them as context.
- `srl` doesn't keep items in Markdown. A source program may, as it may
  keep them anywhere, but `srl` offers nothing for it, such as hiding the
  items of a note shown as context.
- `srl` itself calls no service: no server, no account, no network. It works
  offline, and contains nothing that judges answers.
- `srl` is not a sync service or a multi-user system.
- `srl` is not a frontend or an editor, and does not launch other programs
  for you. The exceptions are the programs you name in
  `.srl/config.toml`: kind programs, which `srl` runs to turn items into
  cards, and source programs, which it runs to read and write items kept
  their own way.

## Principles

1. **The store is the database, and it is made of text files.** Items come
   from the store's sources, which by default are structured files of the
   store, and reviews are lines in JSONL files. A SQLite index exists only
   as a cache that can be deleted at any time.
2. **People and programs are equal.** Anything a script or any other
   program can do with `srl`, a person can also do with the same commands.
3. **The CLI is the API.** Every command is non-interactive, with JSON
   output. There is no separate interface for scripts or other programs.
4. **Flat rules.** One simple, predictable rule per decision. No weights, no
   adaptive policies, no hidden state.
5. **Small fixed contracts.** A handful of formats are rigid so that the
   programs around them can vary freely.
6. **Fail loudly.** No error is swallowed. Every failure is reported on
   standard error, saying what to do about it. `srl` never quietly
   substitutes a guess or a default for something that went wrong, and a
   an error in any source stops every command that reads items until it is
   fixed.

## The pieces

```
 Your study folder (the store): the data layer
 ┌──────────────────────────────────────────────────────────────────────┐
 │   **/*.jsonl, *.xml  collections: items only (the default source)    │
 │   **/*.md, *.txt     your notes, which items name with `see`         │
 │   (a program's)      items kept by a source program, wherever it is  │
 │   .srl/config.toml   configuration                                   │
 │   .srl/log/*.jsonl   append-only review events                       │
 └──────────────────────────────────────────────────────────────────────┘
          │ item                                  ▲ review event
          ▼                                       │
   Kind ─────────────► Card ──► srl next --json   srl review
   qa, or a program             └─ frontend ──┘   │
                                    contract      │
                                          │       ▲
                                          ▼       │ rating
                                  Frontends (outside srl): terminal,
                                  web, scripts, …
```

## Glossary

| Term | Meaning |
|---|---|
| **Store** | A folder with a `.srl/` folder in it, which holds the configuration, the log and caches, and your files: collections of items and study notes. |
| **Source** | A place items come from and are written back to, named in `.srl/config.toml`: by default, `items`, the structured files of the store. Each has the driver `filesystem`, or is a source program that keeps items its own way. |
| **Collection** | A group of items of a source, named by its source, and by that name everywhere: for the `filesystem` source, a file of items, named by its path; for a program, whatever it groups items in, such as a table. |
| **Note** | A file of study material, which items name with `see` as their context: any file `[context]` of `.srl/config.toml` allows, by default Markdown and text files. Notes hold no items. |
| **Item** | A question kept in a collection: header entries (`id`, `kind`, `see`, `draft`, `created`) and fields such as `Q` and `A`, as a JSON object in a JSONL or JSON collection, as an `<item>` element in an XML collection, and as a JSON object to and from a source program. It has an ID, and gives one or more cards. |
| **Format** | How items are written in a collection file of the `filesystem` source, by its extension: JSONL, JSON or XML. |
| **Kind** | How an item's fields become cards. `qa`, a question and an answer with optional cloze deletions, is built in and the default; any other kind is a program named in `.srl/config.toml`. A kind also decides which of an item's cards are siblings, and describes its fields (`srl kinds`). |
| **Card** | One question, ready to show: an ID, a prompt, and, when the kind gives them, the prompt as revealed with the answer and an answer. It is the unit that gets scheduled: every card has its own memory state. Cards are produced on demand and are not stored. |
| **Context** | The note an item names with `see`, which frontends show after the answer of its cards. An item without `see` has none: a collection is data, never context. |
| **Rating** | How well you knew a card, from 1 (Again) to 4 (Easy). Always given by whoever records the review, a person or a program acting for them, never computed by `srl`. |
| **Frontend** | A program outside `srl` that shows cards to a person and records the ratings: it reads cards through the frontend contract and records ratings with `srl review`. `srl` has none built in. |
| **Review event** | One line in the log: this card was rated this way, at this time. |
| **Selector** | A short filter expression that picks cards, such as `in:grammar is:due`. |
| **Memory state** | What FSRS knows about a card (stability, difficulty, due date). Always computed from the log, never stored as truth. |

## The life of a review

1. You add an item to a collection, such as `japanese/grammar.jsonl`: a
   question, an answer, and the note it asks about, with `srl add`, a
   frontend, an agent, or by hand. It has an ID: `srl add` makes one, and
   by hand you write one yourself.
2. A frontend runs `srl next in:grammar --json`, which replays the log
   through FSRS, finds the most overdue card matching the selector, and
   prints it with its context.
3. The frontend shows the card's prompt. When you're ready, it reveals the
   prompt (the blanks of a cloze filled in) and shows the answer and the
   context: the note the item names with `see`.
4. You rate yourself from 1 (Again) to 4 (Easy).
5. The frontend runs `srl review`, which appends a review event to the
   log. The card's next due date follows from replaying the log again.

The item's text can be changed at any time, and the item can be moved to
another collection. A card's identity is its ID, so edits never affect its
schedule.

## The contracts

These seven formats are fixed, because everything else depends on them:

| Contract | Joins | Document |
|---|---|---|
| **Item object** | Authors (scripts, imports), sources and everything that reads items; `srl add`, `srl edit` and `srl show --json` | [items.md](items.md), "The item object" |
| **Collection formats** | Authors (you, scripts, imports) and the `filesystem` source, which reads and writes collection files | [formats.md](formats.md) |
| **Card** | Kinds and everything that shows a card | [cards.md](cards.md) |
| **Frontend contract** | `srl` and frontends: `srl next --json` | [frontends.md](frontends.md) |
| **Review event** | `srl review` and the scheduler or any analysis | [log.md](log.md) |
| **Selector** | People, scripts and other programs, and every command that picks cards | [selectors.md](selectors.md) |
| **Source program calls** | `srl` and source programs: `describe`, `accepts`, `collections`, `read`, `write` | [sources.md](sources.md), "Source programs" |

When something new needs more than a contract offers, the contract is extended
for everyone, deliberately. Individual programs never invent private
extensions.

## What is fixed and what is pluggable

| Fixed (in the core) | Pluggable (outside the core) |
|---|---|
| Store layout, sources, the `filesystem` driver and its formats, the `qa` kind | Frontends (terminal, web, ambient, …) |
| Card format, frontend contract | Importers, generators and other tools that write items |
| Review event format, FSRS scheduling, the sibling rule | Judging answers: by you, or by a program you choose |
| Selector language | Writing notes and items: by hand or by program |
| CLI commands and their JSON output | Scripts and tools that run the CLI |
| How kind programs are called | Kind programs: every kind but `qa` |
| How source programs are called | Source programs: every source that isn't the `filesystem` driver, such as a database, or items written in Markdown |

## Where other programs fit

Outside. An importer, a generator, a frontend or an LLM agent operates the
CLI, the same way a person does: it writes new items (as
drafts, until you accept them), shows cards and records ratings, or
analyzes your log. Programs that need more, such as a network service,
bring it themselves. See [guides/frontends.md](guides/frontends.md) and
[guides/agents.md](guides/agents.md) for two kinds of such programs.

## Specification, guides and examples

What is written about `srl` lives in one of three places, by one rule: **is
it what `srl` is and does, or something done with it?**

- **The specification**, the documents directly in `docs/`: `srl`'s data,
  its commands, its contracts, the reasons for them, ideas for changing
  them, and how the implementation is written. Something belongs here if
  changing it changes what `srl` stores, accepts or prints, or how it is
  built. The specification never depends on a guide or an example.
- **Guides**, in `docs/guides/`: ways of using `srl` and of building on it,
  such as writing a frontend or operating `srl` with an agent, and ideas
  for such things. They are not part of the specification: they use its
  commands and formats like any other program would, and are updated when
  the specification changes.
- **Examples**, in the repository's `examples/`: programs and files built
  on `srl`, to run, copy and change. `examples/README.md` lists them:
  - `examples/kind-ja-words/`: a kind program, one card per marked word
    of a Japanese sentence (see [cards.md](cards.md), "Kind programs",
    and [guides/kind-programs.md](guides/kind-programs.md)).
  - `examples/kind-llm-generated/`: a kind program whose card an LLM
    writes anew each time it is shown.
  - `examples/agents/`: a system prompt and skills that turn an LLM agent
    into a guide to `srl` (see [guides/agents.md](guides/agents.md)).
  - `examples/python-frontend/`: `srl-tui`, a study frontend for the
    terminal in Python with Rich (see
    [guides/frontends.md](guides/frontends.md)).
  - `examples/web-frontend/`: `srl-web`, the web viewer, with a local
    server and a React page, a card browser that shows any card
    without studying it, and a form that adds items (see
    [guides/frontends.md](guides/frontends.md)).
  - `examples/nushell/`: `srl.nu`, a Nushell module that gives `srl`'s data
    as Nushell tables and records, without `--json`.
  - `examples/source-tinydb/`: a source program that keeps items in a
    TinyDB database (see [sources.md](sources.md), "Source programs").
  - `examples/screenshots/`: screenshots of `srl-tui` and `srl-web`, with
    a demo store and the scripts that take them; its `SKILL.md` tells an
    agent how to take new ones.

A guide says how to use or build something; an example is the thing itself.

The details of an example (its options, keys, internals) are in its own
README, not in `docs/`.

The rules for examples:

- **`srl` never depends on an example.** Delete `examples/` and `srl`
  builds, tests and runs exactly as it did. Nothing in it is built, tested
  or installed with `srl`.
- **An example may be anything**: a program of its own, a script, or files
  to give another program, such as prompts.
- **The rules for `srl`'s code don't apply to it**, including platform
  independence. An example that works on some platforms only says so in a
  comment at its top.
- **An example follows the specification.** It is written against the
  same commands and formats as anything else built on `srl`, and is updated
  when they change.

## Documents

The specification:

| Document | Contents |
|---|---|
| [store.md](store.md) | Store layout, how a store is found, configuration, the index cache |
| [sources.md](sources.md) | Sources of items: drivers, collections, what every source does, source programs |
| [items.md](items.md) | Items, whatever their source: header entries, fields, IDs, status, context, how `srl` changes items, errors, the item object |
| [formats.md](formats.md) | The collections of the `filesystem` source: which files they are, their formats (JSONL, JSON, XML), how `srl` writes to them |
| [cards.md](cards.md) | The `qa` kind, cloze deletions, kind programs and groups of siblings, card IDs, the card format and its text formatting |
| [scheduling.md](scheduling.md) | Ratings, FSRS, days, choosing the next card, siblings, new-card limits, schedule, leeches |
| [log.md](log.md) | The review log and its events |
| [selectors.md](selectors.md) | The selector language |
| [cli.md](cli.md) | Command conventions and the command reference |
| [frontends.md](frontends.md) | The frontend contract: what `srl next --json` gives, the loop every frontend runs, rendering |
| [rationale.md](rationale.md) | Why the main decisions were made |
| [ideas.md](ideas.md) | Changes to `srl` not specified yet |
| [audit.md](audit.md) | Known problems with the specification, structure and scope, not fixed yet |
| [rust.md](rust.md) | How the Rust implementation is organized and written |

Guides, not part of the specification:

| Document | Contents |
|---|---|
| [guides/frontends.md](guides/frontends.md) | Writing a frontend, and the example frontends |
| [guides/kind-programs.md](guides/kind-programs.md) | Writing a kind program that stays fast with a large dictionary, a database or a web service |
| [guides/agents.md](guides/agents.md) | Operating `srl` with an LLM agent, with agi as the example |
| [guides/ideas.md](guides/ideas.md) | Ideas for programs and workflows built on `srl` |

## Open questions

What the specification has not settled yet comes in four kinds, each kept
in one place:

- **Design decisions still to take** are notes marked **TODO (design):**
  where the specification touches them. The main ones are listed below.
- **Platform gaps** are notes marked **TODO (platform):** in the document
  they concern, with a matching `TODO(platform):` comment in the code. The
  table in [rust.md](rust.md), "Platform independence", lists them all.
- **Ideas** that may be built later, without being promised, are in
  [ideas.md](ideas.md) when they would change `srl`, and in
  [guides/ideas.md](guides/ideas.md) when they would be built on top.
- **Known problems** with what is already specified (contradictions,
  brittle designs, drift between the vision and the documents) are in
  [audit.md](audit.md), each rated and with ways to fix it. A finding is
  removed in the same piece of work that fixes it.

`grep -rn 'TODO (design)\|TODO (platform)\|TODO(platform)' docs crates`
finds every marked note.

Main design decisions still to take:

- **Other ways to run kind programs.** Today every call is a batch, one
  process per call whose answers aren't kept. Other modes, chosen by a
  program's author and set by the user in `[kinds]`, are postponed: one
  item per process, to make programs easier to write, and an HTTP server
  kept running by a daemon of the store, for programs that are slow to
  start ([cards.md](cards.md), "How srl calls them";
  [ideas.md](ideas.md), "Kind programs").
- **Media in cards (audio, images) and furigana markup.** Today card text is
  Markdown with `==highlight==` only ([cards.md](cards.md), "Text
  formatting").
- **Making strictness less annoying.** Today every error in a source stops
  every command that reads items ([items.md](items.md), "Errors"), and a
  card its kind program can't make stops `srl next`
  ([cli.md](cli.md), "Studying"). That stays the rule: `srl` never works
  with broken data. More configuration and tools are wanted so that it
  gets in the way less, a combination of: health checks that troubleshoot
  a store and say what to fix; more checks in `srl check` that find
  problems before studying does, such as a card that can't be made; and
  settings that turn some errors into warnings. How is not decided.
