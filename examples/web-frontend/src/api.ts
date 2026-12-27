// The server's API (server/server.js).

// A card (docs/cards.md, "Format") with its item's kind, collection and context:
// what /api/card gives the card browser.
export type ShownCard = {
  id: string;
  prompt: string;
  prompt_revealed: string | null;
  answer: string | null;
  kind: string;
  collection: string;
  // The note the item names as its context, and the note's text: null when
  // it is not UTF-8 or holds nothing but blank space.
  see: string | null;
  context: string | null;
};

// What `srl next --json` prints (docs/frontends.md, "What a frontend gets"):
// the same, with where the card is in its schedule and whether it is a leech.
export type Card = ShownCard & { schedule: 'new' | 'due'; leech: boolean };

// The counts of today's study day (api.today).
export type Today = { reviewed: number; new: number; again: number };

// The [schedule] of the store's configuration, as srl config --json gives
// it (docs/cli.md, "Store"): every key with the value in use, its default
// when config.toml leaves it out, and the 21 weights FSRS uses: its defaults
// when it has none, those of an older FSRS filled in (docs/store.md,
// "Configuration").
export type Schedule = {
  desired_retention: number;
  day_starts_at: number;
  new_per_day: number;
  max_skip: number;
  leech_lapses: number;
  mature_days: number;
  weights: number[];
};

// The counts of one study day, as srl stats --days gives them
// (docs/cli.md, "Analysis"): its reviews, the first reviews of new cards
// among them, and those rated Again.
export type DayCounts = { day: string; reviews: number; new: number; again: number };

// The study days of a selector's cards (api.activity), how many cards it
// matches and how many of them are new: never reviewed since their last
// reset. Drafts and suspended cards count too unless the selector leaves
// them out, as srl stats counts them.
export type ActivityCounts = { days: DayCounts[]; cards: number; new: number };

// A card as `srl find --json` lists it (docs/cli.md, "Items and cards"),
// with the first line of its item's first field.
export type FoundCard = {
  id: string;
  item: string;
  collection: string;
  source: string;
  status: 'active' | 'draft' | 'suspended';
  schedule: 'new' | 'due' | 'young' | 'mature';
  leech: boolean;
  due: string | null;
  // Why the card is suspended, if it was suspended with a reason.
  suspend_reason: string | null;
  // The study day it is active again, if it was suspended for some days.
  suspend_end: string | null;
  kind: string;
  see: string | null;
  // When its item was created, as written (docs/items.md, "Creation"), if
  // it says.
  created: string | null;
  excerpt: string;
};

export type Rating = 1 | 2 | 3 | 4;

// An event of the log, as stored (docs/log.md, "Events").
export type LogEvent = { t: string } & (
  | { type: 'review'; card: string; rating: Rating; hash: string }
  | { type: 'reset'; card: string }
  | { type: 'suspend'; card: string; reason: string | null; days: number | null }
  | { type: 'unsuspend'; card: string }
);

// A kind as `srl kinds --json` describes it (docs/cards.md, "Describing a
// kind"): what it is for, and its fields, each with its label for people
// if the kind gives one.
export type KindDescription = {
  name: string;
  description: string;
  fields: FieldDescription[];
};

export type FieldDescription = { name: string; label: string | null; description: string };

// What a field is shown as: its label, or its name when it has none.
export const fieldLabel = (field: FieldDescription) => field.label ?? field.name;


// A collection as `srl collections --json` lists it (docs/cli.md, "Store"):
// its name, which collection: takes.
export type Collection = { name: string };

// An item object for `srl add --stdin` (docs/items.md, "The item object"): its header
// entries kind, see and draft, and its fields. srl add gives it created.
export type NewItem = Record<string, string | boolean>;

// How the --on-change program's last run went: error is what it printed to
// stderr, or null when it succeeded. busy is true until every change so far
// has had its run.
export type OnChangeStatus = { busy: boolean; last: { seq: number; error: string | null } | null };

// The LLM srl-web chats with, as --chat-provider and --chat-model name it.
export type ChatModel = { provider: string; model: string };

// A message of a chat, as OpenAI's chat completions take it.
export type ChatMessage = { role: 'user' | 'assistant'; content: string };

// Called after each change the page makes to the store.
const changeListeners = new Set<() => void>();

// Calls LISTENER after each change the page makes to the store: a review, a
// suspension, an item added or edited. Returns a function that stops it.
export function onStoreChange(listener: () => void) {
  changeListeners.add(listener);
  return () => {
    changeListeners.delete(listener);
  };
}

// Calls the route, then the change listeners.
async function change<T>(path: string, body: object): Promise<T> {
  const value = await call<T>(path, body);
  changeListeners.forEach((listener) => listener());
  return value;
}

async function call<T>(path: string, body?: object, signal?: AbortSignal): Promise<T> {
  const response = await fetch(
    path,
    body === undefined
      ? { signal }
      : {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify(body),
          signal,
        },
  );
  const value = await response.json().catch(() => ({}));
  if (!response.ok) {
    throw new Error(value.error ?? `${path} failed with status ${response.status}`);
  }
  return value as T;
}

