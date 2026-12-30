// Who looks through the conversations, and what is left alone. The command keeps it all; this only shows and changes it.
import { dayOf, hour } from './days.js';
import { about, button, command, iconButton, invoke, listen, make, sign } from './bridge.js';

const isMac = about.system === 'macos', here = isMac ? '这台 Mac' : '这台电脑', shortcut = isMac ? '⌥L' : 'Alt+L';
const near = path => path.startsWith(`${about.home}/`) ? `~${path.slice(about.home.length)}` : path;
const at = time => `${dayOf(time)} ${hour(time)}`;

// MARK: a card of settings

export const group = (name, ...rows) => { const [head, ...rest] = Array.isArray(name) ? name : [name]; return make('section', 'group', head && make('div', 'head', make('h2', '', head), ...rest), make('div', 'rows', ...rows.filter(Boolean))); };
// What it is on the left, how it stands in quiet words, and the control on the right.
export const setting = (name, control, aside = '') => make('div', 'setting', make('span', 'name', name), aside && make('span', 'aside', aside), ...[control].flat().filter(Boolean));
function choose(name, options, value, act) {
  const element = make('select');
  element.setAttribute('aria-label', name);
  for (const [key, words] of options) { const option = make('option', '', words); option.value = key; option.selected = key === value; element.append(option); }
  element.onchange = () => act(options[element.selectedIndex][0]);
  return make('span', 'choose', element, sign('right'));
}
function turn(name, isOn, act) { const element = button('', () => { const now = element.getAttribute('aria-checked') !== 'true'; element.setAttribute('aria-checked', now); act(now); }, 'switch'); element.setAttribute('role', 'switch'); element.setAttribute('aria-checked', isOn); element.setAttribute('aria-label', name); return element; }

// MARK: who judges

