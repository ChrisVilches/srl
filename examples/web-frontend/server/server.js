// The local server: a JSON API over the srl CLI, and the built frontend.
//
// Every API route but /api/config, /api/on-change and /api/chat runs srl commands. There is no
// SRS logic here: scheduling belongs to srl (see docs/frontends.md).
//
//   GET  /api/config       nothing                     → { on_change, chat }: chat
//                                                        is { provider, model }, or
//                                                        null without --chat-provider
//   GET  /api/next?sel=…   srl next SEL --json         → { card } or { card: null }
//   POST /api/review       srl review CARD --rating N  ← { card, rating }
//   POST /api/suspend      srl suspend id:CARD --reason REASON [--days N]
//                                                      ← { card, reason?, days? }
//   GET  /api/stats?sel=…&days=N
//                          srl stats SEL --json [--days N]
//                                                      → { stats } or, with no
//                                                        card, { stats: null }
//   GET  /api/store-config srl config --json           → { config }
//
// The filters, which write a selector from menus, also read /api/kinds and
// /api/collections (below):
//
//   GET  /api/sources      srl sources --json          → { sources: [name…] }
//
// The card browser, which shows any card without studying it:
//
//   GET  /api/find?sel=…   srl find SEL --json, then srl show ITEMS --json
//                          --no-context for each item's kind and first field
//                                                      → { cards: [found…] }
//   GET  /api/card?id=…    srl cards ID --json and srl show ID --json
//                                                      → { card }
//   GET  /api/log?id=…     srl log id:ID --json        → { events: [event…] }
//
// /api/next and /api/card make the card, so a kind program runs and may take
// a while (an LLM, say). When the page stops waiting, srl is killed, and
// stops the kind program with it (docs/cards.md, "Stopping a program").
//
// Adding items, one at a time:
//
//   GET  /api/kinds        srl kinds --json            → { kinds: [kind…] }
//   GET  /api/collections  srl collections --json      → { collections: [{ name }…] }
//   GET  /api/notes        srl notes --json            → { notes: [path…] }
//   POST /api/add          srl add COLLECTION --stdin [--dry-run], with ITEM as its
//                          one line                    ← { collection, item, dry_run }
//                                                      → { ids } or, with
//                                                        dry_run, { text, fresh }
//                          A COLLECTION srl collections doesn't list is new: srl
//                          create COLLECTION makes it first; with dry_run, srl
//                          create --dry-run only checks its name, and gives its
//                          source as text, with fresh true.
//
// Editing an item, of any source:
//
//   GET  /api/item?id=ID   srl show ID --json --no-context → { item }
//   POST /api/edit         srl edit --stdin, with ITEM as its one line
//                                                      ← { item } → { ids }
//
// With --on-change, the program runs after each change srl-web makes to the
// store (review, suspend, add without dry_run; see on-change.js):
//
//   GET  /api/on-change    nothing                     → { busy, last }: last
//                                                        is { seq, error } or
//                                                        null before any run
//
// With --chat-provider, chatting about a card with an LLM (see chat.js):
//
//   POST /api/chat         the API's chat completions  ← { messages }
//                                                      → { text } per line, as the
//                                                        answer comes, and { error }
//                                                        last if the API fails then
//
// Errors are { error: MESSAGE } with status 400 (bad request) or 500 (srl
// failed), MESSAGE being srl's own message when it comes from srl, or 502
// when the chat's API failed, with its message.

import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import { createServer } from 'node:http';
import path from 'node:path';

import { ChatError, checkMessages, streamChat } from './chat.js';
import { createOnChange } from './on-change.js';
import { SrlError, runSrl } from './srl.js';

// How many item IDs to give one srl show, so that its command line stays
// short enough everywhere (Windows allows about 32,000 characters).
const SHOW_BATCH = 500;

const CONTENT_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.json': 'application/json',
  '.webmanifest': 'application/manifest+json',
  '.woff2': 'font/woff2',
};