export const api = {
  // Whether srl-web was started with --on-change.
  hasOnChange: async () => (await call<{ on_change: boolean }>('/api/config')).on_change,
  // The LLM to chat with, or null when srl-web was started without one.
  chatModel: async () => (await call<{ chat: ChatModel | null }>('/api/config')).chat,
  // Sends the chat and calls ON_TEXT with each piece of the answer as it
  // comes. Aborting SIGNAL stops it.
  chat: async (messages: ChatMessage[], signal: AbortSignal, onText: (text: string) => void) => {
    const response = await fetch('/api/chat', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ messages }),
      signal,
    });
    if (!response.ok || !response.body) {
      const value = await response.json().catch(() => ({}));
      throw new Error(value.error ?? `/api/chat failed with status ${response.status}`);
    }
    // A JSON object per line: { text }, or { error } last.
    const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
    let pending = '';
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      pending += value;
      const lines = pending.split('\n');
      pending = lines.pop()!;
      for (const line of lines.filter((l) => l.trim() !== '')) {
        const piece: { text?: string; error?: string } = JSON.parse(line);
        if (piece.error !== undefined) throw new Error(piece.error);
        onText(piece.text ?? '');
      }
    }
  },
  onChangeStatus: () => call<OnChangeStatus>('/api/on-change'),
  next: async (selector: string, signal: AbortSignal) =>
    (await call<{ card: Card | null }>(`/api/next?${new URLSearchParams({ sel: selector })}`, undefined, signal)).card,
  review: (card: string, rating: Rating) => change<object>('/api/review', { card, rating }),
  // An empty REASON is no reason; null DAYS is until the card is unsuspended.
  suspend: (card: string, reason: string, days: number | null) =>
    change<object>('/api/suspend', { card, reason, days }),
  // Today's reviews of every card, the new cards and the Again ratings
  // among them, as srl stats --json counts them: none in a store with no card.
  today: async (): Promise<Today> => {
    const { stats } = await call<{ stats: { reviews_today: number; new_today: number; again_today: number } | null }>(
      '/api/stats',
    );
    return { reviewed: stats?.reviews_today ?? 0, new: stats?.new_today ?? 0, again: stats?.again_today ?? 0 };
  },
  // The scheduling settings in use.
  schedule: async () => (await call<{ config: { schedule: Schedule } }>('/api/store-config')).config.schedule,
  // The counts of each of the last DAYS study days of SELECTOR's cards,
  // oldest first, how many cards it matches and how many of them are new,
  // or null when it matches no card.
  activity: async (selector: string, days: number): Promise<ActivityCounts | null> => {
    const { stats } = await call<{ stats: { days: DayCounts[]; cards: number; schedule: { new: number } } | null }>(
      `/api/stats?${new URLSearchParams({ sel: selector, days: String(days) })}`,
    );
    return stats && { days: stats.days, cards: stats.cards, new: stats.schedule.new };
  },
  find: async (selector: string) =>
    (await call<{ cards: FoundCard[] }>(`/api/find?${new URLSearchParams({ sel: selector })}`)).cards,
  // Makes the card, running its kind program. Aborting SIGNAL stops srl.
  card: async (id: string, signal: AbortSignal) =>
    (await call<{ card: ShownCard }>(`/api/card?${new URLSearchParams({ id })}`, undefined, signal)).card,
  // The card's log events, in log order. Aborting SIGNAL stops srl.
  log: async (id: string, signal: AbortSignal) =>
    (await call<{ events: LogEvent[] }>(`/api/log?${new URLSearchParams({ id })}`, undefined, signal)).events,
  kinds: async () => (await call<{ kinds: KindDescription[] }>('/api/kinds')).kinds,
  collections: async () => (await call<{ collections: Collection[] }>('/api/collections')).collections,
  // The names of the sources, as srl sources --json gives them.
  sources: async () => (await call<{ sources: string[] }>('/api/sources')).sources,
  // The notes: the files an item may name with `see`, as its context.
  notes: async () => (await call<{ notes: string[] }>('/api/notes')).notes,
  // The item as its source would add it to COLLECTION, adding nothing. For
  // a new COLLECTION (fresh), only its name is checked, and the text is the
  // collection and the source srl would create it in.
  check: async (collection: string, item: NewItem) =>
    await call<{ text: string; fresh: boolean }>('/api/add', { collection, item, dry_run: true }),
  // Adds the item to COLLECTION, created first if it is new, and gives its
  // new IDs.
  add: async (collection: string, item: NewItem) =>
    (await change<{ ids: string[] }>('/api/add', { collection, item })).ids,
  // The item of ID as srl show --json prints it: its entries, fields and the
  // keys only srl gives, which srl edit ignores.
  item: async (id: string) =>
    (await call<{ item: Record<string, unknown> }>(`/api/item?${new URLSearchParams({ id })}`)).item,
  // Replaces the item of the object's id with it, whatever its source.
  edit: async (item: Record<string, unknown>) => (await change<{ ids: string[] }>('/api/edit', { item })).ids,
};
