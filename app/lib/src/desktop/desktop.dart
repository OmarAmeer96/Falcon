import 'dart:async';
import 'dart:collection';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:launch_at_startup/launch_at_startup.dart';
import 'package:local_notifier/local_notifier.dart';
import 'package:tray_manager/tray_manager.dart';
import 'package:window_manager/window_manager.dart';
import 'package:windows_taskbar/windows_taskbar.dart';

import '../browser/browser_bridge.dart';
import '../engine/advanced_api.dart';
import '../engine/engine_api.dart';
import '../engine/providers.dart';
import '../l10n/gen/app_localizations.dart';
import '../rust/api/window.dart' as win;
import '../settings/app_settings.dart';
import '../ui/dialogs/links_dialog.dart' show PageLink;
import '../ui/dialogs/new_download_dialog.dart';
import '../ui/dialogs/scheduler_dialog.dart';
import '../ui/popup.dart';
import '../ui/shell.dart' show startNotice, startNoticeText;
import '../ui/settings_page.dart' show installUpdateHook, showSettings;
import 'burst.dart';

/// Used to open dialogs from the tray, notifications and the clipboard watcher.
final navigatorKey = GlobalKey<NavigatorState>();

/// Windows integration: tray, closing to the tray, taskbar progress, notifications,
/// start with Windows and the clipboard watcher. Nothing here runs in widget tests.
class Desktop with TrayListener, WindowListener {
  Desktop(this.container, this.engine);
  final ProviderContainer container;
  final EngineApi engine;

  bool _inTray = false;
  bool _minimized = false;
  bool _popup = false;
  bool _showAfterPopup = false;
  bool _maximizeOnShow = false;
  bool _quitting = false;
  Future<void> _popupQueue = Future.value();
  StreamSubscription<List<DownloadItem>>? _taskbarSub;
  StreamSubscription<StopInfo>? _eventsSub;
  StreamSubscription<String>? _clipSub;
  final _active = <int, DownloadItem>{};
  int _lastPct = -1;

  /// Addresses offered from the clipboard, the latest last.
  final _offered = <String>{};
  static const _maxOffered = 200;

  /// Everything from outside goes through here: one window at a time, limits, an answer for the browser.
  late final BrowserBridge _bridge = BrowserBridge(container, engine, context: () => navigatorKey.currentContext, show: showWindow, present: present, notice: _tell);

  /// Downloads another program may add through the command line without a question.
  final _unasked = Burst(500, const Duration(minutes: 1));

  static bool get supported => Platform.isWindows;

  S get l => lookupS(Locale(container.read(settingsProvider).locale));

  /// Command line: `falcon.exe <url>... [--dir D] [--name N] [--silent] [--minimized]`.
  /// One address opens "New download" (or starts at once with --silent); several go to the main queue.
  Future<void> handleArgs(List<String> args) async {
    final urls = <String>[];
    String? dir, name;
    var silent = false;
    if (args.any((a) => a.trim() == '--quit')) {
      // `falcon.exe --quit`: the same as Quit in the tray menu
      await quit();
      return;
    }
    for (var i = 0; i < args.length; i++) {
      final a = args[i].trim();
      if (a == '--silent' || a == '/s') {
        silent = true;
      } else if (a == '--dir' && i + 1 < args.length) {
        dir = args[++i];
      } else if (a == '--name' && i + 1 < args.length) {
        name = args[++i];
      } else if (RegExp(r'^(https?|ftp)://', caseSensitive: false).hasMatch(a)) {
        urls.add(a);
      }
    }
    if (urls.isEmpty) return;
    if (urls.length == 1 && !silent) {
      unawaited(_bridge.offer(PageLink(url: urls.single, title: name)));
      return;
    }
    final s = container.read(settingsProvider);
    final adds = <AddArgs>[];
    for (final u in urls) {
      if (!_unasked.allow()) {
        // far more than anyone types: show them in one list instead
        unawaited(_bridge.offer(PageLink(url: u)));
        continue;
      }
      final cat = await engine.classify(PageLink(url: u).fileName);
      adds.add(
        AddArgs(
          url: u,
          dir: dir ?? s.folderFor(cat, categoryFolderNames[cat] ?? ''),
          fileName: urls.length == 1 ? name : null,
          connections: s.connections,
          start: silent && urls.length == 1,
          category: cat,
          deferProbe: true,
        ),
      );
    }
    final (_, err) = await engine.addMany(adds);
    if (err != null) _tell(err);
    if (!_inTray) await container.read(downloadsProvider.notifier).reload();
  }

