# Ideas for things built on srl

This is a guide, not part of the specification (see
[overview.md](../overview.md), "Specification, guides and examples"). It
records ideas for programs and workflows that would use `srl` as it is,
through its commands and formats, so they are not lost, not as promises.
Ideas that would change `srl` itself are in [ideas.md](../ideas.md).

## Agent workflows

- **Brain-dump recall.** "Write everything you know about Rust ownership." An
  LLM compares the answer with the items of that topic and records a review
  for each card you recalled or missed. One prompt reviews many cards.
- **Socratic repair of leeches.** After repeated lapses, a short dialogue looks
  for where your understanding breaks, then proposes a rewrite of the item or a
  new draft item for the misconception.
- **Error classification.** On a wrong answer, an LLM labels the error and a
  fixed rule decides what to do: a slip needs nothing, confusion with another
  item adds an item that contrasts the two, a missing prerequisite points to
  the item that should be studied first. Needs the answer you gave, which
  the log doesn't keep, so the program keeps its own record.
- **Synthesis questions.** One question that needs two or three due items from
  different topics, written as a draft item of its own.
- **Contextual questions.** Questions set in your own projects and interests,
  using a personal context file.
- **Language practice at "i+1".** Sentences using only vocabulary you already
  know (`srl find in:vocab is:mature`) plus one new item.
- **Teach-back.** You explain a note to a simulated confused student, or write
  the question yourself, and an LLM points out what was missing.
- **Stale questions.** Compare an item with the note it asks about (its
  context) and propose an edit when the note changed.
- **Code exercises checked by tests.** An agent writes an exercise, runs your
  solution in a sandbox and records the rating.

## Kinds

### Questions written by an LLM

A kind program (see [cards.md](../cards.md), "Kind programs") whose card
is written anew by an LLM every time it is shown.
[examples/kind-llm-generated/](../../examples/kind-llm-generated/) is
one:

```xml
<item id="q8w2e5" kind="llm-generated" see="japanese/grammar/wo-mono-tomo-sezu.md">
  <PROMPT>
    Ask me to use 〜をものともせず in a new sentence about everyday
    work. The answer is a model sentence and its translation.
  </PROMPT>
</item>
```

- `validate` checks that the item has exactly one field, `PROMPT`, and
  `groups` gives `{"groups": [[null]]}`: one card, with the item's ID
  `q8w2e5`. No call to the LLM.
- `make` sends `PROMPT`, and the item's context (the note about
  〜をものともせず), to an LLM API, and prints the question it wrote as
  `prompt`, and the answer it wrote. A new card
  each time, under the same ID.

Each part of `srl` already allows this:

- **Scheduling** sees one card, `q8w2e5`, with one memory state: how well
  you can use 〜をものともせず, asked a different way each time. Different
  content under one ID is the kind's choice; `srl` never compares content.
- **Prompt and answer match**, because they come out of the same `make`
  call, and `srl next --json` gives both at once. A frontend holds the
  card it got; it never asks for it again.
- **Reviews record only the card ID** (and `hash`, of the item's kind and fields), so
  a card that changes doesn't affect the log. What was actually asked is
  not in the log. A program that wants it keeps its own record.
- **A failing API stops studying:** `srl next` fails with the reason,
  every time, until the API works again or you suspend the card. A slow
  one is stopped after `card_timeout`, and fails too.
- **Cost:** one LLM call per card shown, and none for every other command,
  because `validate` and `groups` don't call the LLM. `srl cards` asks the LLM for every
  card it prints. The program may cache answers by item ID and study day,
  so the card stays the same for a day if you prefer that.

## Frontends

- **Confidence calibration.** Rate your confidence before answering, and track
  how well confidence predicts correctness.

## Importing

- **Import from Anki.** The cloze syntax is Anki's, so a note type with a
  front, a back and cloze deletions maps to `qa` items directly. An
  importer creates a collection with `srl create` and writes them with
  `srl add`.

## Analysis

- **How well an agent's judgment agrees with yours**, by having it rate
  answers you also rated yourself.

## Creation time

Uses of an item's `created` (see [items.md](../items.md), "Creation")
built on `srl` as it is, each marked **Important** or **Enhancement** as
in [ideas.md](../ideas.md), "Creation time", which lists the uses that
would change `srl`.

- **Important: giving old items a `created`.** Items written before
  `created` existed have none, and `srl` never gives one to an item that
  exists. A script could give each a date through `srl show --json` and
  `srl edit --stdin`: the day its line or element first appears in the
  history of a store kept with git (`git log --follow --reverse` on its
  collection, looking for its ID), or else the study day of its cards'
  first review (`srl log id:ID --json`), which is later than its
  creation but close to it.
- **Enhancement: keeping the dates of an import.** An importer gives each
  item the `created` of what it imports, which `srl add` keeps: an
  Anki note's ID is the time it was created, in milliseconds.
- **Enhancement: `srl-web`** could filter and sort its card browser by
  `created`, once there is a selector for it, and show the items created
  each day beside the reviews in its Activity view.
- **Enhancement: `srl-tui`** could show `created` with a card, as
  `srl-web`'s details do.
