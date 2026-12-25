# Changelog

The section for a version is its release note on GitHub, and what Calinator shows when you press `U`.

## v0.2.9

- **Much less CPU:** Calinator redraws only when something changed instead of four times a second, and no longer copies every event to do it. You notice it most with thousands of events (thanks @clararaubertas).
- **Fixed:** on a Google calendar someone shared with you, their invites counted as yours. Events that are already synced are corrected when they are next downloaded (thanks @clararaubertas).
- **Fixed:** invites on calendars you switched off no longer count in the status line or show in the invites tray (thanks @clararaubertas).
- **Updated libraries**, including a newer SQLite.

## v0.2.8

- **Day of the year:** Settings → Day of the year (or `show_day_of_year = true` in the file) adds "day 351" to the day view, "days 348–354" to the week view and to each day in the agenda (thanks @silopolis for the idea).
- **Times without a colon:** time fields, "at 0830" and ranges like "0900-1030" in quick add read four digits as a 24-hour time (thanks @croque-madame for the idea).
- **Fixed:** the invites count in the status line included past invites the invites tray doesn't show. It now counts exactly what `i` lists (thanks @photoruction-gb for the report).

## v0.2.7

- **Safer connections:** HTTPS to Google, Outlook, iCloud and your CalDAV server now uses the TLS engine the rustls team recommends (aws-lc), which adds post-quantum key exchange: protection against traffic recorded today being decrypted by future quantum computers. Nothing changes in how you use Calinator.

## v0.2.6

- **The update window fits its text:** it grows with what's new and the lines under it (a long install command wraps instead of being cut off). On a small screen the notes scroll with ↑↓, and the install command always stays in view.

## v0.2.5

- **Change event length from the keyboard:** `+` (shift+=) makes the selected timed event 15 minutes longer, `_` (shift+-) shorter. The start stays, the end moves. It works together with moving: one `enter` saves both, `esc` cancels. A repeating event asks whether to change this one, the following or all (thanks @relston).
- **Day first dates:** Settings → Dates switches to "8 Dec" and reads `6/7` as the 6th of July in quick add, date fields and the command line (`day_first = true` in the config file; thanks @croque-madame for the idea).
- **Fixed:** in the event form, a repeat "until dec 1" without a year ended the series in the year 2000. It now means the next Dec 1 from the event's start.

## v0.2.4

- **Updates work after a reinstall:** when Calinator was replaced while it was open (by the install script or another update), `U` couldn't find its own program file and only showed the install command. It now updates the file in its place.
- The update window is one row taller, so the install command no longer sits on its border.

## v0.2.3

- **Move events with the keyboard:** `shift+arrows` move the selected event a day or one row of time (a week in month view), or press `M` and use the arrows. It shows at its new place right away; `enter` saves, `esc` cancels. A repeating event asks whether to move this one, the following or all, as when editing (thanks u/ryanelston for the idea).
- **First sync is visible:** while your calendars load for the first time, the status line says so with a turning mark, and the accounts list shows "loading your calendars".

## v0.2.2

- **macOS:** Calinator runs on macOS too (Apple silicon and Intel): secrets in the Keychain, reminder notifications, links open in your browser (thanks @noroot). The install line and `U` updates work there as well. Reminders with the app closed (`calinator daemon`) are Linux only for now.
- **`hide_repeating`** in config.toml: hide routine repeating events per calendar, e.g. chores on a shared calendar; they don't remind either (thanks @clararaubertas).

## v0.2.1

- **`b` hides the side panes**, so the calendar gets the whole width (thanks @clararaubertas). Remembered as `show_panes`.
- **`next_skip_calendars`** in config.toml: calendars (weather, holidays…) that still show but don't count for "next" in the status line and the bar (thanks @clararaubertas).
- **Invites:** invites from earlier today can be answered too, `i` opens on the selected invite, and an answer you already gave can be changed. Answering always sends your answer to the organizer again.
- **Outlook:** your own answer to an invite is shown correctly.
- **↑/↓** leave a long event in one press and step through events side by side at the same time.
- The details pane and the event window scroll, and stop at the last line.
- README: what to do when an organizer still sees "awaiting" (answers caught by a spam filter).

## v0.2.0

- **Outlook / Microsoft 365.** Add a Microsoft account (`@` → `a` → Outlook): work, school, or a personal outlook.com / hotmail account. Calinator syncs every calendar both ways: events, repeats, moved and deleted single instances, guests and their answers, reminders and Teams links. Sign in once in the browser; the sign-in stays in your keyring.
  - Outlook keeps one reminder per event (the earliest), and can't hold every kind of repeat: Calinator tells you when one won't fit.
  - Outlook emails a meeting's guests itself when its organizer changes it.
  - If your organization only allows apps an admin approved, an admin has to allow Calinator once.
- Quick add: "team weekly sync every tuesday 9am" keeps "weekly" in the title.

## v0.1.12