  /// A second `falcon.exe` start leaves its arguments here (see windows/runner/main.cpp).
  void _watchInbox() {
    final base = Platform.environment['LOCALAPPDATA'];
    if (base == null) return;
    final inbox = Directory('$base\\Falcon\\inbox');
    inbox.createSync(recursive: true);
    var draining = false, again = false;
    Future<void> drain() async {
      if (draining) {
        again = true; // one pass at a time; look once more afterwards
        return;
      }
      draining = true;
      try {
        do {
          again = false;
          await for (final f in inbox.list()) {
            if (f is! File || !f.path.endsWith('.txt')) continue; // .part: still being written
            try {
              final lines = await f.length() <= 1024 * 1024 ? await f.readAsLines() : const <String>[];
              await f.delete();
              await handleArgs(lines);
            } catch (e) {
              _tell('$e');
            }
          }
        } while (again);
      } finally {
        draining = false;
      }
    }

    drain();
    // files are moved in whole, so there's nothing to wait for
    inbox.watch(events: FileSystemEvent.create | FileSystemEvent.move).listen((_) => drain(), onError: (_) {});
  }

  Future<void> init({required bool startHidden, List<String> args = const []}) async {
    await windowManager.ensureInitialized();
    await windowManager.setPreventClose(true);
    windowManager.addListener(this);

    await trayManager.setIcon('assets/tray.ico');
    await trayManager.setToolTip('Falcon');
    trayManager.addListener(this);
    await _buildTrayMenu();

    await localNotifier.setup(appName: 'Falcon');
    _eventsSub = engine.stopEvents().listen(_onStop);

    // quoted: a user name with a space must not make Windows look for another program
    launchAtStartup.setup(appName: 'Falcon', appPath: '"${Platform.resolvedExecutable}"', args: const ['--minimized']);

    container.listen<AppSettings>(settingsProvider, (old, next) => _applySettings(old, next), fireImmediately: true);
    if (startHidden) {
      _inTray = true;
      container.read(downloadsProvider.notifier).pauseUpdates();
    } else {
      _startTaskbar();
    }
    // dialogs need the app's first frame; before it there is nowhere to show them
    if (navigatorKey.currentContext == null) await WidgetsBinding.instance.endOfFrame.timeout(const Duration(seconds: 5), onTimeout: () {});
    final unusual = startNoticeText(l, startNotice.value);
    if (unusual != null) _tell(unusual);
    _watchInbox();
    _bridge.start();
    _startAdvanced();
    await handleArgs(args);
  }

  // ------------------------------------------------- scheduler, grabber, updates

  AdvancedApi? get _adv => container.read(advancedProvider);

  void _startAdvanced() {
    final adv = _adv;
    if (adv == null) return;
    adv.scheduleEvents().listen(_onSchedule);
    adv.grabberEvents().listen(_onGrabber);
    installUpdateHook = quit;
    // a quiet daily check; a found version only shows a notification
    Timer(const Duration(seconds: 20), _autoUpdate);
    Timer.periodic(const Duration(hours: 6), (_) => _autoUpdate());
  }

