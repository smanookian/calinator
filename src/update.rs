//! Updates from GitHub releases: find the newest version, download it, check its
//! SHA-256, and swap the program file. Installs made by a package manager are not
//! touched; the user gets the command for their package manager instead.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::store::data_dir;

type Result<T, E = String> = std::result::Result<T, E>;

const API: &str = "https://api.github.com/repos/smanookian/calinator/releases/latest";
#[cfg(target_os = "macos")]
const ASSET: &str = "calinator-universal-macos.tar.gz";
#[cfg(not(target_os = "macos"))]
const ASSET: &str = "calinator-x86_64-linux.tar.gz";
/// The install line from the README: also the way to update when Calinator can't.
pub const INSTALL_CMD: &str = "curl -fsSL https://raw.githubusercontent.com/smanookian/calinator/main/install.sh | sh";
const DAY: u64 = 24 * 60 * 60;

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[derive(Clone, Debug)]
pub struct Release {
    /// Without the leading "v".
    pub version: String,
    /// Release notes as plain lines.
    pub notes: Vec<String>,
    tar_url: String,
    sha_url: String,
}

#[cfg(test)]
impl Release {
    pub fn with_notes(version: &str, notes: Vec<String>) -> Self {
        Release { version: version.into(), notes, tar_url: String::new(), sha_url: String::new() }
    }
}

/// Why Calinator can't replace itself, and what to run instead.
#[derive(Clone, Debug, PartialEq)]
pub struct Manual {
    pub why: String,
    pub cmd: String,
}

fn agent(secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(secs))).http_status_as_error(false).build().into()
}

fn get(url: &str, secs: u64, max: u64) -> Result<Vec<u8>> {
    let mut resp = agent(secs)
        .get(url)
        .header("User-Agent", &format!("calinator/{}", current()))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|_| "can't reach GitHub: check that you are online".to_string())?;
    match resp.status().as_u16() {
        200 => {}
        403 | 429 => return Err("GitHub is busy right now: try again in an hour".into()),
        s => return Err(format!("GitHub answered with an error ({s})")),
    }
    let mut out = Vec::new();
    resp.body_mut().as_reader().take(max).read_to_end(&mut out).map_err(|_| "the download stopped halfway: try again".to_string())?;
    Ok(out)
}

/// The newest release on GitHub.
pub fn latest() -> Result<Release> {
    let body = get(API, 15, 1 << 20)?;
    let v: serde_json::Value = serde_json::from_slice(&body).map_err(|_| "GitHub sent an answer Calinator can't read".to_string())?;
    parse_release(&v)
}

fn parse_release(v: &serde_json::Value) -> Result<Release> {
    let version = v["tag_name"].as_str().unwrap_or_default().trim_start_matches('v').to_string();
    if version.is_empty() {
        return Err("GitHub sent a release without a version".into());
    }
    let asset = |name: &str| v["assets"].as_array()?.iter().find(|a| a["name"] == name)?["browser_download_url"].as_str().map(String::from);
    let (Some(tar_url), Some(sha_url)) = (asset(ASSET), asset(&format!("{ASSET}.sha256"))) else {
        return Err(format!("version {version} has no download for this computer yet"));
    };
    Ok(Release { notes: plain_notes(v["body"].as_str().unwrap_or_default()), version, tar_url, sha_url })
}

