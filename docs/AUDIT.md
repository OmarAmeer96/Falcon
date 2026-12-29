# Audit for 0.4.2

Everything found while reading and testing all of Falcon after 0.4.1, and what was done about it.

**Severity:** Critical = wrong files, lost files, stolen logins, or a PC that stops responding. High = likely to hurt in daily
use, or usable by a hostile website or program. Medium = wrong or wasteful in some situations. Low = small.

**Proof:**
- **Test** = a test failed on the old code, and passes now.
- **Read** = found by reading the code; a test covers the new behaviour where one is named, but nobody saw the old code fail.
- **Unproven** = a suspicion that could not be reproduced. The code was made safe anyway.

Tests without a path are in `engine/crates/*/tests` or next to the code they test.

## Confirmed bugs from the request

| # | Severity | Where | Cause | Fix | Test | Proof |
|---|---|---|---|---|---|---|
| 1 | Critical | `engine.rs` `start`, `resume`, `refresh_url` | Only the queue pump looked at the limits; every other path started at once (40 downloads, 640 connections with a limit of 3) | One place hands out slots (`engine/slots.rs`), checking and taking in one step; the rest waits. At most 32 downloads and a cap on all connections, also with every limit off | `limits.rs` (8 tests) | Test |
| 2 | Critical | `falcon-host/src/main.rs`, `falcon-ipc` | A timeout counted as "not running": the helper started Falcon and sent the same request up to 60 times | Falcon is started only when the pipe doesn't exist, once for all helpers. A request that may have arrived is never sent again, has an id, and is done once. Short total time limit | `host.rs`, `falcon-ipc/tests/limits.rs` | Test |
| 3 | Critical | `engine.rs` `worker` | After a stall the unwritten bytes stayed in the buffer and were then received again | The buffer belongs to one attempt; the position moves only with written bytes. Same for FTP; WinHTTP uses the same code | `stalled_connections_never_corrupt_the_file`, `ftp_stall_never_corrupts` | Test |
| 4 | Critical | `source.rs`, `creds.rs` | The login for the site a redirect ended on was sent to the first site | Every login is bound to scheme, host and port of the site that asked, never sent from HTTPS to HTTP, and no longer covers subdomains unless saved as `*.example.com` | `origins.rs` | Test |
| 5 | Critical | `engine/media_run.rs` | The page's cookies went to every playlist, segment and key host | Private headers go only to the site they came from (`web.rs`); also in `refresh_url`, ZIP preview and grabber | `video_cookies_stay_on_their_site`, `a_new_address_elsewhere_gets_no_old_cookie`, `zip_preview_keeps_cookies_home` | Test |

## Wrong or lost files

