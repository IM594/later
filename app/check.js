// What a window does with an item, without a window and without the real list. Run by ./check.sh.
import { Board, choicesOf, isDated } from './page/board.js';
import { away, live, meanings, moment, phrased, plain, sentences, today, tomorrow } from './page/days.js';

let failed = 0;
const expect = (name, holds) => { if (!holds) { failed += 1; console.log('FAIL', name); } };
const same = (one, other) => JSON.stringify(one) === JSON.stringify(other);
const day = today(), soon = tomorrow(), store = () => ({
  items: [
    { id: 'plain', ask: 'Plain.', at: '2026-01-01T00:00:00Z' },
    { id: 'urgent', ask: 'Urgent.', urgent: true, at: '2026-01-01T00:00:00Z', stop: 's', next: 'n' },
    { id: 'due', ask: 'Due.', due: day, at: '2026-01-01T00:00:00Z', buttons: [{ label: 'Copy', do: 'copy', with: 'text' }, { label: 'Done', do: 'done' }] },
    { id: 'tomorrow', ask: 'Dated.', from: soon, at: '2026-01-01T00:00:00Z' },
    { id: 'waits', ask: 'Waits.', trigger: 'release', at: '2026-01-01T00:00:00Z' },
    { id: 'quiet', ask: 'Quiet?', quiet: true, kind: 'reply', buttons: [{ label: 'Yes', do: 'reply', with: 'yes' }] },
    { id: 'old', ask: 'Old.', done: `${day}T01:00:00.123Z` }],
  triggers: [{ id: 'release', name: 'release' }], refused: [{ id: 'no', title: 'No', said: day, why: 'w' }] });
const copyOf = value => JSON.parse(JSON.stringify(value));

const board = new Board(), saved = [];
let copied = '', handed = null;
Object.assign(board.ports, { save: change => saved.push(JSON.stringify(change)), copy: text => { copied = text; }, handoff: async (item, decision) => { handed = [item.id, decision ?? null]; return `all about ${item.id}`; } });
board.load(store());
// As if some time had passed since the last answer.
const later = () => { board.answered = 0; }, item = id => [...board.store.items, ...board.store.refused].find(item => item.id === id), ids = items => items.map(item => item.id), undo = () => board.notice.undo();

expect('due before urgent before the rest', same(ids(board.ready), ['due', 'urgent', 'plain']));
expect('starts with the first', board.chosen === 'due');
{ const arrived = store(), other = new Board(); arrived.items[0].came = day; delete arrived.items[1].urgent; other.load(arrived); expect('what was put off until today is not at the end', same(ids(other.ready), ['due', 'plain', 'urgent'])); }
board.turn(-1); expect('nothing before the first', board.chosen === 'due');
board.turn(1); board.turn(1); board.turn(1); expect('stops at the last', board.chosen === 'plain' && !board.neighbour(1));
expect('looking around saves nothing', !saved.length);

board.turn(-1); board.story(); board.finish(item('urgent'));
expect('finished', item('urgent').done && saved.at(-1).includes('"done":"20'));
expect('goes straight on with the next one', board.chosen === 'plain' && !board.showsStory && board.trips[board.spot('urgent')] === 'done' && board.notice.undo);
board.finish(item('plain')); expect('the second half of a double click answers nothing', !item('plain').done); later();
board.go('due'); board.turn(1); expect('skips what is done', board.chosen === 'plain');
board.reopen(item('urgent')); expect('reopened', board.ready.length === 3 && board.chosen === 'urgent' && saved.at(-1).includes('"done":null'));

