use super::find::seek;
use crate::dates::in_days;
use crate::engines::why;
use crate::items::entries;
use crate::judge::judge;
use crate::later::Later;
use crate::text::{clock, Json};
use crate::Result;
use serde_json::{json, Value};

/// Both models do their real work on a made-up conversation, side by side. Says for each what stands in its way, or nothing.
pub fn try_out(later: &Later) -> Result<Value> {
    later.engine().ok_or("later: no engine")?;
    let due = in_days(3);
    let ending = format!("报销单填好了，放在桌面上。{due} 截止，过了就报不了，提交要你本人登录报销系统。你提交了吗？");
    let shown = format!("他：帮我把这次出差的报销单填好。\n\nAgent：{ending}");
    let candidate = json!({
        "title": "提交差旅报销单", "ask": format!("差旅报销单填好了，{due} 截止。提交了吗？"), "stop": "报销单填好了，还没提交", "next": "登录报销系统，提交报销单",
        "why": "过了截止日期就报不了", "due": due, "when": null, "quote": ending, "ending": ending, "at": clock(crate::system::seconds() * 1000.0),
    });
    let said = |failed: Result<bool>, missed: &'static str| match failed {
        Ok(true) => Value::Null,
        Ok(false) => missed.into(),
        Err(error) => {
            later.log_failure(&format!("trial: {error}"));
            why(&*error).into()
        }
    };
    let nothing = json!({});
    let (found, kept) = std::thread::scope(|scope| {
        let finder = scope.spawn(|| seek(later, "示例对话", "帮我把这次出差的报销单填好。", &shown, &nothing));
        let judge = judge(later, &[candidate], &nothing);
        (finder.join().unwrap(), judge)
    });
    Ok(json!({
        "finder": said(found.map(|found| entries(&found, "add").next().is_some()), "missed"),
        "judge": said(kept.map(|verdicts| verdicts.iter().any(|verdict| verdict["keep"].is_set())), "refused"),
    }))
}
