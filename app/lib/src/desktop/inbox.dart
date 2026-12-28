import 'dart:async';
import 'dart:io';

import 'args.dart';

/// The folder where a second `falcon.exe` start leaves its arguments (see windows/runner/main.cpp).
class Inbox {
  Inbox(this.dir, {required this.started, required this.handle, required this.onError, this.pause = const Duration(seconds: 3), Stream<FileSystemEvent> Function()? watch, Future<List<int>> Function(File f)? read})
    : _watch = watch ?? (() => dir.watch(events: FileSystemEvent.create | FileSystemEvent.move)),
      _read = read ?? _readSmall;

  final Directory dir;

  /// When this Falcon started: a `--quit` from before was for another one.
  final DateTime started;
  final Future<void> Function(Args args) handle;
  final void Function(String message) onError;

  /// How often to look without being told. Windows' watcher can stop or miss a file, and then a
  /// download, or `--quit`, would wait for ever.
  final Duration pause;

  final Stream<FileSystemEvent> Function() _watch;
  final Future<List<int>> Function(File f) _read;
  StreamSubscription<FileSystemEvent>? _sub;
  Timer? _timer;
  bool _busy = false, _again = false;

  /// Files that couldn't be read or removed (a virus scanner may hold a new one), and how often.
  final _failed = <String, int>{};
  static const maxTries = 10;

  static Future<List<int>> _readSmall(File f) async => await f.length() <= 1024 * 1024 ? await f.readAsBytes() : const <int>[];

  void start() {
    dir.createSync(recursive: true);
    _listen();
    _timer = Timer.periodic(pause, (_) {
      if (_sub == null) _listen();
      _drain();
    });
    _drain();
  }

  void stop() {
    _timer?.cancel();
    unawaited(_sub?.cancel());
  }

  void _listen() {
    try {
      // files are moved in whole, so there's nothing to wait for
      _sub = _watch().listen((_) => _drain(), onError: (_) => _sub = null, onDone: () => _sub = null, cancelOnError: true);
    } catch (_) {
      _sub = null; // the next look tries again
    }
  }

  Future<void> _drain() async {
    if (_busy) {
      _again = true; // one pass at a time; look once more afterwards
      return;
    }
    _busy = true;
    try {
      do {
        _again = false;
        await for (final f in dir.list()) {
          if (f is! File || !f.path.endsWith('.txt')) continue; // .part: still being written
          final tries = _failed[f.path] ?? 0;
          if (tries >= maxTries) continue;
          final Args args;
          try {
            final old = (await f.lastModified()).isBefore(started);
            args = Args.read(await _read(f));
            await f.delete();
            _failed.remove(f.path);
            if (args.quit && old) continue;
          } catch (e) {
            _failed[f.path] = tries + 1;
            if (tries + 1 == maxTries) onError('$e');
            continue;
          }
          try {
            await handle(args);
          } catch (e) {
            onError('$e');
          }
        }
      } while (_again);
    } catch (e) {
      // the folder itself is gone or can't be read: the next look tries again
      if (!dir.existsSync()) {
        try {
          dir.createSync(recursive: true);
        } catch (_) {}
      }
    } finally {
      _busy = false;
    }
  }
}
