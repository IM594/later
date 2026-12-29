// The way from a page to the app and to the command.
export const { invoke } = window.__TAURI__.core;
export const { listen } = window.__TAURI__.event;
export async function command(words, input = '') {
  const [status, text] = await invoke('command', { arguments: words, input: typeof input === 'string' ? input : JSON.stringify(input) });
  return { isDone: status === 0, text };
}
export const about = await invoke('about');
document.documentElement.dataset.system = about.system;

export function make(tag, name = '', ...inside) {
  const element = document.createElement(tag);
  if (name) element.className = name;
  element.append(...inside.filter(part => part !== null && part !== undefined && part !== ''));
  return element;
}
const shapes = {
  left: 'M10 3 5 8l5 5', right: 'm6 3 5 5-5 5', moon: 'M13.4 9.6A5.8 5.8 0 0 1 6.4 2.6a5.8 5.8 0 1 0 7 7Z', check: 'm3 8.6 3.4 3.6L13 4', cross: 'm3.8 3.8 8.4 8.4M12.2 3.8l-8.4 8.4',
  told: 'M2 4.5A1.5 1.5 0 0 1 3.5 3h9A1.5 1.5 0 0 1 14 4.5v6a1.5 1.5 0 0 1-1.5 1.5H8l-3 2.5V12H3.5A1.5 1.5 0 0 1 2 10.5ZM5 6.2h6M5 8.8h4',
  stop: 'M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11ZM8 6.8a1.2 1.2 0 1 0 0 2.4 1.2 1.2 0 0 0 0-2.4Z', next: 'M2.5 8h11M9 3.5 13.5 8 9 12.5',
  day: 'M3.5 3.5h9a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-8a1 1 0 0 1 1-1ZM2.5 6.8h11M5.5 2v2.5M10.5 2v2.5',
  quote: 'M6.5 4C4.3 4.7 3 6.3 3 8.5v3h3.7V8H4.9M13 4c-2.2.7-3.5 2.3-3.5 4.5v3h3.7V8h-1.8', window: 'M3 3h10a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1ZM2 6h12M4 4.5h.01M6 4.5h.01',
  gear: 'M2.5 5h6M12 5h1.5M10.2 3.3a1.7 1.7 0 1 0 0 3.4 1.7 1.7 0 0 0 0-3.4ZM13.5 11h-6M4 11H2.5M5.8 9.3a1.7 1.7 0 1 0 0 3.4 1.7 1.7 0 0 0 0-3.4Z',
  side: 'M3 3h10a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1ZM6 3v10', folder: 'M2 12.5v-9h4l1.5 2H14v7Z', wrong: 'M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11ZM8 5.3v3.2M8 10.7h.01',
};
export function sign(name) {
  const space = 'http://www.w3.org/2000/svg', picture = document.createElementNS(space, 'svg'), line = document.createElementNS(space, 'path');
  picture.setAttribute('viewBox', '0 0 16 16'); picture.setAttribute('aria-hidden', 'true'); line.setAttribute('d', shapes[name]); picture.append(line);
  return picture;
}
export function button(words, act, name = '') {
  const element = make('button', name, ...[words].flat());
  element.type = 'button'; element.onclick = act;
  return element;
}
export function iconButton(name, words, act, look = 'icon') { const element = button(sign(name), act, look); element.title = words; element.setAttribute('aria-label', words); return element; }

document.addEventListener('contextmenu', event => event.preventDefault());
