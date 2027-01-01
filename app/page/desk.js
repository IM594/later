// The pile, the bar and the panel under it: the same in the small window and in the main one.
import { Board, isPrompt, mainOf, nameOf, nameOfChoice, wordsOf } from './board.js';
import { away, live, phrased, plain, short, today, tomorrow, whole } from './days.js';
import { about, button, command, iconButton, invoke, listen, make, sign } from './bridge.js';

const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches;
const clamp = (value, from = 0, to = 1) => Math.min(to, Math.max(from, value));

// MARK: motion

class Spring {
  constructor(place, response = 0.28, damping = 0.92) { this.place = this.goal = place; this.speed = 0; this.pull = 2 * Math.PI / response; this.damping = damping; }
  get rests() { return Math.abs(this.place - this.goal) < 0.0004 && Math.abs(this.speed) < 0.004; }
  move(seconds) {
    for (let left = seconds; left > 0; left -= 0.002) {
      const step = Math.min(left, 0.002);
      this.speed += (this.pull ** 2 * (this.goal - this.place) - 2 * this.damping * this.pull * this.speed) * step;
      this.place += this.speed * step;
    }
    if (this.rests || isStill) [this.place, this.speed] = [this.goal, 0];
  }
}
// The sheets are moved by the browser itself, along the same kind of spring.
{
  const pull = 2 * Math.PI / 0.27, length = 0.42, curve = Array.from({ length: 41 }, (_, n) => { const at = n / 40 * length; return n === 40 ? 1 : (1 - (1 + pull * at) * Math.exp(-pull * at)).toFixed(4); });
  document.documentElement.style.setProperty('--sheet', `${length * 1000}ms linear(${curve.join(', ')})`);
}

// MARK: one card

function fact(name, head, words, isAside = false) { return make('div', isAside ? 'fact aside' : 'fact', sign(name), make('div', '', head && make('b', '', head), words && make('span', '', words))); }
// Where it stands, what comes next and what that rests on; the signs say which is which.
function facts(board, item) {
  const all = [], seen = new Set();
  // Said twice, answered twice: the last answer holds.
  for (const told of [...item.told ?? []].reverse()) if (!seen.has(told.text)) { seen.add(told.text); all.push(fact('told', told.text, told.reply)); }
  if (item.stop) all.push(fact('stop', '', live(item.stop)));
  if (item.kind !== 'reply' && item.next) all.push(fact('next', '', live(item.next)));
  const date = item.said_date, said = date && (date.text ? `${date.at ? `${short(date.at)}，` : ''}${date.by === '你' ? '你' : `${date.by ?? ''} `}说：“${date.text}”` : '那次对话里没找到说这个时间的原话，拿不准就再核对一下。'), times = board.times(item);
  if (times.length || said) all.push(fact('day', times.join('\n'), said, true));
  if (!date?.text && item.quote) all.push(fact('quote', '', item.quote.length > 90 ? `${item.quote.slice(0, 90)}……` : item.quote, true));
  if (item.doneBy) all.push(fact('check', '', item.doneBy, true));
  return all;
}

