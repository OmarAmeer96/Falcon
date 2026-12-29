import 'dart:convert';

/// M4 features: scheduler, proxies, saved logins, virus scan, ZIP preview, site grabber, updates.
abstract class AdvancedApi {
  Future<List<Schedule>> schedules();
  Future<int> saveSchedule(Schedule s);
  Future<void> deleteSchedule(int id);
  Future<void> startQueueNow(int queueId);
  Future<void> stopQueueNow(int queueId);
  Stream<ScheduleEvent> scheduleEvents();

  /// 'sleep', 'hibernate' or 'shutdown'.
  Future<void> systemAction(String action);

  Future<void> setProxy(Map<String, Object?> config);
  Future<String> proxyFor(String url);

  Future<List<LoginInfo>> logins();
  Future<void> saveLogin(String host, String user, String password);
  Future<void> removeLogin(String host);

  Future<void> setScan({required bool enabled, String? program, required String args});
  Future<bool> defenderAvailable();

  Future<List<ZipEntryInfo>> zipList(String url, {String? referer, String? cookie});
  Future<List<String>> zipExtract(String url, List<String> names, String dir, {String? referer, String? cookie});

  Future<List<GrabberProject>> grabberProjects();
  Future<int> saveGrabberProject(GrabberProject p);
  Future<void> deleteGrabberProject(int id);
  Future<void> startGrabber(int id);
  Future<void> stopGrabber(int id);
  Stream<GrabberEvent> grabberEvents();

  Future<void> setUpdateToken(String token);
  Future<bool> hasUpdateToken();
  Future<UpdateInfo?> checkUpdate(String current);
  Future<void> installUpdate(UpdateInfo info, String current);
}

/// Day bits: bit 0 = Monday … bit 6 = Sunday.
class Schedule {
  const Schedule({
    this.id = 0,
    required this.queueId,
    this.enabled = true,
    this.startMin,
    this.stopMin,
    this.days = 127,
    this.onceDate,
    this.afterDone = 'nothing',
    this.syncMinutes = 0,
    this.lastStart = 0,
    this.lastStop = 0,
    this.lastSync = 0,
  });
  final int id, queueId;
  final bool enabled;
  final int? startMin, stopMin;
  final int days;
  final String? onceDate;

  /// 'nothing', 'quit', 'sleep', 'hibernate' or 'shutdown'
  final String afterDone;
  final int syncMinutes, lastStart, lastStop, lastSync;

  Schedule copyWith({bool? enabled, int? Function()? startMin, int? Function()? stopMin, int? days, String? Function()? onceDate, String? afterDone, int? syncMinutes}) => Schedule(
    id: id,
    queueId: queueId,
    enabled: enabled ?? this.enabled,
    startMin: startMin != null ? startMin() : this.startMin,
    stopMin: stopMin != null ? stopMin() : this.stopMin,
    days: days ?? this.days,
    onceDate: onceDate != null ? onceDate() : this.onceDate,
    afterDone: afterDone ?? this.afterDone,
    syncMinutes: syncMinutes ?? this.syncMinutes,
    lastStart: lastStart,
    lastStop: lastStop,
    lastSync: lastSync,
  );

  Map<String, Object?> toJson() => {
    'id': id,
    'queue_id': queueId,
    'enabled': enabled,
    'start_min': startMin,
    'stop_min': stopMin,
    'days': days,
    'once_date': onceDate,
    'after_done': afterDone,
    'sync_minutes': syncMinutes,
    'last_start': lastStart,
    'last_stop': lastStop,
    'last_sync': lastSync,
  };

  factory Schedule.fromJson(Map<String, dynamic> j) => Schedule(
    id: j['id'] as int,
    queueId: j['queue_id'] as int,
    enabled: j['enabled'] as bool? ?? true,
    startMin: j['start_min'] as int?,
    stopMin: j['stop_min'] as int?,
    days: j['days'] as int? ?? 127,
    onceDate: j['once_date'] as String?,
    afterDone: j['after_done'] as String? ?? 'nothing',
    syncMinutes: j['sync_minutes'] as int? ?? 0,
    lastStart: j['last_start'] as int? ?? 0,
    lastStop: j['last_stop'] as int? ?? 0,
    lastSync: j['last_sync'] as int? ?? 0,
  );
}

class ScheduleEvent {
  const ScheduleEvent({required this.scheduleId, required this.queueId, required this.kind, required this.afterDone, this.checked = 0, this.changed = 0});
  final int scheduleId, queueId;

