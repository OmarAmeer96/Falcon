import 'dart:async';

/// What the UI needs from the engine. The real one talks to Rust; tests use a fake.
abstract class EngineApi {
  Future<void> start({required String dbPath, required int connections});
  Future<int> add(String url, String dir, {int connections = 16, String? sha256});
  Future<void> pause(int id);
  Future<void> resume(int id);
  Future<void> remove(int id, {bool deleteFile = false});
  Future<void> refreshUrl(int id, String url);
  Future<List<DownloadItem>> list();
  Stream<List<DownloadItem>> progress();
  Future<void> shutdown();
}

class Segment {
  const Segment(this.start, this.end, this.pos);
  final int start;
  final int end;
  final int pos;
}

/// One row of the download list (plain Dart values; the engine sends at most 5 batches a second).
class DownloadItem {
  const DownloadItem({
    required this.id,
    required this.state,
    required this.fileName,
    required this.filePath,
    required this.downloaded,
    required this.total,
    required this.speed,
    required this.etaSecs,
    required this.connections,
    required this.segments,
    required this.error,
  });

  final int id;
  final String state;
  final String fileName;
  final String filePath;
  final int downloaded;
  final int? total;
  final int speed;
  final int? etaSecs;
  final int connections;
  final List<Segment> segments;
  final String? error;

  double? get fraction => (total == null || total == 0) ? null : downloaded / total!;
  bool get isActive => state == 'downloading' || state == 'verifying';
}
