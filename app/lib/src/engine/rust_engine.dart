import 'dart:async';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show Int64List;

import '../rust/api/falcon.dart' as rust;
import 'engine_api.dart';

/// EngineApi backed by the Rust engine through flutter_rust_bridge.
class RustEngine implements EngineApi {
  DownloadItem _map(rust.DownloadView v) => DownloadItem(
    id: v.id.toInt(),
    state: v.state,
    fileName: v.fileName,
    filePath: v.filePath,
    url: v.url,
    downloaded: v.downloaded.toInt(),
    total: v.total?.toInt(),
    speed: v.speed.toInt(),
    etaSecs: v.etaSecs?.toInt(),
    connections: v.connections,
    maxConnections: v.maxConnections,
    resumable: v.resumable,
    hasValidator: v.hasValidator,
    segments: [for (final s in v.segments) Segment(s.start.toInt(), s.end.toInt(), s.pos.toInt(), s.speed.toInt())],
    error: v.error,
    category: v.category,
    queueId: v.queueId.toInt(),
    queuePos: v.queuePos.toInt(),
    createdAt: v.createdAt.toInt(),
    completedAt: v.completedAt?.toInt(),
    speedLimit: v.speedLimit.toInt(),
    waitingForQuota: v.waitingForQuota,
    isMedia: v.isMedia,
  );

  rust.AddArgs _args(AddArgs a) => rust.AddArgs(
    url: a.url,
    dir: a.dir,
    fileName: a.fileName,
    connections: a.connections,
    checksum: a.checksum,
    start: a.start,
    category: a.category,
    queueId: a.queueId,
    speedLimit: BigInt.from(a.speedLimit),
    referer: a.referer,
    cookie: a.cookie,
    userAgent: a.userAgent,
    deferProbe: a.deferProbe,
    mediaKind: a.mediaKind,
    mediaVideo: a.mediaVideo,
    mediaAudio: a.mediaAudio,
  );

  @override
  Future<StartInfo> start({required String dbPath, required int connections}) async {
    final r = await rust.startEngine(dbPath: dbPath, connections: connections);
    return StartInfo(safe: r.safe, repaired: r.repaired);
  }

  @override
  Future<void> settingsApplied() => rust.settingsApplied();

  @override
  Future<void> startWentWell() => rust.startWentWell();

  @override
  Future<void> openPath(String path) => rust.openPath(path: path);

  @override
  Future<void> showInFolder(String path) => rust.showInFolder(path: path);

  @override
  Future<void> openPage(String url) => rust.openPage(url: url);

  @override
  Future<ProbeInfo> probe(String url, {String? referer, String? cookie, String? userAgent}) async {
    final p = await rust.probeUrl(url: url, referer: referer, cookie: cookie, userAgent: userAgent);
    return ProbeInfo(
      fileName: p.fileName,
      total: p.total?.toInt(),
      resumable: p.resumable,
      hasEtag: p.hasEtag,
      contentType: p.contentType,
      category: p.category,
    );
  }

  @override
  Future<int> add(AddArgs args) async => (await rust.addDownload(args: _args(args))).toInt();

  @override
  Future<(int, String?)> addMany(List<AddArgs> items) async {
    final r = await rust.addMany(items: items.map(_args).toList());
    return (r.$1, r.$2);
  }

  @override
  Future<void> pause(int id) => rust.pauseDownload(id: id);

  @override
  Future<void> resume(int id) => rust.resumeDownload(id: id);

  @override
  Future<void> pauseMany(List<int> ids) => rust.pauseDownloads(ids: _i64(ids));

  @override
  Future<void> resumeMany(List<int> ids) => rust.resumeDownloads(ids: _i64(ids));

  @override
  Future<void> pauseAll() => rust.pauseAll();

  @override
  Future<bool> hasUrl(String url) => rust.hasUrl(url: url);

  @override
  Future<void> enqueue(int id) => rust.enqueueDownload(id: id);

  @override
  Future<void> remove(int id, {bool deleteFile = false}) => rust.removeDownload(id: id, deleteFile: deleteFile);

  @override
  Future<void> refreshUrl(int id, String url) => rust.refreshDownloadUrl(id: id, url: url);

  @override
  Future<List<DownloadItem>> list() async => (await rust.listDownloads()).map(_map).toList();

  @override
  Stream<List<DownloadItem>> progress() => rust.watchProgress().map((b) => b.map(_map).toList());

  @override
  Future<void> shutdown() => rust.shutdownEngine();

  @override
  Future<void> setSpeedLimit(int bytesPerSec) => rust.setSpeedLimit(bytesPerSec: BigInt.from(bytesPerSec));

  @override
  Future<void> setDownloadSpeedLimit(int id, int bytesPerSec) => rust.setDownloadSpeedLimit(id: id, bytesPerSec: BigInt.from(bytesPerSec));