| # | Severity | Where | Cause | Fix | Test | Proof |
|---|---|---|---|---|---|---|
| 6 | Critical | `engine.rs` | A partial file that had become shorter was continued, leaving zeros in it | The length is checked; it starts over | `damaged_partial_file_is_downloaded_again` | Test |
| 7 | Critical | `ftp.rs` | A cut transfer of unknown size was marked Completed | The server's final answer is required | `ftp_cut_transfer_of_unknown_size_is_not_complete` | Test |
| 8 | Critical | `installer/falcon.iss` | The uninstaller deleted the whole chosen program folder with everything in it | It removes only what it installed | Install test in `windows.yml` (own file survives) | Read |
| 9 | Critical | `store.rs`, `engine.rs` `remove` | Deleting an unfinished download also deleted a file of that name that Falcon hadn't written | Only Falcon's own file is deleted | `removing_an_unfinished_download_spares_other_files` | Test |
| 10 | High | `browser_bridge.dart` | The browser was told "accepted" before Falcon had decided; a duplicate or one over the cap was then lost in both | The answer comes after the decision, and "stored" only once it is in the list. A late answer takes it out of the list again | `browser_test.dart` | Test |
| 11 | High | `engine.rs` | Two downloads of the same name added at once used the same file | Names are reserved | `simultaneous_adds_never_share_a_file_name` | Test |
| 12 | High | `engine/media_run.rs` | A damaged video track was filled up with zeros | It starts over | `a_damaged_track_starts_over` | Test |
| 13 | High | `engine.rs` | After a crash a finished file was downloaded again as "name (1)" | Falcon notes that the file is in place | `a_finished_file_is_not_downloaded_again` | Test |
| 14 | High | `store.rs` | A damaged list: an invisible process that never opened a window. A list from a newer Falcon was opened and changed | Daily copy, used when the list is damaged, with a message. A newer list is left alone | `a_damaged_list_comes_back_from_its_copy`, `a_newer_list_is_left_alone` | Read |
| 15 | High | `media.rs` | Only the first part (Period) of a DASH video was saved, without a word | All parts, or a clear refusal | `dash_periods_are_all_there_or_refused` | Read |
| 16 | Medium | `engine.rs` | A server without ranges that dropped once made the download fail for good | It starts over | `stall_or_drop_without_ranges_starts_over` | Test |
| 17 | Medium | `zip_remote.rs` | A failed ZIP extraction left its temporary file; a ZIP that changed on the server gave a mixed file | Removed; the size and version must stay the same | `hostile_input.rs` `zip_files` | Test (temporary file), Read (rest) |
| 18 | Medium | `actions.dart` | Deleting several files stopped at the first locked one | The others go on; the locked one is named | `one file that cannot be deleted…` | Read |
| 19 | Medium | `grabber.rs` | The offline copy overwrote files with colliding names | A page that can't have its name isn't saved | none | Read |
| 20 | Medium | `store.rs` | Deleting and reordering weren't one transaction; schedules of a deleted queue stayed | Transactions; they go with the queue | `queues.rs` | Read |
| 20a | Medium | `engine/media_run.rs` | A video that had to change its name and then couldn't be joined was downloaded again from the start, and its parts stayed on the disk | The work folder gets the new name too | `a_failed_join_keeps_the_segments_under_a_new_name` | Test |
| 20b | Low | `desktop.dart` | A request file with unreadable text stayed in the inbox and was reported again and again | It is read as it is, once | `a file in the inbox may hold anything` | Read |
| 20c | Medium | `links_dialog.dart` | FTP downloads that arrived while a window was open were accepted and then left out of the list | They are in it; the names the browser gave stay too | `downloads that waited keep their names, and FTP ones are there too` | Test |
| 20d | Medium | `engine.rs` | A name given with `--name` or by the browser was replaced by the server's | It stays | `a_chosen_name_stays` | Test |
| 20e | Low | `new_download_dialog.dart` | Pressing Enter twice added the download twice; "remember for this site" stayed ticked for the next site | Once; the tick belongs to the site | `Enter twice adds a download once` | Test (first), Read (second) |
| 20f | Low | `zip_dialog.dart` | "Select all" also chose protected files, which can't be unpacked | Only the others | `ZIP preview: pick files...` | Test |
| 20g | Medium | `zip_preview.rs` | Files taken out of a ZIP had no "came from the internet" mark (so no SmartScreen warning) and weren't scanned for viruses | Both, as for downloads | `unpacked_files_are_marked_as_downloaded` (Windows), `unpacked_files_are_scanned` | Test |
| 20h | Medium | `scheduler.rs` | While finished files were checked for changes, the clock stood still: a slow server could make it miss a queue's stop time | The check runs on the side, once at a time | `checking_for_changes_does_not_hold_up_the_clock` | Test |
| 20i | Low | `grabber_run.rs` | Stopping a site grabber waited for sites that didn't answer | It stops at once | `stop_does_not_wait_for_a_silent_site` | Test |

## Freezes and wasted resources

