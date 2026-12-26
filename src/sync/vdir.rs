//! A local folder in vdir format, as vdirsyncer keeps it in sync with a
//! server: one subfolder per calendar (with optional `displayname` and
//! `color` files), one `.ics` file per event or series. vdirsyncer does the
//! syncing with the server; this provider only reads and writes the files.
//!
//! The version tag of a file is its modification time and size, so an edit
//! made by vdirsyncer or another program meanwhile is noticed before a write.
//! Writes go to a temporary file first and are renamed into place, so no
//! program ever reads half a file.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::caldav::file_name;
use super::{Change, Error, Provider, Pull, RemoteCalendar, RemoteObject, Result};
use crate::model::Event;
use crate::{ical, tz};

pub struct Vdir {
    root: PathBuf,
    addresses: Vec<String>,
}

impl Vdir {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Vdir { root: root.into(), addresses: Vec::new() }
    }

    pub fn with_addresses(mut self, addresses: Vec<String>) -> Self {
        self.addresses = addresses;
        self
    }
}

/// `~/…` in a folder typed by the user.
pub fn expand(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(path),
    }
}

fn local(what: &str, path: &Path, e: std::io::Error) -> Error {
    Error::Local(format!("{what} {}: {e}", path.display()))
}

fn ics_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| local("can't read the folder", dir, e))?
        .filter_map(|d| d.ok().map(|d| d.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ics") && !hidden(p))
        .collect();
    out.sort();
    Ok(out)
}

fn hidden(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// Modification time and size: changes whenever another program writes the file.
fn etag(path: &Path) -> Option<String> {
    let m = fs::metadata(path).ok()?;
    let t = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(format!("{}.{:09}-{}", t.as_secs(), t.subsec_nanos(), m.len()))
}

fn meta(dir: &Path, name: &str) -> Option<String> {
    fs::read_to_string(dir.join(name)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".calinator-write-test-{}", std::process::id()));
    let ok = fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    let _ = fs::remove_file(&probe);
    ok
}

fn read(path: &Path, me: &[String]) -> Result<Option<RemoteObject>> {
    let raw = fs::read_to_string(path).map_err(|e| local("can't read", path, e))?;
    let Some(etag) = etag(path) else { return Ok(None) };
    let mut events = ical::events(&raw, "", me, tz::system());
    for e in &mut events {
        e.id.clear();
    }
    Ok((!events.is_empty()).then(|| RemoteObject { href: path.to_string_lossy().into_owned(), etag, events, raw }))
}

/// The file must still be the version we know (`etag`); empty skips the check.
fn unchanged(path: &Path, known: &str) -> Result<()> {
    match etag(path) {
        None => Err(Error::NotFound),
        Some(now) if !known.is_empty() && now != known => Err(Error::Conflict),
        Some(_) => Ok(()),
    }
}

impl Provider for Vdir {
    fn my_addresses(&mut self) -> Result<Vec<String>> {
        Ok(self.addresses.clone())
    }

    fn calendars(&mut self) -> Result<Vec<RemoteCalendar>> {
        if !self.root.is_dir() {
            return Err(Error::Local(format!("the folder {} is not there", self.root.display())));
        }
        // Folders with calendar data (`.ics` files, or vdirsyncer's
        // `displayname` / `color`), or empty ones (a calendar whose last event
        // was deleted must not vanish). A folder with other files only is
        // looked into once more (`root/account/calendar`), else skipped.
        let has_data =
            |d: &Path| !ics_files(d).unwrap_or_default().is_empty() || meta(d, "displayname").is_some() || meta(d, "color").is_some();
        let empty = |d: &Path| fs::read_dir(d).is_ok_and(|mut r| r.next().is_none());
        let is_calendar = |d: &Path| has_data(d) || empty(d);
        let subdirs = |d: &Path| -> Result<Vec<PathBuf>> {
            let mut v: Vec<PathBuf> = fs::read_dir(d)
                .map_err(|e| local("can't read the folder", d, e))?
                .filter_map(|d| d.ok().map(|d| d.path()))
                .filter(|p| p.is_dir() && !hidden(p))
                .collect();
            v.sort();
            Ok(v)
        };
        let mut dirs = Vec::new();
        // Pointed straight at one calendar folder.
        if has_data(&self.root) {
            dirs.push(self.root.clone());
        }
        for d in subdirs(&self.root)? {
            if is_calendar(&d) {
                dirs.push(d);
            } else {
                dirs.extend(subdirs(&d).unwrap_or_default().into_iter().filter(|s| is_calendar(s)));
            }
        }
        Ok(dirs
            .into_iter()
            .map(|d| {
                let name =
                    meta(&d, "displayname").unwrap_or_else(|| d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                // vdirsyncer stores CalDAV colors as #rrggbb or #rrggbbaa.
                let color = meta(&d, "color").filter(|c| c.starts_with('#') && c.len() >= 7).map(|c| c[..7].to_lowercase());
                RemoteCalendar { remote_id: d.to_string_lossy().into_owned(), name, color, read_only: !writable(&d) }
            })
            .collect())
    }

    /// Every object, each time: the engine skips files whose version tag it knows.
    fn pull(&mut self, calendar: &str, _token: Option<&str>) -> Result<Pull> {
        let mut changes = Vec::new();
        for f in ics_files(Path::new(calendar))? {
            if let Some(obj) = read(&f, &self.addresses)? {
                changes.push(Change::Upsert(obj));
            }
        }
        Ok(Pull { changes, token: None, full: true })
    }

    fn put(
        &mut self,
        calendar: &str,
        href: Option<&str>,
        etag: &str,
        raw: Option<&str>,
        events: &[Event],
        notify: bool,
    ) -> Result<RemoteObject> {
        let uid = events.first().map(|e| e.uid.as_str()).filter(|u| !u.is_empty());
        let Some(uid) = uid else { return Err(Error::Local("an event without a UID cannot be saved".into())) };
        let path = match href {
            Some(h) => {
                let p = PathBuf::from(h);
                unchanged(&p, etag)?;
                p
            }
            None => {
                let p = Path::new(calendar).join(format!("{}.ics", file_name(uid)));
                if p.exists() {
                    return Err(Error::Conflict);
                }
                p
            }
        };
        // vdirsyncer uploads the file; `notify` decides whether the server may email guests.
        let text = ical::write_merged(events, raw, tz::system(), notify);
        let tmp = path.with_file_name(format!(".{}.calinator-tmp", path.file_name().unwrap_or_default().to_string_lossy()));
        fs::write(&tmp, &text).map_err(|e| local("can't write", &tmp, e))?;
        fs::rename(&tmp, &path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            local("can't save", &path, e)
        })?;
        read(&path, &self.addresses)?.ok_or_else(|| Error::Local(format!("{} was written but can't be read back", path.display())))
    }

    fn delete(&mut self, _calendar: &str, href: &str, etag: &str, _notify: bool) -> Result<()> {
        let path = Path::new(href);
        match unchanged(path, etag) {
            Err(Error::NotFound) => Ok(()),
            Err(e) => Err(e),
            Ok(()) => match fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(local("can't delete", path, e)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDateTime, Utc};

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn tmp(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("calinator-vdir-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn ev(uid: &str, title: &str) -> Event {
        let t = |s| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
        Event {
            uid: uid.into(),
            title: title.into(),
            start: t("2026-12-07 09:00"),
            end: t("2026-12-07 10:00"),
            tz: "Europe/Berlin".into(),
            updated: Utc::now(),
            ..Default::default()
        }
    }

    const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//test//EN\r\nBEGIN:VEVENT\r\nUID:abc@x\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:20261207T090000Z\r\nDTEND:20261207T100000Z\r\nSUMMARY:Standup\r\nX-KEEP-ME:yes\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn reads_calendars_with_names_and_colors() {
        let d = tmp("cals");
        fs::create_dir_all(d.0.join("work")).unwrap();
        fs::write(d.0.join("work/displayname"), "Work\n").unwrap();
        fs::write(d.0.join("work/color"), "#FF8800FF\n").unwrap();
        fs::create_dir_all(d.0.join("home")).unwrap();
        fs::write(d.0.join("home/a.ics"), ICS).unwrap();
        fs::create_dir_all(d.0.join(".hidden")).unwrap();
        // No calendar data: skipped. One level deeper: found.
        fs::create_dir_all(d.0.join("notes")).unwrap();
        fs::write(d.0.join("notes/todo.txt"), "x").unwrap();
        fs::create_dir_all(d.0.join("fastmail/family")).unwrap();
        fs::write(d.0.join("fastmail/family/displayname"), "Family\n").unwrap();
        // An emptied calendar stays.
        fs::create_dir_all(d.0.join("travel")).unwrap();
        let cals = Vdir::new(&d.0).calendars().unwrap();
        let names: Vec<&str> = cals.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Family", "home", "travel", "Work"]);
        assert_eq!(cals[3].color.as_deref(), Some("#ff8800"));
        assert!(!cals[3].read_only);
        assert!(matches!(Vdir::new(d.0.join("missing")).calendars(), Err(Error::Local(_))));
    }

    #[test]
    fn pulls_writes_and_keeps_unknown_properties() {
        let d = tmp("rw");
        fs::write(d.0.join("abc.ics"), ICS).unwrap();
        let mut v = Vdir::new(&d.0);
        let cal = d.0.to_string_lossy().into_owned();
        // Pointed at a calendar folder directly.
        assert_eq!(v.calendars().unwrap().len(), 1);
        let pull = v.pull(&cal, None).unwrap();
        assert!(pull.full);
        let Change::Upsert(obj) = &pull.changes[0] else { panic!() };
        assert_eq!(obj.events[0].title, "Standup");

        let mut changed = obj.events.clone();
        changed[0].title = "Standup (moved)".into();
        let saved = v.put(&cal, Some(&obj.href), &obj.etag, Some(&obj.raw), &changed, false).unwrap();
        let text = fs::read_to_string(&saved.href).unwrap();
        assert!(text.contains("SUMMARY:Standup (moved)"));
        assert!(text.contains("X-KEEP-ME:yes"), "properties Calinator does not edit stay");
        // No temporary files left behind.
        assert_eq!(fs::read_dir(&d.0).unwrap().count(), 1);

        // A new event gets its own file.
        let new = v.put(&cal, None, "", None, &[ev("new-1", "Dentist")], false).unwrap();
        assert!(new.href.ends_with("new-1.ics"));
        assert_eq!(v.pull(&cal, None).unwrap().changes.len(), 2);

        v.delete(&cal, &new.href, &new.etag, false).unwrap();
        assert!(!Path::new(&new.href).exists());
        // Already gone is fine.
        v.delete(&cal, &new.href, &new.etag, false).unwrap();
    }

    #[test]
    fn notices_edits_by_other_programs() {
        let d = tmp("conflict");
        let path = d.0.join("abc.ics");
        fs::write(&path, ICS).unwrap();
        let mut v = Vdir::new(&d.0);
        let cal = d.0.to_string_lossy().into_owned();
        let Change::Upsert(obj) = v.pull(&cal, None).unwrap().changes.remove(0) else { panic!() };
        // vdirsyncer writes a newer version meanwhile.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&path, ICS.replace("Standup", "Standup from the server")).unwrap();
        let r = v.put(&cal, Some(&obj.href), &obj.etag, Some(&obj.raw), &obj.events, false);
        assert_eq!(r.unwrap_err(), Error::Conflict);
        assert_eq!(v.delete(&cal, &obj.href, &obj.etag, false).unwrap_err(), Error::Conflict);
        assert!(path.exists());
        // Creating over an existing file is a conflict too.
        assert_eq!(v.put(&cal, None, "", None, &[ev("abc", "x")], false).unwrap_err(), Error::Conflict);
    }
}