class Card {
  constructor(pile, board, item, spot, depth) {
    Object.assign(this, { board, spot, id: item.id, depth: new Spring(depth), trip: null, wasFront: false, leap: board.leaps, side: null });
    this.face = make('div', 'face'); this.about = make('div', 'words'); this.head = make('h2'); this.from = make('div', 'from'); this.text = make('div', 'words'); this.shade = make('div', 'shade');
    this.story = make('div', 'sheet story', this.head, this.about, this.from); this.prompt = make('div', 'sheet prompt', this.text); this.days = make('div', 'sheet days');
    this.key = button('这是啥', () => { if (!pile.wasDragged) board.isTurned ? board.back() : board.story(); }, 'turn');
    this.element = make('article', 'card', this.face, this.story, this.prompt, this.days, this.key, this.shade);
    this.key.tabIndex = -1; this.days.inert = true;
    this.face.onclick = () => { if (!pile.wasDragged) board.story(); };
    this.story.onclick = this.prompt.onclick = () => { if (!pile.wasDragged) board.back(); };
    // A plain click is meant for the card; dragging selects, and a click that only clears a selection stays.
    this.text.onpointerdown = () => { this.hadSelection = !getSelection().isCollapsed; };
    this.text.onclick = event => { event.stopPropagation(); if (!this.hadSelection && getSelection().isCollapsed) board.back(); };
  }
  write(item) {
    const board = this.board, when = board.when(item), isPressing = board.isPressing(item), all = [nameOf(item), item.ask == null ? '' : live(wordsOf(item)), when, isPressing, item.stop, item.next, item.told, item.checked, item.doneBy, new Date().toDateString()], look = JSON.stringify(all);
    if (look === this.look) return;
    this.look = look;
    const title = make('h1', '', phrased(nameOf(item)));
    this.face.replaceChildren(title, ...all[1] ? [make('p', '', phrased(all[1]))] : [], ...when ? [make('div', isPressing ? 'when pressing' : 'when', when)] : []);
    if (title.scrollHeight > title.clientHeight + 2) title.className = 'small';
    this.head.textContent = nameOf(item); this.about.replaceChildren(...facts(board, item));
    const source = item.source;
    this.from.replaceChildren(...source ? [make('div', '', `${source.app}：${source.title}`), make('div', '', short(source.at) + (!item.done && item.checked ? `，${away(item.checked) === 0 ? '今天' : short(item.checked)}核对过` : ''))] : []);
    if (!board.isPast(item) && !isPrompt(mainOf(item))) this.story.append(this.hand ??= button('查看 prompt', event => { event.stopPropagation(); board.hand(board.item, board.item.buttons?.find(choice => choice.do === 'reply')?.with); }, 'hand')); else this.hand?.remove();
  }
  // Four weeks at a time, from this one on.
  calendar(item, page = null) {
    const first = new Date(), chosen = item.from?.slice(0, 10) ?? tomorrow();
    page ??= Math.max(0, Math.floor((away(chosen) + (first.getDay() + 6) % 7) / 28)); this.asOf = today();
    first.setDate(first.getDate() - (first.getDay() + 6) % 7 + page * 28);
    const days = Array.from({ length: 28 }, (_, n) => { const date = new Date(first); date.setDate(date.getDate() + n); return date; });
    const day = date => {
      const text = plain(date), isDue = item.due?.slice(0, 10) === text, key = button(date.getDate() === 1 ? `${date.getMonth() + 1}月` : String(date.getDate()), () => this.board.postpone(item, text), isDue ? 'due' : '');
      key.disabled = away(text) < 1; key.title = whole(text) + (isDue ? '，截止' : ''); key.setAttribute('aria-pressed', text === chosen);
      return key;
    };
    const turn = (name, words, by) => { const key = iconButton(name, words, () => this.calendar(item, page + by)); key.disabled = page + by < 0; return key; };
    this.days.replaceChildren(make('div', 'head', make('h2', '', '哪天再问你？'), turn('left', '前四周', -1), turn('right', '后四周', 1)), make('div', 'grid', ...[...'一二三四五六日'].map(name => make('span', '', name)), ...days.map(day)));
  }
  // A card that leaves takes what lies on it along.
  lay(side, draft) {
    if (side === this.side && draft === this.draft && (side !== 'days' || this.asOf === today())) return;
    if (side === 'prompt' && draft !== this.draft) { this.text.replaceChildren(...draft.split(/\n+/).map(line => make('div', '', line))); this.text.scrollTop = 0; }
    if (side === 'story' && this.side !== 'story') this.about.scrollTop = 0;
    if (side === 'days') this.calendar(this.board.item);
    [this.side, this.draft] = [side, side === 'prompt' ? draft : null];
    this.story.classList.toggle('up', side === 'story'); this.prompt.classList.toggle('up', side === 'prompt'); this.days.classList.toggle('up', side === 'days'); this.days.inert = side !== 'days';
    this.key.textContent = side ? '返回' : '这是啥';
  }
  // Below 0 a card is off to the left; 0 is in front; the rest lies underneath, only the lower edges showing.
  draw(width, height, under) {
    const depth = this.depth.place, below = Math.max(0, depth), gone = this.trip?.spring.place ?? 0, way = this.trip?.way, away = Math.min(0, depth);
    let x = away * (width + 40), y = below * 8, scale = 1 - below * 0.05, turn = 0, seen = depth < 0 ? clamp((1 + depth) / 0.35) : clamp(3 - below);
    if (way === 'tomorrow') { x += (width + 40) * gone; turn = 5 * gone; }
    if (way === 'onward' || way === 'backward') x -= (width + 40) * gone;
    if (way === 'done') y -= height * 1.2 * gone;
    if (way === 'dropped') { y += height * 0.5 * gone; scale *= 1 - 0.1 * gone; }
    // Solid while it covers another card, so that two texts never show at once.
    if (way) seen *= clamp((0.98 - gone) / 0.12);
    this.element.style.transform = `translate3d(${x.toFixed(2)}px, ${y.toFixed(2)}px, 0) rotate(${turn.toFixed(3)}deg) scale(${scale.toFixed(4)})`;
    this.element.style.opacity = seen.toFixed(3);
    this.shade.style.opacity = (under * Math.min(below, 3)).toFixed(3);
  }
}

