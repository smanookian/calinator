//! Sync engine with a local vdir folder (as vdirsyncer keeps it): events from
//! the files appear, local edits are written back as files, and a file
//! changed by vdirsyncer meanwhile is kept as a conflict, never overwritten.

use std::fs;
use std::path::PathBuf;

use calinator::accounts::{Account, Kind};
use calinator::cli;
use calinator::edit::Changes;
use calinator::model::{Event, Partstat};
use calinator::store::Store;
use calinator::sync::engine::{Report, sync_account};
use calinator::sync::runner::provider_for;
use calinator::sync::vdir::Vdir;
use chrono::{NaiveDateTime, Utc};

const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//vdirsyncer test//EN\r\nBEGIN:VEVENT\r\nUID:standup@x\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:20261207T090000Z\r\nDTEND:20261207T093000Z\r\nSUMMARY:Standup\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

const INVITE_ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//vdirsyncer test//EN\r\nBEGIN:VEVENT\r\nUID:invite@x\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:20261209T140000Z\r\nDTEND:20261209T150000Z\r\nSUMMARY:Design review\r\nORGANIZER;CN=Boss:mailto:boss@example.org\r\nATTENDEE;CN=You;PARTSTAT=NEEDS-ACTION:mailto:YOU@example.org\r\nATTENDEE;CN=Other;PARTSTAT=ACCEPTED:mailto:other@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

