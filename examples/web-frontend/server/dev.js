// Development: the API server on port 4318, and Vite on 5173 with hot
// reload, sending /api to it (see vite.config.ts). SRL_DIR chooses the
// store, as for srl. SRL_WEB_CHAT_PROVIDER and SRL_WEB_CHAT_MODEL, when set,
// are --chat-provider and --chat-model.

import { chatSettings } from './chat.js';
import { createSrlServer } from './server.js';

const API_PORT = 4318;

const chat = chatSettings(process.env.SRL_WEB_CHAT_PROVIDER, process.env.SRL_WEB_CHAT_MODEL, process.env);
createSrlServer({ chat }).listen(API_PORT, '127.0.0.1');

const { createServer } = await import('vite');
const vite = await createServer();
await vite.listen();
vite.printUrls();
