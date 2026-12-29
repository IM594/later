//! Sentences are kept with exact moments in them, `{2026-12-31}` or `{2026-12-31 15:00}`, and `{+...}` where a length of time was said.
//! They are put into words again whenever they are shown, so that they never go out of date.
use crate::pattern;
use crate::text::first;
use chrono::{DateTime, Datelike, Days, Local, NaiveDate, NaiveDateTime, TimeDelta, Utc};
use fancy_regex::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

pub fn now() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}
pub fn here_and_now() -> NaiveDateTime {
    Local::now().naive_local()
}
pub fn today() -> String {
    in_days(0)
}
pub fn in_days(count: i64) -> String {
    (here_and_now().date() + TimeDelta::days(count)).format("%Y-%m-%d").to_string()
}
pub fn reached(moment: &str) -> bool {
    moment <= here_and_now().format("%Y-%m-%d %H:%M").to_string().as_str()
}
fn known(moment: &str) -> Option<DateTime<Utc>> {
    Some(NaiveDateTime::parse_from_str(first(moment, 19), "%Y-%m-%dT%H:%M:%S").ok()?.and_utc())
}
/// How many seconds ago something was.
pub fn since(moment: &str) -> f64 {
    known(moment).map_or(f64::MAX, |at| (Utc::now() - at).as_seconds_f64())
}
pub fn local(moment: &str) -> Option<NaiveDateTime> {
    Some(known(moment)?.with_timezone(&Local).naive_local())
}
/// A kept moment as the user's clock showed it.
pub fn shown(moment: &str) -> String {
    local(moment).map(|at| at.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

pub fn as_date(text: &str) -> Option<String> {
    let is_whole = pattern!(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$").is_match(text);
    (is_whole && NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()).then(|| text.to_string())
}
pub fn as_moment(text: &str) -> Option<String> {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").ok().map(|at| at.format("%Y-%m-%d %H:%M").to_string()).or_else(|| as_date(text))
}

pub fn moments() -> &'static regex::Regex {
    pattern!(r"\{(\+?)(\d{4}-\d\d-\d\d)(?: (\d\d:\d\d))?\}")
}
/// The days that are named in a sentence with exact moments.
pub fn days_in(text: &str) -> impl Iterator<Item = &str> {
    moments().captures_iter(text).map(|found| found.get(2).unwrap().as_str())
}

type Captures<'t> = fancy_regex::Captures<'t, str>;
struct Pin<'a> {
    base: NaiveDateTime,
    known: &'a [Option<&'a str>],
}
type Put = fn(&Pin, &Captures) -> Option<String>;
static RULES: LazyLock<Vec<(Regex, Put)>> = LazyLock::new(|| {
    let rules: [(&str, Put); 12] = [
        (r"(?<![\d{+.-])(\d{4}-\d\d-\d\d)(?![\d-])", |_, found| Some(format!("{{{}}}", &found[1]))),
        (r"(?:(?<!\d)(20\d\d)\s*年|([去今明后])年)\s*(1[0-2]|0?[1-9])\s*月\s*(3[01]|[12]\d|0?[1-9])\s*[日号]", |pin, found| pin.in_year(found)),
        (r"(?<![\d.])(1[0-2]|0?[1-9])\s*月\s*(3[01]|[12]\d|0?[1-9])\s*[日号]", |pin, found| pin.dated(found)),
        (r"(?<![\w.{/-])(1[0-2]|0[1-9])-(3[01]|[12]\d|0[1-9])(?![\w}/-])", |pin, found| pin.dated(found)),
        (r"(?<![\w.月-])(3[01]|[12]\d|[1-9])\s*号(?![楼线机店位码院])", |pin, found| pin.numbered(found)),
        (r"大前天|大后天|前天|昨天|今天|明天|(?<!以)后天", |pin, found| pin.ahead(near(&found[0]))),
        (r"(昨|今|明)(晚|早)", |pin, found| Some(pin.ahead(near(&found[1]))? + if &found[2] == "晚" { "晚上" } else { "早上" })),
        (r"(?<![每上双单])(下|这|本)?(?:周|星期)([一二三四五六日天])", |pin, found| pin.week(found)),
        (r"(?<!每)(?<!每 )(?<![\d.])(半|\d{1,3})\s*(个?小时|分钟|天)(?:之|以)?后", |pin, found| pin.after(found)),
        (WITH_DATE, |pin, found| pin.clock(found)),
        (r"(?<!每天)(?<!每天 )(?<![\d:.{+ -])()(凌晨|早上|上午|中午|下午|晚上)?\s*(?<![\d:])(\d{1,2}):(\d\d)()(?![\d:}])", |pin, found| {
            pin.clock(found)
        }),
        (r"(?<!每天)()(凌晨|早上|上午|中午|下午|晚上)\s*(\d{1,2})()\s*点(半)?", |pin, found| pin.clock(found)),
    ];
    rules.into_iter().map(|(words, put)| (Regex::new(words).unwrap(), put)).collect()
});
const WITH_DATE: &str = r"(?:\{(\d{4}-\d\d-\d\d)\}\s*)(凌晨|早上|上午|中午|下午|晚上)?\s*(\d{1,2})(?::(\d\d)|\s*点(半)?)";

