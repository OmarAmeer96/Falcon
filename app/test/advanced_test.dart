import 'package:falcon/src/engine/advanced_api.dart';
import 'package:falcon/src/ui/dialogs/scheduler_dialog.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';

import 'fake_advanced.dart';
import 'widget_test.dart' show loadFonts, pumpApp;

void main() {
  setUpAll(loadFonts);

  testWidgets('scheduler: weekdays 02:00 to 07:00, shut down when done, check daily', (tester) async {
    final adv = FakeAdvanced();
    await pumpApp(tester, advanced: adv);
    await tester.tap(find.byKey(const Key('tb-scheduler')));
    await tester.pumpAndSettle();
    // untick Saturday and Sunday
    await tester.tap(find.byKey(const Key('sched-day-5')));
    await tester.pump();
    await tester.tap(find.byKey(const Key('sched-day-6')));
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.byKey(const Key('sched-after')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('sched-after')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Shut down').last);
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.byKey(const Key('sched-sync')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('sched-sync')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Every day').last);
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('sched-save')));
    await tester.pumpAndSettle();
    expect(adv.calls, contains('saveSchedule 1 120 420 31 shutdown 1440'));
    expect(find.byType(SchedulerDialog), findsNothing);
  });

  testWidgets('when the queue is done: countdown, cancel keeps the computer on', (tester) async {
    await pumpApp(tester, advanced: FakeAdvanced());
    final ctx = tester.element(find.byKey(const Key('tb-scheduler')));
    bool? result;
    showWhenDoneDialog(ctx, 'shutdown', seconds: 30).then((v) => result = v);
    await tester.pumpAndSettle();
    expect(find.textContaining('shut down the computer in 30 seconds'), findsOneWidget);
    await tester.pump(const Duration(seconds: 2));
    expect(find.textContaining('in 28 seconds'), findsOneWidget);
    await tester.tap(find.byKey(const Key('when-done-cancel')));
    await tester.pumpAndSettle();
    expect(result, isFalse);
    // left alone, it goes ahead
    showWhenDoneDialog(ctx, 'sleep', seconds: 3).then((v) => result = v);
    await tester.pumpAndSettle();
    await tester.pump(const Duration(seconds: 4));
    await tester.pumpAndSettle();
    expect(result, isTrue);
  });

  testWidgets('the countdown closes itself, not a window opened over it', (tester) async {
    await pumpApp(tester, advanced: FakeAdvanced());
    final ctx = tester.element(find.byKey(const Key('tb-scheduler')));
    bool? result;
    showWhenDoneDialog(ctx, 'sleep', seconds: 2).then((v) => result = v);
    await tester.pumpAndSettle();
    showDialog<void>(context: ctx, builder: (_) => const Text('a download from the browser'));
    await tester.pumpAndSettle();
    await tester.pump(const Duration(seconds: 3));
    await tester.pumpAndSettle();
    expect(result, isTrue);
    expect(find.text('a download from the browser'), findsOneWidget);
  });

  testWidgets('network: manual proxy reaches the engine, logins are added', (tester) async {
    final adv = FakeAdvanced();
    await pumpApp(tester, advanced: adv);
    await tester.tap(find.byKey(const Key('tb-settings')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Network'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Manual'));
    await tester.pumpAndSettle();
    expect(adv.calls, contains('setProxy manual'));
    await tester.enterText(find.byKey(const Key('set-proxy-http')), 'proxy.corp:3128');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    expect(adv.proxy?['http'], 'proxy.corp:3128');
    await tester.tap(find.byKey(const Key('set-proxy-check')));
    await tester.pumpAndSettle();
    expect(find.text('Falcon would use: proxy.corp:3128'), findsOneWidget);
    await tester.tap(find.byKey(const Key('login-add')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('login-site')), 'https://files.corp.example/share');
    await tester.enterText(find.byKey(const Key('login-user')), 'omar');
    await tester.enterText(find.byKey(const Key('login-pass')), 'pw');
    await tester.tap(find.byKey(const Key('login-save')));
    await tester.pumpAndSettle();
    expect(adv.calls.where((c) => c.startsWith('saveLogin')).single, 'saveLogin https://files.corp.example/share omar');
    expect(find.text('omar'), findsOneWidget);
  });

  testWidgets('safety: scan on with Windows Security', (tester) async {
    final adv = FakeAdvanced();
    await pumpApp(tester, advanced: adv);
    await tester.tap(find.byKey(const Key('tb-settings')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Safety'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('set-scan')));
    await tester.pumpAndSettle();
    expect(adv.calls, contains('setScan true defender'));
  });

  testWidgets('updates: a newer version can be installed', (tester) async {
    final adv = FakeAdvanced()..update = const UpdateInfo(version: '9.9.0', tag: 'v9.9.0-m9');
    await pumpApp(tester, advanced: adv);
    await tester.tap(find.byKey(const Key('tb-settings')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Updates'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('upd-token')), 'github_pat_x');
    await tester.tap(find.byKey(const Key('upd-token-save')));
    await tester.pumpAndSettle();
    expect(adv.token, 'github_pat_x');
    expect(find.textContaining('A token is saved'), findsOneWidget);
    await tester.tap(find.byKey(const Key('upd-check')));
    await tester.pumpAndSettle();
    expect(find.text('Falcon 9.9.0 is available'), findsOneWidget);
    await tester.tap(find.byKey(const Key('upd-install')));
    await tester.pumpAndSettle();
    expect(adv.calls, contains('installUpdate v9.9.0-m9'));
  });

  testWidgets('updates: one that is not signed is not installed by Falcon', (tester) async {
    final u = UpdateInfo.fromJsonString('{"version":"9.9.0","tag":"v9.9.0","installable":false,"page":"https://github.com/me/repo/releases/v9.9.0"}');
    final adv = FakeAdvanced()..update = u;
    final engine = await pumpApp(tester, advanced: adv);
    await tester.tap(find.byKey(const Key('tb-settings')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Updates'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('upd-check')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('upd-install')), findsNothing);
    await tester.tap(find.byKey(const Key('upd-page')));
    await tester.pumpAndSettle();
    expect(engine.calls, contains('openPage https://github.com/me/repo/releases/v9.9.0'));
  });

  testWidgets('grabber: new project, run, progress shown', (tester) async {
    final adv = FakeAdvanced();
    await pumpApp(tester, advanced: adv);
    await tester.tap(find.byKey(const Key('tb-grabber')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('grabber-empty')), findsOneWidget);
    await tester.tap(find.byKey(const Key('grabber-new')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('g-start')), 'https://docs.example.com/manuals/');
    await tester.enterText(find.byKey(const Key('g-types')), 'pdf .epub');
    await tester.tap(find.byKey(const Key('g-offline')));
    await tester.tap(find.byKey(const Key('g-save')));
    await tester.pumpAndSettle();
    expect(adv.calls, contains('saveGrabber https://docs.example.com/manuals/ depth=2 types=pdf epub offline=true'));
    expect(find.text('docs.example.com'), findsOneWidget);
    await tester.tap(find.byKey(const Key('grabber-run-1')));
    await tester.pumpAndSettle();
    expect(find.text('Reading pages: 3 read, 2 files found'), findsOneWidget);
    adv.grabberCtl.add(const GrabberEvent(projectId: 1, state: 'done', pages: 9, files: 4, added: 4));
    await tester.pumpAndSettle();
    expect(find.text('Last run: 4 new files added (9 pages read)'), findsOneWidget);
  });

  testWidgets('ZIP preview: pick files from a remote zip and download only those', (tester) async {
    final adv = FakeAdvanced();
    await pumpApp(tester, advanced: adv);
    await tester.tap(find.byKey(const Key('new-download')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('nd-url')), 'https://example.com/tools.zip');
    await tester.pump(const Duration(milliseconds: 600));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('nd-zip-preview')));
    await tester.pumpAndSettle();
    expect(adv.calls, contains('zipList https://example.com/tools.zip'));
    // three files (the folder entry is hidden), the protected one can't be picked
    expect(find.byKey(const Key('zip-entry-2')), findsOneWidget);
    expect(find.byKey(const Key('zip-entry-3')), findsNothing);
    // "select all" leaves the protected one out as well
    await tester.tap(find.byKey(const Key('zip-all')));
    await tester.pumpAndSettle();
    expect(find.textContaining('2 files selected'), findsOneWidget);
    expect(tester.widget<Checkbox>(find.byKey(const Key('zip-all'))).value, isTrue);
    await tester.tap(find.byKey(const Key('zip-all')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('zip-entry-1')));
    await tester.pumpAndSettle();
    expect(find.textContaining('1 files selected'), findsOneWidget);
    await tester.tap(find.byKey(const Key('zip-download')));
    await tester.pumpAndSettle();
    expect(adv.calls.last, startsWith('zipExtract bin/tool.exe -> '));
    expect(adv.calls.last, endsWith('tools'));
    expect(find.byKey(const Key('zip-done')), findsOneWidget);
  });
}