board.postpone(item('urgent')); expect('postponed', item('urgent').from === soon && !ids(board.ready).includes('urgent'));
undo(); expect('postponing undone', !item('urgent').from && board.chosen === 'urgent' && saved.at(-1).includes('"from":null'));
later(); board.story(); board.pick(); expect('asks for a day', board.isPicking && board.isTurned && !board.showsStory && board.back() && !board.isTurned);
board.pick(); board.turn(1); expect('going on puts the days away', !board.isPicking); board.turn(-1);
{ const far = new Date(); far.setDate(far.getDate() + 30); const chosen = plain(far);
  board.pick(); board.postpone(item('urgent'), chosen); expect('put off until the chosen day', item('urgent').from === chosen && !board.isPicking && board.chosen === 'plain' && board.notice.words === `${board.when(item('urgent'))}`); later();
  board.go('urgent'); board.postpone(item('urgent')); expect('and moved to another', item('urgent').from === soon); later();
  undo(); expect('which is taken back to the chosen day', item('urgent').from === chosen); board.postpone(item('urgent')); undo(); later(); board.store.items.find(one => one.id === 'urgent').from = undefined; board.go('urgent');
  board.postpone(item('quiet'), chosen); expect('a question with a day is asked again on it', same(saved.at(-1), JSON.stringify({ items: { quiet: { from: chosen, quiet: null } } })) && !board.quiet.length && ids(board.dated).includes('quiet'));
  undo(); expect('and is quiet again when taken back', item('quiet').quiet && !item('quiet').from); later();
  board.postpone(item('waits'), chosen); expect('a day takes the place of a condition', !item('waits').trigger && ids(board.dated).includes('waits')); undo(); expect('which comes back too', item('waits').trigger === 'release'); later(); board.go('urgent'); }
board.drop(item('urgent')); expect('dropped', same(ids(board.dropped), ['urgent']) && saved.at(-1) === '{"reject":["urgent"]}');
undo(); expect('taken back', !board.dropped.length && board.chosen === 'urgent' && saved.at(-1) === '{"rescue":["urgent"]}');

expect('tomorrow is one day away', away(tomorrow()) === 1 && away(plain(new Date())) === 0);
const main = () => choicesOf(item('due'))[0];
board.go('due'); await board.press(item('due'), main());
expect('hands over the whole item', same(handed, ['due', null]) && board.draft === 'all about due' && board.isTurned);
expect('nothing is copied before it is read', !copied);
board.load(copyOf(board.store)); expect('new data keeps the text on screen', board.draft !== null && board.chosen === 'due');
expect('back from the text', board.back() && board.draft === null && board.chosen === 'due');
await board.press(item('due'), main()); board.turn(1); expect('going on puts the text away', board.chosen === 'urgent' && !board.isTurned); board.turn(-1); expect('and it stays away', !board.isTurned); later();
board.story(); await board.press(item('due'), main()); expect('one step back from the text, wherever it was opened', board.back() && !board.isTurned); later();
await board.press(item('due'), main()); board.copyDraft(); expect('the second half of a double click copies nothing', !copied); later(); board.copyDraft();
expect('copying is the last press: on to the next, asked again tomorrow', copied === 'all about due' && board.draft === null && item('due').from === soon && board.chosen === 'urgent');
undo(); expect('copying undone', board.chosen === 'due' && !item('due').from);
board.go('plain'); board.finish(item('plain')); expect('after the last comes the first', board.chosen === 'due'); undo();

handed = null; later(); board.load(copyOf(board.store)); board.go('due'); await board.prepare(item('due')); expect('fetched ahead', same(handed, ['due', null]) && board.draft === null);
{ const ask = board.ports.handoff; let give; board.ports.handoff = () => new Promise(done => { give = done; });
  board.go('urgent'); const asking = board.hand(item('urgent')); board.go('due'); give('all about urgent'); await asking; expect('a text that comes too late is not laid on another card', !board.isTurned); board.ports.handoff = ask; }
