// Chatting with an LLM about a card, through an API compatible with
// OpenAI's chat completions, such as OpenAI's own or DeepSeek's.
//
// The page sends the whole chat, the card in its first message (src/chatPrompt.ts),
// and the server sends it on with the API key, which never reaches the page,
// and streams the answer back as it comes: one JSON object per line, each
// {"text": …}, a piece of the answer, and, if the API fails after it started
// answering, a last {"error": …}.

// The providers known by name, with the base URL of their API. Any other
// one compatible with OpenAI's is given by its base URL.
export const PROVIDERS = {
  openai: 'https://api.openai.com/v1',
  deepseek: 'https://api.deepseek.com/v1',
};

// The environment variable that holds the API key, kept out of the command
// line, which other users of the machine can see.
export const KEY_VARIABLE = 'SRL_WEB_CHAT_API_KEY';

// An error of the chat, whose message is shown in it.
export class ChatError extends Error {}

// The chat's settings from srl-web's options: null when PROVIDER and MODEL
// are both undefined, which leaves the chat out. Throws an Error saying what
// is wrong with them, or with the API key in ENV.
export function chatSettings(provider, model, env) {
  if (provider === undefined && model === undefined) {
    return null;
  }
  if (provider === undefined) {
    throw new Error('--chat-model needs --chat-provider');
  }
  if (model === undefined || model.trim() === '') {
    throw new Error('--chat-provider needs --chat-model, the model to chat with');
  }
  const url = PROVIDERS[provider] ?? (/^https?:\/\/\S+$/.test(provider) ? provider.replace(/\/+$/, '') : null);
  if (url === null) {
    throw new Error(
      `--chat-provider must be ${Object.keys(PROVIDERS).join(' or ')}, or the base URL of an API ` +
        `compatible with OpenAI's, such as https://api.openai.com/v1, not ${JSON.stringify(provider)}`,
    );
  }
  const key = env[KEY_VARIABLE] ?? '';
  if (key.trim() === '') {
    throw new Error(`--chat-provider needs the API key in the environment variable ${KEY_VARIABLE}`);
  }
  return { name: provider, url, model, key: key.trim() };
}

// Checks that MESSAGES is a chat the API takes: user and assistant messages
// of text, starting and ending with the user's. Throws a ChatError otherwise.
export function checkMessages(messages) {
  if (!Array.isArray(messages) || messages.length === 0) {
    throw new ChatError('messages must be a list of messages');
  }
  for (const message of messages) {
    if (
      message === null ||
      typeof message !== 'object' ||
      !['user', 'assistant'].includes(message.role) ||
      typeof message.content !== 'string'
    ) {
      throw new ChatError('each message must be {"role": "user" or "assistant", "content": TEXT}');
    }
  }
  if (messages[0].role !== 'user' || messages.at(-1).role !== 'user') {
    throw new ChatError("the chat must start and end with the user's message");
  }
}

// Sends MESSAGES to the API of SETTINGS and calls ON_TEXT with each piece of
// the answer as it comes. Aborting SIGNAL stops it. Throws a ChatError, with
// the API's own message when it gives one.
export async function streamChat(settings, messages, signal, onText) {
  let response;
  try {
    response = await fetch(`${settings.url}/chat/completions`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', authorization: `Bearer ${settings.key}` },
      body: JSON.stringify({
        model: settings.model,
        messages: messages.map(({ role, content }) => ({ role, content })),
        stream: true,
      }),
      signal,
    });
  } catch (error) {
    if (signal.aborted) throw error;
    throw new ChatError(`cannot reach ${settings.url} (${error.cause?.message ?? error.message})`);
  }
  if (!response.ok) {
    throw new ChatError(`${settings.name} answered ${response.status}: ${await errorOf(response)}`);
  }

  // Server-sent events: lines `data: JSON`, a blank line after each, and
  // `data: [DONE]` at the end. Other lines, such as comments, are skipped.
  const decoder = new TextDecoder();
  let pending = '';
  for await (const chunk of response.body) {
    pending += decoder.decode(chunk, { stream: true });
    const lines = pending.split('\n');
    pending = lines.pop();
    for (const line of lines) {
      const data = line.match(/^data: ?(.*)$/)?.[1]?.trim();
      if (data === undefined || data === '' || data === '[DONE]') continue;
      let event;
      try {
        event = JSON.parse(data);
      } catch {
        throw new ChatError(`${settings.name} sent something that is not JSON: ${data}`);
      }
      if (event.error) {
        throw new ChatError(`${settings.name} failed: ${event.error.message ?? JSON.stringify(event.error)}`);
      }
      // Only the answer: a reasoning model's reasoning, which DeepSeek's
      // sends as reasoning_content, is left out.
      const text = event.choices?.[0]?.delta?.content;
      if (typeof text === 'string' && text !== '') {
        onText(text);
      }
    }
  }
}

// The message of an API's error answer, {"error": {"message": …}} in
// OpenAI's, or its text as it is.
async function errorOf(response) {
  const text = await response.text().catch(() => '');
  try {
    const message = JSON.parse(text).error?.message;
    if (typeof message === 'string' && message !== '') return message;
  } catch {
    // Not JSON: the text itself.
  }
  return text.trim() === '' ? response.statusText : text.trim();
}
