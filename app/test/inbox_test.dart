import 'dart:async';
import 'dart:io';

import 'package:falcon/src/desktop/inbox.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  late Directory dir;
  final got = <String>[], errors = <String>[];
  Inbox? box;

  setUp(() {
    dir = Directory.systemTemp.createTempSync('falcon-inbox');
    got.clear();
    errors.clear();
  });
  tearDown(() {
    box?.stop();
    dir.deleteSync(recursive: true);
  });

  Inbox make({Duration pause = const Duration(milliseconds: 50), Stream<FileSystemEvent> Function()? watch, Future<List<int>> Function(File)? read}) => box = Inbox(
    dir,
    started: DateTime.now(),
    handle: (a) async => got.addAll([...a.urls, if (a.quit) 'quit']),
    onError: errors.add,
    pause: pause,
    watch: watch,
    read: read,
  )..start();

  /// What main.cpp does.
  File put(String name, String text) {
    File('${dir.path}/$name.part').writeAsStringSync(text);
    return File('${dir.path}/$name.part').renameSync('${dir.path}/$name.txt');
  }

  Future<void> until(bool Function() ok) async {
    for (var i = 0; i < 100 && !ok(); i++) {
      await Future<void>.delayed(const Duration(milliseconds: 20));
    }
    expect(ok(), isTrue, reason: '$got $errors ${dir.listSync()}');
  }

  test('a --quit meant for an earlier Falcon does not end this one, an address does arrive', () async {
    final before = DateTime.now().subtract(const Duration(minutes: 1));
    put('1', '--quit\n').setLastModifiedSync(before);
    put('2', 'https://a.test/x.zip\n').setLastModifiedSync(before);
    make();
    await until(() => dir.listSync().isEmpty);
    expect(got, ['https://a.test/x.zip']);
    put('3', '--quit\n');
    await until(() => got.last == 'quit');
  });

  test('the watcher tells at once', () async {
    make(pause: const Duration(minutes: 1));
    await Future<void>.delayed(const Duration(milliseconds: 100));
    put('1', 'https://a.test/x.zip\n');
    await until(() => got.isNotEmpty);
  });

  test('a file that is held for a moment is read later, once', () async {
    var tries = 0;
    make(read: (f) async => ++tries < 4 ? throw const FileSystemException('in use') : f.readAsBytes());
    put('1', 'https://a.test/x.zip\n');
    await until(() => dir.listSync().isEmpty);
    expect(got, ['https://a.test/x.zip']);
    expect(errors, isEmpty);
  });

  test('one that stays locked is told once, and the others still arrive', () async {
    make(read: (f) async => f.path.endsWith('1.txt') ? throw const FileSystemException('in use') : f.readAsBytes());
    put('1', 'https://a.test/x.zip\n');
    await until(() => errors.isNotEmpty);
    put('2', 'https://a.test/y.zip\n');
    await until(() => got.isNotEmpty);
    expect(got, ['https://a.test/y.zip']);
    expect(errors, hasLength(1));
  });

  test('it goes on when the watcher stops', () async {
    var watches = 0;
    make(watch: () => (++watches).isOdd ? const Stream.empty() : Stream.error(const FileSystemException('gone')));
    await until(() => watches > 2);
    put('1', '--quit\n');
    await until(() => got.isNotEmpty);
    expect(got, ['quit']);
  });
}