handed = null; await board.press(item('due'), main()); expect('and shown without asking again', handed === null && board.draft === 'all about due'); board.back(); later();
board.load(copyOf(board.store)); await board.press(item('due'), main()); expect('new data, fetched anew', same(handed, ['due', null])); board.back(); later();
board.go('quiet'); expect('an item from another pile keeps to its pile', same(ids(board.pages), ['quiet']) && !board.neighbour(1));
await board.press(item('quiet'), choicesOf(item('quiet'))[0]); expect('an answer goes into the handoff', same(handed, ['quiet', 'yes']) && board.draft !== null); board.back();
await board.press(item('quiet'), { label: '', do: 'copy', with: 'address', then: 'Paste it' }); expect('an address is copied as it is', copied === 'address' && board.draft === null && board.chosen === 'quiet');
board.finish(item('quiet')); expect('after the last of a pile comes what can be done now', board.chosen === 'due'); undo(); expect('taken back to its pile', board.chosen === 'quiet');
board.story(); expect('turns back, then closes', board.back() && !board.showsStory && !board.back());
board.go('plain'); board.go('quiet'); board.leaveList(); expect('the small window opens on the card it was left on', board.chosen === 'plain');
board.appear(Date.now() / 1000); expect('and stays there however long it takes', board.chosen === 'plain');
board.typed.plain = 'half a sentence'; board.appear(0); expect('what is half typed is not left', board.chosen === 'plain'); delete board.typed.plain;
board.appear(0); expect('what has just come in is shown first', board.chosen === 'due');
board.go('plain'); board.resting = 'plain'; board.resume(); expect('opened again after a restart', board.chosen === 'plain');
board.resting = 'gone'; board.resume(); expect('or with the first when that one is over', board.chosen === 'due');
board.go('quiet'); later(); board.drop(item('plain')); expect('what is answered from the list leaves the card alone', board.chosen === 'quiet' && board.dropped.length === 1); undo(); expect('and so does taking it back', board.chosen === 'quiet' && !board.dropped.length);
later(); board.finish(item('plain')); board.hush(); board.undo(); expect('undone after the words have gone', !item('plain').done && board.chosen === 'quiet');
board.go('urgent'); { const elsewhere = copyOf(board.store); elsewhere.items.find(item => item.id === 'urgent').done = '2026-01-02T00:00:00Z'; board.load(elsewhere); }
expect('settled elsewhere: says so and goes on', board.chosen !== 'urgent' && board.item && board.notice.undo);
board.undo(); expect('which can be undone', board.chosen === 'urgent' && !item('urgent').done); later();
board.go('due'); let leaps = board.leaps; board.turn(1); board.go('due'); expect('a neighbour is no leap', board.leaps === leaps && !board.trips[board.spot('due')]);
board.go('quiet'); expect('far on: the old one leaves', board.leaps === leaps + 1 && board.trips[board.spot('due', leaps)] === 'onward');
board.go('due'); expect('far back: the new one comes', board.leaps === leaps + 2 && board.trips[board.spot('due')] === 'backward');
board.go('quiet'); later(); board.finish(item('quiet')); expect('answered, then on to another pile', board.leaps === leaps + 4 && board.trips[board.spot('quiet', leaps + 3)] === 'done');
board.undo(); expect('and it comes back the same way', board.leaps === leaps + 5 && board.trips[board.spot('quiet')] === 'done' && board.chosen === 'quiet'); later();
board.go('old'); expect('what is over lies alone', same(ids(board.pages), ['old']) && board.isPast(item('old')) && !board.neighbour(1));
expect('when', board.when(item('due')).startsWith('今天，') && board.when(item('waits')) === '等release' && board.when(item('urgent')) === '越早越好' && board.when(item('plain')) === null);
expect('colour only for what presses', ['due', 'urgent'].every(id => board.isPressing(item(id))) && !['plain', 'tomorrow', 'waits', 'quiet', 'old'].some(id => board.isPressing(item(id))));
expect('every open item is in the list once', same(board.groups.flatMap(group => ids(group.items)).sort(), ['due', 'plain', 'quiet', 'tomorrow', 'urgent', 'waits']));
board.fire(board.store.triggers[0]); expect('condition met', ids(board.ready).includes('waits'));
undo(); expect('condition taken back', !ids(board.ready).includes('waits'));
board.rescue(item('no')); expect('refused item taken in', board.chosen === 'no' && !board.refused.length);

later(); expect('reminder: later', !board.answer('plain', 'later') && item('plain').from === soon);
later(); expect('reminder: something to paste shows the window', board.answer('due', 'first')); await Promise.resolve(); await Promise.resolve(); expect('with the text', board.draft !== null);
expect('reminder: finished item does nothing', !board.answer('old', 'first'));
expect('due today is news once', board.news(Date.now() / 1000 - 86400) && !board.news(Date.now() / 1000));