const why = (kind, name, isOwn) => ({ login: `${name} 未登录。请在终端中登录后重试。`, quota: `${name} 的额度已用完。请选择其他服务，或在额度恢复后重试。`, model: isOwn ? '找不到该模型，请检查模型名称。' : `${name} 当前的模型不可用，请在 ${name} 中更换模型。`, busy: `${name} 正忙，请稍后重试。`, key: 'API 密钥无效或没有权限。', address: '无法连接到该地址。', missing: `未找到 ${name}。`, format: '该模型的回复格式不符合要求，请更换模型。' })[kind] ?? `${name} 没有响应，请重试。`;
export class Engines {
  saved = null; models = null; picked = ''; address = ''; model = ''; judge = ''; secret = ''; isTrying = false; problem = ''; result = '';
  changed = () => {}; chosen = () => {};
  get all() { return [...this.saved?.here ?? [], { key: 'api', name: '自定义 API' }]; }
  get isUnasked() { return !!this.saved && !this.saved.engine; }
  get isNew() { return !!this.saved && (this.picked !== (this.saved.engine ?? '') || this.picked === 'api' && (this.address !== this.saved.address || this.model !== this.saved.model || this.judge !== this.saved.judge || !!this.secret)); }
  get isComplete() { return !this.isTrying && (this.picked !== 'api' || !!this.address.trim() && !!this.model.trim()); }
  name(key) { return [...this.all, { key: 'none', name: '关闭' }].find(engine => engine.key === key)?.name ?? ''; }
  pick(key) { this.picked = key; this.problem = this.result = ''; this.changed(); }
  async load() {
    const { isDone, text } = await command(['settings']);
    if (!isDone) return;
    this.saved = JSON.parse(text);
    Object.assign(this, { picked: this.saved.engine ?? this.all[0].key, address: this.saved.address, model: this.saved.model, judge: this.saved.judge, secret: '', problem: '', result: '' });
  }
  // Doubao has to ask for them, so they come after the page.
  async loadModels() {
    const { engine } = this.saved, { isDone, text } = await command(['models']);
    if (engine !== this.saved.engine) return;
    this.models = isDone ? JSON.parse(text) : null; this.changed();
  }
  // Tried with one short question first, so what is saved is known to work.
  async use(key) {
    this.isTrying = true; this.problem = this.result = ''; this.changed();
    const { isDone, text } = await command(['use'], key === 'api' ? { engine: key, address: this.address.trim(), model: this.model.trim(), judge: this.judge.trim(), secret: this.secret.trim() } : { engine: key });
    this.isTrying = false;
    if (!isDone) { this.problem = why(text, this.name(key), key === 'api'); return this.changed(); }
    await this.load(); this.changed(); this.chosen(); this.loadModels();
  }
  // Kept only once the model has answered.
  async useModel(part, key) {
    const chosen = Object.fromEntries(['finder', 'judge'].map(name => [name, name === part ? key : this.models[name].find(model => model.isChosen)?.key]));
    this.isTrying = true; this.problem = this.result = ''; this.changed();
    const { isDone, text } = await command(['use'], { engine: this.saved.engine, ...chosen });
    this.isTrying = false;
    if (isDone) { for (const model of this.models[part]) model.isChosen = model.key === key; this.result = '模型可用'; } else this.problem = text === 'model' ? '该模型不可用，已保留原来的选择。' : why(text, this.name(this.saved.engine));
    this.changed();
  }
  async test() {
    this.isTrying = true; this.problem = this.result = ''; this.changed();
    const { isDone, text } = await command(['try']), found = isDone ? JSON.parse(text) : { finder: 'other', judge: 'other' }, isOwn = this.saved.engine === 'api';
    this.isTrying = false;
    const told = { model: isOwn ? '找不到该模型，请检查模型名称。' : '该模型不可用，请更换模型。', missed: '未能从示例对话中找到待办，请更换模型。', refused: '未能正确判断示例待办，请更换模型。' };
    const [finder, judge] = ['finder', 'judge'].map(part => found[part] && (told[found[part]] ?? why(found[part], this.name(this.saved.engine), isOwn)));
    if (finder && finder === judge) this.problem = finder; else this.problem = [finder && `识别：${finder}`, judge && `审核：${judge}`].filter(Boolean).join('');
    if (!this.problem) this.result = '识别和审核均可用';
    this.changed();
  }
  // Which model does which part of the work, and whether it can.
  parts() {
    if (!this.saved.engine || this.saved.engine === 'none' || this.isNew) return [];
    const words = this.saved.engine === 'codex' ? ['识别强度', '审核强度'] : ['识别模型', '审核模型'], uses = ['查找待办', '筛选待办、撰写 prompt'], test = button('测试', () => this.test(), 'key');
    test.disabled = this.isTrying;
    const rows = ['finder', 'judge'].map((part, n) => {
      const all = this.models?.[part];
      if (!all?.length) return null;
      const list = choose(words[n], all.map(model => [model.key, model.isUsual ? `${model.name}（默认）` : model.name]), all.find(model => model.isChosen)?.key, key => this.useModel(part, key));
      list.querySelector('select').disabled = this.isTrying;
      return setting(words[n], list, uses[n]);
    });
    return [...rows, setting('模型测试', test, this.isTrying ? '正在测试…' : this.result), this.problem && make('div', 'setting', note(this))];
  }
  fields(isWhole = false) {
    if (this.picked !== 'api') return [];
    const entry = (name, key, hint, type = 'text') => {
      const field = make('input', 'entry');
      Object.assign(field, { type, value: this[key], placeholder: hint, spellcheck: false, autocomplete: 'off' }); field.setAttribute('aria-label', name); field.dataset.keep = key;
      field.oninput = () => { this[key] = field.value; for (const main of document.querySelectorAll('[data-main]')) main.disabled = !this.isComplete; if (!this.wasNew !== !this.isNew) { this.wasNew = this.isNew; this.changed(); } };
      return setting(name, field);
    };
    return [entry('API 地址', 'address', 'https://api.deepseek.com'), entry('API 密钥', 'secret', this.saved?.hasKey && this.address === this.saved.address ? '已保存' : '本机模型可留空', 'password'), ...isWhole ? [entry('识别模型', 'model', '与服务商提供的名称一致'), entry('审核模型', 'judge', '与识别模型相同')] : [entry('模型名称', 'model', '与服务商提供的名称一致')]];
  }
}
// What the press beside it leads to, or what went wrong with the last one.
export function note(engines) {
  if (engines.problem) return make('span', 'note wrong', sign('wrong'), make('span', '', engines.problem));
  if (engines.isTrying) return make('span', 'note late', make('span', 'spin'), '正在测试连接…');
  return make('span', 'note', { none: '停止读取对话，已有待办仍会按时提醒。', api: `费用由服务商收取。使用本机模型时免费，对话不会离开${here}。` }[engines.picked] ?? `使用你的 ${engines.name(engines.picked)} 额度。`);
}

// MARK: the window

