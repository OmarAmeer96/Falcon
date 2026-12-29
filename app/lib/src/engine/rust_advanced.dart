import 'dart:convert';

import '../rust/api/advanced.dart' as rust;
import 'advanced_api.dart';

class RustAdvanced implements AdvancedApi {
  @override
  Future<List<Schedule>> schedules() async => [for (final j in jsonDecode(await rust.listSchedules()) as List) Schedule.fromJson(j as Map<String, dynamic>)];
  @override
  Future<int> saveSchedule(Schedule s) async => (await rust.saveSchedule(json: jsonEncode(s.toJson()))).toInt();
  @override
  Future<void> deleteSchedule(int id) => rust.deleteSchedule(id: id);
  @override
  Future<void> startQueueNow(int queueId) => rust.startQueueNow(queueId: queueId);
  @override
  Future<void> stopQueueNow(int queueId) => rust.stopQueueNow(queueId: queueId);
  @override
  Stream<ScheduleEvent> scheduleEvents() => rust.watchScheduleEvents().map((s) => ScheduleEvent.fromJson(jsonDecode(s) as Map<String, dynamic>));
  @override
  Future<void> systemAction(String action) => rust.systemAction(action: action);
  @override
  Future<void> setProxy(Map<String, Object?> config) => rust.setProxy(json: jsonEncode(config));
  @override
  Future<String> proxyFor(String url) => rust.proxyFor(url: url);
  @override
  Future<List<LoginInfo>> logins() async => [for (final l in await rust.listLogins()) LoginInfo(l.host, l.user)];
  @override
  Future<void> saveLogin(String host, String user, String password) => rust.saveLogin(host: host, user: user, password: password);
  @override
  Future<void> removeLogin(String host) => rust.removeLogin(host: host);
  @override
  Future<void> setScan({required bool enabled, String? program, required String args}) => rust.setScan(enabled: enabled, program: program, args: args);
  @override
  Future<bool> defenderAvailable() => rust.defenderAvailable();
  @override
  Future<List<ZipEntryInfo>> zipList(String url, {String? referer, String? cookie}) async => [
    for (final e in await rust.zipList(url: url, referer: referer, cookie: cookie))
      ZipEntryInfo(name: e.name, size: e.size.toInt(), compressed: e.compressed.toInt(), isDir: e.isDir, encrypted: e.encrypted),
  ];
  @override
  Future<List<String>> zipExtract(String url, List<String> names, String dir, {String? referer, String? cookie}) =>
      rust.zipExtract(url: url, referer: referer, cookie: cookie, names: names, dir: dir);
  @override
  Future<List<GrabberProject>> grabberProjects() async => [
    for (final j in jsonDecode(await rust.listGrabberProjects()) as List) GrabberProject.fromJson(j as Map<String, dynamic>),
  ];
  @override
  Future<int> saveGrabberProject(GrabberProject p) async => (await rust.saveGrabberProject(json: jsonEncode(p.toJson()))).toInt();
  @override
  Future<void> deleteGrabberProject(int id) => rust.deleteGrabberProject(id: id);
  @override
  Future<void> startGrabber(int id) => rust.startGrabber(id: id);
  @override
  Future<void> stopGrabber(int id) => rust.stopGrabber(id: id);
  @override
  Stream<GrabberEvent> grabberEvents() => rust.watchGrabberEvents().map((s) => GrabberEvent.fromJson(jsonDecode(s) as Map<String, dynamic>));
  @override
  Future<void> setUpdateToken(String token) => rust.setUpdateToken(token: token);
  @override
  Future<bool> hasUpdateToken() => rust.hasUpdateToken();
  @override
  Future<UpdateInfo?> checkUpdate(String current) async {
    final s = await rust.checkUpdate(current: current);
    return s == null ? null : UpdateInfo.fromJsonString(s);
  }

  @override
  Future<void> installUpdate(UpdateInfo info, String current) => rust.installUpdate(json: info.raw, current: current);
}
