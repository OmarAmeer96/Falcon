import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'engine_api.dart';

/// Overridden in main() with the real engine, and in tests with a fake.
final engineProvider = Provider<EngineApi>((ref) => throw UnimplementedError('engineProvider must be overridden'));

/// The download list, merged from progress batches. Dart only keeps and shows state.
class DownloadsNotifier extends Notifier<Map<int, DownloadItem>> {
  StreamSubscription<List<DownloadItem>>? _sub;
  AppLifecycleListener? _life;

  @override
  Map<int, DownloadItem> build() {
    final engine = ref.watch(engineProvider);
    _subscribe(engine);
    // When the window is hidden or minimized, stop receiving updates; refresh once on return.
    _life = AppLifecycleListener(
      onHide: () => _unsubscribe(),
      onShow: () async {
        await reload();
        _subscribe(engine);
      },
    );
    ref.onDispose(() {
      _unsubscribe();
      _life?.dispose();
    });
    reload();
    return const {};
  }

  void _subscribe(EngineApi engine) {
    _sub ??= engine.progress().listen((batch) {
      final next = Map<int, DownloadItem>.of(state);
      for (final d in batch) {
        next[d.id] = d;
      }
      state = next;
    });
  }

  void _unsubscribe() {
    _sub?.cancel();
    _sub = null;
  }

  Future<void> reload() async {
    final all = await ref.read(engineProvider).list();
    state = {for (final d in all) d.id: d};
  }

  void removeLocal(int id) {
    final next = Map<int, DownloadItem>.of(state)..remove(id);
    state = next;
  }
}

final downloadsProvider = NotifierProvider<DownloadsNotifier, Map<int, DownloadItem>>(DownloadsNotifier.new);
