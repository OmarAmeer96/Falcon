import 'dart:async';

import 'package:falcon/main.dart';
import 'package:falcon/src/engine/engine_api.dart';
import 'package:falcon/src/engine/providers.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

class FakeEngine implements EngineApi {
  final _ctl = StreamController<List<DownloadItem>>.broadcast();
  final items = <int, DownloadItem>{};
  final calls = <String>[];
  int _next = 1;

  DownloadItem _item(int id, String state, int done) => DownloadItem(
        id: id,
        state: state,
        fileName: 'file-$id.iso',
        filePath: '/tmp/file-$id.iso',
        downloaded: done,
        total: 1000,
        speed: state == 'downloading' ? 250 : 0,
        etaSecs: state == 'downloading' ? 3 : null,
        connections: state == 'downloading' ? 4 : 0,
        segments: [Segment(0, 500, done.clamp(0, 500)), Segment(500, 1000, 500 + (done - 500).clamp(0, 500))],
        error: state == 'needs_new_address' ? 'The link stopped working' : null,
      );

  void emit(int id, String state, int done) {
    items[id] = _item(id, state, done);
    _ctl.add([items[id]!]);
  }

  @override
  Future<int> add(String url, String dir, {int connections = 16, String? sha256}) async {
    calls.add('add $url $connections');
    final id = _next++;
    items[id] = _item(id, 'downloading', 0);
    return id;
  }

  @override
  Future<List<DownloadItem>> list() async => items.values.toList();
  @override
  Future<void> pause(int id) async {
    calls.add('pause $id');
    emit(id, 'paused', items[id]!.downloaded);
  }

  @override
  Future<void> resume(int id) async {
    calls.add('resume $id');
    emit(id, 'downloading', items[id]!.downloaded);
  }

  @override
  Stream<List<DownloadItem>> progress() => _ctl.stream;
  @override
  Future<void> refreshUrl(int id, String url) async => calls.add('refresh $id $url');
  @override
  Future<void> remove(int id, {bool deleteFile = false}) async {
    calls.add('remove $id');
    items.remove(id);
  }

  @override
  Future<void> shutdown() async {}
  @override
  Future<void> start({required String dbPath, required int connections}) async {}
}

void main() {
  testWidgets('add, progress, pause, resume, remove', (tester) async {
    final fake = FakeEngine();
    await tester.pumpWidget(ProviderScope(overrides: [engineProvider.overrideWithValue(fake)], child: const FalconApp(downloadDir: '/tmp')));
    await tester.pumpAndSettle();
    expect(find.text('No downloads yet'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('url-field')), 'https://example.com/a.iso');
    await tester.tap(find.byKey(const Key('add-button')));
    await tester.pumpAndSettle();
    expect(fake.calls, contains('add https://example.com/a.iso 16'));
    expect(find.text('file-1.iso'), findsOneWidget);

    fake.emit(1, 'downloading', 600);
    await tester.pump();
    expect(find.text('Downloading'), findsOneWidget);
    expect(find.textContaining('4 connections'), findsOneWidget);

    await tester.tap(find.byKey(const Key('pause-1')));
    await tester.pumpAndSettle();
    expect(find.text('Paused'), findsOneWidget);

    await tester.tap(find.byKey(const Key('resume-1')));
    await tester.pumpAndSettle();
    expect(fake.calls, contains('resume 1'));

    fake.emit(1, 'needs_new_address', 600);
    await tester.pumpAndSettle();
    expect(find.text('Needs new link'), findsOneWidget);
    expect(find.byKey(const Key('refresh-1')), findsOneWidget);

    await tester.tap(find.byKey(const Key('remove-1')));
    await tester.pumpAndSettle();
    expect(find.text('file-1.iso'), findsNothing);
  });
}