/// Markdown release notes as plain lines: no `#`, `**` or backticks, "•" bullets,
/// one empty line between paragraphs at most.
fn plain_notes(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in body.lines() {
        let l = l.trim_end().trim_start_matches('#').trim_start().replace("**", "").replace('`', "");
        let l = match l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            Some(rest) => format!("• {rest}"),
            None => l,
        };
        if l.is_empty() && out.last().is_none_or(String::is_empty) {
            continue;
        }
        out.push(l);
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// True when `latest` is a newer stable version than `cur` ("0.1.10" > "0.1.9").
pub fn newer(latest: &str, cur: &str) -> bool {
    let parse = |v: &str| -> Option<Vec<u64>> {
        if v.contains('-') {
            return None; // pre-release: never offered
        }
        v.split('.').map(|p| p.parse().ok()).collect()
    };
    match (parse(latest), parse(cur.split('-').next().unwrap_or(cur))) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// Linux names the program file " (deleted)" once something replaced it while
/// it runs (another update, or the install script). The new file is at the
/// same place, and that is the one to replace.
fn running_file(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_suffix(" (deleted)") {
        Some(real) if !p.exists() => PathBuf::from(real),
        _ => p.to_path_buf(),
    }
}

/// Where the running program lives, if Calinator may replace it.
pub fn target() -> Result<PathBuf, Manual> {
    let exe = std::env::current_exe()
        .map(|p| running_file(&p))
        .and_then(|p| p.canonicalize())
        .map_err(|_| Manual { why: "Calinator can't find its own program file.".into(), cmd: INSTALL_CMD.into() })?;
    // Nix: the program lives in the read-only store; Nix updates it.
    if exe.starts_with("/nix/store") {
        return Err(Manual { why: "It was installed with Nix, so Nix updates it.".into(), cmd: "nix profile upgrade calinator".into() });
    }
    if let Some(pkg) = Command::new("pacman")
        .args(["-Qoq", &exe.to_string_lossy()])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|p| !p.is_empty())
    {
        return Err(Manual {
            why: format!("It was installed with pacman as {pkg}, so your package manager updates it."),
            cmd: format!("yay -S {pkg}"),
        });
    }
    let dir = exe.parent().unwrap_or(Path::new("/"));
    if !writable(dir) {
        return Err(Manual { why: format!("Calinator can't write to {}.", dir.display()), cmd: INSTALL_CMD.into() });
    }
    Ok(exe)
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".calinator-write-test-{}", std::process::id()));
    let ok = std::fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Download `rel`, check it, and put it in place of the running program.
/// The running Calinator keeps working; the new version starts next time.
pub fn install(rel: &Release) -> Result<PathBuf> {
    let exe = target().map_err(|m| format!("{} Run: {}", m.why, m.cmd))?;
    let sums = get(&rel.sha_url, 30, 4096).map_err(|e| format!("the checksum file: {e}"))?;
    let want = String::from_utf8_lossy(&sums).split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    let tar = get(&rel.tar_url, 120, 200 << 20)?;
    if !checksum_ok(&tar, &want) {
        return Err("the download is damaged (its checksum does not match): try again".into());
    }
    let tmp = work_dir(&data_dir())?;
    let res = unpack_and_swap(&tmp, &tar, &rel.version, &exe);
    let _ = std::fs::remove_dir_all(&tmp);
    res?;
    // The reminder service runs the program too: start the new one.
    let _ = Command::new("systemctl").args(["--user", "try-restart", crate::daemon::UNIT]).status();
    Ok(exe)
}

