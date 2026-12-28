//! Optional poll of public reset announcements.
//!
//! This module opens a socket. `ops::refresh` does not call it. The fetch
//! sends no credential and does not touch a provider usage endpoint.

use crate::notices::{self, TRACKER_URLS};
use std::io::Read;
use std::time::Duration;

const USER_AGENT: &str = "Leeway/0.1 (public reset announcements)";

pub fn fetch_body() -> Result<String, String> {
    let mut errors = Vec::new();
    for url in TRACKER_URLS {
        match get(url) {
            Ok(body) if notices::is_feed(&body) => return Ok(body),
            Ok(_) => errors.push(format!("{url} was not a reset feed")),
            Err(err) => errors.push(format!("{url}: {err}")),
        }
    }
    Err(brief(errors.join("; ")))
}

fn get(url: &str) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(8))
        .redirects(3)
        .build();
    let response = agent
        .get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/json")
        .call();
    match response {
        Ok(response) => read_capped(response),
        Err(ureq::Error::Status(code, _)) => Err(format!("status {code}")),
        Err(err) => Err(brief(err.to_string())),
    }
}

fn read_capped(response: ureq::Response) -> Result<String, String> {
    let mut reader = response.into_reader().take(1_048_576);
    let mut body = String::new();
    reader.read_to_string(&mut body).map_err(|err| err.to_string())?;
    if body.len() >= 1_048_576 {
        return Err("response was larger than 1MB".into());
    }
    Ok(body)
}

fn brief(err: String) -> String {
    let mut chars = err.chars();
    let short: String = chars.by_ref().take(180).collect();
    if chars.next().is_some() {
        format!("{short}…")
    } else {
        short
    }
}
