//! Updates from GitHub releases (github.com/Un1que0ff/CalculatorCraft).
//!   * Once a day (if "Check for updates automatically" is on) and from
//!     Settings -> Updates, CalculatorCraft asks GitHub for the latest release.
//!     Only the version is compared; nothing about you is sent.
//!   * Installed with CalculatorCraftSetup.exe: "Update now" downloads the new setup
//!     and runs it silently; it replaces the files and starts CalculatorCraft again.
//!   * A portable copy or a development build: the download page opens instead.

use crate::storage;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

pub const REPO: &str = "Un1que0ff/CalculatorCraft";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const SETUP_NAME: &str = "CalculatorCraftSetup.exe";

pub fn releases_page() -> String {
    format!("https://github.com/{REPO}/releases")
}

pub fn repo_page() -> String {
    format!("https://github.com/{REPO}")
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub setup_url: String,
    pub page: String,
}

#[derive(Clone, Debug, Default)]
pub enum UpState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release),
    /// The setup was started; the app should close.
    Installing,
    Error(String),
}

#[derive(Default)]
pub struct Updater {
    pub state: UpState,
    check_rx: Option<Receiver<Result<Release, String>>>,
    dl_rx: Option<Receiver<Result<PathBuf, String>>>,
    /// The banner was closed for this session.
    pub dismissed: bool,
    /// A check started by the user (show "up to date" / errors).
    pub manual: bool,
}

/// "0.10.2" -> (0, 10, 2)
pub fn parse(v: &str) -> (u32, u32, u32) {
    let mut it = v.trim().trim_start_matches('v').split(['.', '-']).map(|x| x.parse().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

pub fn is_newer(remote: &str) -> bool {
    parse(remote) > parse(VERSION)
}

/// Installed by CalculatorCraftSetup.exe (it leaves this marker next to the exe).
pub fn is_installed() -> bool {
    storage::exe_dir().join("installed.txt").exists()
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).user_agent("CalculatorCraft-updater").build().into()
}

fn fetch_latest() -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut resp = agent().get(&url).header("Accept", "application/vnd.github+json").call().map_err(|e| match e {
        ureq::Error::StatusCode(404) => "No release has been published yet".to_string(),
        other => other.to_string(),
    })?;
    let text = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("GitHub answer: {e}"))?;
    let tag = v["tag_name"].as_str().ok_or("GitHub sent no version")?;
    let setup_url = v["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == SETUP_NAME))
        .and_then(|x| x["browser_download_url"].as_str())
        .unwrap_or("")
        .to_string();
    Ok(Release {
        version: tag.trim_start_matches('v').to_string(),
        notes: v["body"].as_str().unwrap_or("").to_string(),
        setup_url,
        page: v["html_url"].as_str().map(str::to_string).unwrap_or_else(releases_page),
    })
}

fn download(url: &str) -> Result<PathBuf, String> {
    let mut resp = agent().get(url).call().map_err(|e| e.to_string())?;
    let bytes = resp.body_mut().with_config().limit(200 * 1024 * 1024).read_to_vec().map_err(|e| e.to_string())?;
    if bytes.len() < 100_000 || &bytes[..2] != b"MZ" {
        return Err("The download is not a Windows program".into());
    }
    let path = std::env::temp_dir().join(format!("CalculatorCraftSetup-{}.exe", storage::unix_now()));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

impl Updater {
    pub fn busy(&self) -> bool {
        matches!(self.state, UpState::Checking | UpState::Downloading(_) | UpState::Installing)
    }

    pub fn check(&mut self, ctx: &eframe::egui::Context, manual: bool) {
        if self.busy() {
            return;
        }
        self.manual = manual;
        self.state = UpState::Checking;
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_latest());
            ctx.request_repaint();
        });
        self.check_rx = Some(rx);
    }

    /// Start installing: download the setup and run it (installed copy), or open the page.
    pub fn install(&mut self, ctx: &eframe::egui::Context, rel: Release) {
        if !is_installed() || rel.setup_url.is_empty() {
            ctx.open_url(eframe::egui::OpenUrl::new_tab(rel.page.clone()));
            return;
        }
        let (tx, rx) = channel();
        let ctx2 = ctx.clone();
        let url = rel.setup_url.clone();
        std::thread::spawn(move || {
            let _ = tx.send(download(&url));
            ctx2.request_repaint();
        });
        self.state = UpState::Downloading(rel);
        self.dl_rx = Some(rx);
    }

    /// Pick up finished work. Returns true when the app must close (setup started).
    pub fn poll(&mut self) -> bool {
        if let Some(rx) = &self.check_rx {
            if let Ok(r) = rx.try_recv() {
                self.check_rx = None;
                self.state = match r {
                    Ok(rel) if is_newer(&rel.version) => UpState::Available(rel),
                    Ok(_) => UpState::UpToDate,
                    Err(e) => UpState::Error(e),
                };
            }
        }
        if let Some(rx) = &self.dl_rx {
            if let Ok(r) = rx.try_recv() {
                self.dl_rx = None;
                match r {
                    Ok(path) => {
                        let started = std::process::Command::new(&path).args(["/S", "/restart"]).spawn();
                        match started {
                            Ok(_) => {
                                self.state = UpState::Installing;
                                return true;
                            }
                            Err(e) => self.state = UpState::Error(format!("Could not start the setup: {e}")),
                        }
                    }
                    Err(e) => self.state = UpState::Error(e),
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(parse("v0.10.0") > parse("0.9.9"));
        assert_eq!(parse("1.2.3"), (1, 2, 3));
        assert!(!is_newer(VERSION));
    }
}