export async function show() {
  const engines = new Engines(), page = make('main', 'form');
  let activity = null, system = {}, isLooking = false, reading = null, words = null, problem = '';
  document.body.append(page);

  const prefer = change => command(['prefer'], change);
  function collecting() {
    const today = activity?.entries.filter(entry => dayOf(entry.at) === '今天').length ?? 0, isMain = engines.isNew, apply = isMain && button(engines.picked === 'none' ? '关闭' : '应用', () => engines.use(engines.picked), 'key strong');
    if (apply) { apply.dataset.main = ''; apply.disabled = !engines.isComplete; }
    const now = button('立即检查', () => invoke('collect'), 'key'), record = button('查看', () => { reading = {}; draw(); }, 'key');
    now.disabled = isLooking; record.disabled = !activity?.entries.length;
    return group('自动收集', setting('AI 服务', choose('AI 服务', [...engines.all, { key: 'none', name: '关闭' }].map(engine => [engine.key, engine.name]), engines.picked, key => engines.pick(key))), ...engines.fields(true),
      apply && make('div', 'setting', note(engines), make('span', 'space'), apply), ...engines.parts(),
      activity && engines.saved.engine !== 'none' && setting('上次检查', now, isLooking ? '正在检查…' : activity.looked ? at(activity.looked) : '从未'), activity && setting('发送记录', record, `今天 ${today} 次`));
  }
  function reminders({ saved }) {
    const some = [0, 1, 3, 5, 10], counts = some.includes(saved.perDay) ? some : [...some, saved.perDay].sort((a, b) => a - b), hours = Array.from({ length: 24 }, (_, n) => [n, `${String(n).padStart(2, '0')}:00`]), isShut = saved.perDay > 0 && system.may_notify === false;
    return group('通知', setting('每日上限', [isShut && isMac && button('打开系统设置', () => invoke('open_notifications'), 'key'), choose('每日上限', counts.map(count => [count, count ? `${count} 次` : '关闭']), saved.perDay, count => { saved.perDay = count; prefer({ perDay: count }); draw(); })], isShut ? '系统通知未开启' : ''),
      saved.perDay > 0 && setting('免打扰时段', [choose('开始', hours, saved.quiet[0], from => { saved.quiet = [from, saved.quiet[1]]; prefer({ quiet: saved.quiet }); }), make('span', 'aside', '至'), choose('结束', hours, saved.quiet[1], to => { saved.quiet = [saved.quiet[0], to]; prefer({ quiet: saved.quiet }); })]));
  }
  function sources({ saved }) {
    return saved.agents.length ? group('对话来源', ...[...saved.agents].sort((a, b) => (b.latest ?? 0) - (a.latest ?? 0)).map(agent => {
      const folder = agent.isRead && agent.place && iconButton('folder', `打开 ${near(agent.place)}`, () => invoke('open_path', { path: agent.place }));
      return setting(agent.name, [folder, turn(agent.name, agent.isRead, isOn => { agent.isRead = isOn; prefer({ unread: saved.agents.filter(agent => !agent.isRead).map(agent => agent.key) }); draw(); })], agent.isRead ? agent.latest ? `上次使用：${dayOf(agent.latest)}` : '近期未使用' : '');
    })) : null;
  }
  function skipped({ saved }) {
    const skip = folders => { saved.skip = folders; prefer({ skip: folders }); draw(); };
    const add = button('添加…', async () => { const found = await invoke('pick_folders', { title: '添加', many: true }); if (found.length) skip([...new Set([...saved.skip, ...found])]); }, 'key');
    return group(['排除的文件夹', add], ...saved.skip.length ? saved.skip.map(folder => { const line = setting(near(folder), iconButton('cross', `移除 ${near(folder)}`, () => skip(saved.skip.filter(other => other !== folder)))); line.title = folder; return line; }) : [make('div', 'setting none', '无')]);
  }
  function general({ saved }) {
    const link = async isOn => {
      saved.linked = isOn;
      const { isDone, text } = await command(['link', isOn ? 'on' : 'off']);
      problem = isDone ? '' : text.includes('moved') ? '请先将 Later 拖入“应用程序”文件夹，再重新打开。' : text.includes('taken') ? `${text.split('taken ').at(-1).trim()} 已存在，且不属于 Later。` : text.trim();
      if (!isDone) saved.linked = !isOn;
      draw();
    };
    const writes = setting('允许 Agent 写入待办', turn('允许 Agent 写入待办', saved.linked, link)); writes.title = '安装 later 命令，并为 Claude Code 和 Codex 安装 skill';
    return group('通用', system.has_shortcut !== null && setting('全局快捷键', button(system.shortcut ? '清除' : `设为 ${shortcut}`, async () => { system = await invoke('set_shortcut', { isOn: !system.shortcut }); draw(); }, 'key'), system.is_taken ? `${shortcut} 已被其他应用占用` : system.shortcut ? shortcut : ''),
      writes, problem && make('div', 'setting', make('span', 'note wrong', sign('wrong'), make('span', '', problem))), setting('登录时打开', turn('登录时打开', !!system.at_login, async isOn => { system = await invoke('set_login', { isOn }); draw(); })));
  }
  function kept() {
    const size = activity?.size ?? 0, clear = button('清除', async () => { await command(['clear']); await glance(); }, 'key');
    clear.disabled = isLooking;
    return group('本地数据', setting('对话缓存和发送记录', clear, size < 1e6 ? `${Math.round(size / 1000)} KB` : `${(size / 1e6).toFixed(1)} MB`), setting('数据文件夹', button(isMac ? '在访达中显示' : '打开', () => invoke('show_data'), 'key')));
  }

  // MARK: what went to a model in the last week, word for word

  function record() {
    const head = (name, aside, leave) => make('header', '', iconButton('left', '返回', leave), make('h2', '', name), make('span', 'space'), make('span', 'aside', aside));
    if (reading.id) {
      const part = (name, text) => group(name, make('div', 'text', text));
      return [head(reading.what, `${reading.engine}，${at(reading.at)}`, () => { reading = {}; words = null; draw(); }), make('div', 'scroll', make('div', 'title', make('h1', '', reading.about), make('p', '', reading.came)), ...words ? [part('发送内容', words.text), part('AI 回复', words.answer), part('固定指令', words.rules)] : [])];
    }
    const days = Map.groupBy ? Map.groupBy(activity?.entries ?? [], entry => dayOf(entry.at)) : (activity?.entries ?? []).reduce((all, entry) => all.set(dayOf(entry.at), [...all.get(dayOf(entry.at)) ?? [], entry]), new Map());
    const line = entry => button([make('span', 'hour', hour(entry.at)), make('span', 'what', make('b', '', entry.about || entry.what), make('span', '', `${entry.what}：${entry.came}`)), sign('right')], async () => { reading = entry; words = null; draw(); const { text } = await command(['sent', String(entry.id)]); if (reading === entry) { words = JSON.parse(text); draw(); } }, 'whole entry-line');
    return [head('发送记录', '仅存储在本机，保留 7 天', () => { reading = null; draw(); }), make('div', 'scroll', ...[...days].map(([day, entries]) => group(day, ...entries.map(line))))];
  }

  let place = 0, look = '';
  function draw() {
    if (!engines.saved) return;
    const now = JSON.stringify([engines.saved, engines.picked, engines.isTrying, engines.problem, engines.result, engines.models, engines.isNew, activity, system, isLooking, reading, words, problem]);
    if (now === look) return;
    look = now;
    const was = page.querySelector('.scroll'), kind = reading ? reading.id ?? 'list' : 'form', field = document.activeElement?.dataset?.keep, spot = field && [document.activeElement.selectionStart, document.activeElement.selectionEnd];
    if (was && page.dataset.kind === 'form') place = was.scrollTop;
    const top = was && page.dataset.kind === String(kind) ? was.scrollTop : kind === 'form' ? place : 0;
    page.dataset.kind = kind;
    page.replaceChildren(...reading ? record() : [make('div', 'scroll', ...[collecting(), reminders(engines), sources(engines), skipped(engines), general(engines), kept(), group('关于', setting('版本', button('查看更新', () => invoke('open_url', { url: 'https://github.com/IM594/later/releases' }), 'key'), about.version))].filter(Boolean))]);
    page.querySelector('.scroll').scrollTop = top;
    if (field) { const again = page.querySelector(`[data-keep="${field}"]`); again?.focus(); if (again) again.setSelectionRange(...spot); }
  }
  async function glance() { const { isDone, text } = await command(['sent']); if (isDone) activity = JSON.parse(text); system = await invoke('system'); draw(); }
  engines.changed = draw; engines.chosen = () => { invoke('chosen', { engine: engines.saved.engine }); draw(); };
  listen('collecting', ({ payload }) => { isLooking = payload; glance(); });
  // Both can be changed in the system's own settings meanwhile.
  listen('opened', async () => { reading = words = null; await engines.load(); await glance(); engines.loadModels(); });
  setInterval(() => { if (document.visibilityState === 'visible') glance(); }, 10000);
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' || (event.metaKey || event.ctrlKey) && event.key === 'w') { event.preventDefault(); if (event.key === 'Escape' && reading) { reading = reading.id ? {} : null; words = null; draw(); } else invoke('close_settings'); }
    if (event.key === 'Enter' && !event.isComposing && event.target.tagName !== 'BUTTON') page.querySelector('[data-main]:enabled')?.click();
  });
  await engines.load(); await glance(); invoke('ready'); engines.loadModels();
}
