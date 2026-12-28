import 'dart:async';

/// What the UI needs from the engine. The real one talks to Rust; tests use a fake.
/// What was unusual about this start.
class StartInfo {
  const StartInfo({this.safe = false, this.repaired, this.problem});

  /// A setting that could not be applied, such as the proxy: nothing runs until Falcon starts again.
  final String? problem;

  /// The last starts crashed or hung, so nothing starts by itself this time.
  final bool safe;

  /// The saved list was damaged: 'backup' (yesterday's copy is used) or 'empty' (there was none).
  final String? repaired;
}

abstract class EngineApi {
  Future<StartInfo> start({required String dbPath, required int connections});

  /// The limits and the proxy are set: what waits may start. Until then nothing does.
  Future<void> settingsApplied();

  /// Falcon has run well for a while (or closes properly): the next start is an ordinary one.
  Future<void> startWentWell();

  /// Opens a file with its program, or a folder.
  Future<void> openPath(String path);
  Future<void> showInFolder(String path);

  /// Opens an https page in the browser.
  Future<void> openPage(String url);
  Future<ProbeInfo> probe(String url, {String? referer, String? cookie, String? userAgent});
  Future<int> add(AddArgs args);

  /// Adds several at once; returns how many were added and the first error, if any.
  Future<(int, String?)> addMany(List<AddArgs> items);
  Future<void> pause(int id);
  Future<void> resume(int id);

  /// The same for many at once. The engine keeps to its limits; the rest wait their turn.
  Future<void> pauseMany(List<int> ids);
  Future<void> resumeMany(List<int> ids);
  Future<void> pauseAll();

  /// Whether this address is in the list already.
  Future<bool> hasUrl(String url);
  Future<void> enqueue(int id);
  Future<void> remove(int id, {bool deleteFile = false});
  Future<void> refreshUrl(int id, String url);
  Future<List<DownloadItem>> list();
  Stream<List<DownloadItem>> progress();
  Future<void> shutdown();

  Future<void> setSpeedLimit(int bytesPerSec);
  Future<void> setDownloadSpeedLimit(int id, int bytesPerSec);
  Future<void> setHourlyQuota(int bytesPerHour);
  Future<QuotaInfo> quotaStatus();
  Future<void> setMaxActiveTotal(int n);
  Future<void> setAdaptive(bool on);
  Future<void> setCategory(int id, String category);
  Future<String> classify(String fileName, {String? contentType});

  Future<List<QueueInfo>> queues();
  Future<int> addQueue(String name, int maxActive);
  Future<void> updateQueue(QueueInfo q);
  Future<void> deleteQueue(int id);
  Future<void> moveToQueue(int id, int queueId);
  Future<void> reorderQueue(int queueId, List<int> ids);

  Future<List<String>> expandBatch(String pattern);
  Future<List<String>> expandWildcard(String pattern, String from, String to, int width);
  Future<List<String>> findLinks(String text, {bool onlyKnownTypes = false});
  Future<List<ListItem>> parseList(String text);
  Future<String> exportList(List<int> ids, String format);

  /// One event per download that stops (completed, failed...): cheap, kept open in the tray.
  Stream<StopInfo> stopEvents();

  /// New download links copied to the clipboard (Windows).
  Stream<String> clipboardLinks();
  Future<void> stopClipboard();

  /// Qualities of a video playlist (HLS .m3u8 / DASH .mpd). Throws for protected or live video.
  Future<MediaInfo> probeMedia(String url, {String? referer, String? cookie, String? userAgent});

  /// Requests from the browser extension (through the native messaging host).
  Stream<BrowserRequest> browserRequests();

  /// Answers a [BrowserRequest]. The browser gives up its copy of a download only when it was
  /// [accepted], and forgets it only when it's also [stored] in Falcon's list. False when the answer
  /// came too late: the browser kept the download, so Falcon must drop it.
  Future<bool> answerBrowser(int token, {required bool accepted, bool stored = false, String? message});

  /// Why the browser can't reach Falcon right now, or null when all is well.
  Future<String?> browserProblem();

  /// The rules the extension follows (JSON), answered without waking the UI.
  Future<void> setBrowserConfig(String json);

  /// FFmpeg's file or folder ('' = look next to Falcon and on PATH).
  Future<void> setFfmpegPath(String path);
  Future<String?> ffmpegLocation();

  /// When the browser extension last talked to Falcon (seconds since 1970, 0 = never).
  Future<int> browserLastSeen();

  Future<String?> getSetting(String key);
  Future<void> setSetting(String key, String value);
  Future<int> diskFree(String path);
}

