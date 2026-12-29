// Days and sentences, as people say them.
const DAY = 86400000, pad = number => String(number).padStart(2, '0');
export const moment = text => { const [year, month, day, hour = 0, minute = 0] = text.match(/\d+/g).map(Number); return new Date(year, month - 1, day, hour, minute); };
const midnight = date => new Date(date.getFullYear(), date.getMonth(), date.getDate());
export const plain = date => `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
export const today = () => plain(new Date());
export const tomorrow = () => { const date = new Date(); date.setDate(date.getDate() + 1); return plain(date); };
export const away = (text, now = new Date()) => Math.round((moment(text.slice(0, 10)) - midnight(now)) / DAY);
export const short = text => { const date = moment(text); return `${date.getMonth() + 1} 月 ${date.getDate()} 日`; };
export const whole = text => `${short(text)} 星期${'日一二三四五六'[moment(text).getDay()]}${text.slice(10)}`;
export const until = text => { const days = away(text); return days < 0 ? '已过期' : ['今天', '明天', '后天'][days] ?? short(text); };
export const stamp = text => (text ? Date.parse(text) || 0 : 0) / 1000;
export const hour = at => { const date = new Date(at * 1000); return `${pad(date.getHours())}:${pad(date.getMinutes())}`; };
export const dayOf = at => {
  const date = new Date(at * 1000), days = Math.round((midnight(new Date()) - midnight(date)) / DAY);
  return days === 0 ? '今天' : days === 1 ? '昨天' : `${date.getFullYear() === new Date().getFullYear() ? '' : `${date.getFullYear()} 年 `}${date.getMonth() + 1} 月 ${date.getDate()} 日`;
};
const isHan = letter => /\p{Script=Han}/u.test(letter ?? ''), isPlain = letter => /[\x00-\x7f]/.test(letter);

// Sentences hold exact moments, {2026-12-31}, {2026-12-31 15:00} or, for a length of time, {+2026-12-31 15:00}; `live` in the command does the same.
export function live(text, now = new Date(), exact = false) {
  let result = '', last = 0;
  for (const found of text.matchAll(/\{(\+?)(\d{4}-\d\d-\d\d)(?: (\d\d:\d\d))?\}/g)) {
    result += text.slice(last, found.index); last = found.index + found[0].length;
    const [, length, date, time] = found, rest = text.slice(last), days = away(date, now), left = time ? Math.round((moment(`${date} ${time}`) - now) / 60000) : 0;
    let words;
    if (exact) words = whole(date + (time ? ` ${time}` : ''));
    else if (length && left >= 1 && left < 60) words = `${left} 分钟后`;
    else if (length && left >= 60 && left < 1440) words = `${Math.round(left / 60)} 小时后`;
    else {
      const near = !time && /^[之以]?[前后]/.test(rest) ? null : { '-2': '前天', '-1': '昨天', 0: '今天', 1: '明天', 2: '后天' }[days];
      words = near ?? (Math.abs(days) > 300 ? `${date.slice(0, 4)} 年 ` : '') + short(date);
      if (time) words += ` ${time}`;
    }
    if (isHan(result.at(-1)) && isPlain(words[0])) result += ' ';
    result += words;
    if (isPlain(words.at(-1)) && isHan(rest[0])) result += ' ';
  }
  return result + text.slice(last);
}
// What the words of a sentence stand for: “后天”是 12 月 31 日 星期四.
export const meanings = (text, now = new Date()) => [...text.matchAll(/\{\+?\d{4}-[^}]*\}/g)].map(([found]) => { const words = live(found, now), full = live(found, now, true); return full.startsWith(words) ? full : `“${words}”是 ${full}`; });

export function sentences(text) {
  const lines = [''];
  for (const letter of text) { if ('。？'.includes(lines.at(-1).at(-1) || ' ') && letter !== '”') lines.push(''); lines[lines.length - 1] += letter; }
  return lines;
}

// Chinese has no spaces, so a line can break in the middle of a word; a word joiner keeps its characters together.
const segments = new Intl.Segmenter('zh', { granularity: 'word' }), phrases = new Map();
export function phrased(text) {
  if (phrases.has(text)) return phrases.get(text);
  let result = '', wasHan = false, wasLone = false, held = 0;
  for (const { segment: word } of segments.segment(text)) {
    const han = /^\p{Script=Han}+$/u.test(word), size = [...word].length;
    // A line starts neither with a particle nor right after a lone character that belongs to what follows.
    const isParticle = han && size === 1 && '的了吗呢吧着过们地得啊呀'.includes(word), joins = result !== '' && han && wasHan && (isParticle || wasLone && held + size < 5);
    if (joins) result += '\u2060';
    [held, wasHan, wasLone] = [(joins ? held : 0) + size, han, han && size === 1 && !isParticle];
    result += han ? [...word].join('\u2060') : word;
  }
  phrases.set(text, result);
  return result;
}