  Future<void> _onSchedule(ScheduleEvent e) async {
    final l = this.l;
    final queues = await engine.queues();
    final name = queues.where((q) => q.id == e.queueId).firstOrNull?.name ?? '';
    container.read(queuesProvider.notifier).reload();
    switch (e.kind) {
      case 'started':
        _notify(LocalNotification(title: l.notifySchedStarted(name), body: ''));
      case 'stopped':
        _notify(LocalNotification(title: l.notifySchedStopped(name), body: ''));
      case 'synced' when e.changed > 0:
        _notify(LocalNotification(title: l.notifySynced(e.changed), body: name));
      case 'finished' when e.afterDone != 'nothing':
        await showWindow();
        final ctx = navigatorKey.currentContext;
        if (ctx == null || !ctx.mounted) return;
        final go = await showWhenDoneDialog(ctx, e.afterDone);
        if (!go) return;
        if (e.afterDone == 'quit') {
          await quit();
        } else {
          try {
            await _adv?.systemAction(e.afterDone);
          } catch (err) {
            _notify(LocalNotification(title: l.whenDoneTitle, body: '$err'));
          }
        }
      default:
    }
  }

  void _onGrabber(GrabberEvent e) {
    if (e.state == 'running') return;
    final l = this.l;
    final body = e.state == 'failed' ? l.grabberFailed(e.message ?? '') : l.grabberDone(e.added, e.pages);
    _notify(LocalNotification(title: l.grabberTitle, body: body));
  }

  DateTime? _lastUpdateCheck;

  Future<void> _autoUpdate() async {
    final adv = _adv;
    if (adv == null || !container.read(settingsProvider).autoUpdate) return;
    if (_lastUpdateCheck != null && DateTime.now().difference(_lastUpdateCheck!) < const Duration(hours: 20)) return;
    _lastUpdateCheck = DateTime.now();
    try {
      final u = await adv.checkUpdate(appVersion);
      if (u == null) return;
      final n = LocalNotification(title: l.updAvailable(u.version), body: l.setUpdatesSub);
      n.onClick = () async {
        await showWindow();
        final ctx = navigatorKey.currentContext;
        if (ctx != null && ctx.mounted) await showSettings(ctx, section: 'updates');
      };
      _notify(n);
    } catch (_) {
      // no token yet, offline, or GitHub busy: try again later
    }
  }

  Future<void> _applySettings(AppSettings? old, AppSettings s) async {
    if (old == null || old.startWithWindows != s.startWithWindows) {
      try {
        if (!s.startWithWindows) {
          await launchAtStartup.disable();
          await engine.setSetting('autostart', '');
        } else if (old != null || await engine.getSetting('autostart') != Platform.resolvedExecutable) {
          // at start only when Falcon moved, so that turning it off in Task Manager stays respected
          await launchAtStartup.enable();
          await engine.setSetting('autostart', Platform.resolvedExecutable);
        }
      } catch (e) {
        if (old != null) _tell('$e');
      }
    }
    if (old == null || old.theme != s.theme) {
      // the tray menu is a Windows menu: tell Windows which theme Falcon uses
      try {
        win.setMenuTheme(mode: switch (s.theme) { 'light' => 2, 'system' => 0, _ => 1 });
      } catch (_) {}
    }
    if (old == null || old.clipboardWatch != s.clipboardWatch) {
      // a Rust stream's cancel can wait for its next event, so don't wait for it
      unawaited(_clipSub?.cancel());
      _clipSub = null;
      if (s.clipboardWatch) {
        _clipSub = engine.clipboardLinks().listen(_onClipboardLink);
      } else {
        await engine.stopClipboard();
      }
    }
    if (old == null || old.locale != s.locale || old.speedLimitOn != s.speedLimitOn || old.theme != s.theme) await _buildTrayMenu();
  }

  // ------------------------------------------------------------------ tray

