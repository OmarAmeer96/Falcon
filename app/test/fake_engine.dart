import 'dart:async';

import 'package:falcon/src/engine/engine_api.dart';

/// In-memory engine for widget tests: records calls and lets tests push progress.
class FakeEngine implements EngineApi {
  final _ctl = StreamController<List<DownloadItem>>.broadcast();
  final items = <int, DownloadItem>{};
  final calls = <String>[];
  final added = <AddArgs>[];
  Object? addError;

  /// Downloads whose file is open in another program.
  final locked = <int>{};
  final settings = <String, String>{};
  var queuesList = <QueueInfo>[const QueueInfo(id: 1, name: 'Main queue', maxActive: 3, running: true)];
  int _next = 1;
  int speedLimit = -1;
  int quota = -1;

  DownloadItem make(
    int id, {
    String state = 'downloading',
    int done = 0,
    int total = 1000,
    String name = '',
    String category = 'compressed',
    int queueId = 1,
    int queuePos = 0,
    int createdAt = 0,
  }) => DownloadItem(
    id: id,
    state: state,
    fileName: name.isEmpty ? 'file-$id.iso' : name,
    filePath: '/tmp/${name.isEmpty ? 'file-$id.iso' : name}',
    url: 'https://example.com/${name.isEmpty ? 'file-$id.iso' : name}',
    downloaded: done,
    total: total,
    speed: state == 'downloading' ? 250 : 0,
    etaSecs: state == 'downloading' ? 3 : null,
    connections: state == 'downloading' ? 4 : 0,
    maxConnections: 16,
    resumable: true,
    hasValidator: true,
    segments: [Segment(0, total ~/ 2, done.clamp(0, total ~/ 2), 120), Segment(total ~/ 2, total, total ~/ 2 + (done - total ~/ 2).clamp(0, total ~/ 2), 130)],
    error: state == 'needs_new_address' ? 'The link stopped working' : null,
    category: category,
    queueId: queueId,
    queuePos: queuePos == 0 ? id : queuePos,
    createdAt: createdAt == 0 ? 1798000000 + id : createdAt,
  );

  void put(DownloadItem d) {
    items[d.id] = d;
    _ctl.add([d]);
  }

  void emit(int id, String state, int done) =>
      put(make(id, state: state, done: done, name: items[id]?.fileName ?? '', category: items[id]?.category ?? 'compressed'));

  @override
  Future<StartInfo> start({required String dbPath, required int connections}) async => const StartInfo();

  @override
  Future<void> settingsApplied() async => calls.add('settingsApplied');

  @override
  Future<void> startWentWell() async => calls.add('startWentWell');

  @override
  Future<void> openPath(String path) async => calls.add('openPath $path');

  @override
  Future<void> showInFolder(String path) async => calls.add('showInFolder $path');

  @override
  Future<void> openPage(String url) async => calls.add('openPage $url');

  @override
  Future<ProbeInfo> probe(String url, {String? referer, String? cookie, String? userAgent}) async {
    calls.add('probe $url');
    if (url.contains('bad')) throw Exception('HTTP 404');
    final name = Uri.parse(url).pathSegments.last;
    return ProbeInfo(fileName: name, total: 6 * 1024 * 1024 * 1024, resumable: true, hasEtag: true, category: name.endsWith('.mp4') ? 'video' : 'compressed');
  }

  @override
  Future<int> add(AddArgs a) async {
    if (addError != null) throw addError!;
    added.add(a);
    calls.add('add ${a.url} ${a.connections} start=${a.start}');
    final id = _next++;
    items[id] = make(id, state: a.start ? 'downloading' : 'queued', name: a.fileName ?? Uri.parse(a.url).pathSegments.last, category: a.category ?? 'general');
    return id;
  }

  @override
  Future<(int, String?)> addMany(List<AddArgs> list) async {
    for (final a in list) {
      await add(a);
    }
    return (list.length, null);
  }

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
  Future<void> pauseMany(List<int> ids) async {
    for (final id in ids) {
      await pause(id);
    }
  }

  @override
  Future<void> resumeMany(List<int> ids) async {
    for (final id in ids) {
      await resume(id);
    }
  }

  @override
  Future<void> pauseAll() async => calls.add('pauseAll');

  @override
  Future<bool> hasUrl(String url) async => items.values.any((d) => d.url == url);

  @override
  Future<void> enqueue(int id) async => calls.add('enqueue $id');

  @override
  Future<void> remove(int id, {bool deleteFile = false}) async {
    calls.add('remove $id $deleteFile');
    items.remove(id);
    if (deleteFile && locked.contains(id)) throw Exception('the file could not be deleted');
  }

  @override
  Future<void> refreshUrl(int id, String url) async => calls.add('refresh $id $url');

  @override
  Future<List<DownloadItem>> list() async => items.values.toList();

  @override
  Stream<List<DownloadItem>> progress() => _ctl.stream;

  @override
  Future<void> shutdown() async {}

  @override
  Future<void> setSpeedLimit(int bytesPerSec) async => speedLimit = bytesPerSec;

  @override
  Future<void> setDownloadSpeedLimit(int id, int bytesPerSec) async => calls.add('limit $id $bytesPerSec');

