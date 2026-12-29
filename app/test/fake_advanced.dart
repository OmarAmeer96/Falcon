import 'dart:async';

import 'package:falcon/src/engine/advanced_api.dart';

class FakeAdvanced implements AdvancedApi {
  final calls = <String>[];
  final scheduleCtl = StreamController<ScheduleEvent>.broadcast();
  final grabberCtl = StreamController<GrabberEvent>.broadcast();
  final scheduleList = <Schedule>[];
  final projects = <GrabberProject>[];
  final loginList = <LoginInfo>[];
  Map<String, Object?>? proxy;
  String? token;
  UpdateInfo? update;
  List<ZipEntryInfo> zip = const [
    ZipEntryInfo(name: 'docs/readme.txt', size: 1200, compressed: 600),
    ZipEntryInfo(name: 'docs/', size: 0, compressed: 0, isDir: true),
    ZipEntryInfo(name: 'bin/tool.exe', size: 5000000, compressed: 2000000),
    ZipEntryInfo(name: 'secret.bin', size: 10, compressed: 10, encrypted: true),
  ];

  @override
  Future<List<Schedule>> schedules() async => List.of(scheduleList);
  @override
  Future<int> saveSchedule(Schedule s) async {
    calls.add('saveSchedule ${s.queueId} ${s.startMin} ${s.stopMin} ${s.days} ${s.afterDone} ${s.syncMinutes}');
    final id = s.id > 0 ? s.id : scheduleList.length + 1;
    scheduleList.removeWhere((x) => x.id == id);
    scheduleList.add(Schedule.fromJson({...s.toJson(), 'id': id}));
    return id;
  }

  @override
  Future<void> deleteSchedule(int id) async => scheduleList.removeWhere((s) => s.id == id);
  @override
  Future<void> startQueueNow(int queueId) async => calls.add('startQueueNow $queueId');
  @override
  Future<void> stopQueueNow(int queueId) async => calls.add('stopQueueNow $queueId');
  @override
  Stream<ScheduleEvent> scheduleEvents() => scheduleCtl.stream;
  @override
  Future<void> systemAction(String action) async => calls.add('system $action');
  @override
  Future<void> setProxy(Map<String, Object?> config) async {
    proxy = config;
    calls.add('setProxy ${config['mode']}');
  }

  @override
  Future<String> proxyFor(String url) async => proxy?['mode'] == 'manual' ? (proxy!['http'] as String? ?? 'direct') : 'direct';
  @override
  Future<List<LoginInfo>> logins() async => List.of(loginList);
  @override
  Future<void> saveLogin(String host, String user, String password) async {
    calls.add('saveLogin $host $user');
    loginList.add(LoginInfo(host, user));
  }

  @override
  Future<void> removeLogin(String host) async => loginList.removeWhere((l) => l.host == host);
  @override
  Future<void> setScan({required bool enabled, String? program, required String args}) async => calls.add('setScan $enabled ${program ?? 'defender'}');
  @override
  Future<bool> defenderAvailable() async => true;
  @override
  Future<List<ZipEntryInfo>> zipList(String url, {String? referer, String? cookie}) async {
    calls.add('zipList $url');
    return zip;
  }

  @override
  Future<List<String>> zipExtract(String url, List<String> names, String dir, {String? referer, String? cookie}) async {
    calls.add('zipExtract ${names.join(',')} -> $dir');
    return [for (final n in names) '$dir/$n'];
  }

  @override
  Future<List<GrabberProject>> grabberProjects() async => List.of(projects);
  @override
  Future<int> saveGrabberProject(GrabberProject p) async {
    final id = p.id > 0 ? p.id : projects.length + 1;
    projects.removeWhere((x) => x.id == id);
    projects.add(GrabberProject.fromJson({...p.toJson(), 'id': id}));
    calls.add('saveGrabber ${p.startUrl} depth=${p.maxDepth} types=${p.fileTypes.join(' ')} offline=${p.offlineCopy}');
    return id;
  }

  @override
  Future<void> deleteGrabberProject(int id) async => projects.removeWhere((p) => p.id == id);
  @override
  Future<void> startGrabber(int id) async {
    calls.add('startGrabber $id');
    grabberCtl.add(GrabberEvent(projectId: id, state: 'running', pages: 3, files: 2));
  }

  @override
  Future<void> stopGrabber(int id) async => calls.add('stopGrabber $id');
  @override
  Stream<GrabberEvent> grabberEvents() => grabberCtl.stream;
  @override
  Future<void> setUpdateToken(String t) async => token = t.isEmpty ? null : t;
  @override
  Future<bool> hasUpdateToken() async => token != null;
  @override
  Future<UpdateInfo?> checkUpdate(String current) async {
    calls.add('checkUpdate $current');
    return update;
  }

  @override
  Future<void> installUpdate(UpdateInfo info, String current) async => calls.add('installUpdate ${info.tag}');
}