| # | Severity | Where | Cause | Fix | Test | Proof |
|---|---|---|---|---|---|---|
| 21 | Critical | `windows/runner/main.cpp` | A second start called `ShowWindow` on the running window and waited for it: with a hung Falcon every start stayed as a process | It leaves its request in the inbox and ends. No waiting, and `--minimized` is respected | `falcon-stress hung` on Windows | Test |
| 22 | High | `desktop.dart`, `browser_bridge.dart` | Links, videos, clipboard, command line and "without asking" skipped the flood guard; the list of waiting windows had no limit | One queue for all of them, with one window at a time, a limit, and a message when it is reached | `browser_test.dart`, `desktop_test.dart` | Test |
| 23 | High | `background.js` | No time limit for the helper; one helper process per message; the guards were forgotten whenever the browser restarted the extension's worker | `link.js`: one helper, 20 s limit, at most 32 waiting. The guards are kept until the browser closes | `background.test.mjs` | Test |
| 24 | High | `falcon-host` | A Falcon started by the helper kept the browser's pipes open for as long as it ran | The helper keeps its pipes to itself | `falcon-stress hung` | Test |
| 25 | High | `engine.rs` | Pausing or quitting waited for a silent server; quitting could start new downloads | Both stop at once | `pause_and_quit_dont_wait_for_a_silent_server`, `quitting_starts_nothing_new` | Test |
| 26 | High | `engine.rs` | A server that sent one byte per attempt was retried without end | Retries are counted against real progress | `engine.rs` tests | Read |
| 27 | High | `engine.rs`, `store.rs` | One flush to the disk per download each second, all segments rewritten each time, also when nothing had changed; on the threads that download | At most every 3 s, only what changed, a few at a time, on separate threads | `progress_is_saved_with_few_writes` | Test |
| 28 | High | `platform.rs` | Without sparse files (USB sticks) Windows fills gaps with gigabytes of zeros | Parts stay close together there | `parts_stay_close_together_on_drives_without_sparse_files` | Read |
| 29 | High | `engine/media_run.rs` | Whole video segments in memory, up to 512 MB each and several at once | At most 64 MB for all; bigger ones go to the disk | `large_segments_join_correctly` | Read |
| 30 | High | `engine/media_run.rs`, `scan.rs` | FFmpeg and the virus scanner could run for ever, also after a cancel | Time limits; they end with the download | `media.rs`, `scan.rs` | Read |
| 31 | Medium | `engine.rs`, `slots.rs`, bridge | Work that grows with the square of the list: all records read per start or stop, one query per changed row, list reloaded per added download | Kept in memory, read together, and once per burst | `limits.rs`, `perf_test.dart` | Read |
| 32 | Medium | `engine.rs` | After a panic a download counted as running for ever | The slot is always given back | none | Read |
| 33 | Medium | `popup.dart` | The small window was always on top, also when it hung | It isn't any more | none | Read |
| 34 | Medium | `desktop.dart` | Loops for tray and taskbar kept running; one notification per finished download, never released | They end; notifications are grouped and released | none | Read |
| 35 | Medium | `grabber.rs` | All pages kept in memory; no limit on links, files or sites; a page of open quotes took minutes | Pages go to the disk; limits; read once | `a_page_of_open_quotes_is_read_quickly` | Read |
| 36 | Medium | `engine/grabber_run.rs` | Stop then start ran a project twice at once, and a run undid edits made meanwhile | One run at a time; only the time is written | `one_run_at_a_time_and_edits_stay` | Test |
| 37 | Medium | `net.rs` | Looking up a proxy script blocked a download thread; the cache had no limit | Separate thread, limit | `net.rs` | Read |
| 38 | Unproven | `engine.rs` | A pause could get lost in the moment a download starts | One lock per download for starting and stopping | `a_pause_is_never_lost` (also passed before) | Unproven |
| 38a | Low | `background.js` | With a hung Falcon, the video button appeared up to 20 s late, because it waited for Falcon's settings | The last known settings, at once | `the video button does not wait for a Falcon that hangs` | Test |
| 38b | Medium | `falcon-host` | With 3,000 requests at once, each with its own helper, only 8 worked and the others waited 2 s to be refused | 8 work and 8 wait; the rest end at once with an answer. (How many start is up to whoever starts them: the extension uses one) | `a_crowd_of_helpers_doesnt_pile_up` | Test |
| 38c | Medium | `engine.rs` | Caused by #27: on a busy drive the saved progress could be up to 60 s old, so a killed Falcon downloaded most of a file again (978 MB of 1 GB on Windows) | Between flushes the progress is noted without one, and that note counts only while the computer hasn't restarted, and only on a built-in drive | `a_killed_falcon_goes_on_where_it_was`, `kill_resume.rs` | Test |
| 38d | High | `engine.rs` | When a download had to start over, its partial file was emptied before its old progress was removed. A crash between the two left a wrong file marked as finished | The progress goes first | `starting_over_clears_the_progress_before_the_file` | Test |