board.load(store()); later();
let understand, change = () => {};
board.ports.listen = () => { const answer = new Promise(done => { understand = done; }); return answer; };
board.ports.reload = async () => { const after = copyOf(board.store); change(after); board.load(after); };
async function tell(id, words, heard, meanwhile = () => {}) { board.typed[id] = words; const telling = board.tell(item(id)); meanwhile(); understand(heard); await telling; later(); }
const edit = (id, act) => after => act(after.items.find(item => item.id === id));
board.go('due'); board.typed.due = '  '; await board.tell(item('due')); expect('nothing said, nothing asked', !understand);
await tell('due', ' half of it ', null, () => expect('on its way', board.telling.due === 'half of it' && !board.typed.due));
expect('not understood: the words are still there', board.typed.due === 'half of it' && !Object.keys(board.telling).length && board.notice.isTrouble);
change = edit('due', item => { item.ask = 'The rest?'; }); await tell('due', 'half of it', { did: 'changed', undo: { ask: 'Due.' } });
expect('changed on the spot', item('due').ask === 'The rest?' && board.chosen === 'due' && board.notice.undo && !board.notice.look);
change = () => {}; board.undo(); expect('a change taken back', saved.at(-1) === '{"items":{"due":{"ask":"Due."}}}');
await tell('due', 'did it', { did: 'done', undo: { done: null } }); expect('said to be done: on to the next', item('due').done && board.chosen !== 'due');
board.undo(); expect('and back', !item('due').done && board.chosen === 'due' && saved.at(-1).includes('"done":null')); later();
change = edit('due', item => { item.from = soon; }); await tell('due', 'tomorrow', { did: 'later', undo: { from: null } }); expect('said to be for later', board.chosen !== 'due' && item('due').from === soon);
change = () => {}; board.undo(); expect('and back again', !item('due').from && board.chosen === 'due'); later();
await tell('due', 'never', { did: 'dropped', undo: {} }); expect('said to be dropped', same(ids(board.dropped), ['due']) && board.chosen !== 'due'); board.undo(); expect('dropped, taken back', board.chosen === 'due' && !board.dropped.length); later();
await tell('due', 'where is it', { did: 'answer', undo: {} }); expect('an answer turns the card', board.showsStory && board.chosen === 'due');
await tell('due', 'where is it', { did: 'answer', undo: {} }, () => board.go('plain')); expect('an answer does not pull the user away', board.chosen === 'plain' && !board.showsStory && board.notice.look);
board.notice.look(); expect('until asked', board.chosen === 'due' && board.showsStory && board.notice === null);
await tell('due', 'did it', { did: 'done', undo: {} }, () => board.go('plain')); expect('done elsewhere leaves the card alone', board.chosen === 'plain' && item('due').done); board.undo();
board.store.items = []; board.go(null); expect('nothing left', !board.item && !board.pages.length);

for (const [text, now, wanted] of [['差旅报销{2026-12-31}截止', '2026-12-24 09:00', '差旅报销 12 月 31 日截止'], ['差旅报销{2026-12-31}截止', '2026-12-30 23:59', '差旅报销明天截止'], ['差旅报销{2026-12-31}截止', '2027-01-01 09:00', '差旅报销昨天截止'],
  ['{+2026-12-29 12:00}看结果', '2026-12-29 09:00', '3 小时后看结果'], ['{+2026-12-29 12:00}看结果', '2026-12-29 10:00', '2 小时后看结果'], ['{+2026-12-29 12:00}看结果', '2026-12-29 11:40', '20 分钟后看结果'], ['{+2026-12-29 12:00}看结果', '2026-12-29 14:00', '今天 12:00 看结果'],
  ['{2026-12-30 15:00}开会', '2026-12-29 09:00', '明天 15:00 开会'], ['Wiki {2027-01-13}后打不开', '2027-01-12 09:00', 'Wiki 1 月 13 日后打不开']]) expect(`${now}: ${wanted}, not ${live(text, moment(now))}`, live(text, moment(now)) === wanted);
expect('what a day stands for', same(meanings('差旅报销{2026-12-31}截止', moment('2026-12-29 09:00')), ['“后天”是 12 月 31 日 星期四']));
expect('what a length of time stands for', same(meanings('{+2026-12-29 12:00}看结果', moment('2026-12-29 10:00')), ['“2 小时后”是 12 月 29 日 星期二 12:00']));
expect('a date in full only gains its weekday', same(meanings('{2027-01-08}见', moment('2026-12-29 09:00')), ['1 月 8 日 星期五']));
expect('the whole sentence, exact', live('差旅报销{2026-12-31}截止', moment('2026-12-29 09:00'), true) === '差旅报销 12 月 31 日 星期四截止');
expect('sentences', same(sentences('好，“到了。”再来。行吗？'), ['好，“到了。”再来。', '行吗？']));
expect('words stay together', phrased('有没有自己跟着变化').includes('自\u2060己') && phrased('a b').replaceAll('\u2060', '') === 'a b' && phrased('都齐了。').includes('齐\u2060了'));
expect('dated', isDated({ from: soon }) && !isDated({ from: day }) && !isDated({}));
console.log(failed ? `cards: ${failed} failed` : 'cards: all passed'); process.exit(failed ? 1 : 0);
