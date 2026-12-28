import 'package:falcon/main.dart';
import 'package:falcon/src/engine/engine_api.dart';
import 'package:falcon/src/settings/app_settings.dart';
import 'package:falcon/src/ui/shell.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'fake_advanced.dart';
import 'fake_engine.dart';
import 'widget_test.dart' show loadFonts, pumpApp;

class _NoProxy extends FakeAdvanced {
  @override
  Future<void> setProxy(Map<String, Object?> config) async => throw Exception('bad proxy');
}

void main() {
  setUpAll(loadFonts);
  tearDown(() => startNotice.value = const StartInfo());

  test('after repeated crashes the browser keeps its downloads', () async {
    final engine = FakeEngine();
    const s = AppSettings(connections: 7);
    final ordinary = await safeSettings(engine, s, const StartInfo());
    expect(ordinary.browserTakeover, isTrue);
    expect(engine.settings, isEmpty);
    final safe = await safeSettings(engine, s, const StartInfo(safe: true));
    expect(safe.browserTakeover, isFalse);
    expect(safe.browserConfig()['enabled'], isFalse);
    final saved = AppSettings.decode(engine.settings['settings']);
    expect((saved.browserTakeover, saved.connections), (false, 7));
  });

  testWidgets('a safe start and a restored list are explained until closed', (tester) async {
    startNotice.value = const StartInfo(safe: true, repaired: 'backup');
    await pumpApp(tester);
    expect(find.textContaining('Everything is paused'), findsOneWidget);
    expect(find.textContaining('latest copy'), findsOneWidget);
    await tester.tap(find.byKey(const Key('start-notice-close')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('start-notice')), findsNothing);
  });

  test('downloads wait for the proxy, and stay waiting when it cannot be set', () async {
    startNotice.value = const StartInfo();
    final fake = FakeEngine();
    await applyRest(fake, FakeAdvanced(), const AppSettings());
    expect(fake.calls, contains('settingsApplied'));
    expect(startNotice.value.problem, isNull);

    final other = FakeEngine();
    await applyRest(other, _NoProxy(), const AppSettings());
    expect(other.calls, isNot(contains('settingsApplied')));
    expect(startNotice.value.problem, contains('bad proxy'));
    startNotice.value = const StartInfo();
  });

  testWidgets('a start that fails says why', (tester) async {
    await tester.pumpWidget(const StartFailedApp(error: 'the list was saved by a newer version'));
    await tester.pumpAndSettle();
    expect(find.text("Falcon can't start"), findsOneWidget);
    expect(find.text('the list was saved by a newer version'), findsOneWidget);
  });

  testWidgets('one file that cannot be deleted does not keep the others in the list', (tester) async {
    final fake = FakeEngine();
    for (var i = 1; i <= 3; i++) {
      fake.items[i] = fake.make(i, name: 'f$i.zip', state: 'completed', done: 1000);
    }
    fake.locked.add(2);
    await pumpApp(tester, engine: fake);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyA);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('tb-delete')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('delete-files')));
    await tester.pump();
    await tester.tap(find.byKey(const Key('delete-confirm')));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.textContaining('could not be deleted'), findsOneWidget);
    expect(fake.items, isEmpty);
    await tester.pumpAndSettle(const Duration(seconds: 10));
  });
}