## Starting and closing

| # | Severity | Where | Cause | Fix | Test | Proof |
|---|---|---|---|---|---|---|
| 39 | High | `startup.rs`, `main.dart` | No way out when something in the list crashes Falcon at each start | After two failed starts: everything paused, browser takeover off, and a message | `two_failed_starts_make_a_safe_one`, `a_safe_start_starts_nothing`, `start_test.dart` | Read |
| 40 | High | `engine.rs`, `main.dart` | Waiting downloads started before the speed limit, the number at once and **the proxy** were set | Nothing runs until the settings are in place; if they can't be set, nothing starts and Falcon says why | `a_new_start_waits_for_the_settings` | Test |
| 41 | High | `main.dart` | An engine that couldn't open left a process without a window that kept the next one from starting | A window says what is wrong | `start_test.dart` | Read |
| 42 | High | `installer/falcon.iss` | `taskkill /F` of every `falcon.exe`, in the middle of writing | Asks Falcon to quit, waits, then ends only the processes from its own folder | Install test in `windows.yml` | Read |
| 43 | Medium | `scheduler_dialog.dart` | The countdown before a shutdown closed whichever window was on top | It closes itself | `the countdown closes itself…` | Read |
| 44 | Medium | `desktop.dart` | The start-with-Windows entry had no quotes, and overrode "disabled" in Task Manager | Quoted; the user's choice stays | none | Read |
| 44a | Medium | `desktop.dart` | A `--quit` that a stopped Falcon left unread ended the next one as soon as it started; a file held for a moment, or a folder watcher that stopped, left downloads and `--quit` unread | `inbox.dart`: an old `--quit` is ignored, files are tried again, and it also looks every 3 s | `inbox_test.dart` | Test |

## Security

