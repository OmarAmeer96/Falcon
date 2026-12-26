// Runs on the Windows CI runner against the real Rust engine and the local test server.
// flutter test integration_test/app_test.dart -d windows --dart-define=FALCON_TEST_URL=http://127.0.0.1:8099 --dart-define=FALCON_SHOT_DIR=...
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:falcon/main.dart';
import 'package:falcon/src/browser/browser_bridge.dart';
import 'package:falcon/src/desktop/desktop.dart' show navigatorKey;
import 'package:falcon/src/engine/engine_api.dart';
import 'package:falcon/src/engine/providers.dart';
import 'package:falcon/src/settings/app_settings.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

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

late EngineApi engine;
late Directory tmp;
late Directory downloads;

Future<void> pumpFalcon(WidgetTester tester, AppSettings settings) async {
  tester.view.physicalSize = const Size(1360, 860);
  tester.view.devicePixelRatio = 1;
  await tester.pumpWidget(
    RepaintBoundary(
      key: _shotKey,
      child: ProviderScope(
        overrides: [engineProvider.overrideWithValue(engine), initialSettingsProvider.overrideWithValue(settings)],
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
        'url': '$testUrl/file/report.zip?size=3000000&seed=8&need_cookie=sid%3D42&need_referer=https%3A%2F%2Fexample.test%2F&name=report.zip',
        'filename': 'report.zip',
        'referrer': 'https://example.test/files',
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
}