struct World {
    root: PathBuf,
    store: Store,
    account: Account,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl World {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("calinator-vdir-sync-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("work")).unwrap();
        fs::write(root.join("work/displayname"), "Work").unwrap();
        fs::write(root.join("work/standup.ics"), ICS).unwrap();
        let path = root.to_string_lossy().into_owned();
        let account =
            Account { id: "acc".into(), kind: Kind::Vdir, name: "Folder".into(), url: path.clone(), username: path, ..Default::default() };
        let store = Store::open_in_memory().unwrap();
        store.save_account(&account).unwrap();
        World { root, store, account }
    }

    fn sync(&mut self) -> Report {
        let mut p = Vdir::new(&self.root);
        let r = sync_account(&mut self.store, &mut self.account, &mut p);
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        r
    }

    fn local(&self, uid: &str) -> Vec<Event> {
        self.store.group(uid).unwrap()
    }

    fn file(&self, name: &str) -> String {
        fs::read_to_string(self.root.join("work").join(name)).unwrap_or_default()
    }
}

#[test]
fn files_come_in_and_edits_go_back_as_files() {
    let mut w = World::new("roundtrip");
    w.sync();
    let cal = w.store.calendars().unwrap().into_iter().find(|c| c.name == "Work").unwrap();
    assert_eq!(w.local("standup@x")[0].title, "Standup");

    // Edit here: the file changes.
    let mut e = w.local("standup@x").remove(0);
    e.title = "Standup (room 4)".into();
    w.store.apply(&Changes::new(vec![e], vec![])).unwrap();
    w.sync();
    assert!(w.file("standup.ics").contains("SUMMARY:Standup (room 4)"));

    // New here: a new file named after the UID.
    let t = |s| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
    let new = Event {
        uid: "dentist-1".into(),
        title: "Dentist".into(),
        calendar: cal.id.clone(),
        start: t("2026-12-08 15:00"),
        end: t("2026-12-08 16:00"),
        tz: "Europe/Berlin".into(),
        updated: Utc::now(),
        ..Default::default()
    };
    w.store.apply(&Changes::new(vec![new], vec![])).unwrap();
    w.sync();
    assert!(w.file("dentist-1.ics").contains("SUMMARY:Dentist"));

    // Deleted here: the file goes.
    let id = w.local("dentist-1")[0].id.clone();
    w.store.apply(&Changes::new(vec![], vec![id])).unwrap();
    w.sync();
    assert!(!w.root.join("work/dentist-1.ics").exists());
    assert_eq!(w.store.pending().unwrap().iter().map(|(_, n)| n).sum::<i64>(), 0);

    // Deleted by vdirsyncer (on the server): gone here too.
    fs::remove_file(w.root.join("work/standup.ics")).unwrap();
    w.sync();
    assert!(w.local("standup@x").is_empty());
}

#[test]
fn a_file_changed_meanwhile_is_not_overwritten() {
    let mut w = World::new("conflict");
    w.sync();
    // Changed here…
    let mut e = w.local("standup@x").remove(0);
    e.title = "Mine".into();
    w.store.apply(&Changes::new(vec![e], vec![])).unwrap();
    // …and vdirsyncer brought a newer version before the next sync.
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(w.root.join("work/standup.ics"), ICS.replace("SUMMARY:Standup", "SUMMARY:From the server")).unwrap();
    let r = w.sync();
    assert_eq!(r.conflicts, 1);
    assert!(w.file("standup.ics").contains("SUMMARY:From the server"));
    assert_eq!(w.local("standup@x")[0].title, "From the server");
    // Mine is kept in the conflicts list.
    let c = w.store.conflicts().unwrap();
    assert_eq!(c[0].mine[0].title, "Mine");
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn temp_dir(name: &str) -> TempDir {
    let d = std::env::temp_dir().join(format!("calinator-vdir-cli-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    TempDir(d)
}

#[test]
fn invite_flags_configured_addresses_and_rsvp_roundtrips() {
    let dir = temp_dir("invite");
    let vdir = dir.0.join("cals");
    let db = dir.0.join("cal.db");
    fs::create_dir_all(vdir.join("work")).unwrap();
    fs::write(vdir.join("work/displayname"), "Work").unwrap();
    fs::write(vdir.join("work/invite.ics"), INVITE_ICS).unwrap();

    let args: Vec<String> = ["add", "vdir", vdir.to_str().unwrap(), "--email", "you@example.org", "--email", "alias@example.org"]
        .into_iter()
        .map(String::from)
        .collect();
    cli::run(&db, "accounts", &args).unwrap().unwrap();

    let mut store = Store::open(&db).unwrap();
    let mut account = store.accounts().unwrap().remove(0);
    assert_eq!(account.addresses, vec!["you@example.org", "alias@example.org"]);

    let mut p = provider_for(&account).unwrap();
    let r = sync_account(&mut store, &mut account, p.as_mut());
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    // Configured addresses survive sync.
    assert_eq!(account.addresses, vec!["you@example.org", "alias@example.org"]);

    let ev = store.group("invite@x").unwrap().remove(0);
    assert_eq!(ev.my_status(), Some(Partstat::NeedsAction));
    let me = ev.attendees.iter().find(|a| a.email.eq_ignore_ascii_case("you@example.org")).unwrap();
    let other = ev.attendees.iter().find(|a| a.email == "other@example.org").unwrap();
    assert!(me.me);
    assert!(!other.me);

    // Answering the invite writes PARTSTAT=ACCEPTED and keeps `me: true` on the round-tripped event.
    let mut answered = ev;
    answered.attendees.iter_mut().find(|a| a.me).unwrap().status = Partstat::Accepted;
    store.apply(&Changes::new(vec![answered], vec![])).unwrap();
    let r = sync_account(&mut store, &mut account, p.as_mut());
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    let raw = fs::read_to_string(vdir.join("work/invite.ics")).unwrap();
    assert!(raw.contains("PARTSTAT=ACCEPTED"), "{raw}");
    let after = store.group("invite@x").unwrap().remove(0);
    assert_eq!(after.my_status(), Some(Partstat::Accepted));
    assert!(after.attendees.iter().find(|a| a.email.eq_ignore_ascii_case("you@example.org")).unwrap().me);
}

#[test]
fn cli_vdir_email_flag_handles_duplicates_forms_and_errors() {
    let dir = temp_dir("flags");
    let vdir1 = dir.0.join("cals1");
    let vdir2 = dir.0.join("cals2");
    fs::create_dir_all(vdir1.join("work")).unwrap();
    fs::create_dir_all(vdir2.join("work")).unwrap();
    let db = dir.0.join("cal.db");

    let run = |args: &[&str]| {
        let a: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
        cli::run(&db, "accounts", &a).unwrap()
    };

    // Error cases rejected before saving anything.
    assert!(run(&["add", "vdir", vdir1.to_str().unwrap(), "--email"]).is_err());
    assert!(run(&["add", "vdir", vdir1.to_str().unwrap(), "--email", "not-an-email"]).is_err());
    assert!(run(&["add", "vdir", vdir1.to_str().unwrap(), "--bogus", "x"]).is_err());

    // Zero --email flags still works.
    run(&["add", "vdir", vdir1.to_str().unwrap()]).unwrap();

    // Repeatable, `--email=...`, `mailto:` prefix, flag before folder, and case-insensitive dedupe.
    run(&[
        "add",
        "vdir",
        "--email",
        "mailto:First@Example.org",
        vdir2.to_str().unwrap(),
        "--email=second@example.org",
        "--email",
        "first@example.org",
    ])
    .unwrap();

    let store = Store::open(&db).unwrap();
    let accounts = store.accounts().unwrap();
    let a1 = accounts.iter().find(|a| a.url == vdir1.to_string_lossy()).unwrap();
    let a2 = accounts.iter().find(|a| a.url == vdir2.to_string_lossy()).unwrap();
    assert!(a1.addresses.is_empty());
    assert_eq!(a2.addresses, vec!["First@Example.org", "second@example.org"]);
}