// The longest POST body read, in characters: an item is far shorter.
const MAX_BODY = 1024 * 1024;

// Sent with every answer. The page runs only its own scripts and styles,
// can't be framed by another page (which could trick clicks into it), and
// sends no Referer when a link in a card or context is followed. Style
// attributes are allowed for the alignment of table columns. Images may
// come from anywhere, since an item's Markdown can show any.
const SECURITY_HEADERS = {
  'content-security-policy':
    "default-src 'self'; script-src 'self'; style-src 'self'; style-src-attr 'unsafe-inline'; " +
    "img-src * data:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
  'x-content-type-options': 'nosniff',
  'x-frame-options': 'DENY',
  'referrer-policy': 'no-referrer',
};

class BadRequest extends Error {}

// What a route returns when it has written its answer itself, as a stream.
const STREAMED = Symbol('streamed');

// Creates the server. DIR is the store passed to srl as --dir (or
// undefined, to let srl find it), STATIC_DIR the built frontend, or
// undefined to serve the API only (as in development, where Vite serves the
// frontend), ON_CHANGE the program to run after each change, or
// undefined, and CHAT the chat's settings (chatSettings in chat.js), or
// null to leave it out. The selector is the page's own, kept in its address.
export function createSrlServer({ dir, staticDir, onChange, chat = null }) {
  const srl = (args, input, signal) => runSrl(args, { dir, input, signal });
  const hook = onChange ? createOnChange(onChange, dir) : null;
  // Called once srl has made a change.
  const changed = () => hook?.changed();

  const routes = {
    'GET /api/config': async () => ({
      on_change: hook !== null,
      chat: chat && { provider: chat.name, model: chat.model },
    }),

    'GET /api/on-change': async () => hook?.status() ?? { busy: false, last: null },

    'GET /api/next': async (url, _body, signal) => {
      const { found, stdout } = await srl(['next', '--json', ...selectorArgs(url)], undefined, signal);
      return { card: found ? JSON.parse(stdout) : null };
    },

    'POST /api/review': async (_url, body) => {
      if (![1, 2, 3, 4].includes(body.rating)) {
        throw new BadRequest('rating must be 1, 2, 3 or 4');
      }
      await srl(['review', requireId(body.card), `--rating=${body.rating}`]);
      changed();
      return {};
    },

    // An empty or missing reason is no reason; null or missing days is
    // until the card is unsuspended.
    'POST /api/suspend': async (_url, body) => {
      const reason = body.reason ?? '';
      if (typeof reason !== 'string') {
        throw new BadRequest('reason must be text');
      }
      const days = body.days ?? null;
      if (days !== null && !(Number.isInteger(days) && days >= 1 && days <= 36500)) {
        throw new BadRequest('days must be a whole number from 1 to 36500');
      }
      const args = ['suspend', `id:${requireId(body.card)}`, `--reason=${reason}`];
      if (days !== null) args.push(`--days=${days}`);
      await srl(args);
      changed();
      return {};
    },

    // The store's configuration, every key with the value in use.
    'GET /api/store-config': async () => {
      const { stdout } = await srl(['config', '--json']);
      return { config: JSON.parse(stdout) };
    },

    // The statistics of the cards of the selector, every card without one,
    // with the counts of each of the last DAYS study days if given: null
    // when no card matches.
    'GET /api/stats': async (url) => {
      const days = url.searchParams.get('days');
      if (days !== null && !/^[1-9][0-9]*$/.test(days)) {
        throw new BadRequest('days must be a whole number from 1');
      }
      const daysArgs = days === null ? [] : [`--days=${days}`];
      const { found, stdout } = await srl(['stats', '--json', ...daysArgs, ...selectorArgs(url)]);
      return { stats: found ? JSON.parse(stdout) : null };
    },

    // Each card as srl find --json gives it, with the first line of its
    // item's first field, as srl find prints without --json.
    'GET /api/find': async (url) => {
      const { found, stdout } = await srl(['find', '--json', ...selectorArgs(url)]);
      const cards = found ? jsonLines(stdout) : [];
      const items = new Map();
      const itemIds = [...new Set(cards.map((card) => card.item))];
      for (let i = 0; i < itemIds.length; i += SHOW_BATCH) {
        const show = await srl(['show', '--json', '--no-context', ...itemIds.slice(i, i + SHOW_BATCH)]);
        for (const item of jsonLines(show.stdout)) {
          items.set(item.id, item);
        }
      }
      return {
        cards: cards.map((card) => {
          const item = items.get(card.item);
          // Field names are the item object's uppercase keys.
          const first = Object.entries(item).find(([key]) => /^[A-Z]/.test(key))?.[1] ?? '';
          return { ...card, excerpt: first.split('\n')[0] };
        }),
      };
    },

    // The card as srl cards --json makes it, with what srl next --json gives
    // around it but its schedule and leech, from its item.
    'GET /api/card': async (url, _body, signal) => {
      const id = requireId(url.searchParams.get('id'));
      const [cards, show] = await Promise.all([
        srl(['cards', '--json', id], undefined, signal),
        srl(['show', '--json', id], undefined, signal),
      ]);
      const card = jsonLines(cards.stdout).find((c) => c.id === id);
      if (!card) {
        throw new BadRequest(`${id} is not a card ID`);
      }
      const item = jsonLines(show.stdout)[0];
      return {
        card: {
          ...card,
          kind: item.kind,
          collection: item.collection,
          see: item.see,
          context: item.context,
        },
      };
    },

    // The card's log events, in log order. id: also matches the cards of an
    // item of that ID, so only the card's own are kept.
    'GET /api/log': async (url, _body, signal) => {
      const id = requireId(url.searchParams.get('id'));
      const { found, stdout } = await srl(['log', '--json', '--', `id:${id}`], undefined, signal);
      return { events: found ? jsonLines(stdout).filter((event) => event.card === id) : [] };
    },

    'GET /api/kinds': async () => ({ kinds: jsonLines((await srl(['kinds', '--json'])).stdout) }),

    'GET /api/collections': async () => {
      const { found, stdout } = await srl(['collections', '--json']);
      return {
        collections: found ? jsonLines(stdout).map((listed) => ({ name: listed.collection })) : [],
      };
    },

    // The names of the sources, which the filters offer for source:.
    'GET /api/sources': async () => ({
      sources: jsonLines((await srl(['sources', '--json'])).stdout).map((source) => source.name),
    }),

    // The notes: the files items may name with `see`, as their context.
    'GET /api/notes': async () => {
      const { found, stdout } = await srl(['notes', '--json']);
      return { notes: found ? jsonLines(stdout).map((note) => note.path) : [] };
    },

    // The item is passed to srl as it is: srl checks it, and the name of
    // the collection, given as `collection`. With dry_run, srl prints the item
    // as its source would add it, as written in its collection or a source
    // program's preview of it, and adds nothing.
    'POST /api/add': async (_url, body) => {
      if (typeof body.collection !== 'string' || body.collection === '') {
        throw new BadRequest('collection must be the name of a collection');
      }
      if (body.item === null || typeof body.item !== 'object' || Array.isArray(body.item)) {
        throw new BadRequest('item must be a JSON object');
      }
      const dryRun = body.dry_run === true;
      const dryRunFlag = dryRun ? ['--dry-run'] : [];
      // srl add only adds to a collection that exists, so a new one is
      // created first, in the source srl picks. A dry run can't add to a
      // collection it doesn't create, so it checks only the name: the item
      // is checked when it is added. The collection goes after `--`, so that
      // one starting with `-` is never read as an option.
      const listed = await srl(['collections', '--json']);
      const fresh = !(listed.found && jsonLines(listed.stdout).some((c) => c.collection === body.collection));
      if (fresh) {
        const created = await srl(['create', ...dryRunFlag, '--', body.collection]);
        if (dryRun) {
          return { text: created.stdout, fresh };
        }
      }
      const args = ['add', '--stdin', ...dryRunFlag, '--', body.collection];
      let added = false;
      try {
        const { stdout } = await srl(args, JSON.stringify(body.item) + '\n');
        added = true;
        return dryRun ? { text: stdout, fresh } : { ids: stdout.split('\n').filter((line) => line.trim() !== '') };
      } finally {
        // A collection created for an item srl then refused stays, empty: the
        // store changed all the same.
        if (!dryRun && (added || fresh)) {
          changed();
        }
      }
    },

    // The item of a card or item ID, as srl show --json prints it, to edit.
    'GET /api/item': async (url) => {
      const id = requireId(url.searchParams.get('id'));
      const { stdout } = await srl(['show', '--json', '--no-context', id]);
      return { item: jsonLines(stdout)[0] };
    },

    // The item, given whole, replaces the item of its id: srl checks it,
    // and its source writes it, whatever source that is.
    'POST /api/edit': async (_url, body) => {
      if (body.item === null || typeof body.item !== 'object' || Array.isArray(body.item)) {
        throw new BadRequest('item must be a JSON object');
      }
      const { stdout } = await srl(['edit', '--stdin'], JSON.stringify(body.item) + '\n');
      changed();
      return { ids: stdout.split('\n').filter((line) => line.trim() !== '') };
    },

    // The chat is sent on as it is, the card in its first message, and the
    // answer streamed back as it comes, a JSON object per line. Once it has
    // started, an error can only be told on a line of its own.
    'POST /api/chat': async (_url, body, signal, res) => {
      if (chat === null) {
        throw new BadRequest('srl-web was started without --chat-provider');
      }
      try {
        checkMessages(body.messages);
      } catch (error) {
        throw new BadRequest(error.message);
      }
      let started = false;
      const write = (value) => {
        if (!started) {
          // x-accel-buffering: nginx sends each piece on at once.
          res.writeHead(200, {
            'content-type': 'application/x-ndjson; charset=utf-8',
            'cache-control': 'no-store',
            'x-accel-buffering': 'no',
          });
          started = true;
        }
        res.write(JSON.stringify(value) + '\n');
      };
      try {
        await streamChat(chat, body.messages, signal, (text) => write({ text }));
      } catch (error) {
        if (!started || signal.aborted) throw error;
        write({ error: error instanceof ChatError ? error.message : `srl-web: ${error.message}` });
      }
      if (!started) {
        // An empty answer.
        write({ text: '' });
      }
      res.end();
      return STREAMED;
    },
  };

  return createServer(async (req, res) => {
    const url = new URL(req.url, 'http://localhost');
    // Aborted when the page stops waiting before the answer is sent.
    const abort = new AbortController();
    res.on('close', () => {
      if (!res.writableFinished) abort.abort();
    });
    for (const [name, value] of Object.entries(SECURITY_HEADERS)) {
      res.setHeader(name, value);
    }
    try {
      checkHost(req);
      if (url.pathname.startsWith('/api/')) {
        checkFetchSite(req);
        const route = routes[`${req.method} ${url.pathname}`];
        if (!route) {
          throw new BadRequest(`no route ${req.method} ${url.pathname}`);
        }
        const body = req.method === 'POST' ? await readJson(req) : undefined;
        const value = await route(url, body, abort.signal, res);
        if (value !== STREAMED) {
          sendJson(res, 200, value);
        }
      } else if (staticDir && req.method === 'GET') {
        await sendStatic(res, staticDir, url.pathname);
      } else {
        sendJson(res, 404, { error: 'not found' });
      }
    } catch (error) {
      if (abort.signal.aborted) {
        // Nobody is waiting for the answer.
      } else if (error instanceof BadRequest) {
        sendJson(res, 400, { error: error.message });
      } else if (error instanceof SrlError) {
        sendJson(res, 500, { error: error.message });
      } else if (error instanceof ChatError) {
        sendJson(res, 502, { error: error.message });
      } else {
        console.error(error);
        sendJson(res, 500, { error: `srl-web: ${error.message}` });
      }
    }
  });
}