  @override
  Future<void> setHourlyQuota(int bytesPerHour) => rust.setHourlyQuota(bytesPerHour: BigInt.from(bytesPerHour));

  @override
  Future<QuotaInfo> quotaStatus() async {
    final q = await rust.quotaStatus();
    return QuotaInfo(limit: q.limit.toInt(), used: q.used.toInt(), resetsInSecs: q.resetsInSecs.toInt());
  }

  @override
  Future<void> setMaxActiveTotal(int n) => rust.setMaxActiveTotal(n: n);

  @override
  Future<void> setAdaptive(bool on) => rust.setAdaptive(on_: on);

  @override
  Future<void> setCategory(int id, String category) => rust.setCategory(id: id, category: category);

  @override
  Future<String> classify(String fileName, {String? contentType}) => rust.classifyFile(fileName: fileName, contentType: contentType);

  @override
  Future<List<QueueInfo>> queues() async => [
    for (final q in await rust.listQueues()) QueueInfo(id: q.id.toInt(), name: q.name, maxActive: q.maxActive, running: q.running),
  ];

  @override
  Future<int> addQueue(String name, int maxActive) async => (await rust.addQueue(name: name, maxActive: maxActive)).toInt();

  @override
  Future<void> updateQueue(QueueInfo q) => rust.updateQueue(id: q.id, name: q.name, maxActive: q.maxActive, running: q.running);

  @override
  Future<void> deleteQueue(int id) => rust.deleteQueue(id: id);

  @override
  Future<void> moveToQueue(int id, int queueId) => rust.moveToQueue(id: id, queueId: queueId);

  @override
  Future<void> reorderQueue(int queueId, List<int> ids) => rust.reorderQueue(queueId: queueId, ids: _i64(ids));

  @override
  Future<List<String>> expandBatch(String pattern) => rust.expandBatch(pattern: pattern);

  @override
  Future<List<String>> expandWildcard(String pattern, String from, String to, int width) =>
      rust.expandWildcard(pattern: pattern, from: from, to: to, width: width);

  @override
  Future<List<String>> findLinks(String text, {bool onlyKnownTypes = false}) => rust.findLinks(text: text, onlyKnownTypes: onlyKnownTypes);

  @override
  Future<List<ListItem>> parseList(String text) async => [
    for (final i in await rust.parseList(text: text))
      ListItem(url: i.url, fileName: i.fileName, referer: i.referer, userAgent: i.userAgent, cookie: i.cookie, category: i.category, sha256: i.sha256),
  ];

  @override
  Future<String> exportList(List<int> ids, String format) => rust.exportList(ids: _i64(ids), format: format);

  @override
  Stream<StopInfo> stopEvents() =>
      rust.watchEvents().map((e) => StopInfo(id: e.id.toInt(), state: e.state, fileName: e.fileName, filePath: e.filePath, error: e.error));

  @override
  Stream<String> clipboardLinks() => rust.watchClipboard(onlyKnownTypes: true);

  @override
  Future<void> stopClipboard() => rust.stopClipboardWatch();

  @override
  Future<MediaInfo> probeMedia(String url, {String? referer, String? cookie, String? userAgent}) async {
    final m = await rust.probeMedia(url: url, referer: referer, cookie: cookie, userAgent: userAgent);
    MediaQuality q(rust.MediaVariantView v) =>
        MediaQuality(id: v.id, label: v.label, height: v.height, bandwidth: v.bandwidth.toInt(), audio: v.audio, language: v.language);
    return MediaInfo(kind: m.kind, variants: [for (final v in m.variants) q(v)], audio: [for (final a in m.audio) q(a)], durationSecs: m.durationSecs);
  }

  @override
  Stream<BrowserRequest> browserRequests() => rust.startBrowserBridge().map((r) => BrowserRequest(r.kind, r.json, token: r.token.toInt()));

  @override
  Future<bool> answerBrowser(int token, {required bool accepted, bool stored = false, String? message}) =>
      rust.answerBrowser(token: token, accepted: accepted, stored: stored, message: message);

  @override
  Future<String?> browserProblem() => rust.browserBridgeProblem();

  @override
  Future<void> setBrowserConfig(String json) => rust.setBrowserConfig(json: json);

  @override
  Future<void> setFfmpegPath(String path) => rust.setFfmpegPath(path: path);

  @override
  Future<String?> ffmpegLocation() => rust.ffmpegLocation();

  @override
  Future<int> browserLastSeen() async => (await rust.browserLastSeen()).toInt();

  @override
  Future<String?> getSetting(String key) => rust.getSetting(key: key);

  @override
  Future<void> setSetting(String key, String value) => rust.setSetting(key: key, value: value);

  @override
  Future<int> diskFree(String path) async => (await rust.diskFree(path: path)).toInt();
}

Int64List _i64(List<int> ids) => Int64List.fromList(ids);
