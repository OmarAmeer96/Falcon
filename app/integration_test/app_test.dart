// Runs on the Windows CI runner against the real Rust engine and the local test server.
// flutter test integration_test -d windows --dart-define=FALCON_TEST_URL=http://127.0.0.1:8099 --dart-define=FALCON_SHOT_DIR=...
import 'dart:io';
import 'dart:ui' as ui;

import 'package:falcon/main.dart';
import 'package:falcon/src/engine/providers.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

const testUrl = String.fromEnvironment('FALCON_TEST_URL', defaultValue: 'http://127.0.0.1:8099');
const shotDir = String.fromEnvironment('FALCON_SHOT_DIR');

final _shotKey = GlobalKey();

Future<void> shot(WidgetTester tester, String name) async {
  if (shotDir.isEmpty) return;
  await tester.runAsync(() async {
    final boundary = _shotKey.currentContext!.findRenderObject()! as RenderRepaintBoundary;
    final image = await boundary.toImage(pixelRatio: 1.5);
    final png = await image.toByteData(format: ui.ImageByteFormat.png);
    await Directory(shotDir).create(recursive: true);
    await File('$shotDir${Platform.pathSeparator}$name.png').writeAsBytes(png!.buffer.asUint8List());
  });
}

Future<void> waitFor(WidgetTester tester, Finder f, {Duration timeout = const Duration(seconds: 90)}) async {
  final end = DateTime.now().add(timeout);
  while (DateTime.now().isBefore(end)) {
    await tester.pump(const Duration(milliseconds: 200));
    if (f.evaluate().isNotEmpty) return;
  }
  throw TestFailure('timed out waiting for $f');
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('download, pause, resume and finish with the real engine', (tester) async {
    final tmp = await Directory.systemTemp.createTemp('falcon-it');
    final downloads = Directory('${tmp.path}${Platform.pathSeparator}دانلود تجربة'); // Arabic folder name
    final engine = await startEngine(dataDir: '${tmp.path}${Platform.pathSeparator}data');
    await tester.pumpWidget(RepaintBoundary(
      key: _shotKey,
      child: ProviderScope(overrides: [engineProvider.overrideWithValue(engine)], child: FalconApp(downloadDir: downloads.path)),
    ));
    await tester.pumpAndSettle();
    await shot(tester, '01-empty');

    // 64 MB, each connection capped at 1 MB/s so the progress is visible
    const size = 64 * 1024 * 1024;
    final name = Uri.encodeQueryComponent('محاضرة الخوارزميات ٣.bin');
    await tester.enterText(find.byKey(const Key('url-field')), '$testUrl/file?size=$size&seed=5&rate=1000000&name=$name');
    await tester.tap(find.byKey(const Key('add-button')));
    await waitFor(tester, find.text('Downloading'));
    await tester.pump(const Duration(seconds: 2));
    await shot(tester, '02-downloading');

    await tester.tap(find.byIcon(Icons.pause_rounded));
    await waitFor(tester, find.text('Paused'));
    await shot(tester, '03-paused');

    await tester.tap(find.byIcon(Icons.play_arrow_rounded));
    await waitFor(tester, find.text('Completed'));
    await shot(tester, '04-completed');

    final files = downloads.listSync().whereType<File>().toList();
    expect(files.length, 1);
    expect(files.single.path.endsWith('محاضرة الخوارزميات ٣.bin'), isTrue);
    expect(files.single.lengthSync(), size);
    await engine.shutdown();
  });
}