// The selector goes after `--`, so that a term starting with `-` (a
// negation) is never read as an option. srl joins arguments with spaces, so
// the whole selector can be one argument.
function selectorArgs(url) {
  const selector = (url.searchParams.get('sel') ?? '').trim();
  return selector === '' ? [] : ['--', selector];
}

// srl prints JSON objects one per line.
function jsonLines(text) {
  return text
    .split('\n')
    .filter((line) => line.trim() !== '')
    .map((line) => JSON.parse(line));
}

// Card IDs are lowercase letters, digits, `-` and `.` (docs/cards.md).
function requireId(id) {
  if (typeof id !== 'string' || !/^[a-z0-9][a-z0-9.-]*$/.test(id)) {
    throw new BadRequest(`not a card ID: ${JSON.stringify(id)}`);
  }
  return id;
}

// Only pages served from localhost may use the API: a Host header naming
// another domain means a page from that domain resolved its name to us (DNS
// rebinding).
function checkHost(req) {
  const host = (req.headers.host ?? '').replace(/:\d+$/, '');
  if (!['localhost', '127.0.0.1', '[::1]'].includes(host)) {
    throw new BadRequest(`refusing requests for host ${JSON.stringify(host)}`);
  }
}

// Only the page itself may use the API: browsers say in Sec-Fetch-Site where
// a request comes from, and a request from another site is refused even
// when the browser would send it with credentials, such as the basic auth of
// a reverse proxy in front of this server. A GET /api/card from another
// page, an <img> say, would otherwise run a kind program. Requests without
// the header (curl, older browsers) are let through: the other checks still
// apply to them. The built frontend's files are served whatever the header
// says: a link on another site opens the page, and a phone's browser fetches
// the manifest and icons itself when installing the app, not as same-origin.
function checkFetchSite(req) {
  const site = req.headers['sec-fetch-site'];
  if (site !== undefined && site !== 'same-origin' && site !== 'none') {
    throw new BadRequest(`refusing a ${site} request`);
  }
}

