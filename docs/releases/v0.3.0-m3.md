**Falcon 0.3.0, M3 (browser) pre-release.** Falcon now takes downloads over from Chrome, Edge and Firefox, and downloads videos from pages. The scheduler, site grabber, proxies and logins come in M4.

### What's new
- Browser extension for Chrome, Edge (and other Chromium browsers) and Firefox, installed with Falcon in its `extension` folder, and also attached here as two zip files
- Takes over downloads of the file types you choose, with the browser's cookies, referrer and user agent, so links that need you signed in still work. Falcon starts in the tray if it isn't running. If Falcon isn't there, the browser keeps the download
- Rules in Settings → Browser: file types, a minimum size, sites to leave alone, sites to always take, and whether to show the download window for each file. Alt+click on a link lets the browser download it
- Right-click: "Download with Falcon" on a link, "Download all links with Falcon" on a page (choose from the list, filter by text or type)
- Videos: a "Download with Falcon" button over videos and a list in the extension's menu. Plain video files and unencrypted HLS (.m3u8) and DASH (.mpd) streams, with a choice of quality; segments download several at a time, are written in order as they arrive, and resume after a stop
- FFmpeg joins separate picture and sound without re-encoding. Falcon doesn't include FFmpeg: choose ffmpeg.exe in Settings → Browser (Windows builds are listed on ffmpeg.org) or put it next to falcon.exe
- Protected (DRM) and live videos are refused with a clear message. No DRM bypass

### Set up the extension
- **Chrome or Edge:** open the extensions page (`chrome://extensions` or `edge://extensions`), turn on Developer mode, choose **Load unpacked**, and pick `%LOCALAPPDATA%\Programs\Falcon\extension\chromium` (Settings → Browser has a button that opens it)
- **Firefox:** open `about:debugging`, choose **This Firefox**, **Load Temporary Add-on**, and pick `manifest.json` in `...\Falcon\extension\firefox`. Firefox removes unsigned add-ons when it closes; a permanent install needs Mozilla's signing
- Publishing to the Chrome Web Store, Edge Add-ons or Mozilla's add-on site needs your OK first (an account on each, and $5 once for Chrome)

### Install
Windows 10/11, per-user, no admin rights needed. It installs over earlier builds and keeps your list. The installer isn't code-signed, so Windows SmartScreen may show "Windows protected your PC": choose **More info**, then **Run anyway**.
