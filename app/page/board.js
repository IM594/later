import { away, live, meanings, moment, sentences, short, stamp, tomorrow, whole, until } from './days.js';

export const isPrompt = choice => choice.do === 'reply' || choice.do === 'copy' && !choice.then;
// Only shows the text; a name like “充值” or “复制” would seem to do it at once.
export const nameOfChoice = choice => isPrompt(choice) ? '查看 prompt' : choice.label;
export const nameOf = item => item.title ?? sentences(item.ask ?? item.next ?? '')[0];
export const wordsOf = item => item.ask ?? item.next ?? item.title ?? '';
export const choicesOf = item => item.buttons?.length ? item.buttons : [{ label: '做完了', do: 'done' }];
// The wide button is always the next step, never an answer; the three answers have places of their own.
export const mainOf = item => choicesOf(item).find(choice => choice.do !== 'done') ?? { label: '', do: 'copy' };
export const isDated = item => !!item.from && moment(item.from) > new Date();
const decisionOf = item => choicesOf(item).find(choice => choice.do === 'reply')?.with, now = () => new Date().toISOString();

// Everything a window shows and does with the items; what leaves the page goes through `ports`. `changed` is called whenever something has to be drawn again.
export class Board {
  store = { items: [], triggers: [] };
  chosen = null; showsStory = false; isPicking = false; draft = null; notice = null; lastUndo = null;
  // Since when nothing has been collected; only set when that is wrong, because then something may be missing here.
  silentSince = null;
  // From the moment the user agrees until the recent conversations have been looked through once.
  isLookingBack = false;
  // Said to a card but not sent yet, kept while the user looks elsewhere; and sent, but not understood yet.
  typed = {}; telling = {};
  // Which way each card of each pile travels, so that quick answers in a row do not disturb one another.
  trips = {};
  // An answered card leaves above the rest, a dropped one below.
  height = 0;
  // Counts the leaps to a card that is not the next one: the pile is a new one then, and nothing in between passes by.
  leaps = 0;
  // The card last looked at among those that can be done now, where the small window opens again.
  resting = null;
  answered = 0; loads = 0;
  #returning = null; #part = 'ready'; #place = 0; #prompts = new Map();
  changed = () => {};
  ports = { save() {}, copy() {}, open: async () => true, handoff: async () => null, listen: async () => null, reload: async () => {}, isCalled: () => true };

  // MARK: what there is