fn near(word: &str) -> i64 {
    match word {
        "大前天" => -3,
        "前天" => -2,
        "昨天" | "昨" => -1,
        "明天" | "明" => 1,
        "后天" => 2,
        "大后天" => 3,
        _ => 0,
    }
}
fn number(text: &str) -> Option<u32> {
    text.nfkc().collect::<String>().parse().ok()
}
fn day(date: NaiveDate) -> String {
    date.format("{%Y-%m-%d}").to_string()
}

impl Pin<'_> {
    fn ahead(&self, days: i64) -> Option<String> {
        Some(day(self.base.date() + TimeDelta::days(days)))
    }
    fn away(&self, date: NaiveDate) -> i64 {
        (date - self.base.date()).num_days().abs()
    }
    fn dated(&self, found: &Captures) -> Option<String> {
        let (month, number) = (number(&found[1])?, number(&found[2])?);
        let said = format!("{month:02}-{number:02}");
        if let Some(date) = self.known.iter().flatten().find(|date| date.get(5..10) == Some(&said)) {
            return Some(format!("{{{}}}", &date[..10]));
        }
        let mut years = [self.base.year() - 1, self.base.year(), self.base.year() + 1];
        years.sort_by_key(|year| self.away(NaiveDate::from_ymd_opt(*year, month, number.min(28)).unwrap()));
        years.into_iter().find_map(|year| NaiveDate::from_ymd_opt(year, month, number)).map(day)
    }
    fn in_year(&self, found: &Captures) -> Option<String> {
        let year = match (found.get(1), found.get(2).map(|word| word.as_str())) {
            (Some(year), _) => number(year.as_str())? as i32,
            (_, Some("去")) => self.base.year() - 1,
            (_, Some("明")) => self.base.year() + 1,
            (_, Some("后")) => self.base.year() + 2,
            _ => self.base.year(),
        };
        NaiveDate::from_ymd_opt(year, number(&found[3])?, number(&found[4])?).map(day)
    }
    fn numbered(&self, found: &Captures) -> Option<String> {
        let (number, months) = (number(&found[1])?, self.base.year() * 12 + self.base.month0() as i32);
        let choices = [-1, 0, 1]
            .into_iter()
            .filter_map(|shift| NaiveDate::from_ymd_opt((months + shift).div_euclid(12), (months + shift).rem_euclid(12) as u32 + 1, number));
        choices.min_by_key(|date| self.away(*date)).map(day)
    }
    fn week(&self, found: &Captures) -> Option<String> {
        let ahead = "一二三四五六日".chars().position(|name| found[2].starts_with(name)).unwrap_or(6) as u64;
        let which = found.get(1).map(|word| word.as_str());
        let monday = self.base.date() - Days::new(self.base.weekday().num_days_from_monday() as u64);
        let there = monday + Days::new(ahead + if which == Some("下") { 7 } else { 0 });
        Some(day(if which.is_none() && there < self.base.date() { there + Days::new(7) } else { there }))
    }
    fn after(&self, found: &Captures) -> Option<String> {
        let halves = if &found[1] == "半" { 1 } else { number(&found[1])? as i64 * 2 };
        if &found[2] == "天" {
            return Some(day((self.base + TimeDelta::hours(halves * 12)).date()));
        }
        let ahead = if found[2].contains("小时") { TimeDelta::minutes(halves * 30) } else { TimeDelta::seconds(halves * 30) };
        Some((self.base + ahead).format("{+%Y-%m-%d %H:%M}").to_string())
    }
    fn clock(&self, found: &Captures) -> Option<String> {
        let part = |at: usize| found.get(at).map(|part| part.as_str()).filter(|part| !part.is_empty());
        let (mut hour, minute) = (number(&found[3])?, part(4).map_or(Some(if part(5).is_some() { 30 } else { 0 }), number)?);
        if matches!(part(2), Some("下午" | "晚上")) && hour < 12 || part(2) == Some("中午") && hour < 3 {
            hour += 12;
        }
        let date = part(1).map_or_else(|| self.base.format("%Y-%m-%d").to_string(), str::to_string);
        (hour < 24 && minute < 60).then(|| format!("{{{date} {hour:02}:{minute:02}}}"))
    }
}