  @override
  Future<void> setHourlyQuota(int bytesPerHour) async => quota = bytesPerHour;

  @override
  Future<QuotaInfo> quotaStatus() async => QuotaInfo(limit: quota, used: 1024, resetsInSecs: 100);

  @override
  Future<void> setMaxActiveTotal(int n) async => calls.add('maxActive $n');

  @override
  Future<void> setAdaptive(bool on) async => calls.add('adaptive $on');

  @override
  Future<void> setCategory(int id, String category) async => calls.add('category $id $category');

  @override
  Future<String> classify(String fileName, {String? contentType}) async {
    final ext = fileName.contains('.') ? fileName.split('.').last.toLowerCase() : '';
    return switch (ext) {
      'pdf' => 'documents',
      'mp4' || 'mkv' => 'video',
      '' || 'jpg' => 'general',
      _ => 'compressed',
    };
  }

  @override
  Future<List<QueueInfo>> queues() async => queuesList;

  @override
  Future<int> addQueue(String name, int maxActive) async {
    final id = queuesList.length + 1;
    queuesList = [...queuesList, QueueInfo(id: id, name: name, maxActive: maxActive, running: false)];
    return id;
  }

  @override
  Future<void> updateQueue(QueueInfo q) async {
    calls.add('queue ${q.id} running=${q.running}');
    queuesList = [for (final x in queuesList) x.id == q.id ? q : x];
  }

  @override
  Future<void> deleteQueue(int id) async => queuesList = queuesList.where((q) => q.id != id).toList();

  @override
  Future<void> moveToQueue(int id, int queueId) async => calls.add('move $id $queueId');

  @override
  Future<void> reorderQueue(int queueId, List<int> ids) async {
    calls.add('reorder $queueId ${ids.join(',')}');
    for (var i = 0; i < ids.length; i++) {
      final d = items[ids[i]]!;
      items[ids[i]] = make(d.id, state: d.state, done: d.downloaded, name: d.fileName, category: d.category, queueId: queueId, queuePos: i + 1);
    }
  }

  @override
  Future<List<String>> expandBatch(String pattern) async {
    final m = RegExp(r'\[(\d+)-(\d+)\]').firstMatch(pattern);
    if (m == null) return [pattern];
    final a = int.parse(m.group(1)!), b = int.parse(m.group(2)!);
    return [for (var i = a; i <= b; i++) pattern.replaceRange(m.start, m.end, '$i')];
  }

  @override
  Future<List<String>> expandWildcard(String pattern, String from, String to, int width) async => [pattern];

  @override
  Future<List<String>> findLinks(String text, {bool onlyKnownTypes = false}) async => RegExp(r'https?://\S+').allMatches(text).map((m) => m.group(0)!).toList();

  @override
  Future<List<ListItem>> parseList(String text) async => [for (final u in await findLinks(text)) ListItem(url: u)];

  @override
  Future<String> exportList(List<int> ids, String format) async => '';

  final stopCtl = StreamController<StopInfo>.broadcast();
  final clipCtl = StreamController<String>.broadcast();

  @override
  Stream<StopInfo> stopEvents() => stopCtl.stream;

  @override
  Stream<String> clipboardLinks() => clipCtl.stream;

  @override
  Future<void> stopClipboard() async {}

  final browserCtl = StreamController<BrowserRequest>.broadcast();
  String? browserConfig;
  String? ffmpegPath;
  MediaInfo media = const MediaInfo(
    kind: 'hls',
    variants: [
      MediaQuality(id: 'https://v.test/720p.m3u8', label: '720p · 2.5 Mbit/s', height: 720, bandwidth: 2500000),
      MediaQuality(id: 'https://v.test/360p.m3u8', label: '360p · 0.8 Mbit/s', height: 360, bandwidth: 800000),
    ],
    durationSecs: 95,
  );

  @override
  Future<MediaInfo> probeMedia(String url, {String? referer, String? cookie, String? userAgent}) async {
    calls.add('probeMedia $url');
    if (url.contains('drm')) throw Exception("this video is encrypted or protected (DRM); Falcon doesn't download protected streams");
    return media;
  }

  @override
  Stream<BrowserRequest> browserRequests() => browserCtl.stream;

  /// What the bridge answered: (token, accepted, stored).
  final answers = <(int, bool, bool)>[];

  /// False: every answer comes too late, as when the browser has already kept the download.
  bool answersInTime = true;

  @override
  Future<bool> answerBrowser(int token, {required bool accepted, bool stored = false, String? message}) async {
    answers.add((token, accepted, stored));
    return answersInTime;
  }

  String? problem;

  @override
  Future<String?> browserProblem() async => problem;

  @override
  Future<void> setBrowserConfig(String json) async => browserConfig = json;

  @override
  Future<void> setFfmpegPath(String path) async => ffmpegPath = path;

  @override
  Future<String?> ffmpegLocation() async => (ffmpegPath ?? '').isEmpty ? null : ffmpegPath;

  int lastSeen = 0;

  @override
  Future<int> browserLastSeen() async => lastSeen;

  @override
  Future<String?> getSetting(String key) async => settings[key];

  @override
  Future<void> setSetting(String key, String value) async => settings[key] = value;

  @override
  Future<int> diskFree(String path) async => 61 * 1024 * 1024 * 1024;
}
