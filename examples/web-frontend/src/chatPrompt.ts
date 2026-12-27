// What the LLM gets when chatting about a card (src/Chat.tsx): the chat as
// shown, with the card before the first message, as the card gives it.

import type { ChatMessage, ShownCard } from './api';

// What the LLM is told before the card, so that it knows why a question and
// its answer come first.
const PREAMBLE =
  "I'm studying with flashcards, and I'd like to chat about the card below. " +
  'Its question and answer are as the card gives them: Markdown, with math in TeX between $ or $$. ' +
  'When the question hides part of itself, as a cloze deletion does, the question as I was asked it ' +
  'comes first, then the question with the hidden part revealed. The note the card was written from, ' +
  'its context, follows them when it has one. My message comes after the card.';

// The card as the LLM reads it: its question as asked, the question with
// its blanks filled in when the card has them, its answer when it has one,
// and the note of its context when it has text, each as it is.
export function cardText(card: ShownCard): string {
  const parts = [`<question>\n${card.prompt}\n</question>`];
  if (card.prompt_revealed !== null) {
    parts.push(`<question_revealed>\n${card.prompt_revealed}\n</question_revealed>`);
  }
  if (card.answer !== null) {
    parts.push(`<answer>\n${card.answer}\n</answer>`);
  }
  if (card.see !== null && card.context !== null) {
    parts.push(`<context path=${JSON.stringify(card.see)}>\n${card.context}\n</context>`);
  }
  return `<flashcard>\n${parts.join('\n')}\n</flashcard>`;
}

// SHOWN, the chat as the page shows it, as the API gets it: the first
// message, which is the user's, starts with the preamble and the card.
export function chatMessages(card: ShownCard, shown: ChatMessage[]): ChatMessage[] {
  return shown.map((message, i) =>
    i === 0 ? { ...message, content: `${PREAMBLE}\n\n${cardText(card)}\n\n${message.content}` } : message,
  );
}
