// The window under the bookmark: what can be done now and nothing else.
import { connect, desk } from './desk.js';
import { invoke, listen } from './bridge.js';

const { board, view, reload } = connect();
const all = desk(board, { exit: () => invoke('close_small'), openWindow: () => { view.left(); invoke('show_main'); }, showList: () => { view.memory.set('go', board.quiet[0]?.id); invoke('show_main'); } });
document.body.append(all.element);
view.loaded = () => { if (!view.isShown) invoke('light', { on: !!board.news(view.seenAt()) }); };

listen('opened', async () => { const ready = view.opened(); board.appear(view.seenAt()); board.leaveList(); all.draw(); all.pile.rest(); view.seen(); all.focus(); await ready; });
listen('closed', () => view.left());
listen('answer', async ({ payload: [id, action] }) => { await reload(); if (board.answer(id, action)) invoke('show_small'); });
await reload(); board.resume(); all.pile.rest(); invoke('ready');