/// Puts exact moments where a sentence speaks of a time, as it was meant when it was said.
///
/// `known` holds days that are already certain, such as the deadline; a day said without its year means one of them first.
pub fn pin(text: &str, base: NaiveDateTime, known: &[Option<&str>]) -> String {
    if !text.contains(|sign: char| sign.is_numeric() || "天今明昨周星半".contains(sign)) {
        return text.to_string();
    }
    let (pin, mut text) = (Pin { base, known }, text.to_string());
    for (words, put) in RULES.iter() {
        let change = |part: &str| {
            let changed = words.try_replacen(part, 0, |found: &Captures| put(&pin, found).unwrap_or_else(|| found[0].to_string()));
            changed.map_or(part.to_string(), Cow::into_owned)
        };
        // What is already pinned stays as it is, except where a time of day follows its date.
        text = if words.as_str() == WITH_DATE {
            if is_moment(&text) {
                text
            } else {
                change(&text)
            }
        } else {
            around(&text, change)
        };
    }
    static GAPS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?<=[\u4e00-\u9fff]) +(?=\{\+?\d{4}-)|(?<=\d\}) +(?=[\u4e00-\u9fff])").unwrap());
    GAPS.try_replacen(&text, 0, "").map_or(text.clone(), Cow::into_owned)
}
fn is_moment(text: &str) -> bool {
    moments().find(text).is_some_and(|found| found.len() == text.len())
}
fn around(text: &str, change: impl Fn(&str) -> String) -> String {
    let (mut whole, mut last) = (String::new(), 0);
    for found in pattern!(r"\{\+?\d{4}-[^}]*\}").find_iter(text) {
        whole += &change(&text[last..found.start()]);
        whole += &if is_moment(found.as_str()) { Cow::from(found.as_str()) } else { change(found.as_str()).into() };
        last = found.end();
    }
    whole + &change(&text[last..])
}

fn is_han(sign: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&sign)
}
/// The sentence as it reads now.
pub fn live(text: &str) -> String {
    live_at(text, here_and_now())
}
pub fn live_at(text: &str, now: NaiveDateTime) -> String {
    worded(text, |found, rest| {
        let date = NaiveDate::parse_from_str(&found[2], "%Y-%m-%d").ok()?;
        let (time, away) = (found.get(3).map(|time| time.as_str()), (date - now.date()).num_days());
        if let (false, Some(time)) = (found[1].is_empty(), time) {
            let there = NaiveDateTime::parse_from_str(&format!("{date} {time}"), "%Y-%m-%d %H:%M").ok()?;
            let left = ((there - now).as_seconds_f64() / 60.0).round_ties_even();
            if 0.0 < left && left < 60.0 {
                return Some(format!("{left} 分钟后"));
            }
            if 0.0 < left && left < 1440.0 {
                return Some(format!("{} 小时后", (left / 60.0).round_ties_even()));
            }
        }
        let is_bounded = pattern!("^(之|以)?[前后]").is_match(rest) && time.is_none();
        let near = ["前天", "昨天", "今天", "明天", "后天"].get((away + 2) as usize).filter(|_| !is_bounded && away >= -2);
        let year = if away.abs() > 300 { format!("{} 年 ", date.year()) } else { String::new() };
        let words = near.map_or_else(|| format!("{year}{} 月 {} 日", date.month(), date.day()), |near| near.to_string());
        Some(time.map_or(words.clone(), |time| format!("{words} {time}")))
    })
}
/// The sentence with its dates written out, for a model to read.
pub fn exact(text: &str) -> String {
    worded(text, |found, _| Some(found.get(3).map_or(found[2].to_string(), |time| format!("{} {}", &found[2], time.as_str()))))
}
fn worded(text: &str, say: impl Fn(&regex::Captures, &str) -> Option<String>) -> String {
    let (mut whole, mut last) = (String::new(), 0);
    for found in moments().captures_iter(text) {
        let place = found.get(0).unwrap();
        let words = say(&found, &text[place.end()..]).unwrap_or_else(|| found[0].to_string());
        whole += &text[last..place.start()];
        last = place.end();
        if whole.ends_with(is_han) && words.starts_with(|sign: char| sign.is_ascii_digit()) {
            whole.push(' ');
        }
        whole += &words;
        if words.ends_with(|sign: char| sign.is_ascii_digit()) && text[last..].starts_with(is_han) {
            whole.push(' ');
        }
    }
    whole + &text[last..]
}
