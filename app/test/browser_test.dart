import 'dart:convert';

import 'package:falcon/main.dart';
import 'package:falcon/src/browser/browser_bridge.dart';
import 'package:falcon/src/desktop/desktop.dart' show navigatorKey;
import 'package:falcon/src/engine/engine_api.dart';
import 'package:falcon/src/settings/app_settings.dart';
import 'package:falcon/src/ui/popup.dart';
import 'package:falcon/src/ui/shell.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import 'fake_engine.dart';
import 'widget_test.dart' show loadFonts, pumpApp;

Future<(FakeEngine, BrowserBridge)> setUp(WidgetTester tester, {AppSettings settings = const AppSettings(downloadDir: '/dl')}) async {
  final fake = await pumpApp(tester, settings: settings);
  final container = ProviderScope.containerOf(tester.element(find.byType(FalconApp)));
  final bridge = BrowserBridge(container, fake, context: () => navigatorKey.currentContext, show: () async {});
  return (fake, bridge);
}

BrowserRequest req(String kind, Map<String, Object?> body) => BrowserRequest(kind, jsonEncode(body));

void main() {
  setUpAll(loadFonts);

  testWidgets('a browser download opens the dialog and keeps its cookies and referrer', (tester) async {
    final (fake, bridge) = await setUp(tester);
    bridge.handle(
      req('download', {
        'type': 'download',
        'item': {'url': 'https://cdn.example.com/dl?id=7', 'final_url': 'https://cdn2.example.com/files/setup.exe', 'filename': 'setup.exe', 'referrer': 'https://example.com/', 'cookies': 'sid=1', 'user_agent': 'UA/1'},
      }),
    );
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('nd-from-browser')), findsOneWidget);
    expect(tester.widget<TextField>(find.byKey(const Key('nd-name'))).controller!.text, 'setup.exe');
    expect(fake.calls, contains('probe https://cdn2.example.com/files/setup.exe'));
    await tester.tap(find.byKey(const Key('nd-start')));
    await tester.pumpAndSettle();
    final a = fake.added.single;
    expect(a.url, 'https://cdn2.example.com/files/setup.exe');
    expect(a.cookie, 'sid=1');
    expect(a.referer, 'https://example.com/');
    expect(a.userAgent, 'UA/1');
    expect(a.fileName, 'setup.exe');
  });

  testWidgets('with "ask for each download" off, files start without a dialog', (tester) async {
    final (fake, bridge) = await setUp(tester, settings: const AppSettings(downloadDir: '/dl', browserAsk: false));
    await bridge.handle(req('download', {'item': {'url': 'https://example.com/a/movie.mkv', 'cookies': 'k=v'}}));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('nd-from-browser')), findsNothing);
    expect(fake.added.single.start, isTrue);
    expect(fake.added.single.cookie, 'k=v');
    expect(fake.added.single.dir, contains('Video'));
  });

  testWidgets('a page video: choose a quality, download as HLS', (tester) async {
    final (fake, bridge) = await setUp(tester);
    bridge.handle(
      req('media', {
        'page': 'https://example.com/watch',
        'items': [
          {'url': 'https://v.test/master.m3u8', 'kind': 'hls', 'title': 'My: talk / part 1', 'cookies': 'c=1'},
        ],
      }),
    );
    await tester.pumpAndSettle();
    expect(find.text('720p · 2.5 Mbit/s'), findsOneWidget);
    expect(tester.widget<TextField>(find.byKey(const Key('vd-name'))).controller!.text, 'My talk part 1.mp4');
    await tester.tap(find.byKey(const Key('vd-q-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('vd-start')));
    await tester.pumpAndSettle();
    final a = fake.added.single;
    expect(a.mediaKind, 'hls');
    expect(a.mediaVideo, 'https://v.test/360p.m3u8');
    expect(a.url, 'https://v.test/master.m3u8');
    expect(a.referer, 'https://example.com/watch');
    expect(a.category, 'video');
  });

  testWidgets('a protected video says so and offers no download', (tester) async {
    final (fake, bridge) = await setUp(tester);
    bridge.handle(req('media', {'items': [{'url': 'https://v.test/drm.mpd', 'kind': 'dash'}]}));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('vd-error')), findsOneWidget);
    expect(find.textContaining('DRM'), findsWidgets);
    await tester.tap(find.byKey(const Key('vd-start')));
    await tester.pumpAndSettle();
    expect(fake.added, isEmpty);
  });

  testWidgets('separate picture and sound without FFmpeg shows the note', (tester) async {
    final fake = FakeEngine()
      ..media = const MediaInfo(
        kind: 'dash',
        variants: [MediaQuality(id: 'v1080', label: '1080p · 5.0 Mbit/s', height: 1080, bandwidth: 5000000)],
        audio: [MediaQuality(id: 'a128', label: 'en · 128 kbit/s', bandwidth: 128000)],
      );
    await pumpApp(tester, engine: fake);
    final container = ProviderScope.containerOf(tester.element(find.byType(FalconApp)));
    BrowserBridge(container, fake, context: () => navigatorKey.currentContext, show: () async {}).handle(req('media', {'items': [{'url': 'https://v.test/m.mpd', 'kind': 'dash'}]}));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('vd-ffmpeg')), findsOneWidget);
    await tester.tap(find.byKey(const Key('vd-start')));
    await tester.pumpAndSettle();
    expect(fake.added.single.mediaAudio, 'a128');
  });

  testWidgets('download all links: files are picked, pages are not; filter by type', (tester) async {
    final (fake, bridge) = await setUp(tester);
    bridge.handle(
      req('links', {
        'page': 'https://example.com/files',
        'items': [
          {'url': 'https://example.com/a.zip'},
          {'url': 'https://example.com/b.pdf'},
          {'url': 'https://example.com/about'},
          {'url': 'https://example.com/a.zip'},
          {'url': 'javascript:void(0)'},
        ],
      }),
    );
    await tester.pumpAndSettle();
    expect(find.text('3 links on the page'), findsOneWidget);
    expect(find.text('2 of 3 chosen'), findsOneWidget);
    await tester.tap(find.byKey(const Key('ld-cat-documents')));
    await tester.pumpAndSettle();
    expect(find.text('1 of 1 chosen'), findsOneWidget);
    await tester.tap(find.byKey(const Key('ld-start')));
    await tester.pumpAndSettle();
    expect(fake.added.map((a) => a.url), ['https://example.com/b.pdf']);
    expect(fake.added.single.referer, 'https://example.com/files');
  });

  testWidgets('Browser settings send the rules to the extension', (tester) async {
    final fake = await pumpApp(tester);
    await tester.tap(find.byKey(const Key('tb-settings')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Browser'));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('set-browser-seen')), findsOneWidget);
    await tester.enterText(find.byKey(const Key('set-skip')), 'https://Intranet.local/x, bank.example');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.byKey(const Key('set-video-button')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('set-video-button')));
    await tester.pumpAndSettle();
    final cfg = jsonDecode(fake.browserConfig!) as Map<String, dynamic>;
    expect(cfg['skipSites'], ['intranet.local', 'bank.example']);
    expect(cfg['videoButton'], isFalse);
    expect((cfg['types'] as List).contains('zip'), isTrue);
  });

  testWidgets('popup mode: the browser dialog fills a small window on its own and reports its size', (tester) async {
    // what Falcon does when it's in the tray: the window shows only the dialog, not the main window
    final fake = await pumpApp(tester);
    final container = ProviderScope.containerOf(tester.element(find.byType(FalconApp)));
    popupMaxSize = const Size(1200, 900);
    popupSize.value = null;
    popupMode.value = true;
    addTearDown(() => popupMode.value = false);
    await tester.pump();
    final opened = <Future<void>>[];
    final bridge = BrowserBridge(
      container,
      fake,
      context: () => navigatorKey.currentContext,
      show: () async => fail('the main window must not be shown'),
      present: (open) async {
        final f = open(navigatorKey.currentContext!);
        opened.add(f);
        await f;
      },
    );
    bridge.handle(req('download', {'item': {'url': 'https://example.com/files/setup.exe', 'filename': 'setup.exe', 'cookies': 'sid=1', 'referrer': 'https://example.com/'}}));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('nd-from-browser')), findsOneWidget);
    // the main window is offstage behind it
    expect(find.byType(MainWindow), findsNothing);
    expect(find.byType(MainWindow, skipOffstage: false), findsOneWidget);
    final size = popupSize.value!;
    expect(size.width, closeTo(580, 1));
    expect(size.height, inInclusiveRange(300, 900));
    // the dialog sits at the window's top-left corner, so the window can be exactly its size
    final box = tester.getRect(find.byType(PopupFrame));
    expect(box.topLeft, Offset.zero);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(opened, hasLength(1));
    await opened.single;
    expect(find.byKey(const Key('nd-from-browser')), findsNothing);
  });

  testWidgets('a flood of 3,000 browser downloads: one window at a time, the rest in one capped list', (tester) async {
    final (fake, bridge) = await setUp(tester);
    final sw = Stopwatch()..start();
    for (var i = 0; i < 3000; i++) {
      bridge.handle(req('download', {'item': {'url': 'https://example.com/files/f$i.zip', 'filename': 'f$i.zip'}}));
    }
    // the same address again and again is one download
    for (var i = 0; i < 200; i++) {
      bridge.handle(req('download', {'item': {'url': 'https://example.com/files/f0.zip'}}));
    }
    await tester.pumpAndSettle();
    sw.stop();
    expect(sw.elapsed, lessThan(const Duration(seconds: 10)));
    expect(find.byKey(const Key('nd-name')), findsOneWidget);
    expect(bridge.waiting, hasLength(BrowserBridge.maxWaiting));
    expect(bridge.dropped, 3000 - 1 - BrowserBridge.maxWaiting);
    // closing it shows the waiting downloads together in one list, nothing started by itself
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(find.text('500 more downloads from your browser'), findsOneWidget);
    expect(find.byKey(const Key('nd-name')), findsNothing);
    expect(fake.added, isEmpty);
  });
}