// MARK: the pile

class Pile {
  cards = new Map(); leaving = new Set(); covered = new Set(); wasDragged = false; #isRunning = false; #before = 0; #isHeld = false;
  constructor(board) {
    this.board = board; this.element = make('section', 'pile');
    this.#hand(); this.#fingers();
  }
  get width() { return this.element.clientWidth || 328; }
  show() {
    const { board } = this, pages = board.pages, now = Math.max(0, pages.findIndex(item => item.id === board.chosen)), wanted = new Map();
    for (let n = Math.max(0, now - 2); n < Math.min(pages.length, now + 4); n++) wanted.set(board.spot(pages[n].id), [pages[n], n - now]);
    for (const [spot, card] of this.cards) {
      if (wanted.has(spot)) continue;
      this.cards.delete(spot); card.element.classList.remove('front');
      const way = board.trips[spot];
      if (way) { card.trip = { way, spring: new Spring(card.trip?.spring.place ?? 0) }; card.trip.spring.goal = 1; this.leaving.add(card); }
      // The one another card comes to lie on waits underneath; the rest are gone at once.
      else if (card.wasFront && board.leaps === card.leap + 1) this.covered.add(card); else card.element.remove();
    }
    for (const [spot, [item, place]] of wanted) {
      let card = this.cards.get(spot);
      if (!card) {
        // Taken back while it was still on its way out.
        const old = [...this.leaving].find(old => old.id === item.id), way = board.trips[spot];
        card = new Card(this, board, item, spot, place); this.cards.set(spot, card); this.element.append(card.element);
        if (way && place === 0) { card.trip = { way, spring: new Spring(old?.trip.spring.place ?? 1) }; card.trip.spring.goal = 0; }
        if (old) { old.element.remove(); this.leaving.delete(old); }
      }
      card.write(item); card.depth.goal = place; card.wasFront = place === 0;
      card.element.classList.toggle('front', place === 0); card.element.inert = place !== 0;
      card.element.style.zIndex = 100000 - place - (place > 0 ? 15 : 0) - 10 * board.height;
      if (place === 0) card.lay(board.draft !== null ? 'prompt' : board.isPicking ? 'days' : board.showsStory ? 'story' : null, board.draft); else setTimeout(() => { if (!card.wasFront) card.lay(null); }, 400);
    }
    this.run();
  }
  // Nothing has to move that nobody has seen yet.
  rest() { for (const card of [...this.leaving, ...this.covered]) card.element.remove(); this.leaving.clear(); this.covered.clear(); for (const card of this.cards.values()) { card.depth.place = card.depth.goal; card.depth.speed = 0; card.trip = null; } this.#draw(); }
  run() { if (!this.#isRunning) { this.#isRunning = true; this.#before = 0; requestAnimationFrame(time => this.#frame(time)); } }
  #draw() {
    const width = this.width, height = this.element.clientHeight || 248, under = matchMedia('(prefers-color-scheme: dark)').matches ? 0.02 : 0.045;
    for (const card of [...this.cards.values(), ...this.leaving]) card.draw(width, height, under);
  }
  #frame(time) {
    const seconds = this.#before ? Math.min(0.034, (time - this.#before) / 1000) : 1 / 120;
    this.#before = time;
    let isBusy = false, isTravelling = false;
    for (const card of [...this.cards.values(), ...this.leaving]) {
      if (!this.#isHeld) card.depth.move(seconds);
      if (!card.depth.rests) isBusy = true;
      if (!card.trip) continue;
      const { spring } = card.trip;
      spring.move(seconds);
      if (spring.goal === 1 && spring.place > 0.98) { card.element.remove(); this.leaving.delete(card); } else if (spring.goal === 0 && spring.rests) card.trip = null; else isBusy = isTravelling = true;
    }
    if (!isTravelling) { for (const card of this.covered) card.element.remove(); this.covered.clear(); }
    this.#draw();
    if (isBusy && !this.#isHeld) requestAnimationFrame(time => this.#frame(time)); else this.#isRunning = false;
  }

  // MARK: the hand on it

  #follow(distance) {
    const width = this.width, pull = (this.board.neighbour(distance < 0 ? 1 : -1) ? clamp(distance, -width, width) : distance / (1 + Math.abs(distance) / 60)) / width;
    this.#isHeld = true;
    for (const card of this.cards.values()) { card.depth.place = card.depth.goal + pull; card.depth.speed = 0; }
    this.run();
  }
  #release(distance, speed) {
    this.#isHeld = false;
    for (const card of this.cards.values()) card.depth.speed = clamp(speed / this.width, -12, 12);
    if (Math.abs(distance) < this.width * 0.35 || !this.board.turn(distance < 0 ? 1 : -1)) this.run();
  }
  #hand() {
    let drag = null;
    this.element.addEventListener('pointerdown', event => { this.wasDragged = false; if (event.button === 0 && this.board.draft === null && !event.target.closest('button')) drag = { from: event.clientX, x: event.clientX, at: event.timeStamp, speed: 0, isOn: false }; });
    this.element.addEventListener('pointermove', event => {
      if (!drag) return;
      const passed = event.timeStamp - drag.at;
      if (passed > 0) drag.speed = 0.6 * (event.clientX - drag.x) / passed * 1000 + 0.4 * drag.speed;
      [drag.x, drag.at] = [event.clientX, event.timeStamp];
      if (!drag.isOn && Math.abs(drag.x - drag.from) > 10) { drag.isOn = this.wasDragged = true; this.element.setPointerCapture(event.pointerId); }
      if (drag.isOn) this.#follow(drag.x - drag.from);
    });
    const drop = event => {
      if (drag?.isOn) { const speed = event.timeStamp - drag.at > 80 ? 0 : drag.speed; this.#release(drag.x - drag.from + speed * 0.2, speed); setTimeout(() => { this.wasDragged = false; }); }
      drag = null;
    };
    this.element.addEventListener('pointerup', drop); this.element.addEventListener('pointercancel', drop);
  }
  // Where the system says when fingers touch and leave a trackpad, that decides; elsewhere a short silence does.
  #fingers() {
    const pad = { knows: about.system === 'macos', isDown: false, isSideways: null, distance: 0, speed: 0, at: 0, wait: 0 };
    const touch = () => Object.assign(pad, { isDown: true, isSideways: null, distance: 0, speed: 0 });
    const lift = () => { clearTimeout(pad.wait); if (pad.isSideways) this.#release(pad.distance + pad.speed * 12, pad.speed * 60); pad.isDown = false; pad.isSideways = null; };
    // The last movements may still be on their way when the fingers have left.
    listen('fingers', ({ payload }) => { if (payload === 'down') touch(); else setTimeout(lift, 12); });
    this.element.addEventListener('wheel', event => {
      if (!pad.knows) { if (event.timeStamp - pad.at > 150) touch(); pad.at = event.timeStamp; }
      const isSideways = Math.abs(event.deltaX) > Math.abs(event.deltaY);
      if (!pad.isDown) { if (isSideways) event.preventDefault(); return; }
      if (pad.isSideways === null && (event.deltaX || event.deltaY)) pad.isSideways = isSideways && this.board.pages.length > 1;
      if (!pad.isSideways) return;
      event.preventDefault();
      pad.distance -= event.deltaX; pad.speed = -event.deltaX; this.#follow(pad.distance);
      if (!pad.knows) { clearTimeout(pad.wait); pad.wait = setTimeout(lift, 80); }
    }, { passive: false });
  }
}

// MARK: all of it

const troubles = { quota: name => [`${name} 的额度已用完`, '额度恢复后会自动继续，不会遗漏', false], login: name => [`${name} 未登录`, '自动收集已暂停，在终端中登录后会自动继续', true], key: () => ['API 密钥已失效', '更换后会自动继续', true], model: name => [`${name} 的模型不可用`, '更换后会自动继续', true], missing: name => [`未找到 ${name}`, '可以选择其他 AI 服务', true] };

export function desk(board, { exit, openWindow, showList } = {}) {
  const pile = new Pile(board), empty = make('section', 'empty'), slip = make('div', 'slip'), step = button('', () => act(), 'step'), back = iconButton('left', '上一件', () => board.turn(-1), 'end'), on = iconButton('right', '下一件', () => board.turn(1), 'end');
  const bar = make('nav', 'bar', back, make('i'), step, make('i'), on);
  const answers = [['moon', '以后再说', () => board.pick()], ['check', '做完了', item => board.finish(item)], ['cross', '不用管了', item => board.drop(item)]].map(([name, words, act]) => button([sign(name), words], () => board.item && act(board.item)));
  const say = make('input'), telling = make('div', 'telling'), panel = make('section', 'panel', make('div', 'answers', answers[0], make('i'), answers[1], make('i'), answers[2]), make('div', 'say', say, telling, openWindow && iconButton('window', '打开主窗口', openWindow, 'end')));
  Object.assign(say, { placeholder: '说一句，比如“已经发了”', autocomplete: 'off', spellcheck: false }); say.setAttribute('aria-label', '对这件事说一句'); slip.setAttribute('role', 'status');
  const element = make('main', 'desk', slip, pile.element, empty, bar, panel);
  let waiting = 0, silence = 0, noticed = null;

  // What the wide button does, for the return key as well.
  function act() {
    const { item } = board;
    if (!item) return;
    if (board.isPast(item)) item.done ? board.reopen(item) : board.rescue(item); else if (board.isPicking) board.postpone(item); else if (board.draft !== null) board.copyDraft(); else board.press(item, mainOf(item));
  }
  // What has just happened, or that nothing new has come in.
  function news() {
    const { notice, store } = board, agent = store.unread?.[0], trouble = store.trouble && troubles[store.trouble.why]?.(store.trouble.name);
    if (notice) return { ...notice, key: notice.look ? '看看' : notice.undo ? '撤销' : '', act: () => notice.look ? notice.look() : board.undo() };
    if (trouble) return { words: trouble[0], help: trouble[1], key: trouble[2] ? '设置…' : '', act: () => invoke('show_settings') };
    if (board.silentSince) return { words: `${Math.floor((Date.now() / 1000 - board.silentSince) / 3600)} 小时没收到新的事`, help: '可能有漏掉的', key: '再试一次', act: () => invoke('collect') };
    if (agent) return agent.why === 'missing' ? { words: `读不到 ${agent.name} 了`, help: '它的对话可能换了文件夹', key: '选文件夹…', act: () => chooseFolder(agent) } : { words: `无法读取 ${agent.name}`, help: '它可能更改了对话的存储格式，需要更新 Later' };
    return null;
  }
  async function chooseFolder(agent) {
    const [folder] = await invoke('pick_folders', { title: `${agent.name} 现在把对话放在哪个文件夹？`, many: false });
    if (!folder) return;
    const { isDone } = await command(['folder', agent.key, folder]);
    board.tellNotice(isDone ? `找到了，接着读 ${agent.name}` : `这个文件夹里没有 ${agent.name} 的对话`, { isTrouble: !isDone }); board.changed();
  }
  function showSlip() {
    const said = news();
    slip.classList.toggle('shown', !!said);
    if (said) { slip.replaceChildren(...[said.isTrouble && sign('wrong'), make('span', '', said.words), said.key && make('i'), said.key && button(said.key, said.act)].filter(Boolean)); slip.title = said.help ?? said.words; }
    if (board.notice !== noticed) { noticed = board.notice; clearTimeout(silence); if (noticed) silence = setTimeout(() => board.hush(), 8000); }
  }
  function draw() {
    const { item } = board, isPast = !!item && board.isPast(item), isTelling = !!item && !!board.telling[item.id];
    element.classList.toggle('bare', !item); panel.classList.toggle('over', isPast);
    if (item) {
      step.textContent = isPast ? item.done ? '还没完' : item.mine ? '拿回来' : '收进来' : board.isPicking ? '明天再说' : board.draft !== null ? '复制 prompt' : nameOfChoice(mainOf(item));
      back.disabled = !board.neighbour(-1); on.disabled = !board.neighbour(1);
      say.hidden = isTelling; telling.hidden = !isTelling; if (isTelling) telling.replaceChildren(make('span', 'spin'), make('span', '', `正在看：${board.telling[item.id]}`));
      const typed = board.typed[item.id] ?? '';
      if (say.value !== typed) say.value = typed;
    } else {
      const next = board.dated[0];
      empty.replaceChildren(make('h1', '', board.isLookingBack ? '正在看你最近的对话' : '现在没你的事'), ...board.isLookingBack ? [make('p', '', '要一两分钟，可以先去忙。', make('br'), `以后点${about.system === 'macos' ? '菜单栏' : '托盘'}的书签就能打开这里。`)] : [],
        ...next ? [make('p', '', `下一件是“${nameOf(next)}”，${short(next.from)}叫你`)] : [], ...showList && board.quiet.length ? [button('看看没回的几句话', showList, 'key')] : []);
    }
    pile.show(); showSlip();
    clearTimeout(waiting); if (item) waiting = setTimeout(() => board.prepare(item), 200);
    if (item && !isPast && !isTelling && !board.isTurned) focus();
  }
  const focus = () => { if (document.activeElement !== say && document.hasFocus()) say.focus({ preventScroll: true }); };
  say.oninput = () => { if (board.item) { if (say.value) board.typed[board.item.id] = say.value; else delete board.typed[board.item.id]; } };
  // Pressing a button must not take the keys away from the field.
  element.addEventListener('mousedown', event => { if (!event.target.closest('input, .prompt .words')) event.preventDefault(); });
  document.addEventListener('keydown', event => {
    if (event.isComposing || event.keyCode === 229 || !element.isConnected || element.hidden) return;
    const isEmpty = !say.value || say.hidden, isBare = !event.metaKey && !event.ctrlKey && !event.altKey;
    if (event.key === 'z' && (event.metaKey || event.ctrlKey) && !event.shiftKey && isEmpty && board.lastUndo) board.undo();
    else if (event.key === 'Enter' && isBare && !event.repeat && event.target.tagName !== 'BUTTON') { if (isEmpty) act(); else board.tell(board.item); }
    else if (event.key === 'ArrowLeft' && isBare && isEmpty) board.turn(-1);
    else if (event.key === 'ArrowRight' && isBare && isEmpty) board.turn(1);
    else if (event.key === 'Escape') { if (!isEmpty) { delete board.typed[board.item?.id]; say.value = ''; } else if (!board.back()) exit?.(); }
    else return;
    event.preventDefault();
  });
  window.addEventListener('focus', focus);
  board.changed = draw;
  return { element, draw, focus, pile };
}

// MARK: a board that knows the command

// Both windows remember in one place where the user was; the storage is theirs together.
const memory = { get: (name, other) => { try { return JSON.parse(localStorage.getItem(name)) ?? other; } catch { return other; } }, set: (name, value) => localStorage.setItem(name, JSON.stringify(value)) };
export function connect() {
  const board = new Board(), view = { isShown: false, loaded: null };
  let stamp = null;
  async function reload() {
    const found = await invoke('store', { stamp });
    if (found) { stamp = found.stamp; board.load(JSON.parse(found.text)); }
    view.loaded?.();
  }
  Object.assign(board.ports, {
    save: async change => { await command(['patch'], change); await reload(); },
    copy: text => invoke('copy', { text }),
    open: async (item, target) => (await command(['open'], { id: item.id, target })).isDone,
    handoff: async (item, text) => { const answer = await command(['handoff'], text ? { id: item.id, text } : { id: item.id }); return answer.isDone ? answer.text : null; },
    listen: async (item, text) => { const answer = await command(['tell'], { id: item.id, text }); try { const heard = JSON.parse(answer.text); return answer.isDone && heard.did ? { did: heard.did, undo: heard.undo ?? {} } : null; } catch { return null; } },
    reload, isCalled: () => { if (view.isShown) return true; invoke('light', { on: true }); return false; },
  });
  const look = async () => { const health = await invoke('health'); board.silentSince = health.silent_since; board.isLookingBack = health.is_first; board.changed(); };
  listen('changed', reload); listen('tick', look); listen('collecting', look);
  Object.assign(view, {
    // What has been settled elsewhere crosses itself off before it is read again.
    async opened() {
      view.isShown = true; board.notice = null; board.resting = memory.get('resting', board.resting); Object.assign(board.typed, memory.get('typed', {}));
      command(['settle']).then(reload); look(); await reload();
    },
    left() { view.isShown = false; view.seen(); memory.set('resting', board.resting); memory.set('typed', board.typed); },
    seen() { memory.set('seen', Date.now() / 1000); invoke('light', { on: false }); },
    seenAt: () => memory.get('seen', 0), memory,
  });
  board.resting = memory.get('resting', null);
  return { board, view, reload };
}
