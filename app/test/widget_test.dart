import 'package:falcon/main.dart';
import 'package:falcon/src/engine/advanced_api.dart';
import 'package:falcon/src/engine/engine_api.dart';
import 'package:falcon/src/engine/providers.dart';
import 'package:falcon/src/settings/app_settings.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import 'fake_engine.dart';

Future<FakeEngine> pumpApp(WidgetTester tester, {FakeEngine? engine, AppSettings settings = const AppSettings(downloadDir: '/dl'), AdvancedApi? advanced}) async {
  tester.view.physicalSize = const Size(1400, 900);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final fake = engine ?? FakeEngine();
  await tester.pumpWidget(
    ProviderScope(
      overrides: [engineProvider.overrideWithValue(fake), initialSettingsProvider.overrideWithValue(settings), if (advanced != null) advancedProvider.overrideWithValue(advanced)],
      child: const FalconApp(),
    ),
  );
  await tester.pumpAndSettle();
  return fake;
}

Future<void> loadFonts() async {
  for (final (family, file) in [('Readex Pro', 'assets/fonts/ReadexPro.ttf'), ('Geist Mono', 'assets/fonts/GeistMono.ttf')]) {
    final loader = FontLoader(family)..addFont(rootBundle.load(file));
    await loader.load();
  }
}

