import 'dart:convert';
import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../settings/app_settings.dart';
import 'advanced_api.dart';
import 'engine_api.dart';

/// Overridden in main() with the real engine, and in tests with a fake.
final engineProvider = Provider<EngineApi>((ref) => throw UnimplementedError('engineProvider must be overridden'));

/// M4 features (scheduler, proxies, logins, grabber, updates). Null where they aren't available
/// (most widget tests).
final advancedProvider = Provider<AdvancedApi?>((ref) => null);

/// Settings read before the first frame (overridden in main and tests).
final initialSettingsProvider = Provider<AppSettings>((ref) => const AppSettings());

/// The user's settings. Every change is saved and applied to the engine right away.
class SettingsNotifier extends Notifier<AppSettings> {
  @override
  AppSettings build() => ref.watch(initialSettingsProvider);

  Future<void> update(AppSettings Function(AppSettings s) change) async {
    final old = state;
    final next = change(old);
    state = next;
    final engine = ref.read(engineProvider);
    await engine.setSetting('settings', next.encode());
    await applyToEngine(engine, next, old: old);
    final adv = ref.read(advancedProvider);
    if (adv != null) await applyAdvanced(adv, next, old: old);
  }
}

/// Pushes the M4 settings (proxy, virus scan) into the engine.
Future<void> applyAdvanced(AdvancedApi adv, AppSettings s, {AppSettings? old}) async {
  final proxy = jsonEncode(s.proxyConfig());
  if (old == null || jsonEncode(old.proxyConfig()) != proxy) await adv.setProxy(s.proxyConfig());
  if (old == null || old.scanOn != s.scanOn || old.scanProgram != s.scanProgram || old.scanArgs != s.scanArgs) {
    await adv.setScan(enabled: s.scanOn, program: s.scanProgram.trim().isEmpty ? null : s.scanProgram, args: s.scanArgs);
  }
}

/// Pushes engine-side settings (limits, quota, adaptive mode) into the engine.
Future<void> applyToEngine(EngineApi engine, AppSettings s, {AppSettings? old}) async {
  if (old == null || old.speedLimitOn != s.speedLimitOn || old.speedLimitKBps != s.speedLimitKBps) {
    await engine.setSpeedLimit(s.speedLimitOn ? s.speedLimitKBps * 1024 : 0);
  }
  if (old == null || old.quotaOn != s.quotaOn || old.quotaMBPerHour != s.quotaMBPerHour) {
    await engine.setHourlyQuota(s.quotaOn ? s.quotaMBPerHour * 1024 * 1024 : 0);
  }
  if (old == null || old.maxActive != s.maxActive) await engine.setMaxActiveTotal(s.maxActive);
  if (old == null || old.adaptive != s.adaptive) await engine.setAdaptive(s.adaptive);
  final cfg = jsonEncode(s.browserConfig());
  if (old == null || jsonEncode(old.browserConfig()) != cfg) await engine.setBrowserConfig(cfg);
  if (old == null || old.ffmpegPath != s.ffmpegPath) await engine.setFfmpegPath(s.ffmpegPath);
}

final settingsProvider = NotifierProvider<SettingsNotifier, AppSettings>(SettingsNotifier.new);

/// False while the window is hidden or minimized: nothing should update or render then.
class WindowVisible extends Notifier<bool> {
  @override
  bool build() => true;
  void set(bool v) => state = v;
}

final windowVisibleProvider = NotifierProvider<WindowVisible, bool>(WindowVisible.new);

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
      onHide: () {
        _unsubscribe();
        ref.read(windowVisibleProvider.notifier).set(false);
      },
      onShow: () async {
        ref.read(windowVisibleProvider.notifier).set(true);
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

  /// Called by the tray code when the window is hidden to the tray (no lifecycle event then).
  void pauseUpdates() {
    _unsubscribe();
    ref.read(windowVisibleProvider.notifier).set(false);
  }

  Future<void> resumeUpdates() async {
    ref.read(windowVisibleProvider.notifier).set(true);
    await reload();
    _subscribe(ref.read(engineProvider));
  }

  void _subscribe(EngineApi engine) {
    _sub ??= engine.progress().listen((batch) {
      final next = Map<int, DownloadItem>.of(state);
      for (final d in batch) {
        if (d.url.isEmpty && next[d.id] == null) continue; // removed meanwhile
        next[d.id] = d;
      }
      state = next;
    });
  }

  void _unsubscribe() {
    _sub?.cancel();
    _sub = null;
  }

  Future<void>? _reading, _next;

  /// Reads the whole list again. Calls that come while it's being read share one more read.
  Future<void> reload() {
    final now = _reading;
    if (now == null) return _reading = _read().whenComplete(() => _reading = null);
    return _next ??= now.catchError((_) {}).then((_) {
      _next = null;
      return reload();
    });
  }

  Future<void> _read() async {
    final all = await ref.read(engineProvider).list();
    state = {for (final d in all) d.id: d};
  }

  void removeLocal(Iterable<int> ids) {
    final next = Map<int, DownloadItem>.of(state);
    for (final id in ids) {
      next.remove(id);
    }
    state = next;
  }
}