- **Safer output** (thanks Bryan Everly): text from invites and servers can no longer send hidden terminal commands (change the title, clear the screen, overwrite a line) when you run `calinator agenda`, `events list`, `search`, `accounts`, `doctor` and the other commands.
- **Bar:** event titles with `&`, `<` or `>` show correctly in the Omarchy bar and Waybar.
- **Join call:** a Google event's call link must be a web link (`https://`) before Calinator opens it, as for .ics invites.

## v0.1.11

- **Google sign-in screen** (thanks @noroot): shows the whole link, wrapped, and `c` copies it (also over SSH, through your terminal). The old "Google hasn't verified this app" note is gone: Google verified Calinator.
- **Safer updates** (thanks Bryan Everly): the download is unpacked in Calinator's private data folder instead of the shared temp folder, so no other user on the computer can swap the program during an update. Updates now also work where /tmp is mounted noexec.
- Build pipeline hardening (thanks Bryan Everly): GitHub Actions pinned to exact versions, read-only tokens in CI.

## v0.1.10

- **vdirsyncer folders:** only subfolders with calendar data (`.ics` files, or `displayname` / `color`) become calendars; other folders are skipped, and one level deeper is searched too (`~/.calendars/fastmail/work`). An emptied calendar folder stays. Thanks u/carlocapocasa.
- Settings hides "Show in Omarchy bar" when you are not on Omarchy (`show_in_bar` still works in config.toml for Waybar).
- README: how to use `calinator accounts --json` for a status bar, with an offline example. Thanks u/KingsleyAK.
- Dependency updates (rusqlite 0.43, sha2 0.11, base64 0.23, ureq, toml) and actions/checkout v7.

## v0.1.9

- **Transparent background:** Settings → Transparent background (or `transparent = true` in config.toml) lets your terminal's background, transparency and blur show through. Dialogs stay solid.
- **Edit in your editor:** in the event form, `ctrl+o` opens the title and notes in `$VISUAL` / `$EDITOR` (title on the first line, notes below a blank line).
- **Sync status for scripts:** `calinator accounts --json` now also has `pending` (changes waiting to go up) and `conflicts` per account, next to `last_sync`. The plain `calinator accounts` list shows them too.
- **Security hardening** (suggested by Bryan Everly): a CalDAV server given by IP address no longer trusts "subdomains" of that address, plus tests that a login never goes to user@host tricks and still follows a move on the same server.
- SQLite 3.54.1 (RUSTSEC-2026-0459, thanks Bryan Everly), and a weekly dependency audit in CI.

## v0.1.8

- **Importing a .ics file adds its events to your default calendar** (or `--calendar NAME`), so they sync to your account. Before, each import made a new local calendar named after the file. Importing the same invite again updates it instead of adding a copy. Handy for mail clients: in neomutt, add `text/calendar; calinator import %s` to your mailcap.

## v0.1.7

- **Security:** your CalDAV or iCloud password is now only sent to the server you added, its subdomains over https, and (for iCloud) Apple's own iCloud hosts. Before, a broken or malicious server could send Calinator to another address in a redirect or in a reply, and the password went along. Calinator now stops with a clear message instead. Found and reported privately by Bryan Everly. Thank you!

## v0.1.6

- **Nix flake** (thanks @ruiiiijiiiiang): `nix run github:smanookian/calinator`, or `nix profile install github:smanookian/calinator`. In a Nix install, `U` tells you to update with `nix profile upgrade calinator`.
- **Google sign-in works in every build**, also when you build from source or with Nix. Calinator's Google client ID is now part of the code, as Google's guide for installed apps describes.

## v0.1.5

- **Settings file.** Settings and keys are in `~/.config/calinator/config.toml`, ready for your dotfiles. The file lists every action name and its default keys; Calinator writes it when you change a setting and reads it at start. A mistake in it is reported with its line, and the last good settings stay in use.
- **Edit events from the command line:** `calinator events edit ID` with `--title`, `--description`, `--location`, `--when "fri 3pm-4pm"` and `--calendar`. For repeating events, `--start` picks the instance and `--scope this|following|all` says how far the change goes. Guests are only emailed with `--notify`.

## v0.1.4

- **vdirsyncer folders.** Add a "Local folder" account (`@` → `a`, or `calinator accounts add vdir ~/.calendars`): Calinator reads and writes the `.ics` files that vdirsyncer keeps in sync, the way khal does. A file changed by vdirsyncer meanwhile is never overwritten; your version goes to the conflicts list.

## v0.1.3

- The update window shows all of what's new, wrapped to fit, with its keys.
- The install script is quiet on a computer without a ~/.config folder.

## v0.1.2

- **Updates inside the app.** At the first start Calinator asks whether it may look for a new version once a day. When one is out, the status bar says so: press `U` to see what's new, install it and restart. Or run `calinator update`.
- **The install script checks the download** against its checksum, and installs the Calinator icon for your app launcher.
- **Keys:** in Settings → Keys, `a` adds another key to an action and keeps the ones it has. Enter still replaces them.
- On other processors than x86_64, the install script says how to build from source.

## v0.1.1

- The calendar file can only be read by you.
- Opens in the view you left, always on today.
- Sign in again (`@`, then `r`) when a Google sign-in has run out.
- Clearer sync errors.

## v0.1.0

- First release.