void main() {
  setUpAll(loadFonts);
  testWidgets('dark mode is the default', (tester) async {
    await pumpApp(tester);
    final app = tester.widget<MaterialApp>(find.byType(MaterialApp));
    expect(app.themeMode, ThemeMode.dark);
    expect(find.text('Nothing here yet'), findsOneWidget);
  });

  testWidgets('new download: probe, category folder, download now', (tester) async {
    final fake = await pumpApp(tester);
    await tester.tap(find.byKey(const Key('new-download')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('nd-url')), 'https://releases.example.com/ubuntu.iso');
    await tester.pump(const Duration(milliseconds: 600));
    await tester.pumpAndSettle();
    expect(fake.calls, contains('probe https://releases.example.com/ubuntu.iso'));
    expect(find.text('6.0 GB'), findsOneWidget);
    expect(find.text('Resumable'), findsOneWidget);
    // compressed → Compressed subfolder
    final folder = tester.widget<TextField>(find.byKey(const Key('nd-folder'))).controller!.text;
    expect(folder, endsWith('Compressed'));
    await tester.tap(find.byKey(const Key('nd-start')));
    await tester.pumpAndSettle();
    expect(fake.added.single.category, 'compressed');
    expect(fake.added.single.start, isTrue);
    expect(fake.added.single.connections, 16);
    expect(find.text('ubuntu.iso'), findsWidgets);
  });

  testWidgets('a bad link shows the error', (tester) async {
    await pumpApp(tester);
    await tester.tap(find.byKey(const Key('new-download')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('nd-url')), 'https://x.example/bad.zip');
    await tester.pump(const Duration(milliseconds: 600));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('nd-error')), findsOneWidget);
  });

  testWidgets('sort, search, sidebar filters and counts', (tester) async {
    final fake = FakeEngine();
    fake.items[1] = fake.make(1, name: 'beta.zip', total: 300, state: 'completed', done: 300, category: 'compressed');
    fake.items[2] = fake.make(2, name: 'alpha.mp4', total: 900, category: 'video');
    fake.items[3] = fake.make(3, name: 'gamma.pdf', total: 100, state: 'paused', done: 20, category: 'documents');
    await pumpApp(tester, engine: fake);
    List<String> names() => tester
        .widgetList<Text>(find.descendant(of: find.byKey(const Key('download-list')), matching: find.byType(Text)))
        .map((t) => t.data ?? '')
        .where((s) => s.contains('.'))
        .where((s) => !s.contains('example'))
        .toList();
    // newest first by default
    expect(names().first, 'gamma.pdf');
    await tester.tap(find.byKey(const Key('col-name')));
    await tester.pumpAndSettle();
    expect(names().take(3).toList(), ['alpha.mp4', 'beta.zip', 'gamma.pdf']);
    await tester.tap(find.byKey(const Key('col-size')));
    await tester.pumpAndSettle();
    expect(names().first, 'alpha.mp4'); // biggest first
    await tester.tap(find.byKey(const Key('col-size')));
    await tester.pumpAndSettle();
    expect(names().first, 'gamma.pdf');

    await tester.enterText(find.byKey(const Key('search')), 'bet');
    await tester.pumpAndSettle();
    expect(names(), ['beta.zip']);
    await tester.enterText(find.byKey(const Key('search')), '');
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('side-cat-video')));
    await tester.pumpAndSettle();
    expect(names(), ['alpha.mp4']);
    await tester.tap(find.byKey(const Key('side-completed')));
    await tester.pumpAndSettle();
    expect(names(), ['beta.zip']);
    await tester.tap(find.byKey(const Key('side-unfinished')));
    await tester.pumpAndSettle();
    expect(names().length, 2);
  });

  testWidgets('select, pause, resume, details panel, delete with files', (tester) async {
    final fake = FakeEngine();
    fake.items[1] = fake.make(1, done: 600);
    fake.items[2] = fake.make(2, done: 100);
    await pumpApp(tester, engine: fake);
    await tester.tap(find.byKey(const Key('row-1')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('details')), findsOneWidget);
    expect(find.textContaining('4 connections'), findsOneWidget);
    await tester.tap(find.byKey(const Key('tb-pause')));
    await tester.pumpAndSettle();
    expect(fake.calls, contains('pause 1'));
    expect(find.text('Paused'), findsWidgets);
    await tester.tap(find.byKey(const Key('tb-resume')));
    await tester.pumpAndSettle();
    expect(fake.calls, contains('resume 1'));

    // ctrl-click adds the second row
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.tap(find.byKey(const Key('row-2')));
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('tb-delete')));
    await tester.pumpAndSettle();
    expect(find.text('Delete 2 downloads?'), findsOneWidget);
    await tester.tap(find.byKey(const Key('delete-files')));
    await tester.tap(find.byKey(const Key('delete-confirm')));
    await tester.pumpAndSettle();
    expect(fake.calls, containsAll(['remove 1 true', 'remove 2 true']));
    expect(find.byKey(const Key('row-1')), findsNothing);
  });

  testWidgets('batch pattern adds every address to the queue without waiting', (tester) async {
    final fake = await pumpApp(tester);
    await tester.tap(find.byKey(const Key('tb-batch')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('batch-pattern')), 'https://example.com/pic[1-12].jpg');
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pumpAndSettle();
    expect(find.text('12 addresses'), findsOneWidget);
    await tester.tap(find.byKey(const Key('batch-add')));
    await tester.pumpAndSettle();
    expect(fake.added.length, 12);
    expect(fake.added.every((a) => a.deferProbe && !a.start && a.queueId == 1), isTrue);
  });

  testWidgets('queue view: start queue and drag to reorder', (tester) async {
    final fake = FakeEngine();
    fake.queuesList = [const QueueInfo(id: 1, name: 'Main queue', maxActive: 2, running: false)];
    for (var i = 1; i <= 3; i++) {
      fake.items[i] = fake.make(i, state: 'queued', name: 'q$i.zip');
    }
    await pumpApp(tester, engine: fake);
    await tester.tap(find.byKey(const Key('side-queue-1')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('tb-start-queue')));
    await tester.pumpAndSettle();
    expect(fake.calls, contains('queue 1 running=true'));
    final handle = find.byIcon(Icons.drag_indicator_rounded).first;
    final g = await tester.startGesture(tester.getCenter(handle));
    await tester.pump(const Duration(milliseconds: 100));
    await g.moveBy(const Offset(0, 110));
    await tester.pump(const Duration(milliseconds: 100));
    await g.up();
    await tester.pumpAndSettle();
    // the first row, dragged down past the second one
    expect(fake.calls.where((c) => c.startsWith('reorder 1')).single, 'reorder 1 2,1,3');
  });

  testWidgets('settings: light theme, speed limit and quota reach the engine', (tester) async {
    final fake = await pumpApp(tester);
    await tester.tap(find.byKey(const Key('tb-settings')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Light'));
    await tester.pumpAndSettle();
    expect(tester.widget<MaterialApp>(find.byType(MaterialApp)).themeMode, ThemeMode.light);
    expect(AppSettings.decode(fake.settings['settings']).theme, 'light');
    await tester.tap(find.byKey(const Key('set-speed')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('set-limit-on')));
    await tester.pumpAndSettle();
    expect(fake.speedLimit, 1024 * 1024);
    await tester.tap(find.byKey(const Key('set-quota-on')));
    await tester.pumpAndSettle();
    expect(fake.quota, 5120 * 1024 * 1024);
    await tester.tap(find.byKey(const Key('set-connections')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('set-adaptive')));
    await tester.pumpAndSettle();
    expect(fake.calls, contains('adaptive false'));
  });

  testWidgets('1,000 downloads: only the visible rows are built, updates stay cheap', (tester) async {
    final fake = FakeEngine();
    for (var i = 1; i <= 1000; i++) {
      fake.items[i] = fake.make(i, done: i % 1000, name: 'file-${i.toString().padLeft(4, '0')}.zip');
    }
    await pumpApp(tester, engine: fake);
    final built = find.byKey(const Key('row-1000')).evaluate().length + tester.widgetList(find.byWidgetPredicate((w) => w.key is ValueKey<int>)).length;
    expect(built, lessThan(60));
    // a progress batch for 200 rows
    final sw = Stopwatch()..start();
    for (var i = 1; i <= 200; i++) {
      fake.put(fake.make(i, done: 500, name: 'file-${i.toString().padLeft(4, '0')}.zip'));
    }
    await tester.pump();
    expect(sw.elapsedMilliseconds, lessThan(2000));
    await tester.scrollUntilVisible(
      find.text('file-0001.zip'),
      3000,
      scrollable: find.descendant(of: find.byKey(const Key('download-list')), matching: find.byType(Scrollable)).first,
    );
    expect(find.text('file-0001.zip'), findsOneWidget); // oldest is last when newest first
  });

  testWidgets('language switch in settings turns the app Arabic', (tester) async {
    await pumpApp(tester);
    await tester.tap(find.byKey(const Key('tb-settings')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('العربية'));
    await tester.pumpAndSettle();
    expect(find.text('الإعدادات'), findsWidgets);
    expect(Directionality.of(tester.element(find.byKey(const Key('language')))), TextDirection.rtl);
  });

  testWidgets('Arabic: translated, right to left, sidebar on the right', (tester) async {
    final fake = FakeEngine();
    fake.items[1] = fake.make(1, name: 'محاضرة.pdf', done: 400, category: 'documents');
    await pumpApp(tester, engine: fake, settings: const AppSettings(downloadDir: '/dl', locale: 'ar'));
    expect(find.text('كل التنزيلات'), findsOneWidget);
    expect(find.text('تنزيل جديد'), findsOneWidget);
    final dir = Directionality.of(tester.element(find.byKey(const Key('download-list'))));
    expect(dir, TextDirection.rtl);
    final sidebarX = tester.getCenter(find.byKey(const Key('side-all'))).dx;
    final listX = tester.getCenter(find.byKey(const Key('download-list'))).dx;
    expect(sidebarX, greaterThan(listX));
    await tester.tap(find.byKey(const Key('row-1')));
    await tester.pumpAndSettle();
    expect(find.text('قيد التنزيل'), findsWidgets);
  });
}
