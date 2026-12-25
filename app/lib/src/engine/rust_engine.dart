import 'dart:async';

import '../rust/api/falcon.dart' as rust;
import 'engine_api.dart';

/// EngineApi backed by the Rust engine through flutter_rust_bridge.
class RustEngine implements EngineApi {
  DownloadItem _map(rust.DownloadView v) => DownloadItem(
        id: v.id.toInt(),
        state: v.state,
        fileName: v.fileName,
        filePath: v.filePath,
        downloaded: v.downloaded.toInt(),
        total: v.total?.toInt(),
        speed: v.speed.toInt(),
        etaSecs: v.etaSecs?.toInt(),
        connections: v.connections,
        segments: [for (final s in v.segments) Segment(s.start.toInt(), s.end.toInt(), s.pos.toInt())],
        error: v.error,
      );

  @override
  Future<void> start({required String dbPath, required int connections}) => rust.startEngine(dbPath: dbPath, connections: connections);

  @override
  Future<int> add(String url, String dir, {int connections = 16, String? sha256}) async =>
      (await rust.addDownload(url: url, dir: dir, connections: connections, sha256: sha256)).toInt();

  @override
  Future<void> pause(int id) => rust.pauseDownload(id: id);

  @override
  Future<void> resume(int id) => rust.resumeDownload(id: id);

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
}