final downloadsProvider = NotifierProvider<DownloadsNotifier, Map<int, DownloadItem>>(DownloadsNotifier.new);

class QueuesNotifier extends Notifier<List<QueueInfo>> {
  @override
  List<QueueInfo> build() {
    reload();
    return const [];
  }

  Future<void> reload() async => state = await ref.read(engineProvider).queues();

  Future<void> save(QueueInfo q) async {
    await ref.read(engineProvider).updateQueue(q);
    await reload();
  }

  Future<int> add(String name, int maxActive) async {
    final id = await ref.read(engineProvider).addQueue(name, maxActive);
    await reload();
    return id;
  }

  Future<void> delete(int id) async {
    await ref.read(engineProvider).deleteQueue(id);
    await reload();
    await ref.read(downloadsProvider.notifier).reload();
  }
}

final queuesProvider = NotifierProvider<QueuesNotifier, List<QueueInfo>>(QueuesNotifier.new);

/// What the list shows: a sidebar choice.
sealed class SideView {
  const SideView();
}

class StatusView extends SideView {
  const StatusView(this.kind);

  /// all, downloading, unfinished, completed, failed
  final String kind;
  @override
  bool operator ==(Object other) => other is StatusView && other.kind == kind;
  @override
  int get hashCode => kind.hashCode;
}

class CategoryView extends SideView {
  const CategoryView(this.key);
  final String key;
  @override
  bool operator ==(Object other) => other is CategoryView && other.key == key;
  @override
  int get hashCode => key.hashCode ^ 7;
}

class QueueView extends SideView {
  const QueueView(this.id);
  final int id;
  @override
  bool operator ==(Object other) => other is QueueView && other.id == id;
  @override
  int get hashCode => id.hashCode ^ 13;
}

class ViewNotifier extends Notifier<SideView> {
  @override
  SideView build() => const StatusView('all');
  void set(SideView v) => state = v;
}

final viewProvider = NotifierProvider<ViewNotifier, SideView>(ViewNotifier.new);

class SearchNotifier extends Notifier<String> {
  @override
  String build() => '';
  void set(String v) => state = v;
}

final searchProvider = NotifierProvider<SearchNotifier, String>(SearchNotifier.new);

bool matchesView(DownloadItem d, SideView v) => switch (v) {
  StatusView(kind: 'all') => true,
  StatusView(kind: 'downloading') => d.isActive,
  StatusView(kind: 'unfinished') => !d.isFinished,
  StatusView(kind: 'completed') => d.state == 'completed',
  StatusView(kind: 'failed') => d.isFailed,
  StatusView() => true,
  CategoryView(:final key) => d.category == key,
  QueueView(:final id) => d.queueId == id && !d.isFinished,
};

int _statusRank(String s) => switch (s) {
  'downloading' => 0,
  'verifying' => 1,
  'queued' => 2,
  'paused' => 3,
  'needs_new_address' || 'remote_changed' || 'disk_full' || 'failed' || 'checksum_mismatch' => 4,
  _ => 5,
};

