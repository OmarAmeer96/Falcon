// Frame timings with 1,000 downloads in the list, while 4 downloads update live.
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

  testWidgets('scrolling 1,000 downloads while 4 are running', (tester) async {
    final tmp = await Directory.systemTemp.createTemp('falcon-perf');
    final engine = await startEngine(dataDir: '${tmp.path}${Platform.pathSeparator}data');
    final dl = '${tmp.path}${Platform.pathSeparator}dl';
    final parked = await engine.addQueue('Parked', 1); // stopped: nothing starts
    final seeds = [
      for (var i = 0; i < 996; i++)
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
    expect(rows.length, 1000);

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
    }, reportKey: 'scroll_1000');
    binding.reportData!['setup'] = {'add_1000_ms': addMs, 'rss_mb_after_scroll': (ProcessInfo.currentRss / (1024 * 1024)).round()};
    await engine.shutdown();
  });
}