/// A fresh folder for unpacking, inside `base` (the data folder, which only the
/// user can open), so no other user on the computer can put files in it.
fn work_dir(base: &Path) -> Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = base.join(format!("update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|e| format!("can't make a folder for the download: {e}"))?;
    Ok(dir)
}

fn checksum_ok(data: &[u8], want: &str) -> bool {
    let got: String = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
    want.len() == 64 && got == want
}

fn unpack_and_swap(tmp: &Path, tar: &[u8], version: &str, exe: &Path) -> Result<()> {
    let archive = tmp.join(ASSET);
    std::fs::write(&archive, tar).map_err(|e| format!("can't save the download: {e}"))?;
    let ok = Command::new("tar").arg("-xzf").arg(&archive).arg("-C").arg(tmp).status().is_ok_and(|s| s.success());
    let new = tmp.join("calinator");
    if !ok || !new.is_file() {
        return Err("the download could not be unpacked".into());
    }
    // The new program must run here and say it is the version we asked for.
    let says = Command::new(&new).arg("--version").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    if says.as_deref() != Some(&format!("calinator {version}")) {
        return Err(format!("the new version does not start on this computer (it says: {})", says.unwrap_or_default()));
    }
    swap(&new, exe)?;
    refresh_desktop_files(tmp, exe);
    Ok(())
}

/// Replace `exe` with `new` so that a failure at any step leaves a working program.
fn swap(new: &Path, exe: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let next = exe.with_file_name("calinator.new");
    let bak = exe.with_file_name("calinator.bak");
    std::fs::copy(new, &next).map_err(|e| format!("can't write {}: {e}", next.display()))?;
    std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    std::fs::rename(exe, &bak).map_err(|e| format!("can't move {}: {e}", exe.display()))?;
    if let Err(e) = std::fs::rename(&next, exe) {
        let _ = std::fs::rename(&bak, exe);
        let _ = std::fs::remove_file(&next);
        return Err(format!("can't replace {}: {e}", exe.display()));
    }
    let _ = std::fs::remove_file(&bak);
    Ok(())
}

/// Update the launcher entry and icon where the install script put them.
fn refresh_desktop_files(tmp: &Path, exe: &Path) {
    let share = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    let desktop = share.join("applications/calinator.desktop");
    if desktop.exists()
        && let Ok(s) = std::fs::read_to_string(tmp.join("calinator.desktop"))
    {
        // Same as install.sh: the launcher points at this program file.
        let s = s.replace("Exec=calinator", &format!("Exec={}", exe.display()));
        let _ = std::fs::write(&desktop, s);
    }
    let icon = share.join("icons/hicolor/scalable/apps/calinator.svg");
    if icon.exists() {
        let _ = std::fs::copy(tmp.join("calinator.svg"), icon);
    }
}

// ---------------- when to check ----------------

/// Kept apart from the settings, so they do not change on every check.
#[derive(Default, Serialize, Deserialize)]
struct State {
    last_check: u64,
    skipped: String,
}

fn state_path() -> PathBuf {
    data_dir().join("update.json")
}

fn load() -> State {
    std::fs::read_to_string(state_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn store(s: &State) {
    let _ = std::fs::write(state_path(), serde_json::to_string(s).unwrap_or_default());
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The daily check is due (and this is noted, so it runs once a day).
pub fn take_due() -> bool {
    let mut s = load();
    let due = now().saturating_sub(s.last_check) >= DAY;
    if due {
        s.last_check = now();
        store(&s);
    }
    due
}

pub fn skip(version: &str) {
    let mut s = load();
    s.skipped = version.into();
    store(&s);
}

pub fn skipped(version: &str) -> bool {
    load().skipped == version
}

// ---------------- command line ----------------

/// `calinator update`
pub fn cli() -> i32 {
    println!("Checking for updates…");
    let rel = match latest() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("calinator: {e}");
            return 1;
        }
    };
    if !newer(&rel.version, current()) {
        println!("You have the newest version (v{}).", current());
        return 0;
    }
    println!("Calinator v{} is out. You have v{}.\n", rel.version, current());
    for l in &rel.notes {
        println!("  {l}");
    }
    println!();
    if let Err(m) = target() {
        println!("{}\nRun: {}", m.why, m.cmd);
        return 1;
    }
    println!("Downloading and checking…");
    match install(&rel) {
        Ok(p) => {
            println!("Updated {} to v{}. Restart Calinator to use it.", p.display(), rel.version);
            0
        }
        Err(e) => {
            eprintln!("calinator: update failed: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.1.10", "0.1.9"));
        assert!(newer("0.2.0", "0.1.99"));
        assert!(!newer("0.1.1", "0.1.1"));
        assert!(!newer("0.1.0", "0.1.1"));
        // Pre-releases are never offered.
        assert!(!newer("0.2.0-beta", "0.1.1"));
    }

    #[test]
    fn release_needs_both_files() {
        let v = serde_json::json!({
            "tag_name": "v0.1.2",
            "body": "## What's new\n\n- **Updates** with `U`\n\n\n- Faster",
            "assets": [
                {"name": ASSET, "browser_download_url": "https://x/a.tar.gz"},
                {"name": format!("{ASSET}.sha256"), "browser_download_url": "https://x/a.sha256"}
            ]
        });
        let r = parse_release(&v).unwrap();
        assert_eq!(r.version, "0.1.2");
        assert_eq!(r.notes, ["What's new", "", "• Updates with U", "", "• Faster"]);
        let no_sum = serde_json::json!({"tag_name": "v0.1.2", "assets": [{"name": ASSET, "browser_download_url": "https://x"}]});
        assert!(parse_release(&no_sum).is_err());
    }

    #[test]
    fn damaged_download_is_refused() {
        // The published SHA-256 of "abc" (FIPS 180-2), not one computed here.
        let data = b"abc";
        let good = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(checksum_ok(data, good));
        assert!(!checksum_ok(b"abd", good));
        assert!(!checksum_ok(data, ""));
    }

    #[test]
    fn download_folder_is_private_and_fresh() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("calinator-test-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let dir = work_dir(&base).unwrap();
        assert!(dir.starts_with(&base));
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        // Anything left over from an earlier try is cleared out.
        std::fs::write(dir.join("calinator"), b"old").unwrap();
        let again = work_dir(&base).unwrap();
        assert!(!again.join("calinator").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_program_replaced_while_running_is_found_at_its_place() {
        let dir = std::env::temp_dir().join(format!("calinator-exe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("calinator");
        std::fs::write(&file, "new").unwrap();
        let deleted = PathBuf::from(format!("{} (deleted)", file.display()));
        assert_eq!(running_file(&deleted), file);
        assert_eq!(running_file(&file), file);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