int compareBy(String column, DownloadItem a, DownloadItem b) {
  int c;
  switch (column) {
    case 'name':
      c = a.fileName.toLowerCase().compareTo(b.fileName.toLowerCase());
    case 'size':
      c = (a.total ?? -1).compareTo(b.total ?? -1);
    case 'progress':
      c = (a.fraction ?? 0).compareTo(b.fraction ?? 0);
    case 'speed':
      c = a.speed.compareTo(b.speed);
    case 'eta':
      c = (a.etaSecs ?? 1 << 40).compareTo(b.etaSecs ?? 1 << 40);
    case 'status':
      c = _statusRank(a.state).compareTo(_statusRank(b.state));
    case 'category':
      c = a.category.compareTo(b.category);
    case 'connections':
      c = a.connections.compareTo(b.connections);
    case 'folder':
      c = a.folder.toLowerCase().compareTo(b.folder.toLowerCase());
    case 'queue':
      c = a.queuePos.compareTo(b.queuePos);
    default:
      c = a.createdAt.compareTo(b.createdAt);
  }
  return c != 0 ? c : a.id.compareTo(b.id);
}

/// The rows shown, after the sidebar choice, the search box and the sort.
/// A queue view is always in queue order, so rows can be dragged to reorder it.
final visibleDownloadsProvider = Provider<List<DownloadItem>>((ref) {
  final all = ref.watch(downloadsProvider);
  final view = ref.watch(viewProvider);
  final q = ref.watch(searchProvider).trim().toLowerCase();
  final s = ref.watch(settingsProvider.select((s) => (s.sortColumn, s.sortAscending)));
  final rows = [
    for (final d in all.values)
      if (matchesView(d, view) && (q.isEmpty || d.fileName.toLowerCase().contains(q) || d.url.toLowerCase().contains(q))) d,
  ];
  if (view is QueueView) {
    rows.sort((a, b) => compareBy('queue', a, b));
  } else if (s.$1 == 'name' || s.$1 == 'folder') {
    // (this runs on every progress message: each text is made lower case once, not at every comparison)
    final keys = {for (final d in rows) d.id: (s.$1 == 'name' ? d.fileName : d.folder).toLowerCase()};
    final up = s.$2 ? 1 : -1;
    rows.sort((a, b) {
      final c = keys[a.id]!.compareTo(keys[b.id]!);
      return up * (c != 0 ? c : a.id.compareTo(b.id));
    });
  } else {
    rows.sort((a, b) => s.$2 ? compareBy(s.$1, a, b) : compareBy(s.$1, b, a));
  }
  return rows;
});

/// Sidebar counts.
final countsProvider = Provider<Map<Object, int>>((ref) {
  final all = ref.watch(downloadsProvider).values;
  final m = <Object, int>{};
  void inc(Object k) => m[k] = (m[k] ?? 0) + 1;
  for (final d in all) {
    inc(const StatusView('all'));
    if (d.isActive) inc(const StatusView('downloading'));
    if (!d.isFinished) inc(const StatusView('unfinished'));
    if (d.state == 'completed') inc(const StatusView('completed'));
    if (d.isFailed) inc(const StatusView('failed'));
    inc(CategoryView(d.category));
    if (!d.isFinished) inc(QueueView(d.queueId));
  }
  return m;
});

class Selection {
  const Selection(this.ids, this.focused);
  final Set<int> ids;
  final int? focused;
}

class SelectionNotifier extends Notifier<Selection> {
  int? _anchor;

  @override
  Selection build() => const Selection({}, null);

  void only(int id) {
    _anchor = id;
    state = Selection({id}, id);
  }

  void toggle(int id) {
    final s = Set<int>.of(state.ids);
    s.contains(id) ? s.remove(id) : s.add(id);
    _anchor = id;
    state = Selection(s, id);
  }

  void range(int id, List<int> order) {
    final a = _anchor == null ? -1 : order.indexOf(_anchor!);
    final b = order.indexOf(id);
    if (a < 0 || b < 0) return only(id);
    final lo = a < b ? a : b, hi = a < b ? b : a;
    state = Selection({for (var i = lo; i <= hi; i++) order[i]}, id);
  }

  void all(List<int> order) => state = Selection(order.toSet(), state.focused ?? (order.isEmpty ? null : order.first));
  void clear() => state = const Selection({}, null);
  void drop(Iterable<int> ids) {
    final s = Set<int>.of(state.ids)..removeAll(ids);
    state = Selection(s, ids.contains(state.focused) ? null : state.focused);
  }
}

final selectionProvider = NotifierProvider<SelectionNotifier, Selection>(SelectionNotifier.new);
