// Runs on the Windows CI runner against the real Rust engine and the local test server.
// flutter test integration_test/app_test.dart -d windows --dart-define=FALCON_TEST_URL=http://127.0.0.1:8099 --dart-define=FALCON_SHOT_DIR=...
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:falcon/main.dart';
import 'package:falcon/src/browser/browser_bridge.dart';
import 'package:falcon/src/desktop/desktop.dart' show navigatorKey;
import 'package:falcon/src/engine/advanced_api.dart';
import 'package:falcon/src/engine/engine_api.dart';
import 'package:falcon/src/engine/providers.dart';
import 'package:falcon/src/engine/rust_advanced.dart';
import 'package:falcon/src/engine/rust_engine.dart';
import 'package:falcon/src/rust/api/window.dart' as win;
import 'package:falcon/src/settings/app_settings.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:tray_manager/tray_manager.dart';

const testUrl = String.fromEnvironment('FALCON_TEST_URL', defaultValue: 'http://127.0.0.1:8099');
const shotDir = String.fromEnvironment('FALCON_SHOT_DIR');
const hostExe = String.fromEnvironment('FALCON_HOST_EXE');

final _shotKey = GlobalKey();

Future<void> shot(WidgetTester tester, String name) async {
  if (shotDir.isEmpty) return;
  await tester.pump(const Duration(milliseconds: 300));
  await tester.runAsync(() async {
    final boundary = _shotKey.currentContext!.findRenderObject()! as RenderRepaintBoundary;
    final image = await boundary.toImage(pixelRatio: 1.25);
    final png = await image.toByteData(format: ui.ImageByteFormat.png);
    await Directory(shotDir).create(recursive: true);
    await File('$shotDir${Platform.pathSeparator}$name.png').writeAsBytes(png!.buffer.asUint8List());
  });
}

Future<void> waitFor(WidgetTester tester, Finder f, {Duration timeout = const Duration(seconds: 120)}) async {
  final end = DateTime.now().add(timeout);
  while (DateTime.now().isBefore(end)) {
    await tester.pump(const Duration(milliseconds: 200));
    if (f.evaluate().isNotEmpty) return;
  }
  throw TestFailure('timed out waiting for $f');
}

/// pumpAndSettle with a short limit: a dialog with a spinner or a busy list fails the test in
/// 30 seconds with a clear line instead of hanging the CI job for ten minutes.
Future<void> settle(WidgetTester tester) => tester.pumpAndSettle(const Duration(milliseconds: 100), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 30));

/// Status text inside the list (the sidebar also says "Downloading" and "Completed").
Finder inList(String text) => find.descendant(of: find.byKey(const Key('download-list')), matching: find.text(text));

/// The real engine, with a browser that still waits for each answer. (Requests made up here have no helper
/// behind them; `falcon-stress` sends 3,000 real ones.)
class _BrowserWaits extends RustEngine {
  @override
  Future<bool> answerBrowser(int token, {required bool accepted, bool stored = false, String? message}) async => true;
}

late EngineApi engine;
late Directory tmp;
late Directory downloads;