// Reads a JSON object from the request. Requiring the JSON content type
// keeps other web pages from posting here: a cross-site request can't set it
// without a CORS preflight, which this server never allows.
async function readJson(req) {
  if (!(req.headers['content-type'] ?? '').startsWith('application/json')) {
    throw new BadRequest('POST bodies must be application/json');
  }
  let text = '';
  for await (const chunk of req.setEncoding('utf8')) {
    text += chunk;
    if (text.length > MAX_BODY) {
      throw new BadRequest(`POST bodies must be at most ${MAX_BODY} characters`);
    }
  }
  let body;
  try {
    body = JSON.parse(text);
  } catch {
    throw new BadRequest('the body is not valid JSON');
  }
  if (body === null || typeof body !== 'object' || Array.isArray(body)) {
    throw new BadRequest('the body must be a JSON object');
  }
  return body;
}

function sendJson(res, status, value) {
  res.writeHead(status, {
    'content-type': 'application/json; charset=utf-8',
    'cache-control': 'no-store',
  });
  res.end(JSON.stringify(value));
}

// Serves a file of the built frontend; any path that isn't a file gets
// index.html, the single page.
async function sendStatic(res, staticDir, pathname) {
  const root = path.resolve(staticDir);
  let file = path.resolve(root, '.' + decodeURIComponent(pathname));
  if (!file.startsWith(root + path.sep) || !(await isFile(file))) {
    file = path.join(root, 'index.html');
  }
  const type = CONTENT_TYPES[path.extname(file)] ?? 'application/octet-stream';
  res.writeHead(200, { 'content-type': type });
  createReadStream(file).pipe(res);
}

async function isFile(file) {
  try {
    return (await stat(file)).isFile();
  } catch {
    return false;
  }
}