class AddArgs {
  const AddArgs({
    required this.url,
    required this.dir,
    this.fileName,
    this.connections = 16,
    this.checksum,
    this.start = true,
    this.category,
    this.queueId,
    this.speedLimit = 0,
    this.referer,
    this.cookie,
    this.userAgent,
    this.deferProbe = false,
    this.mediaKind,
    this.mediaVideo,
    this.mediaAudio,
  });
  final String url;
  final String dir;
  final String? fileName;
  final int connections;
  final String? checksum;
  final bool start;
  final String? category;
  final int? queueId;
  final int speedLimit;
  final String? referer;
  final String? cookie;
  final String? userAgent;
  final bool deferProbe;

  /// 'hls' or 'dash' for streaming video (then [url] is the playlist).
  final String? mediaKind;
  final String? mediaVideo;
  final String? mediaAudio;
}

class MediaQuality {
  const MediaQuality({required this.id, required this.label, this.height, this.bandwidth = 0, this.audio, this.language});
  final String id;
  final String label;
  final int? height;
  final int bandwidth;
  final String? audio;
  final String? language;
}

class MediaInfo {
  const MediaInfo({required this.kind, required this.variants, this.audio = const [], this.durationSecs});
  final String kind;
  final List<MediaQuality> variants;
  final List<MediaQuality> audio;
  final double? durationSecs;
}

class BrowserRequest {
  const BrowserRequest(this.kind, this.json, {this.token = 0});

  /// Goes back with [EngineApi.answerBrowser].
  final int token;

  /// 'download', 'links' or 'media'
  final String kind;
  final String json;
}

class StopInfo {
  const StopInfo({required this.id, required this.state, required this.fileName, required this.filePath, this.error});
  final int id;
  final String state;
  final String fileName;
  final String filePath;
  final String? error;
}

class ProbeInfo {
  const ProbeInfo({required this.fileName, this.total, required this.resumable, required this.hasEtag, this.contentType, required this.category});
  final String fileName;
  final int? total;
  final bool resumable;
  final bool hasEtag;
  final String? contentType;
  final String category;
}

class QueueInfo {
  const QueueInfo({required this.id, required this.name, required this.maxActive, required this.running});
  final int id;
  final String name;
  final int maxActive;
  final bool running;

  QueueInfo copyWith({String? name, int? maxActive, bool? running}) =>
      QueueInfo(id: id, name: name ?? this.name, maxActive: maxActive ?? this.maxActive, running: running ?? this.running);
}

class QuotaInfo {
  const QuotaInfo({required this.limit, required this.used, required this.resetsInSecs});
  final int limit;
  final int used;
  final int resetsInSecs;
}

class ListItem {
  const ListItem({required this.url, this.fileName, this.referer, this.userAgent, this.cookie, this.category, this.sha256});
  final String url;
  final String? fileName;
  final String? referer;
  final String? userAgent;
  final String? cookie;
  final String? category;
  final String? sha256;
}

class Segment {
  const Segment(this.start, this.end, this.pos, [this.speed = 0]);
  final int start;
  final int end;
  final int pos;
  final int speed;

  bool get done => pos >= end;
  double get fraction => end <= start ? 1 : ((pos - start) / (end - start)).clamp(0, 1);
}

/// One row of the download list (plain Dart values; the engine sends at most 5 batches a second).
class DownloadItem {
  const DownloadItem({
    required this.id,
    required this.state,
    required this.fileName,
    required this.filePath,
    this.url = '',
    required this.downloaded,
    required this.total,
    required this.speed,
    required this.etaSecs,
    required this.connections,
    this.maxConnections = 0,
    this.resumable = false,
    this.hasValidator = false,
    required this.segments,
    required this.error,
    this.category = 'general',
    this.queueId = 1,
    this.queuePos = 0,
    this.createdAt = 0,
    this.completedAt,
    this.speedLimit = 0,
    this.waitingForQuota = false,
    this.isMedia = false,
  });

  final int id;
  final String state;
  final String fileName;
  final String filePath;
  final String url;
  final int downloaded;
  final int? total;
  final int speed;
  final int? etaSecs;
  final int connections;
  final int maxConnections;
  final bool resumable;
  final bool hasValidator;
  final List<Segment> segments;
  final String? error;
  final String category;
  final int queueId;
  final int queuePos;

  /// Seconds since 1970 (UTC).
  final int createdAt;
  final int? completedAt;
  final int speedLimit;
  final bool waitingForQuota;
  final bool isMedia;

  double? get fraction => (total == null || total == 0) ? (state == 'completed' ? 1 : null) : (downloaded / total!).clamp(0, 1);
  bool get isActive => state == 'downloading' || state == 'verifying';
  bool get isFinished => state == 'completed' || state == 'checksum_mismatch';
  bool get isFailed => const {'failed', 'needs_new_address', 'remote_changed', 'disk_full', 'checksum_mismatch'}.contains(state);
  bool get canResume => !isActive && !isFinished;

  String get host {
    final u = Uri.tryParse(url);
    return (u == null || u.host.isEmpty) ? '' : u.host;
  }

  String get folder {
    final i = filePath.lastIndexOf(RegExp(r'[\\/]'));
    return i < 0 ? '' : filePath.substring(0, i);
  }
}