Future<void> pumpFalcon(WidgetTester tester, AppSettings settings, {AdvancedApi? advanced}) async {
  tester.view.physicalSize = const Size(1360, 860);
  tester.view.devicePixelRatio = 1;
  await tester.pumpWidget(
    RepaintBoundary(
      key: _shotKey,
      child: ProviderScope(
        overrides: [engineProvider.overrideWithValue(engine), initialSettingsProvider.overrideWithValue(settings), if (advanced != null) advancedProvider.overrideWithValue(advanced)],
        child: const FalconApp(),
      ),
    ),
  );
  await settle(tester);
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    tmp = await Directory.systemTemp.createTemp('falcon-it');
    downloads = Directory('${tmp.path}${Platform.pathSeparator}دانلود تجربة'); // Arabic folder name
    engine = await startEngine(dataDir: '${tmp.path}${Platform.pathSeparator}data');
    await engine.settingsApplied(); // (main does this once the limits and the proxy are set)
  });

  tearDownAll(() async => engine.shutdown());

  testWidgets('new download, live segments, pause, resume, finish (real engine)', (tester) async {
    final settings = AppSettings(downloadDir: downloads.path);
    await applyToEngine(engine, settings);
    await pumpFalcon(tester, settings);
    await shot(tester, '01-empty');

    // 96 MB, each connection capped at 1.5 MB/s so the progress is visible
    const size = 96 * 1024 * 1024;
    final name = Uri.encodeQueryComponent('محاضرة الخوارزميات ٣.zip');
    await tester.tap(find.byKey(const Key('new-download')));
    await settle(tester);
    await tester.enterText(find.byKey(const Key('nd-url')), '$testUrl/file?size=$size&seed=5&rate=1500000&name=$name');
    await waitFor(tester, find.byKey(const Key('nd-size')));
    await settle(tester);
    await shot(tester, '02-new-download');
    await tester.tap(find.byKey(const Key('nd-start')));
    await waitFor(tester, inList('Downloading'));
    await tester.tap(find.textContaining('محاضرة').first);
    await tester.pump(const Duration(seconds: 3));
    await shot(tester, '03-downloading-details');

    await tester.tap(find.byKey(const Key('tb-pause')));
    await waitFor(tester, inList('Paused'));
    await tester.tap(find.byKey(const Key('tb-resume')));
    await waitFor(tester, inList('Completed'), timeout: const Duration(seconds: 180));
    await shot(tester, '04-completed');

    final f = File('${downloads.path}${Platform.pathSeparator}Compressed${Platform.pathSeparator}محاضرة الخوارزميات ٣.zip');
    expect(f.existsSync(), isTrue, reason: 'file goes to the Compressed category folder');
    expect(f.lengthSync(), size);
  });

  testWidgets('batch into a queue that runs two at a time; reorder; light theme', (tester) async {
    final settings = AppSettings(downloadDir: downloads.path);
    final q = await engine.addQueue('Night queue', 2); // created stopped
    await pumpFalcon(tester, settings);
    await tester.tap(find.byKey(const Key('tb-batch')));
    await settle(tester);
    await tester.enterText(find.byKey(const Key('batch-pattern')), '$testUrl/file?size=6000000&seed=[1-6]&rate=800000');
    await tester.pump(const Duration(milliseconds: 500));
    await settle(tester);
    expect(find.text('6 addresses'), findsOneWidget);
    // choose the night queue
    await tester.tap(find.text('Main queue').last);
    await settle(tester);
    await tester.tap(find.text('Night queue').last);
    await settle(tester);
    await shot(tester, '05-batch');
    await tester.tap(find.byKey(const Key('batch-add')));
    await settle(tester);

    await tester.tap(find.byKey(Key('side-queue-$q')));
    await settle(tester);
    expect(inList('Queued'), findsNWidgets(6));
    await tester.tap(find.byKey(const Key('tb-start-queue')));
    await waitFor(tester, inList('Downloading'));
    await tester.pump(const Duration(seconds: 2));
    expect(inList('Downloading').evaluate().length, lessThanOrEqualTo(2));
    await shot(tester, '06-queue-running');
    // finished downloads leave the queue view; wait for all
    await waitFor(tester, find.text('Nothing here yet'), timeout: const Duration(seconds: 180));

    await tester.tap(find.byKey(const Key('side-all')));
    await tester.tap(find.byKey(const Key('tb-settings')));
    await settle(tester);
    await tester.tap(find.text('Light'));
    await settle(tester);
    await shot(tester, '07-settings-light');
    await tester.tap(find.byIcon(Icons.close_rounded).last);
    await settle(tester);
    await shot(tester, '08-main-light');

    // Arabic, right to left
    await tester.tap(find.byKey(const Key('tb-settings')));
    await settle(tester);
    await tester.tap(find.text('العربية'));
    await settle(tester);
    await tester.tap(find.text('Dark').evaluate().isEmpty ? find.text('داكن') : find.text('Dark'));
    await settle(tester);
    await tester.tap(find.byIcon(Icons.close_rounded).last);
    await settle(tester);
    await tester.tap(find.byKey(const Key('side-all')));
    await settle(tester);
    await shot(tester, '09-main-arabic-rtl');
    expect(find.text('كل التنزيلات'), findsOneWidget);
  });

  testWidgets('browser hand-off through the real native host: a file with cookies, then an HLS video', (tester) async {
    if (hostExe.isEmpty) return;
    final settings = AppSettings(downloadDir: downloads.path, ffmpegPath: '-'); // '-': no FFmpeg (the test video is not real video)
    await applyToEngine(engine, settings);
    await pumpFalcon(tester, settings);
    final container = ProviderScope.containerOf(tester.element(find.byType(FalconApp)));
    final bridge = BrowserBridge(container, engine, context: () => navigatorKey.currentContext, show: () async {});
    bridge.start();
    await tester.pump(const Duration(milliseconds: 500));

    // what Chrome does: start falcon-host.exe and write length-prefixed JSON on its stdin
    Future<String> viaHost(Map<String, Object?> msg) async {
      final out = await tester.runAsync(() async {
        final p = await Process.start(hostExe, ['chrome-extension://leejehnkfakjpcfhdhlapdooegecfcaf/']);
        final body = utf8.encode(jsonEncode(msg));
        final len = ByteData(4)..setUint32(0, body.length, Endian.little);
        p.stdin.add(len.buffer.asUint8List());
        p.stdin.add(body);
        await p.stdin.close();
        final bytes = await p.stdout.fold<List<int>>([], (a, b) => a..addAll(b));
        await p.exitCode;
        return bytes.length > 4 ? utf8.decode(bytes.sublist(4)) : '';
      });
      return out ?? '';
    }

    final ping = await viaHost({'type': 'ping'});
    expect(ping, contains('"running":true'));

    final reply = await viaHost({
      'type': 'download',
      'item': {
        'url': '$testUrl/file/report.zip?size=3000000&seed=8&need_cookie=sid%3D42&need_referer=http%3A%2F%2Fexample.test%2F&name=report.zip',
        'filename': 'report.zip',
        'referrer': 'http://example.test/files', // (an https page's address isn't sent to an http server)
        'cookies': 'theme=dark; sid=42',
        'user_agent': 'Mozilla/5.0 (Windows NT 10.0) Chrome/131',
      },
    });
    expect(reply, contains('"ok":true'));
    await waitFor(tester, find.byKey(const Key('nd-from-browser')));
    await waitFor(tester, find.byKey(const Key('nd-size')));
    await settle(tester);
    await shot(tester, '10-from-browser');
    await tester.tap(find.byKey(const Key('nd-start')));
    await waitFor(tester, inList('Completed'));
    final zip = File('${downloads.path}${Platform.pathSeparator}Compressed${Platform.pathSeparator}report.zip');
    expect(zip.lengthSync(), 3000000, reason: 'the server only sends it with the browser cookie and referrer');

    await viaHost({
      'type': 'media',
      'page': 'https://example.test/watch',
      'items': [
        {'url': '$testUrl/hls/master.m3u8?segs=6&seg_size=250000', 'kind': 'hls', 'title': 'Falcon test video'},
      ],
    });
    await waitFor(tester, find.byKey(const Key('vd-q-0')));
    await settle(tester);
    expect(find.text('720p · 2.5 Mbit/s'), findsOneWidget);
    await shot(tester, '11-video-quality');
    await tester.tap(find.byKey(const Key('vd-start')));
    await settle(tester);
    final ts = File('${downloads.path}${Platform.pathSeparator}Video${Platform.pathSeparator}Falcon test video.ts');
    final end = DateTime.now().add(const Duration(seconds: 120));
    while (!ts.existsSync() && DateTime.now().isBefore(end)) {
      await tester.pump(const Duration(milliseconds: 300));
    }
    expect(ts.existsSync(), isTrue, reason: 'HLS video saved (MPEG-TS, no FFmpeg)');
    expect(ts.lengthSync(), 6 * 250000);
    await shot(tester, '12-video-done');
    await bridge.stop();
  });

  testWidgets('M4: scheduler, saved logins, power action, site grabber, ZIP preview and updates (real engine)', (tester) async {
    final adv = RustAdvanced();
    await pumpFalcon(tester, AppSettings(downloadDir: downloads.path), advanced: adv);

    // scheduler: a weekday night schedule for the main queue
    await tester.tap(find.byKey(const Key('tb-scheduler')));
    await settle(tester);
    await tester.ensureVisible(find.byKey(const Key('sched-after')));
    await tester.tap(find.byKey(const Key('sched-after')));
    await settle(tester);
    await tester.tap(find.text('Shut down').last);
    await settle(tester);
    await shot(tester, '13-scheduler');
    await tester.tap(find.byKey(const Key('sched-save')));
    await settle(tester);
    final saved = await adv.schedules();
    expect(saved.single.queueId, 1);
    expect(saved.single.afterDone, 'shutdown');
    expect(saved.single.startMin, 120);

    // the "when done" action, written to a file in CI instead of shutting the runner down
    final dry = Platform.environment['FALCON_POWER_DRY_RUN'];
    if (dry != null) {
      await adv.systemAction('shutdown');
      expect(File(dry).readAsStringSync().trim().split('\n').last, 'shutdown');
    }

    // saved logins live in Windows Credential Manager
    await adv.saveLogin('ci-login.falcon.test', 'ci-user', 'not-a-real-password');
    expect((await adv.logins()).any((l) => l.host == 'ci-login.falcon.test' && l.user == 'ci-user'), isTrue);
    await tester.tap(find.byKey(const Key('tb-settings')));
    await settle(tester);
    await tester.tap(find.text('Network'));
    await settle(tester);
    expect(find.text('ci-login.falcon.test'), findsOneWidget);
    await shot(tester, '14-network-logins');
    await adv.removeLogin('ci-login.falcon.test');
    expect((await adv.logins()).any((l) => l.host == 'ci-login.falcon.test'), isFalse);

    // updates from the test server's stand-in for GitHub's API
    await tester.tap(find.text('Updates'));
    await settle(tester);
    await tester.tap(find.byKey(const Key('upd-check')));
    await waitFor(tester, find.text('Falcon 9.9.0 is available'), timeout: const Duration(seconds: 30));
    await shot(tester, '15-updates');
    await tester.tap(find.text('Safety'));
    await settle(tester);
    await shot(tester, '16-safety');
    await tester.tapAt(const Offset(5, 5)); // close settings
    await settle(tester);

    // site grabber: PDFs two links deep, laid out like the site
    final grabDir = '${downloads.path}${Platform.pathSeparator}grab';
    await tester.tap(find.byKey(const Key('tb-grabber')));
    await settle(tester);
    await tester.tap(find.byKey(const Key('grabber-new')));
    await settle(tester);
    await tester.enterText(find.byKey(const Key('g-start')), '$testUrl/static/site/index.html');
    await tester.enterText(find.byKey(const Key('g-types')), 'pdf');
    await settle(tester);
    await tester.tap(find.byKey(const Key('g-save')));
    await settle(tester);
    final projects = await adv.grabberProjects();
    await adv.saveGrabberProject(GrabberProject.fromJson({...projects.single.toJson(), 'dest_dir': grabDir, 'max_depth': 1, 'delay_ms': 0}));
    await tester.tap(find.byKey(Key('grabber-run-${projects.single.id}')));
    await waitFor(tester, find.textContaining('new files added'), timeout: const Duration(seconds: 60));
    // depth 1: one.pdf (start page) and two.pdf (page 2); three.pdf is a link further
    expect(find.text('Last run: 2 new files added (2 pages read)'), findsOneWidget);
    await shot(tester, '17-grabber');
    await tester.tap(find.byIcon(Icons.close_rounded).last);
    await settle(tester);
    await waitFor(tester, inList('Completed'), timeout: const Duration(seconds: 60));

    // ZIP preview: list a remote ZIP from its directory and download one file out of it
    await tester.tap(find.byKey(const Key('new-download')));
    await settle(tester);
    await tester.enterText(find.byKey(const Key('nd-url')), '$testUrl/static/sample.zip');
    await waitFor(tester, find.byKey(const Key('nd-zip-preview')), timeout: const Duration(seconds: 30));
    await tester.tap(find.byKey(const Key('nd-zip-preview')));
    await waitFor(tester, find.byKey(const Key('zip-all')), timeout: const Duration(seconds: 30));
    await settle(tester);
    final big = find.textContaining('big.bin');
    expect(big, findsOneWidget);
    await tester.tap(big);
    await settle(tester);
    await shot(tester, '18-zip-preview');
    await tester.tap(find.byKey(const Key('zip-download')));
    await waitFor(tester, find.byKey(const Key('zip-done')), timeout: const Duration(seconds: 60));
    final out = Directory(downloads.path).listSync(recursive: true).whereType<File>().where((f) => f.path.endsWith('big.bin')).toList();
    expect(out.single.lengthSync(), 3000000);
  });

  testWidgets('the tray menu follows Falcon\'s theme (real Windows menu, screen capture)', (tester) async {
    if (!Platform.isWindows) return;
    await pumpFalcon(tester, AppSettings(downloadDir: downloads.path));
    await tester.runAsync(() async {
      await trayManager.setIcon('assets/tray.ico');
      await trayManager.setContextMenu(
        Menu(items: [MenuItem(key: 'show', label: 'Show Falcon'), MenuItem(key: 'new', label: 'New download'), MenuItem.separator(), MenuItem(key: 'pause', label: 'Pause all'), MenuItem(key: 'resume', label: 'Resume all'), MenuItem.separator(), MenuItem(key: 'quit', label: 'Quit Falcon')]),
      );
    });
    // Opens the menu at the middle of the screen, captures the area under it from another process,
    // counts near-white pixels, then closes the menu with Escape.
    Future<int> capture(String name) async {
      final out = shotDir.isEmpty ? Directory.systemTemp.path : shotDir;
      final script = '''
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
\$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Start-Sleep -Milliseconds 1500
\$x = [int](\$b.Width / 2); \$y = [int](\$b.Height / 2)
\$bmp = New-Object System.Drawing.Bitmap 520, 360
\$g = [System.Drawing.Graphics]::FromImage(\$bmp)
\$g.CopyFromScreen((\$x - 260), (\$y - 180), 0, 0, \$bmp.Size)
\$bmp.Save("$out\\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
\$white = 0
for (\$i = 0; \$i -lt 520; \$i += 4) { for (\$j = 0; \$j -lt 360; \$j += 4) { \$c = \$bmp.GetPixel(\$i, \$j); if ((\$c.R + \$c.G + \$c.B) -gt 690) { \$white++ } } }
"white=\$white"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}")
''';
      final r = await tester.runAsync(() async {
        await Process.run('powershell', ['-NoProfile', '-Command', 'Add-Type -AssemblyName System.Windows.Forms; \$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int](\$b.Width/2)), ([int](\$b.Height/2))']);
        final shooter = Process.run('powershell', ['-NoProfile', '-Command', script]);
        await Future<void>.delayed(const Duration(milliseconds: 300));
        await trayManager.popUpContextMenu();
        return shooter;
      });
      final res = r!;
      final m = RegExp(r'white=(\d+)').firstMatch('${res.stdout}');
      expect(m, isNotNull, reason: 'capture script: ${res.stdout} ${res.stderr}');
      return int.parse(m!.group(1)!);
    }

    win.setMenuTheme(mode: 2);
    final light = await capture('19-tray-menu-light');
    win.setMenuTheme(mode: 1);
    final dark = await capture('20-tray-menu-dark');
    debugPrint('tray menu near-white pixels: light theme $light, dark theme $dark');
    // the area around the menu is the same in both captures; only the menu itself changes, by about
    // its own size in sampled pixels (a 180 x 140 menu is about 1,500 samples)
    expect(light - dark, greaterThan(600), reason: 'the menu should turn from white to dark');
    await tester.runAsync(() => trayManager.destroy());
  });

  testWidgets('a flood of 3,000 browser requests: Falcon stays responsive (real engine, memory measured)', (tester) async {
    await pumpFalcon(tester, AppSettings(downloadDir: downloads.path));
    final container = ProviderScope.containerOf(tester.element(find.byType(FalconApp)));
    final bridge = BrowserBridge(container, _BrowserWaits(), context: () => navigatorKey.currentContext, show: () async {});
    final rssBefore = ProcessInfo.currentRss;
    final sw = Stopwatch()..start();
    for (var i = 0; i < 3000; i++) {
      bridge.handle(BrowserRequest('download', jsonEncode({'item': {'url': '$testUrl/file/flood$i.zip?size=1000', 'filename': 'flood$i.zip'}})));
    }
    await settle(tester);
    final handled = sw.elapsed;
    // the window still answers: a frame takes well under a second
    final f = Stopwatch()..start();
    await tester.pump(const Duration(milliseconds: 16));
    final frame = f.elapsed;
    final rssAfter = ProcessInfo.currentRss;
    debugPrint('flood: 3000 requests handled in ${handled.inMilliseconds} ms, next frame ${frame.inMilliseconds} ms, memory ${rssBefore ~/ 1048576} MB -> ${rssAfter ~/ 1048576} MB, waiting ${bridge.waiting.length}, dropped ${bridge.dropped}');
    expect(find.byKey(const Key('nd-name')), findsOneWidget);
    expect(bridge.waiting.length, BrowserBridge.maxWaiting);
    expect(handled, lessThan(const Duration(seconds: 20)));
    expect(rssAfter - rssBefore, lessThan(150 * 1048576));
    await tester.tap(find.text('Cancel'));
    await settle(tester);
    expect(find.text('500 more downloads from your browser'), findsOneWidget);
    await tester.tap(find.byIcon(Icons.close_rounded).last);
    await settle(tester);
  });
}