  Future<void> _buildTrayMenu() async {
    final s = container.read(settingsProvider);
    final l = this.l;
    await trayManager.setContextMenu(
      Menu(
        items: [
          MenuItem(key: 'show', label: l.trayShow),
          MenuItem(key: 'new', label: l.newDownload),
          MenuItem.separator(),
          MenuItem(key: 'pause_all', label: l.trayPauseAll),
          MenuItem(key: 'resume_all', label: l.trayResumeAll),
          MenuItem.checkbox(key: 'limit', label: l.speedLimit, checked: s.speedLimitOn),
          MenuItem.separator(),
          MenuItem(key: 'quit', label: l.trayQuit),
        ],
      ),
    );
  }

  @override
  void onTrayIconMouseDown() => showWindow();

  @override
  void onTrayIconRightMouseDown() => trayManager.popUpContextMenu();

  @override
  void onTrayMenuItemClick(MenuItem menuItem) async {
    switch (menuItem.key) {
      case 'show':
        await showWindow();
      case 'new':
        // one is enough: a second click brings the open one forward
        _popup ? win.bringToFront() : await _openNewDownload(null);
      case 'pause_all':
        await engine.pauseAll();
      case 'resume_all':
        await engine.resumeMany([for (final d in await engine.list()) if (d.canResume && d.state != 'needs_new_address') d.id]);
      case 'limit':
        await container.read(settingsProvider.notifier).update((s) => s.copyWith(speedLimitOn: !s.speedLimitOn));
      case 'quit':
        await quit();
    }
  }

  // ---------------------------------------------------------------- window

  /// Back from the tray: show the window and resume UI updates.
  Future<void> showWindow() async {
    if (_popup) {
      // the window is showing a popup right now: open the main window when it closes
      _showAfterPopup = true;
      return;
    }
    await windowManager.show();
    if (await windowManager.isMinimized()) await windowManager.restore();
    if (_maximizeOnShow) {
      _maximizeOnShow = false;
      await windowManager.maximize();
    }
    await windowManager.focus();
    _leaveTray();
  }

  // ----------------------------------------------------------------- popup

  /// Opens a dialog for something that came from outside (the browser, the tray, a notification, the
  /// command line). With the main window open it opens there; with Falcon in the tray or minimized,
  /// the window turns into a small popup that shows only that dialog, and goes back to the tray after.
  /// One at a time: a second request waits until the first dialog closes.
  Future<void> present(Future<void> Function(BuildContext ctx) open) {
    final run = _popupQueue.then((_) => _present(open));
    _popupQueue = run.catchError((_) {});
    return run;
  }

  Future<void> _present(Future<void> Function(BuildContext ctx) open) async {
    final mainOpen = !_inTray && !_minimized && await windowManager.isVisible();
    if (mainOpen) {
      await showWindow();
      final ctx = navigatorKey.currentContext;
      if (ctx == null || !ctx.mounted) throw StateError('Falcon has no window yet');
      await open(ctx);
      return;
    }
    final ctx = navigatorKey.currentContext;
    if (ctx == null || !ctx.mounted) throw StateError('Falcon has no window yet');
    final wasMinimized = _minimized;
    final wasMaximized = await windowManager.isMaximized();
    final bounds = await windowManager.getBounds();
    _popup = true;
    final area = win.popupWorkArea();
    popupMaxSize = area.length == 2 ? Size(area[0], area[1]) : const Size(1000, 900);
    popupSize.value = null;
    popupMode.value = true; // the main content goes offstage; dialogs fill the window
    var placed = false;
    void follow() {
      final s = popupSize.value;
      if (placed && s != null) win.popupPlace(width: s.width, height: s.height, centerOnCursor: false, offscreen: false);
    }

    popupSize.addListener(follow);
    try {
      await windowManager.setResizable(false);
      await windowManager.setMaximizable(false);
      await windowManager.setMinimizable(false);
      // measure out of sight at full size, then place it where the mouse is
      win.popupPlace(width: popupMaxSize.width, height: popupMaxSize.height, centerOnCursor: false, offscreen: true);
      await windowManager.show(inactive: true);
      final c2 = navigatorKey.currentContext;
      if (c2 == null || !c2.mounted) return;
      final done = open(c2);
      final size = await _firstPopupSize();
      win.popupPlace(width: size.width, height: size.height, centerOnCursor: true, offscreen: false);
      placed = true;
      // in front once, not "always on top": if Falcon ever hangs, its window can't cover the screen
      win.bringToFront();
      await windowManager.focus();
      // moving to a monitor with another scale makes Windows resize the window: size it again
      Timer(const Duration(milliseconds: 200), follow);
      await done;
    } finally {
      popupSize.removeListener(follow);
      await windowManager.hide();
      popupMode.value = false;
      await windowManager.setResizable(true);
      await windowManager.setMaximizable(true);
      await windowManager.setMinimizable(true);
      await windowManager.setBounds(bounds);
      _popup = false;
      if (wasMaximized) _maximizeOnShow = true;
      if (_showAfterPopup) {
        _showAfterPopup = false;
        await showWindow();
      } else if (wasMinimized) {
        await windowManager.minimize();
      }
    }
  }

