// The main window: everything in a list, and the card beside it. Before the first use it asks who may look through the conversations.
import { connect, desk } from './desk.js';
import { isDated, nameOf, wordsOf } from './board.js';
import { live, short, until } from './days.js';
import { about, button, command, iconButton, invoke, listen, make, sign } from './bridge.js';
import { Engines, group, note, setting } from './settings.js';

const { board, view, reload } = connect();
const all = desk(board, { exit: () => invoke('close_main') });

// MARK: the list

const shelf = make('nav', 'shelf'), side = iconButton('side', '边栏', () => showList(!isListed), 'icon side'), settings = iconButton('gear', about.system === 'macos' ? '设置（⌘,）' : '设置', () => invoke('show_settings'), 'icon gear');
let isListed = view.memory.get('isListed', true), showsOlder = false, look = '';
const showList = isOn => { isListed = isOn; view.memory.set('isListed', isOn); document.body.classList.toggle('unlisted', !isOn); };
function row(item, part) {
  const day = part === 'dated' ? short(item.from) : part === 'ready' && item.due ? until(item.due) : '', isPressing = board.isPressing(item);
  const element = button([make('span', 'name', nameOf(item)), day && make('span', 'day', day), isPressing && make('i', 'dot')].filter(Boolean), () => { board.go(item.id); all.focus(); }, item.id === board.chosen ? 'row picked' : 'row');
  element.title = live(wordsOf(item), new Date(), true); element.dataset.id = item.id;
  element.oncontextmenu = () => board.isPast(item) || menu(item);
  return element;
}
async function menu(item) {
  const { Menu, PredefinedMenuItem } = window.__TAURI__.menu, line = await PredefinedMenuItem.new({ item: 'Separator' });
  const words = [{ text: '做完了', action: () => board.finish(item) }, ...isDated(item) ? [] : [{ text: '明天再说', action: () => board.postpone(item) }], { text: '不用管了', action: () => board.drop(item) }, line, { text: '查看 prompt', action: () => { board.go(item.id); board.hand(item); } }];
  (await Menu.new({ items: words })).popup();
}
function part(group) {
  const head = make('div', 'head', make('span', '', group.name), group.condition && button('到了', () => board.fire(group.condition), 'tiny'));
  return make('section', '', head, ...group.items.map(item => row(item, group.id)));
}
function drawShelf() {
  const now = JSON.stringify([board.groups, board.past, showsOlder, new Date().toDateString()]);
  if (now !== look) {
    look = now;
    const place = shelf.scrollTop, older = button(['过去的', sign('right')], () => { showsOlder = !showsOlder; drawShelf(); }, showsOlder ? 'older open' : 'older');
    shelf.replaceChildren(...board.groups.map(part), ...board.past.length ? [older, ...showsOlder ? board.past.map(part) : []] : []);
    shelf.scrollTop = place;
  }
  for (const element of shelf.querySelectorAll('.row')) element.classList.toggle('picked', element.dataset.id === board.chosen);
}
const drawDesk = board.changed;
board.changed = () => { drawDesk(); drawShelf(); };

// MARK: the first time

const page = make('main', 'first'), engines = new Engines();
let isAsked = false;
function tools() {
  const wait = make('div', 'wait', make('span', 'spin'), make('span', '', '正在等待安装完成'));
  wait.hidden = !isAsked;
  const install = button(isAsked ? '再次安装' : '安装', () => { isAsked = true; invoke('install_tools'); tools(); }, 'key strong');
  page.replaceChildren(make('div', 'sheet-page', make('h1', '', '需要 Apple 的命令行工具'), make('p', '', 'Later 依靠其中的 Python 运行。由 Apple 免费提供，安装需要几分钟，完成后会自动继续。'), make('div', 'foot', install, wait)));
}
function welcome() {
  const begin = button('开始', () => engines.use(engines.picked), 'key strong'), skip = button('暂不使用', () => engines.use('none'), 'key');
  begin.disabled = !engines.isComplete; begin.dataset.main = ''; skip.disabled = engines.isTrying;
  const rows = engines.all.map(engine => { const line = setting(engine.name, engines.picked === engine.key ? sign('check') : null), whole = button([line], () => { engines.pick(engine.key); }, 'whole'); whole.setAttribute('aria-pressed', engines.picked === engine.key); return whole; });
  page.replaceChildren(make('div', 'sheet-page', make('div', 'title', make('h1', '', '选择 AI 服务'), make('p', '', 'Later 会将你与 Agent 的对话片段发送给它，从中找出待办。')), group('', ...rows, ...engines.fields()), make('div', 'foot', note(engines), make('span', 'space'), skip, begin)));
}
engines.changed = () => { if (!page.hidden) welcome(); else if (engines.isUnasked) begin(); };
engines.chosen = () => { page.hidden = true; invoke('chosen', { engine: engines.saved.engine }); show(); };
document.addEventListener('keydown', event => {
  if (event.key === 'Enter' && !page.hidden && !event.isComposing) page.querySelector('[data-main]:enabled')?.click();
  if ((event.metaKey || event.ctrlKey) && event.key === 'l') { event.preventDefault(); showList(!isListed); }
  if ((event.metaKey || event.ctrlKey) && event.key === ',') { event.preventDefault(); invoke('show_settings'); }
});
function show() { const isFirst = !page.hidden; document.body.classList.toggle('asking', isFirst); all.element.hidden = isFirst; }
let isDrawn = false;
const drawn = () => { if (!isDrawn) { isDrawn = true; invoke('ready'); } };
async function begin() {
  while (!await invoke('has_tools_now')) { page.hidden = false; show(); if (!page.firstChild) tools(); drawn(); await new Promise(done => setTimeout(done, 2000)); }
  await engines.load(); page.hidden = !engines.isUnasked; show(); if (!page.hidden) welcome(); drawn();
}

showList(isListed); page.hidden = true;
document.body.append(make('div', 'grip'), side, settings, shelf, all.element, page);
document.querySelector('.grip').dataset.tauriDragRegion = '';
listen('opened', async () => {
  const ready = view.opened(), wanted = view.memory.get('go', null);
  if (board.ready.some(item => item.id === board.resting)) board.go(board.resting);
  board.appear(view.seenAt());
  if (wanted) { view.memory.set('go', null); showList(true); board.go(wanted); }
  all.draw(); drawShelf(); all.pile.rest(); view.seen(); all.focus(); await ready;
});
listen('closed', () => view.left());
await reload(); board.resume(); all.pile.rest(); begin();
