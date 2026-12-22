// The chat about a card: what the LLM gets (src/chatPrompt.ts), the chat's
// settings, and the answer streamed from an API compatible with OpenAI's
// (server/chat.js), here a fake one on localhost.
//
// Run with npm test.

import assert from 'node:assert/strict';
import { createServer, type IncomingMessage, type ServerResponse } from 'node:http';
import type { AddressInfo } from 'node:net';
import { test } from 'node:test';

import { ChatError, KEY_VARIABLE, chatSettings, checkMessages, streamChat } from '../server/chat.js';
import type { ShownCard } from '../src/api.ts';
import { cardText, chatMessages } from '../src/chatPrompt.ts';

const CARD: ShownCard = {
  id: 'abc',
  prompt: 'What is $e^{i\\pi}$?',
  prompt_revealed: null,
  answer: '**-1**',
  kind: 'qa',
  collection: 'math.jsonl',
  see: 'notes/euler.md',
  context: '# Euler\n\n$$e^{ix} = \\cos x + i \\sin x$$\n',
};

test('the card goes to the LLM as it is written', () => {
  const text = cardText(CARD);
  assert.ok(text.includes('<question>\nWhat is $e^{i\\pi}$?\n</question>'));
  assert.ok(text.includes('<answer>\n**-1**\n</answer>'));
  assert.ok(text.includes('<context path="notes/euler.md">\n# Euler\n\n$$e^{ix} = \\cos x + i \\sin x$$\n\n</context>'));
  assert.ok(!text.includes('question_revealed'));
});

test('a cloze gives its revealed question, and no answer when it has none', () => {
  const text = cardText({ ...CARD, prompt: '[...] is 1', prompt_revealed: '==e^0== is 1', answer: null });
  assert.ok(text.includes('<question_revealed>\n==e^0== is 1\n</question_revealed>'));
  assert.ok(!text.includes('<answer>'));
});

test('a card without context text gives none', () => {
  assert.ok(!cardText({ ...CARD, see: null, context: null }).includes('<context'));
  assert.ok(!cardText({ ...CARD, context: null }).includes('<context'));
});

test('only the first message carries the card', () => {
  const sent = chatMessages(CARD, [
    { role: 'user', content: 'Why?' },
    { role: 'assistant', content: 'Because.' },
    { role: 'user', content: 'Thanks' },
  ]);
  assert.ok(sent[0].content.startsWith("I'm studying with flashcards"));
  assert.ok(sent[0].content.includes(cardText(CARD)));
  assert.ok(sent[0].content.endsWith('\n\nWhy?'));
  assert.deepEqual(sent.slice(1), [
    { role: 'assistant', content: 'Because.' },
    { role: 'user', content: 'Thanks' },
  ]);
});

test('no provider and no model is no chat', () => {
  assert.equal(chatSettings(undefined, undefined, {}), null);
});

test('a provider is known by name or given by its URL', () => {
  const env = { [KEY_VARIABLE]: ' sk-1 \n' };
  assert.deepEqual(chatSettings('deepseek', 'deepseek-chat', env), {
    name: 'deepseek',
    url: 'https://api.deepseek.com/v1',
    model: 'deepseek-chat',
    key: 'sk-1',
  });
  assert.equal(chatSettings('http://localhost:8080/v1/', 'm', env)!.url, 'http://localhost:8080/v1');
});

test('wrong chat settings say what is wrong', () => {
  const env = { [KEY_VARIABLE]: 'sk-1' };
  assert.throws(() => chatSettings(undefined, 'gpt-4o', env), /--chat-model needs --chat-provider/);
  assert.throws(() => chatSettings('openai', undefined, env), /needs --chat-model/);
  assert.throws(() => chatSettings('anthropic', 'm', env), /must be openai or deepseek, or the base URL/);
  assert.throws(() => chatSettings('openai', 'gpt-4o', {}), new RegExp(KEY_VARIABLE));
});

test('a chat must be messages of text, from the user first and last', () => {
  checkMessages([{ role: 'user', content: 'hi' }]);
  for (const messages of [
    [],
    'hi',
    [{ role: 'system', content: 'hi' }],
    [{ role: 'user', content: 1 }],
    [
      { role: 'user', content: 'hi' },
      { role: 'assistant', content: 'hello' },
    ],
  ]) {
    assert.throws(() => checkMessages(messages), ChatError);
  }
});

// A fake API on localhost: HANDLER answers each request, given its body.
async function withApi(
  handler: (body: { model: string; messages: unknown[]; stream: boolean }, req: IncomingMessage, res: ServerResponse) => void,
  run: (url: string) => Promise<void>,
) {
  const server = createServer(async (req, res) => {
    let text = '';
    for await (const chunk of req) text += chunk;
    handler(JSON.parse(text), req, res);
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    await run(`http://127.0.0.1:${(server.address() as AddressInfo).port}/v1`);
  } finally {
    server.close();
  }
}

const delta = (content: string) => `data: ${JSON.stringify({ choices: [{ delta: { content } }] })}\n\n`;

test('the answer streams in pieces, and reasoning is left out', async () => {
  await withApi(
    (body, req, res) => {
      assert.equal(req.url, '/v1/chat/completions');
      assert.equal(req.headers.authorization, 'Bearer sk-1');
      assert.equal(body.model, 'm');
      assert.equal(body.stream, true);
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      res.write(': keep-alive\n\n');
      res.write(`data: ${JSON.stringify({ choices: [{ delta: { reasoning_content: 'hmm' } }] })}\n\n`);
      // A piece split across two chunks.
      const piece = delta('Hel');
      res.write(piece.slice(0, 10));
      res.write(piece.slice(10));
      res.write(delta('lo') + 'data: [DONE]\n\n');
      res.end();
    },
    async (url) => {
      const pieces: string[] = [];
      await streamChat(
        { name: 'fake', url, model: 'm', key: 'sk-1' },
        [{ role: 'user', content: 'hi' }],
        new AbortController().signal,
        (text: string) => pieces.push(text),
      );
      assert.deepEqual(pieces, ['Hel', 'lo']);
    },
  );
});

test("the API's error is told with its own message", async () => {
  await withApi(
    (_body, _req, res) => {
      res.writeHead(401, { 'content-type': 'application/json' });
      res.end(JSON.stringify({ error: { message: 'Incorrect API key provided' } }));
    },
    async (url) => {
      await assert.rejects(
        streamChat({ name: 'fake', url, model: 'm', key: 'bad' }, [{ role: 'user', content: 'hi' }], new AbortController().signal, () => {}),
        { name: 'Error', message: 'fake answered 401: Incorrect API key provided' },
      );
    },
  );
});

test('an API that cannot be reached says so', async () => {
  await assert.rejects(
    streamChat(
      { name: 'fake', url: 'http://127.0.0.1:1/v1', model: 'm', key: 'k' },
      [{ role: 'user', content: 'hi' }],
      new AbortController().signal,
      () => {},
    ),
    /cannot reach http:\/\/127\.0\.0\.1:1\/v1/,
  );
});