  Future<Size> _firstPopupSize() async {
    if (popupSize.value != null) return popupSize.value!;
    final c = Completer<Size>();
    void got() {
      final s = popupSize.value;
      if (s != null && !c.isCompleted) c.complete(s);
    }

    popupSize.addListener(got);
    try {
      return await c.future.timeout(const Duration(milliseconds: 1500), onTimeout: () => const Size(600, 640));
    } finally {
      popupSize.removeListener(got);
    }
  }

  void _leaveTray() {
    if (!_inTray) return;
    _inTray = false;
    container.read(downloadsProvider.notifier).resumeUpdates();
    _startTaskbar();
  }

  /// To the tray: the window is hidden and all UI updates stop.
  Future<void> hideToTray() async {
    _inTray = true;
    await windowManager.hide();
    container.read(downloadsProvider.notifier).pauseUpdates();
    await _stopTaskbar();
  }

  /// Quit (tray menu, `--quit`, closing the window with "close to tray" off, or after an update):
  /// running downloads are paused and saved, so they continue where they stopped, then the process ends.
  Future<void> quit() async {
    if (_quitting) return;
    _quitting = true;
    // whatever below gets stuck, Falcon still ends
    Timer(const Duration(seconds: 10), () => exit(0));
    // Rust streams' cancels can wait for their next event (that kept Quit from closing Falcon), so
    // they're not awaited
    unawaited(_clipSub?.cancel());
    unawaited(_eventsSub?.cancel());
    try {
      await _stopTaskbar().timeout(const Duration(seconds: 2));
    } catch (_) {}
    try {
      await engine.shutdown().timeout(const Duration(seconds: 6));
    } catch (_) {}
    try {
      await trayManager.destroy();
    } catch (_) {}
    try {
      await windowManager.setPreventClose(false);
      await windowManager.destroy();
    } catch (_) {}
    exit(0);
  }

  @override
  void onWindowClose() async {
    if (_popup) {
      // the popup's own close button: the same as Cancel
      navigatorKey.currentState?.maybePop();
      return;
    }
    if (container.read(settingsProvider).minimizeToTray) {
      await hideToTray();
    } else {
      await quit();
    }
  }

  // A second Falcon start, or Windows itself, may show the window directly.
  @override
  void onWindowFocus() {
    if (!_popup) _leaveTray();
  }

  @override
  void onWindowMinimize() {
    if (!_popup) _minimized = true;
  }

  @override
  void onWindowRestore() {
    if (_popup) return;
    _minimized = false;
    _leaveTray();
  }

  // --------------------------------------------------------------- taskbar

  /// Taskbar progress has its own light subscription, so it keeps moving while the window
  /// is minimized (the list itself stops updating then). It stops in the tray.
  void _startTaskbar() {
    _taskbarSub ??= engine.progress().listen((batch) {
      for (final d in batch) {
        if (d.isActive && d.total != null) {
          _active[d.id] = d;
        } else {
          _active.remove(d.id);
        }
      }
      _updateTaskbar();
    });
  }