| # | Severity | Where | Cause | Fix | Test | Proof |
|---|---|---|---|---|---|---|
| 45 | Critical | `update.rs` | The checksum came from the same place as the installer; an older version could be offered; the file could be swapped between check and start; the token went to other hosts | A signature by a key that is built into Falcon (`release/update-key.pub`), newer versions only, checked and started from a locked file with a random name, the token only for GitHub's API | `only_what_the_key_signed_is_installed`, `private_repo_needs_the_token_and_it_stays_there` | Read |
| 46 | High | `store.rs` | Cookies and logins were readable in the list and never deleted | Encrypted with Windows' DPAPI (`vault.rs`), deleted when a download is done, old ones converted and wiped | `cookies_and_logins_are_not_readable_and_go_when_done`, `an_old_list_is_kept_and_its_secrets_wiped` | Test |
| 47 | High | `falcon-ipc` | Any program could take the pipe's name first and receive the browser's cookies; no explicit access list | Random name, only for this user, and the helper checks which program answers | `only_this_user_can_open_the_pipe`, `a_taken_name_is_an_error` | Read |
| 48 | High | `falcon-ipc`, `browser_bridge.dart` | `silent` in a request skipped the question | It is ignored: asking is only the user's setting | `a sender cannot skip the question` | Test |
| 49 | High | `falcon-host`, `update.rs`, `main.dart` | Environment variables could make release builds start another program or send cookies elsewhere | Only test builds read them | Install test in `windows.yml` | Read |
| 50 | High | `winhttp.rs`, `net.rs` | The Windows account was offered to any server that asked; a saved login went to the proxy; a proxy script found on the network got it too | Only for this network or domain; logins stay with their site; never automatic for a found script | `the_windows_account_stays_in_the_neighbourhood`, `windows_sign_in_only_where_it_is_asked` | Read |
| 51 | High | `ftp.rs` | A line break in an address became an FTP command; the server could send Falcon to another computer | Refused | `no_commands_in_addresses` | Read |
| 52 | High | `engine/media_run.rs` | A playlist could make FFmpeg open other files and addresses | Only the files Falcon gives it | `media.rs` | Read |
| 53 | High | `app/rust/Cargo.lock` | The app was built with much older libraries than the tests: 7 known holes in `rustls`/`rustls-webpki`, one in SQLite | Updated; both lock files have the same versions; `cargo deny` runs in CI | `cargo audit`: none left | Test |
| 54 | Medium | `web.rs` | The page's full address went to other sites as `Referer` | Only to its own site, otherwise the origin | `origins.rs` | Test |
| 55 | Medium | `filename.rs`, `batch.rs`, `import_export.rs`, `media.rs`, `zip_remote.rs` | `CON .txt`, overflowing batch ranges and byte ranges, line breaks and passwords in exported lists, ZIP bombs, panics on odd playlists | Each handled or refused | `hostile_input.rs` (random input for every parser) | Test (first three), Read (rest) |
| 56 | Medium | `error.rs`, `platform.rs` | Addresses with keys in error messages and in the file's "from the internet" mark | Left out | `no_address_in_messages`, `the_mark_holds_no_secrets_and_no_extra_lines` | Read |
| 57 | Medium | `background.js` | Links of other sites got the page's cookies; pages could send commands meant for the popup; `tabs` permission | Cookies per address; refused; removed | `background.test.mjs` | Test |
| 58 | Medium | `grabber.rs` | A website could lead the grabber to addresses in the user's own network, and off the chosen site by redirects | Refused, unless the project starts there | `local_network` | Read |
| 59 | Medium | `.github/workflows` | Actions by tag, write tokens for jobs that run tests, event text inside scripts | Pinned to commits, read-only, one small job that writes, no event text | none | Read |
| 60 | Low | `shell.rs`, `power.rs`, `winutil.rs` | `explorer.exe`, `shutdown.exe` and `uxtheme.dll` by name only | Windows functions, or Windows' own folder | none | Read |

## What froze the PC

**How it froze: reproduced.** On GitHub's Windows machine (2 cores), v0.4.0-m4 got a burst of downloads from
its browser helper. Each request that Falcon didn't answer fast enough started another Falcon, and every copy's
waiting requests stayed in memory:

| Requests | v0.4.0-m4: Falcon processes at once | v0.4.0-m4: memory | v0.4.0-m4: longest time the window didn't answer |
|---|---|---|---|
| 200 at once, Falcon not running | 200 | 6.0 GB | more than 3 s |
| 3,000 in 10 seconds | 134 | 10.2 GB | 10.9 s |

A PC with 8 or 16 GB starts swapping long before that and stops responding.

