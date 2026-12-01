use crate::checks::{self, Outcome};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    io::{Seek, Write},
    process::Command,
    sync::atomic::AtomicBool,
};
use url::Url;

fn parse(value: &str) -> Result<Url> {
    let message = "Provide an HTTPS change-request URL without credentials, query or fragment.";
    ensure!(
        !value
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '\\')),
        "{message}"
    );
    let url = Url::parse(value).context(message)?;
    ensure!(
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && url.path() != "/"
            && value.split_once("://").is_some_and(|(_, s)| !s
                .split('/')
                .next()
                .unwrap_or("")
                .contains('@')
                && !s.split('/').any(|p| matches!(p, "." | ".."))),
        "{message}"
    );
    Ok(url)
}
pub fn identity(value: &str) -> Result<String> {
    let mut url = parse(value)?;
    let path = url.path().trim_end_matches('/');
    if url.host_str() == Some("github.com") {
        let parts: Vec<_> = path.trim_start_matches('/').split('/').collect();
        if let [owner, repo, pull, number, tail @ ..] = parts.as_slice()
            && pull.eq_ignore_ascii_case("pull")
            && !number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
            && (tail.is_empty()
                || matches!(tail,[view] if ["files","checks","commits"].iter().any(|v|view.eq_ignore_ascii_case(v))))
        {
            let digits = number.trim_start_matches('0');
            url.set_path(&format!(
                "/{}/{}/pull/{}",
                owner.to_lowercase(),
                repo.to_lowercase(),
                if digits.is_empty() { "0" } else { digits }
            ));
            return Ok(url.to_string());
        }
    }
    let path = path.to_owned();
    url.set_path(&path);
    Ok(url.to_string())
}
pub fn track(state: &mut Value, role: &str, value: &str) -> Result<()> {
    let id = identity(value)?;
    let other = if role == "draft" { "upstream" } else { "draft" };
    if let Some(url) = state["pull_requests"][other].as_str() {
        ensure!(
            identity(url)? != id,
            "The draft and upstream URLs must refer to different pull requests."
        );
    }
    state["pull_requests"][role] = if id.starts_with("https://github.com/") {
        id.into()
    } else {
        value.into()
    };
    Ok(())
}
pub fn handoff(body: &str, urls: &[String]) -> Result<()> {
    let mut rendered = body.to_owned();
    if !urls.is_empty() {
        let newline = if body.ends_with("\r\n") { "\r\n" } else { "\n" };
        if !body.ends_with(&newline.repeat(2)) {
            if !body.ends_with(newline) {
                rendered.push_str(newline);
            }
            rendered.push_str(newline);
        }
        rendered.push_str("### Evidence");
        rendered.push_str(newline);
        rendered.push_str(newline);
        for url in urls {
            parse(url)?;
            rendered.push_str(&format!("- <{url}>{newline}"));
        }
    }
    std::io::stdout().lock().write_all(rendered.as_bytes())?;
    Ok(())
}
fn gh(args: &[&str], capture: bool, interrupted: &AtomicBool) -> Result<(i32, Value)> {
    let mut command = Command::new("gh");
    command.args(args);
    let mut output = if capture {
        Some(tempfile::tempfile()?)
    } else {
        None
    };
    if let Some(file) = &output {
        command.stdout(file.try_clone()?);
    }
    let code = match checks::run(&mut command, 60, interrupted)? {
        Outcome::Finished(s) => s.code().unwrap_or(1),
        Outcome::Interrupted => bail!("GitHub CLI interrupted."),
        Outcome::Timeout => bail!("GitHub CLI timed out."),
    };
    if let Some(file) = output.as_mut() {
        ensure!(code == 0, "GitHub CLI failed with exit {code}.");
        file.rewind()?;
        return Ok((code, serde_json::from_reader(file)?));
    }
    Ok((code, Value::Null))
}
pub fn github(value: &str, feedback: bool) -> Result<i32> {
    let url = parse(value)?;
    let parts: Vec<_> = url
        .path()
        .trim_start_matches('/')
        .trim_end_matches('/')
        .split('/')
        .collect();
    let message = "Track the full GitHub pull request URL ending in /pull/NUMBER.";
    let [owner, repo, "pull", number] = parts.as_slice() else {
        bail!("{message}");
    };
    ensure!(
        [owner, repo].iter().all(|v| !v.is_empty()
            && v.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_')))
            && !number.is_empty()
            && number.bytes().all(|c| c.is_ascii_digit()),
        "{message}"
    );
    let interrupted = checks::interrupt_flag()?;
    if !feedback {
        let fields = "url,state,isDraft,baseRefName,baseRefOid,headRefName,headRefOid,mergeable,reviewDecision";
        let (code, _) = gh(
            &["pr", "view", value, "--json", fields],
            false,
            &interrupted,
        )?;
        return Ok(code);
    }
    let (_, mut discussion) = gh(
        &[
            "pr",
            "view",
            value,
            "--json",
            "url,headRefOid,comments,reviews",
        ],
        true,
        &interrupted,
    )?;
    let endpoint = format!("repos/{owner}/{repo}/pulls/{number}/comments?per_page=100");
    let (_, pages) = gh(
        &[
            "api",
            "--hostname",
            url.host_str().context("Missing hostname")?,
            "--paginate",
            "--slurp",
            &endpoint,
        ],
        true,
        &interrupted,
    )?;
    let mut comments = Vec::new();
    for page in pages.as_array().context("Invalid GitHub comment pages")? {
        for item in page.as_array().context("Invalid GitHub comment page")? {
            let mut row = json!({"author":item["user"]["login"]});
            for field in [
                "id",
                "body",
                "path",
                "line",
                "original_line",
                "commit_id",
                "html_url",
            ] {
                row[field] = item[field].clone();
            }
            comments.push(row);
        }
    }
    discussion["inline_comments"] = comments.into();
    println!("{}", serde_json::to_string_pretty(&discussion)?);
    Ok(0)
}
