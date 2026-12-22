import { useEffect, useRef, useState } from 'react';

import { api, type ChatMessage, type ChatModel, type ShownCard } from './api';
import { Key, MAIN_BUTTON, OUTLINE_BUTTON, WITH_KEY } from './CardParts';
import { chatMessages } from './chatPrompt';
import { Markdown } from './Markdown';
import { Modal, ResultBox, UnsavedGuard } from './Modal';

// How close to the bottom, in pixels, the chat must be scrolled for it to
// follow the answer as it comes.
const FOLLOW_WITHIN_PX = 48;

// A chat with an LLM about CARD, in a dialog shown while OPEN. Closing it
// keeps the chat: it is made with the card's answer and goes with it, as
// Study makes it anew for each card (its key). The LLM gets the card before
// the first message (src/chatPrompt.ts); the dialog shows only what was typed and
// answered. The answer streams in as it comes, and Stop ends it, keeping
// what came. An answer that fails is taken back, its message put back in
// the box, with the API's error under the chat.
export function ChatDialog({
  card,
  model,
  open,
  onClose,
}: {
  card: ShownCard;
  model: ChatModel;
  open: boolean;
  onClose: () => void;
}) {
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [draft, setDraft] = useState('');
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // The answer coming, stopped by Stop and when the card goes.
  const asking = useRef<AbortController | null>(null);
  useEffect(() => () => asking.current?.abort(), []);

  // The box is focused each time the dialog opens, after Modal opens it.
  const input = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (open) input.current?.focus();
  }, [open]);

  // The chat follows the answer while it is scrolled to its bottom.
  const scroller = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  useEffect(() => {
    const box = scroller.current;
    if (box && following.current) box.scrollTop = box.scrollHeight;
  }, [messages, error]);

  const send = async () => {
    const text = draft.trim();
    if (text === '' || waiting) return;
    const asked: ChatMessage[] = [...messages, { role: 'user', content: text }];
    setMessages([...asked, { role: 'assistant', content: '' }]);
    setDraft('');
    setError(null);
    setWaiting(true);
    following.current = true;
    const abort = new AbortController();
    asking.current = abort;
    // Takes back the message and its answer, putting the message back in
    // the box.
    const takeBack = () => {
      setMessages(messages);
      setDraft(text);
    };
    let answered = false;
    try {
      await api.chat(chatMessages(card, asked), abort.signal, (piece) => {
        answered ||= piece !== '';
        setMessages((shown) => [...shown.slice(0, -1), { role: 'assistant', content: shown.at(-1)!.content + piece }]);
      });
      if (!answered) {
        takeBack();
        setError(`${model.model} gave an empty answer.`);
      }
    } catch (failed) {
      if (!abort.signal.aborted) {
        takeBack();
        setError((failed as Error).message);
      } else if (!answered) {
        takeBack();
      }
    } finally {
      setWaiting(false);
    }
  };

  // Leaving Study loses the chat, as rating the card does, so it asks first
  // (outside the chat's dialog, which may be closed).
  return (
    <>
      <UnsavedGuard
        unsaved={messages.length > 0 || draft.trim() !== ''}
        what="The chat about this card will be lost."
      />
      <Modal
        open={open}
        title="Chat about this card"
        tall
        onClose={onClose}
        actions={
          waiting ? (
            <button onClick={() => asking.current?.abort()} className={OUTLINE_BUTTON}>
              Stop
            </button>
          ) : (
            <button
              onClick={send}
              disabled={draft.trim() === ''}
              className={`px-4 py-2 text-sm ${WITH_KEY} ${MAIN_BUTTON}`}
            >
              Send <Key>Enter</Key>
            </button>
          )
        }
      >
        <div
          ref={scroller}
          onScroll={(event) => {
            const box = event.currentTarget;
            following.current = box.scrollHeight - box.scrollTop - box.clientHeight < FOLLOW_WITHIN_PX;
          }}
          className="-mx-6 flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto overscroll-y-contain px-6"
        >
          {messages.length === 0 && (
            <p className="text-sm text-stone-500">
              Ask anything about this card. With your first message, <span className="font-mono">{model.model}</span>{' '}
              ({model.provider}) also gets the card's question, answer and context, as they are written.
            </p>
          )}
          {messages.map((message, i) =>
            message.role === 'user' ? (
              <div
                key={i}
                className="max-w-[85%] self-end rounded-2xl bg-stone-100 px-4 py-2 break-words whitespace-pre-wrap dark:bg-stone-800"
              >
                {message.content}
              </div>
            ) : message.content === '' ? (
              <p key={i} role="status" className="text-sm text-stone-500 motion-safe:animate-pulse">
                Thinking…
              </p>
            ) : (
              <Markdown key={i} text={message.content} />
            ),
          )}
          {error !== null && <ResultBox tone="error">{error}</ResultBox>}
        </div>
        {/* The whole width, over the dialog's buttons, Send (or Stop) at the
            right of Close. Enter sends, Shift+Enter starts a new line; Enter
            that ends an input method's composition, as when typing
            Japanese, sends nothing. The box can't change while the answer
            comes, so a message taken back never replaces what was typed. */}
        <textarea
          ref={input}
          value={draft}
          readOnly={waiting}
          onChange={(event) => setDraft(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
              event.preventDefault();
              send();
            }
          }}
          rows={2}
          placeholder="Ask about this card…"
          aria-label="Your message"
          className="shrink-0 resize-none rounded-lg border border-stone-300 bg-white p-2 text-base text-stone-900 dark:border-stone-700 dark:bg-stone-900 dark:text-stone-100"
        />
      </Modal>
    </>
  );
}