  /// 'started', 'stopped', 'finished' or 'synced'
  final String kind;
  final String afterDone;
  final int checked, changed;
  factory ScheduleEvent.fromJson(Map<String, dynamic> j) => ScheduleEvent(
    scheduleId: j['schedule_id'] as int,
    queueId: j['queue_id'] as int,
    kind: j['kind'] as String,
    afterDone: j['after_done'] as String? ?? 'nothing',
    checked: j['checked'] as int? ?? 0,
    changed: j['changed'] as int? ?? 0,
  );
}

class LoginInfo {
  const LoginInfo(this.host, this.user);
  final String host, user;
}

class ZipEntryInfo {
  const ZipEntryInfo({required this.name, required this.size, required this.compressed, this.isDir = false, this.encrypted = false});
  final String name;
  final int size, compressed;
  final bool isDir, encrypted;
}

class GrabberProject {
  const GrabberProject({
    this.id = 0,
    this.name = '',
    required this.startUrl,
    this.maxDepth = 2,
    this.sameSite = true,
    this.fileTypes = const [],
    this.exclude = const [],
    this.maxPages = 500,
    this.offlineCopy = false,
    required this.destDir,
    this.queueId = 1,
    this.delayMs = 250,
    this.repeatHours = 0,
    this.lastRun = 0,
  });
  final int id;
  final String name, startUrl;
  final int maxDepth;
  final bool sameSite;
  final List<String> fileTypes, exclude;
  final int maxPages;
  final bool offlineCopy;
  final String destDir;
  final int queueId, delayMs, repeatHours, lastRun;

  Map<String, Object?> toJson() => {
    'id': id,
    'name': name,
    'start_url': startUrl,
    'max_depth': maxDepth,
    'same_site': sameSite,
    'file_types': fileTypes,
    'exclude': exclude,
    'max_pages': maxPages,
    'offline_copy': offlineCopy,
    'dest_dir': destDir,
    'queue_id': queueId,
    'delay_ms': delayMs,
    'repeat_hours': repeatHours,
    'last_run': lastRun,
  };

  factory GrabberProject.fromJson(Map<String, dynamic> j) => GrabberProject(
    id: j['id'] as int? ?? 0,
    name: j['name'] as String? ?? '',
    startUrl: j['start_url'] as String? ?? '',
    maxDepth: j['max_depth'] as int? ?? 2,
    sameSite: j['same_site'] as bool? ?? true,
    fileTypes: [for (final e in (j['file_types'] as List? ?? const [])) e as String],
    exclude: [for (final e in (j['exclude'] as List? ?? const [])) e as String],
    maxPages: j['max_pages'] as int? ?? 500,
    offlineCopy: j['offline_copy'] as bool? ?? false,
    destDir: j['dest_dir'] as String? ?? '',
    queueId: j['queue_id'] as int? ?? 1,
    delayMs: j['delay_ms'] as int? ?? 250,
    repeatHours: j['repeat_hours'] as int? ?? 0,
    lastRun: j['last_run'] as int? ?? 0,
  );
}

class GrabberEvent {
  const GrabberEvent({required this.projectId, required this.state, this.pages = 0, this.files = 0, this.added = 0, this.skippedByRobots = 0, this.message});
  final int projectId;

  /// 'running', 'done', 'failed' or 'stopped'
  final String state;
  final int pages, files, added, skippedByRobots;
  final String? message;
  factory GrabberEvent.fromJson(Map<String, dynamic> j) => GrabberEvent(
    projectId: j['project_id'] as int,
    state: j['state'] as String,
    pages: j['pages'] as int? ?? 0,
    files: j['files'] as int? ?? 0,
    added: j['added'] as int? ?? 0,
    skippedByRobots: j['skipped_by_robots'] as int? ?? 0,
    message: j['message'] as String?,
  );
}

class UpdateInfo {
  const UpdateInfo({required this.version, required this.tag, this.notes = '', this.size = 0, this.installable = true, this.page = '', this.raw = '{}'});
  final String version, tag, notes;

  /// The release's page on GitHub.
  final String page;

  /// Falcon can check who made it, and so install it by itself.
  final bool installable;
  final int size;
  final String raw;
  factory UpdateInfo.fromJsonString(String s) {
    final j = jsonDecode(s) as Map<String, dynamic>;
    return UpdateInfo(version: j['version'] as String, tag: j['tag'] as String, notes: j['notes'] as String? ?? '', size: j['size'] as int? ?? 0, installable: j['installable'] == true, page: j['page'] as String? ?? '', raw: s);
  }
}

/// The version this build was made as (set by CI).
const appVersion = String.fromEnvironment('FALCON_VERSION', defaultValue: '0.4.2');
