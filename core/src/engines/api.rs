use super::{parsed, why, with_form, About, Engine, Question, Trouble};
use crate::later::Later;
use crate::text::{first, Json};
use crate::{pattern, Result};
use reqwest::blocking::Client;
use reqwest::{redirect::Policy, Proxy, Url};
use serde_json::{json, Value};
use std::net::IpAddr;
use std::time::Duration;

/// Any address that speaks OpenAI's chat completions, which most providers and local models do.
pub struct Api;

pub fn saved_key(later: &Later) -> String {
    std::fs::read_to_string(later.path("api-key")).map(|key| key.trim().to_string()).unwrap_or_default()
}

fn is_local(host: &str) -> bool {
    let is_near = |address: IpAddr| match address {
        IpAddr::V4(address) => address.is_private() || address.is_loopback() || address.is_link_local(),
        IpAddr::V6(address) => address.is_loopback() || address.is_unique_local() || address.is_unicast_link_local(),
    };
    host == "localhost" || host.ends_with(".local") || host.trim_matches(['[', ']']).parse().is_ok_and(is_near)
}
/// What people paste: the provider's front address, the one ending in /v1, or the whole of it.
pub fn addresses(text: &str) -> Vec<String> {
    let mut text = text.trim().trim_end_matches('/').to_string();
    if !text.contains("://") {
        let is_near = is_local(text.split([':', '/']).next().unwrap_or_default());
        text = format!("{}://{text}", if is_near { "http" } else { "https" });
    }
    if text.ends_with("/chat/completions") {
        return vec![text];
    }
    let is_whole = pattern!(r"/v[0-9]+$").is_match(&text);
    [Some(format!("{text}/chat/completions")), (!is_whole).then(|| format!("{text}/v1/chat/completions"))].into_iter().flatten().collect()
}
/// The place a key is sent to.
pub fn host(text: &str) -> Option<(String, Option<u16>)> {
    let place = Url::parse(addresses(text).first()?).ok()?;
    Some((place.host_str()?.to_string(), place.port_or_known_default()))
}

fn say(later: &Later, question: &Question, words: &str) -> Result<String> {
    let api = &question.config["api"];
    let trouble = |error: String| Trouble::new("address", &error);
    let place = Url::parse(api.text("address")).map_err(|error| trouble(error.to_string()))?;
    let is_near = is_local(place.host_str().unwrap_or_default());
    if place.scheme() != "https" && !(place.scheme() == "http" && is_near) {
        return Err(trouble("only https, or http on this computer or the local network".into()).into());
    }
    // The key must not follow to another address.
    let mut client = Client::builder().redirect(Policy::none()).timeout(later.within(Duration::from_secs(240))).user_agent("later");
    if is_near {
        client = client.no_proxy();
    } else if let Some(proxy) =
        ["https_proxy", "HTTPS_PROXY"].into_iter().find_map(|name| later.agents.shell().get(name).filter(|proxy| proxy.starts_with("http")).cloned())
    {
        client = client.proxy(Proxy::all(proxy)?);
    }
    let body = json!({ "model": question.model, "messages": [{ "role": "system", "content": question.system }, { "role": "user", "content": words }], "stream": false });
    let mut request = client.build()?.post(place).header("Content-Type", "application/json").body(body.to_string());
    let key = api["key"].as_str().map_or_else(|| saved_key(later), str::to_string);
    if !key.is_empty() {
        request = request.bearer_auth(key);
    }
    let answer = request.send().map_err(|error| trouble(error.without_url().to_string()))?;
    let status = answer.status();
    let said = answer.text().map_err(|error| trouble(error.without_url().to_string()))?;
    if !status.is_success() {
        let why = match status.as_u16() {
            401 | 403 => "key",
            402 | 429 => "quota",
            400 | 404 if said.to_lowercase().contains("model") => "model",
            301 | 302 | 307 | 308 | 404 | 405 => "address",
            _ => "other",
        };
        return Err(Trouble::new(why, &format!("{} {}", status.as_u16(), first(&said, 2000))).into());
    }
    let said: Value = serde_json::from_str(&said).map_err(|error| trouble(error.to_string()))?;
    let message = said["choices"][0]["message"].get("content").ok_or_else(|| trouble("the answer has no message".into()))?;
    Ok(message.as_str().unwrap_or_default().to_string())
}

impl Engine for Api {
    fn about(&self) -> &About {
        &About { key: "api", name: "自定义 API", command: "", models: ["", "", ""] }
    }
    fn is_here(&self) -> bool {
        true
    }
    fn choices(&self, _later: &Later) -> Result<Vec<(String, String)>> {
        Ok(vec![])
    }
    fn ask(&self, later: &Later, question: &Question) -> Result<Value> {
        let words = with_form(question);
        let ask = || parsed(&say(later, question, &words)?, question.schema);
        ask().or_else(|error| if why(&*error) == "format" { ask() } else { Err(error) })
    }
}

#[test]
fn what_people_paste_is_understood() {
    assert_eq!(addresses("api.example.com/"), ["https://api.example.com/chat/completions", "https://api.example.com/v1/chat/completions"]);
    assert_eq!(addresses("127.0.0.1:8080/v1"), ["http://127.0.0.1:8080/v1/chat/completions"]);
    assert_eq!(addresses("https://example.com/x/chat/completions"), ["https://example.com/x/chat/completions"]);
    assert!(host("example.com") == host("https://EXAMPLE.com:443/v1") && host("example.com") != host("example.com:8443"));
    assert!(
        ["localhost", "mac.local", "192.168.1.2", "[::1]", "[fd00::1]"].into_iter().all(is_local) && !is_local("8.8.8.8") && !is_local("local.example.com")
    );
}