  Future<void> _stopTaskbar() async {
    unawaited(_taskbarSub?.cancel());
    _taskbarSub = null;
    _active.clear();
    _lastPct = -1;
    try {
      await WindowsTaskbar.setProgressMode(TaskbarProgressMode.noProgress);
    } catch (_) {}
  }

  void _updateTaskbar() {
    var done = 0, total = 0;
    for (final d in _active.values) {
      done += d.downloaded;
      total += d.total!;
    }
    final pct = total == 0 ? -1 : (done * 100 ~/ total);
    if (pct == _lastPct) return;
    _lastPct = pct;
    if (pct < 0) {
      WindowsTaskbar.setProgressMode(TaskbarProgressMode.noProgress);
    } else {
      WindowsTaskbar.setProgressMode(TaskbarProgressMode.normal);
      WindowsTaskbar.setProgress(pct, 100);
    }
  }

  // --------------------------------------------------------- notifications

  final _notices = Burst(5, const Duration(seconds: 10));
  final _shown = Queue<LocalNotification>();
  int _more = 0;
  Timer? _moreTimer;

  /// Shows a notification: at most a few in a row, then one that counts the rest.
  void _notify(LocalNotification n) {
    if (!_notices.allow()) {
      _more++;
      _moreTimer ??= Timer(const Duration(seconds: 11), () {
        _moreTimer = null;
        final more = LocalNotification(title: 'Falcon', body: l.notifyMore(_more))..onClick = showWindow;
        _more = 0;
        _notify(more);
      });
      return;
    }
    // the plugin keeps every notification until it's destroyed
    _shown.add(n);
    if (_shown.length > 20) unawaited(localNotifier.destroy(_shown.removeFirst()).catchError((_) {}));
    unawaited(n.show().catchError((_) {}));
  }

  void _tell(String message) => _notify(LocalNotification(title: 'Falcon', body: message)..onClick = showWindow);

  void _onStop(StopInfo e) {
    final s = container.read(settingsProvider);
    final l = this.l;
    if (e.state == 'completed' && s.playSound) SystemSound.play(SystemSoundType.alert);
    if (e.state == 'completed' && s.notifyOnComplete) {
      final n = LocalNotification(
        title: l.notifyDone,
        body: e.fileName,
        actions: [
          LocalNotificationAction(text: l.openFile),
          LocalNotificationAction(text: l.openFolder),
        ],
      );
      void go(Future<void> Function(String path) open) => unawaited(open(e.filePath).catchError((Object err) => _tell('$err')));
      n.onClickAction = (i) => go(i == 0 ? engine.openPath : engine.showInFolder);
      n.onClick = () => go(engine.showInFolder);
      _notify(n);
    } else if (e.state != 'paused' && e.state != 'completed' && e.state != 'queued' && s.notifyOnError) {
      final n = LocalNotification(title: l.notifyFailed(e.fileName), body: e.error ?? '');
      n.onClick = showWindow;
      _notify(n);
    }
  }

  // -------------------------------------------------------------- clipboard

  Future<void> _onClipboardLink(String url) async {
    if (!_offered.add(url)) return;
    if (_offered.length > _maxOffered) _offered.remove(_offered.first);
    if (await engine.hasUrl(url)) return;
    void open() => unawaited(_bridge.offer(PageLink(url: url)));
    if (!_inTray && !_minimized && await windowManager.isFocused()) {
      open();
      return;
    }
    final n = LocalNotification(
      title: l.notifyLinkCopied,
      body: PageLink(url: url).fileName,
      actions: [LocalNotificationAction(text: l.downloadEllipsis)],
    );
    n.onClick = open;
    n.onClickAction = (_) => open();
    _notify(n);
  }

  Future<void> _openNewDownload(String? url) => present((ctx) => showFalconDialog<void>(context: ctx, builder: (_) => NewDownloadDialog(initialUrl: url)));
}
