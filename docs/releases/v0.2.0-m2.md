**Falcon 0.2.0, M2 (the app) pre-release.** The full Windows app on top of the M1 engine. Browser integration comes in M3, and the scheduler, site grabber, proxies and logins in M4.

### What's new
- Main window from the approved design: sidebar with categories, queues and counts; customizable toolbar; sortable, searchable list with live progress; right-click menus; details panel with the segment map and the speed of each connection; status bar
- New download dialog: checks the file first (size, resume support), picks the category and its folder, connections, optional MD5 / SHA-1 / SHA-256, and can remember the category and folder per site
- Automatic categories (Video, Music, Documents, Compressed, Programs, General), each with its own folder
- Queues: several queues, how many run at once, start / stop, drag to reorder; an overall limit too
- Speed limit for all downloads or for one download, and an hourly quota
- Batch downloads (`file[001-120].jpg`, `[a-z]`, several ranges), pasted lists, import and export (text, Falcon JSON, `.ef2`)
- Clipboard watching, drag and drop of links and link files, command line (`falcon.exe <url> [--dir D] [--name N] [--silent]`)
- Tray (closing the window keeps Falcon running next to the clock and stops all window updates), taskbar progress, Windows notifications with Open / Open folder, optional sound, start with Windows (starts in the tray)
- Dark (default), light or Windows setting; English and Arabic with a right-to-left layout
- One Falcon at a time: starting it again brings the window forward
- Faster adaptive connections: 94–99% of aria2 on servers that cap each connection (was 78–87%)

### Measurements
The numbers from the Windows test machine for this build are in `perf.json` (startup, memory and CPU with an empty list, with 1,000 downloads, and in the tray) and `frames.json` (frame times while scrolling 1,000 downloads), attached to this release. `SUMMARY.md` lists every test.

### Install
Windows 10/11, per-user, no admin rights needed. It installs over the M1 build and keeps your list. The installer isn't code-signed, so Windows SmartScreen may show "Windows protected your PC": choose **More info**, then **Run anyway**.