  get isTurned() { return this.showsStory || this.isPicking || this.draft !== null; }
  spot(id, leap = this.leaps) { return `${leap}:${id}`; }
  isWaiting = item => this.store.triggers.some(trigger => trigger.id === item.trigger && !trigger.fired);
  isPast = item => !!item.done || this.refusedOnes.some(other => other.id === item.id);
  get refusedOnes() { return this.store.refused ?? []; }
  get unfinished() { return this.store.items.filter(item => !item.done); }
  get ready() { return this.unfinished.filter(item => !item.quiet && !isDated(item) && !this.isWaiting(item)).map((item, n) => [this.#weight(item), n, item]).sort((a, b) => a[0] - b[0] || a[1] - b[1]).map(all => all[2]); }
  get quiet() { return this.unfinished.filter(item => item.quiet).sort((a, b) => (b.at ?? '') > (a.at ?? '') ? 1 : -1); }
  get dated() { return this.unfinished.filter(isDated).sort((a, b) => a.from < b.from ? -1 : 1); }
  get dropped() { return this.refusedOnes.filter(item => item.mine).reverse(); }
  get refused() { return this.refusedOnes.filter(item => !item.mine && item.said && away(item.said) > -30).reverse().slice(0, 20); }
  get past() {
    const finished = this.store.items.filter(item => item.done && Date.now() / 1000 - stamp(item.done) < 7 * 86400).reverse();
    return [{ id: 'finished', name: '这周做完的', items: finished }, { id: 'dropped', name: '你说不用管的', items: this.dropped }, { id: 'refused', name: '没收进来的', items: this.refused }].filter(group => group.items.length);
  }
  get groups() {
    const waiting = this.store.triggers.filter(trigger => !trigger.fired).map(trigger => ({ id: `waiting ${trigger.id}`, name: `等${trigger.name}`, items: this.unfinished.filter(item => item.trigger === trigger.id && !isDated(item)), condition: trigger }));
    return [{ id: 'ready', name: '现在能做', items: this.ready }, { id: 'quiet', name: '问过你、你没回的', items: this.quiet }, ...waiting, { id: 'dated', name: '到日子再说', items: this.dated }].filter(group => group.items.length);
  }
  get item() { return this.#find(this.chosen); }
  #find(id) { return [...this.store.items, ...this.refusedOnes].find(item => item.id === id); }
  // The pile an item lies in; what is over lies alone.
  get pages() { return this.groups.find(group => group.items.some(item => item.id === this.chosen))?.items ?? (this.item ? [this.item] : []); }
  // The only thing that gives a card a colour.
  isPressing(item) { return !this.isPast(item) && !item.quiet && !isDated(item) && !this.isWaiting(item) && (!!item.urgent || !!item.due && away(item.due) <= 2); }
  when(item) {
    if (item.done) return `${short(item.done.slice(0, 10))}做完的`;
    if (this.isPast(item)) return null;
    if (item.due) { const near = until(item.due), full = whole(item.due); return full.startsWith(near) ? full : `${near}，${full}`; }
    if (isDated(item)) return `${short(item.from)}再问你`;
    const condition = this.store.triggers.find(trigger => trigger.id === item.trigger && !trigger.fired);
    if (condition) return `等${condition.name}`;
    if (item.quiet) { const at = item.source?.at ?? item.at; return at ? `${short(at.slice(0, 10))}问过你` : null; }
    return item.urgent ? '越早越好' : null;
  }
  times(item) { return [...meanings(wordsOf(item)), ...(item.due && !wordsOf(item).includes(`{${item.due}`) ? [`最晚 ${whole(item.due)}`] : [])]; }
  live = text => live(text);
  #weight(item) {
    const days = item.due ? away(item.due) : null;
    if (days !== null && days <= 0) return 0;
    if (item.urgent) return 1;
    if (days !== null && days <= 3) return 2 + days / 100;
    // Put off until a day that has just come.
    if (item.came && away(item.came) > -3) return 2.1;
    if (item.ask == null) return 9;
    if (days !== null && days <= 30) return 2.5;
    return item.kind === 'reply' || item.trigger ? 3 : 4;
  }
  news(seen) {
    const midnight = new Date().setHours(0, 0, 0, 0) / 1000;
    return this.ready.find(item => Math.max(stamp(item.at), stamp(this.store.triggers.find(trigger => trigger.id === item.trigger)?.fired), item.due && away(item.due) <= 0 ? midnight : 0) > seen);
  }

  // MARK: moving about

  #choose(id) {
    if (id === this.chosen) return;
    this.chosen = id; this.draft = null; this.showsStory = this.isPicking = false;
    this.#remember();
  }
  load(store) {
    const shown = this.item && !this.isPast(this.item) ? this.item : null;
    this.store = { ...store, items: store.items ?? [], triggers: store.triggers ?? [] };
    this.#prompts.clear(); this.loads += 1;
    const after = shown && this.store.items.find(item => item.id === shown.id);
    if (after?.done) this.#say('这件已经办好，划掉了', after, 'done', () => this.reopen(after));
    this.#settle(); this.#remember(); this.changed();
  }
  undo() { const undo = this.lastUndo; this.lastUndo = null; undo?.(); this.changed(); }
  tellNotice(words, more = {}) { this.notice = { words, ...more }; if (more.undo) this.lastUndo = more.undo; }
  hush() { this.notice = null; this.changed(); }
  go(id) {
    const old = this.chosen, before = this.pages.map(item => item.id);
    this.draft = null; this.showsStory = this.isPicking = false;
    this.#choose(id ?? null); this.#settle();
    this.#arrive(old, this.#areNeighbours(old, this.chosen, before) || this.#areNeighbours(old, this.chosen, this.pages.map(item => item.id)));
    this.changed();
  }
  #areNeighbours(one, other, pile) { const [a, b] = [pile.indexOf(one), pile.indexOf(other)]; return a >= 0 && b >= 0 && Math.abs(a - b) === 1; }
  #arrive(old, isNext, way = null) {
    if (!old || !this.chosen || old === this.chosen) return;
    if (isNext) {
      if (!way) for (const spot of Object.keys(this.trips)) if (spot.startsWith(`${this.leaps}:`)) delete this.trips[spot];
      if (this.#returning) this.trips[this.spot(this.chosen)] = this.#returning;
      return;
    }
    const last = this.spot(old);
    this.leaps += 1;
    for (const spot of Object.keys(this.trips)) if (parseInt(spot) <= this.leaps - 9) delete this.trips[spot];
    if (!way) delete this.trips[last];
    if (this.#returning) { this.height -= 1; this.trips[this.spot(this.chosen)] = this.#returning; }
    if (way || this.#returning) return;
    const order = [...this.groups, ...this.past].flatMap(group => group.items).map(item => item.id), isOnward = Math.max(0, order.indexOf(old)) < Math.max(0, order.indexOf(this.chosen));
    this.trips[isOnward ? last : this.spot(this.chosen)] = isOnward ? 'onward' : 'backward'; this.height += isOnward ? 1 : -1;
  }
  #remember() {
    const group = this.groups.find(group => group.items.some(item => item.id === this.chosen));
    if (!group) return;
    [this.#part, this.#place] = [group.id, group.items.findIndex(item => item.id === this.chosen)];
    if (this.#part === 'ready') this.resting = this.chosen;
  }
  #settle() {
    if (this.item || this.draft !== null) return;
    const items = this.groups.find(group => group.id === this.#part)?.items ?? this.ready;
    this.#choose((items[this.#place] ?? items[0])?.id ?? null);
  }
  neighbour(step) { const pages = this.pages, place = pages.findIndex(item => item.id === this.chosen); return place < 0 ? null : pages[place + step]?.id ?? null; }
  turn(step) {
    const next = this.neighbour(step), old = this.chosen;
    if (!next) return false;
    this.#choose(next); this.#arrive(old, true); this.changed();
    return true;
  }
  // Asks for the day on which the card comes back.
  pick() { this.draft = null; this.showsStory = false; this.isPicking = true; this.changed(); }
  story(isOpen = true) { this.showsStory = isOpen; this.changed(); }
  // False when there is nothing left to go back to.
  back() {
    if (!this.isTurned) return false;
    if (this.draft !== null) this.answered = 0;
    this.draft = null; this.showsStory = this.isPicking = false; this.changed();
    return true;
  }
  // Opens where it was left, unless something has come in since; that is what the bookmark was lit for.
  appear(seen) {
    const news = this.news(seen);
    if (this.draft !== null || this.typed[this.chosen] || !news || news.id === this.chosen) return;
    this.resting = news.id; this.resume();
  }
  resume() { if (this.ready.some(item => item.id === this.resting)) { this.go(this.resting); this.#afresh(); } else this.begin(); }
  // The small window is only just opening: nothing has to move.
  begin() { [this.#part, this.#place] = ['ready', 0]; this.go(null); this.#afresh(); }
  #afresh() { this.leaps += 1; this.height -= 1; this.trips = {}; this.changed(); }
  // The small window shows what can be done now and nothing else.
  leaveList() { if (this.draft === null && (this.#part !== 'ready' || this.item && this.isPast(this.item))) this.resume(); }

  // MARK: doing something

  async press(item, choice) {
    if (choice.do === 'done') return this.finish(item);
    if (choice.do === 'open') { if (!await this.ports.open(item, choice.with ?? '')) { this.tellNotice('打不开了，可能挪了地方', { isTrouble: true }); this.changed(); } return; }
    // Something to paste elsewhere as it is, such as an address; the item stays until that is done.
    if (choice.do === 'copy' && choice.then) { this.ports.copy(choice.with ?? ''); this.tellNotice(`复制好了，${choice.then}`); return this.changed(); }
    await this.hand(item, choice.do === 'reply' ? choice.with : undefined);
  }
  // Everything a new agent needs: what is left, how to do it and which conversation it comes from.
  async hand(item, decision) {
    if (!this.isReady) return;
    const known = this.#prompts.get(item.id + (decision ?? ''));
    if (known) return this.#show(known);
    const prompt = await this.ports.handoff(item, decision);
    if (this.chosen !== item.id) return;
    if (prompt) this.#show(prompt); else { this.tellNotice('没打开，再点一次试试', { isTrouble: true }); this.changed(); }
  }
  #show(prompt) { [this.draft, this.isPicking, this.notice, this.answered] = [prompt, false, null, Date.now()]; this.changed(); }
  // Fetched as soon as the card lies in front, so that the press has nothing to wait for.
  async prepare(item) {
    const decision = decisionOf(item), key = item.id + (decision ?? ''), load = this.loads;
    if (this.#prompts.has(key) || this.isPast(item)) return;
    const prompt = await this.ports.handoff(item, decision);
    if (prompt && load === this.loads) this.#prompts.set(key, prompt);
  }
  copyDraft() {
    if (!this.isReady || !this.item || this.draft === null) return;
    this.ports.copy(this.draft); this.postpone(this.item, tomorrow(), '复制好了，明天再问你');
  }
  // The next item comes up under the pointer, so the second half of a double click must not answer it too.
  get isReady() { return Date.now() - this.answered > 400; }

  #edit(id, change) { const item = this.store.items.find(item => item.id === id); if (item) { Object.assign(item, change); for (const name in change) if (change[name] == null) delete item[name]; } }
  finish(item) {
    if (!this.isReady) return;
    const change = { done: now(), doneBy: '你划掉的' };
    this.#edit(item.id, change); this.ports.save({ items: { [item.id]: change } });
    this.#say('做完了', item, 'done', () => this.reopen(item)); this.changed();
  }
  reopen(item) {
    const change = { done: null, doneBy: null };
    this.#edit(item.id, change); this.ports.save({ items: { [item.id]: change } }); this.go(item.id);
  }
  postpone(item, day = tomorrow(), words = `${until(day)}再问你`) {
    if (!this.isReady) return;
    // On that day it is asked again, whatever it waited for and even if it was never answered.
    const change = { from: day, ...item.quiet && { quiet: null }, ...this.isWaiting(item) && { trigger: null } }, was = Object.fromEntries(Object.keys(change).map(name => [name, item[name] ?? null]));
    this.#edit(item.id, change); this.ports.save({ items: { [item.id]: change } });
    this.#say(words, item, 'tomorrow', () => { this.#edit(item.id, was); this.ports.save({ items: { [item.id]: was } }); this.go(item.id); }); this.changed();
  }
  #discard(item) { this.store.items = this.store.items.filter(other => other.id !== item.id); this.store.refused = [...this.refusedOnes.filter(other => other.id !== item.id), { ...item, mine: true }]; }
  drop(item) {
    if (!this.isReady) return;
    this.#discard(item); this.ports.save({ reject: [item.id] });
    this.#say('以后不提了', item, 'dropped', () => this.rescue(item)); this.changed();
  }
  rescue(item) {
    const { mine, ...kept } = item;
    this.store.refused = this.refusedOnes.filter(other => other.id !== item.id); this.store.items.push(kept);
    this.ports.save({ rescue: [item.id] }); this.go(item.id);
  }
  fire(condition, isOn = true) {
    const trigger = this.store.triggers.find(trigger => trigger.id === condition.id);
    if (trigger) trigger.fired = isOn ? now() : null;
    this.ports.save({ triggers: { [condition.id]: isOn } });
    if (isOn) this.tellNotice(`“${condition.name}”已经到了`, { undo: () => this.fire(condition, false) }); else this.notice = null;
    this.changed();
  }
  // From a button on a reminder: true when the window has to show what comes next.
  answer(id, action) {
    const item = this.unfinished.find(item => item.id === id);
    if (!item) return id === 'later';
    this.go(id);
    if (action === 'later') { this.postpone(item); return false; }
    if (action === 'first') { const choice = choicesOf(item)[0]; this.press(item, choice); return choice.do === 'copy' || choice.do === 'reply'; }
    return true;
  }

  // The user can go on to something else at once; the card follows when it has been understood.
  async tell(item) {
    const words = (this.typed[item.id] ?? '').trim();
    if (!words || this.telling[item.id]) return;
    this.telling[item.id] = words; delete this.typed[item.id]; this.changed();
    const heard = await this.ports.listen(item, words);
    delete this.telling[item.id];
    if (!heard) { this.typed[item.id] ??= words; this.tellNotice('没记上，再按一次回车', { isTrouble: true }); return this.changed(); }
    const takeBack = () => this.ports.save({ items: { [item.id]: heard.undo } }), begins = [...nameOf(item)].slice(0, 8).join('');
    if (heard.did === 'done') {
      this.#edit(item.id, { done: now() });
      this.#say('做完了', item, 'done', () => { this.#edit(item.id, { done: null }); takeBack(); this.go(item.id); });
      this.changed(); await this.ports.reload();
    } else if (heard.did === 'dropped') {
      this.#discard(item);
      this.#say('以后不提了', item, 'dropped', () => this.rescue(item));
      this.changed(); await this.ports.reload();
    } else if (heard.did === 'later') {
      // The card has moved to another pile by now; the next one comes from the pile it lay in.
      const pile = [this.#part, this.#place]; await this.ports.reload(); if (this.chosen === item.id) [this.#part, this.#place] = pile;
      const after = this.store.items.find(other => other.id === item.id);
      this.#say(after && this.when(after) || '以后再问你', item, 'tomorrow', () => { this.#edit(item.id, { from: item.from ?? null, trigger: item.trigger ?? null }); takeBack(); this.go(item.id); });
    } else if (heard.did === 'changed') {
      await this.ports.reload();
      this.tellNotice(this.chosen === item.id ? '改好了' : `“${begins}…”改好了`, { undo: () => { this.notice = this.lastUndo = null; takeBack(); this.go(item.id); } });
    } else {
      await this.ports.reload();
      const look = () => { this.notice = null; this.go(item.id); this.showsStory = true; this.changed(); };
      if (this.chosen === item.id || !this.ports.isCalled()) look(); else this.tellNotice(heard.did === 'answer' ? `“${begins}…”有回话` : '先记在背面了', { look });
    }
    this.changed();
  }
  // On to the next one in the same pile at once.
  #say(words, item, way, undo) {
    const wasShown = this.chosen === item.id, last = [this.#part, this.#place];
    if (wasShown) this.trips[this.spot(item.id)] = way;
    this.height += way === 'dropped' ? -1 : 1;
    if (wasShown) { this.#choose(null); this.#settle(); this.#arrive(item.id, this.#part === last[0] && this.#place === last[1], way); } else this.#remember();
    const shown = this.chosen;
    this.tellNotice(words, { undo: () => {
      this.notice = this.lastUndo = null; this.answered = 0;
      this.#returning = way; undo(); this.#returning = null;
      if (!wasShown) this.go(shown);
    } });
    this.answered = Date.now();
  }
}