v0.4.1 stopped the process storm for this case, but two ways to a freeze remained: when Falcon itself hung, each further
start stayed as a process (32 of them in the test, #21 and #2), and with "Ask for each download" off nothing limited the
downloads (307 threads, window stuck for 1.4 s, #1 and #22).

**What sent so many requests: not proven.** The suspicion was that the browser reports its whole history as new
downloads after a restart. With 1,000 finished downloads in Chromium's history, no version of the extension sent a
single old one (Linux; a new download did arrive, so the test works). Chrome on Windows with your profile may behave
differently. 0.4.2 doesn't depend on the answer: old downloads are ignored, at most 20 every 10 seconds leave the
browser, one helper carries them, and Falcon takes a limited number whoever sends them.

## Measured before and after

GitHub Actions, Windows, 4 cores, no graphics card, all on 2026-12-28 at the same time. Memory is private memory. 0.4.2 is commit
`0668fd3`. The table under "What froze the PC" is from an earlier run with 2 cores.

| Test | Target | v0.4.0-m4 | v0.4.1 | 0.4.2 |
|---|---|---|---|---|
| Idle for 60 s: processor (of one core) | under 1% | 0.16% | 0.34% | 0.47% |
| Idle: memory | under 150 MB | 110 MB | 111 MB | 109 MB |
| Idle: writes to the disk | none | 0 | 0 | 0 |
| Start with 5,000 downloads | under 2 s | 0.15 s | 0.18 s | 0.35 s |
| In the tray with 5,000 downloads: memory | under 150 MB | 134 MB | 156 MB | 137 MB |
| 200 requests at once, not running: Falcon processes | 1 | 176 | 1 | 1 |
| ... memory | under 300 MB | 4,247 MB | 168 MB | 170 MB |
| 3,000 requests in 10 s: Falcon processes | 1 | 398 | 1 | 1 |
| ... memory | under 300 MB | 11,430 MB | 183 MB | 165 MB |
| ... longest time the window didn't answer | | 5.9 s | 0.00 s | 0.00 s |
| 1,000 requests, "Ask" off: memory | under 300 MB | 246 MB | 399 MB | 173 MB |
| ... threads | | 126 | 212 | 42 |
| Falcon hangs, 30 more starts: processes left | 1 | 32 | 32 | 1 |
| ... a browser request takes | | over 60 s | over 60 s | 6 s |

| Test | Target | 0.4.2 |
|---|---|---|
| Scrolling and sorting 5,000 downloads: preparing a frame | smooth (16 ms) | 1.7 ms on average, 99 of 100 under 21 ms, worst 25 ms; 69 of 2,596 frames over 16 ms |
| "Resume all" on 1,000 paused downloads, limit 5 | the limit holds, the window answers | Never more than 5 at once; 2.0 s for all 1,000. Meanwhile 1.3 ms for a frame on average, worst 19 ms |
| 1 hour of stalls, drops, pauses, restarts and 34 kills | every file right | 9,150 files, all SHA-256 right, nothing left behind |
| ... handles, threads (first and last quarter) | no growth | 163 to 165, 17.5 to 20 |
| ... memory (first and last quarter) | no growth | 11.2 to 13.1 MB (see below) |
| ... two earlier runs of the same hour | | 9,123 and 9,037 files, all right |
| Speed against v0.4.1: 1 GB / 200 MB on a limited line / 5 MB | at most 5% slower | -1.6% / -1.2% / -4.1% |
| Falcon killed at 414 MB of 1 GB | goes on where it was | 652 MB fetched after that (42 MB twice) |

What these numbers don't say:

- **3,000 in 10 seconds:** the test starts one helper process for each request, as the extension of v0.4.0-m4 did. How many are there
  at once depends on how fast the machine starts them: 340 to 395 for 0.4.2, 17 to 384 for v0.4.1. They take up to 355 MB
  together and are gone within seconds. Falcon can't limit what a browser starts; it refuses quickly, and the 0.4.2 extension
  uses one helper for all requests. So after installing, reload the extension.
- **Helpers with places in memory (`081726c`):** one run each: 3,000 were started in 11 s instead of 15 s, and 44 instead of 93
  were there at once for 200 requests.
- **Memory in the soak:** every five minutes 9.4, 12.2, 11.7, 12.5, 12.6, 12.9, 12.6, 13.3, 13.0 MB. It fills up in the first ten
  minutes and then stays near 13 MB. The engine keeps nothing for a finished download (`growth.rs`), so this is probably the
  database's cache. A very slow growth can't be ruled out after one hour.
- **Drawing:** the test machine has no graphics card, so only the preparation of each frame was measured, not the drawing.

## On Windows

Everything passes: engine tests, kill and resume, app, integration, scrolling, start and memory, install and uninstall, and the
extension's tests on `5cde640`; floods, speed and the soak on `0668fd3`. Between the two only the browser helper changed (its places
moved from files into memory, #38b); the floods passed with that change too (`081726c`).

## What was read

| Part | Files | Read |
|---|---|---|
| Engine | `engine/crates/falcon-core/src` (31 files), every `unsafe` block | All |
| Pipe and browser helper | `falcon-ipc/src`, `falcon-host/src` | All |
| Bridge | `app/rust/src` without the generated `frb_generated.rs` | All |
| App | `app/lib` without generated code (`src/rust`, `gen-l10n` output), both language files | All |
| Windows runner | `app/windows/runner`, `CMakeLists.txt` | All |
| Extension | `extension/src`, manifests, `build.mjs` | All |
| Installer, workflows, `bench/` | `installer/falcon.iss`, `.github/workflows` | All |
| Tests | `engine/crates/*/tests`, `falcon-testserver`, `app/test`, `app/integration_test`, `extension/test` | All |
| Not written here | `app/rust_builder` (cargokit), Flutter's `app/windows/flutter` | Not read |

## Libraries and secrets

- `cargo audit`: no known holes. `chrono` is reported as no longer maintained (RUSTSEC-2026-0543); it is used only for the
  scheduler's local time. `cargo deny` checks holes, licences and sources of both workspaces in CI.
- `npm audit`: 13 reports (10 high, 3 moderate), all inside `web-ext`, a tool that only checks and packs the extension on the
  build machine. Nothing of it is in the extension.
- Dart: major updates exist for `cupertino_icons`, `launch_at_startup`, `tray_manager` and `window_manager`. Not taken: no
  known holes, and they change how the tray and the window behave, which needs tests by hand.
- No keys, tokens or passwords in the files or in the git history.

## The old name

No file here has it any more; `main` gets the right title when this branch reaches it through `m4-advanced`. It remains in:

- `ci-results`: 62 old logs in `runs/` (`build.txt`, `frames.txt`, `installer.txt`, `integration-test.txt`, `kill-test.txt`,
  `rust-tests.txt`, `widget-tests.txt`);
- git history: old versions of files, and commit messages such as `f27bef3`, `41f6aef`, `cbb7e19`, `13db4c1`, `2718486`;
- the branches `main`, `m4-advanced` and `claude/inspiring-bohr-r1kbzl`, until they are merged.

## Known and left as it is

All low:

- The installer isn't code-signed, so Windows warns about it.
- A program that runs as you can read what you can read, also Falcon's list and saved logins. Windows offers no protection
  against that here; the pipe and the encryption keep out other users and copies of the files.
- `watch_events` can lose events in a burst of more than its buffer: a notification may be missing or its count wrong. The list
  is right.
- With a hung Falcon, taking over a download waits a few seconds for its settings; the browser then keeps the download.
- Partly written `.part` files in the inbox stay there until the uninstaller removes them.
- The video button's script runs in every frame of a page, because players sit in frames.
- Falcon counts a start as failed when Windows shuts down within its first minute; twice in a row gives a safe start.
- If you pause every download of a scheduled queue, the queue counts as finished and its "when done" countdown appears (30 s, with
  Cancel).
- The site grabber refuses addresses in your own network by their number or by names such as `nas.local`. A name on the internet
  that leads to a private address isn't recognised. It gets no logins or cookies.
- Chrome on Windows with your own profile was not tested (see "What sent so many requests").
