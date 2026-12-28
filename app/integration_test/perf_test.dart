// Frame timings with 5,000 downloads in the list, while 4 downloads update live; then "Resume all" on 1,000.
// Run in profile mode on Windows:
//   flutter drive --profile -d windows --driver=test_driver/perf_driver.dart --target=integration_test/perf_test.dart
import 'dart:io';

import 'package:falcon/main.dart';
import 'package:falcon/src/engine/engine_api.dart';
import 'package:falcon/src/engine/providers.dart';
import 'package:falcon/src/settings/app_settings.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

const testUrl = String.fromEnvironment('FALCON_TEST_URL', defaultValue: 'http://127.0.0.1:8099');

void main() {
  final binding = IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('scrolling 5,000 downloads while 4 are running, then Resume all on 1,000', (tester) async {
    final tmp = await Directory.systemTemp.createTemp('falcon-perf');
    final engine = await startEngine(dataDir: '${tmp.path}${Platform.pathSeparator}data');
    await engine.settingsApplied(); // (main does this once the limits and the proxy are set)
    final dl = '${tmp.path}${Platform.pathSeparator}dl';
    final parked = await engine.addQueue('Parked', 1); // stopped: nothing starts
    final seeds = [
      for (var i = 0; i < 4996; i++)
        AddArgs(url: 'http://127.0.0.1:9/seed/file-${i.toString().padLeft(4, '0')}.zip', dir: dl, start: false, queueId: parked, deferProbe: true),
    ];
    final sw = Stopwatch()..start();
    await engine.addMany(seeds);
    for (var i = 0; i < 4; i++) {
      await engine.add(AddArgs(url: '$testUrl/file?size=${400 * 1024 * 1024}&seed=${90 + i}&rate=500000', dir: dl, connections: 4));
    }
    final addMs = sw.elapsedMilliseconds;

    tester.view.physicalSize = const Size(1360, 860);
    tester.view.devicePixelRatio = 1;
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          engineProvider.overrideWithValue(engine),
          initialSettingsProvider.overrideWithValue(AppSettings(downloadDir: dl)),
        ],
        child: const FalconApp(),
      ),
    );
    await tester.pumpAndSettle(const Duration(milliseconds: 100), EnginePhase.sendSemanticsUpdate, const Duration(seconds: 10));
    final rows = await engine.list();
    expect(rows.length, 5000);

    final list = find.byKey(const Key('download-list'));
    await binding.watchPerformance(() async {
      for (var round = 0; round < 3; round++) {
        for (var i = 0; i < 12; i++) {
          await tester.fling(list, const Offset(0, -1200), 4000);
          await tester.pump(const Duration(milliseconds: 250));
        }
        for (var i = 0; i < 12; i++) {
          await tester.fling(list, const Offset(0, 1200), 4000);
          await tester.pump(const Duration(milliseconds: 250));
        }
      }
      // sort by size and by status while updates keep arriving
      await tester.tap(find.byKey(const Key('col-size')));
      await tester.pump(const Duration(milliseconds: 500));
      await tester.tap(find.byKey(const Key('col-status')));
      await tester.pump(const Duration(milliseconds: 500));
    }, reportKey: 'scroll_5000');
    binding.reportData!['setup'] = <String, Object>{'add_5000_ms': addMs, 'rss_mb_after_scroll': (ProcessInfo.currentRss / (1024 * 1024)).round()};

    // Resume all: the limit holds, and the window keeps drawing
    await engine.pauseMany([for (final d in await engine.list()) if (d.isActive) d.id]);
    const limit = 5;
    await engine.setMaxActiveTotal(limit);
    final many = await engine.addQueue('Many', 32);
    await engine.addMany([
      for (var i = 0; i < 1000; i++) AddArgs(url: '$testUrl/file/r$i.bin?size=3000000&seed=$i&rate=300000', dir: dl, start: false, queueId: many, deferProbe: true),
    ]);
    final ids = [for (final d in await engine.list()) if (d.url.contains('/file/r')) d.id];
    expect(ids.length, 1000);
    var most = 0;
    final resume = Stopwatch()..start();
    late int resumeMs;
    await binding.watchPerformance(() async {
      final done = engine.resumeMany(ids).then((_) => resumeMs = resume.elapsedMilliseconds);
      for (var i = 0; i < 60; i++) {
        await tester.fling(list, Offset(0, i.isEven ? -900 : 900), 3000);
        await tester.pump(const Duration(milliseconds: 100));
        final running = (await engine.list()).where((d) => d.isActive).length;
        if (running > most) most = running;
      }
      await done;
    }, reportKey: 'resume_all_1000');
    (binding.reportData!['setup'] as Map)['resume_1000'] = {'call_ms': resumeMs, 'most_running': most, 'limit': limit};
    expect(most, inInclusiveRange(1, limit));
    await engine.shutdown();
  });
}
