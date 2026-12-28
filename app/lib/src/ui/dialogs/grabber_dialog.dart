import 'dart:async';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../engine/advanced_api.dart';
import '../../engine/providers.dart';
import '../theme.dart';
import '../widgets.dart';
import 'dialog_frame.dart';

/// The latest grabber event of each project, kept while the app runs.
class GrabberStatus extends Notifier<Map<int, GrabberEvent>> {
  StreamSubscription<GrabberEvent>? _sub;
  @override
  Map<int, GrabberEvent> build() {
    final adv = ref.watch(advancedProvider);
    _sub?.cancel();
    _sub = adv?.grabberEvents().listen((e) => state = {...state, e.projectId: e});
    ref.onDispose(() => _sub?.cancel());
    return const {};
  }
}

final grabberStatusProvider = NotifierProvider<GrabberStatus, Map<int, GrabberEvent>>(GrabberStatus.new);

Future<void> showGrabberDialog(BuildContext context) => showDialog<void>(context: context, builder: (_) => const GrabberDialog());

/// Site grabber projects: run, stop, edit, remove.
class GrabberDialog extends ConsumerStatefulWidget {
  const GrabberDialog({super.key});
  @override
  ConsumerState<GrabberDialog> createState() => _GrabberDialogState();
}

class _GrabberDialogState extends ConsumerState<GrabberDialog> {
  List<GrabberProject> _projects = const [];
  AdvancedApi get _adv => ref.read(advancedProvider)!;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    final p = await _adv.grabberProjects();
    if (mounted) setState(() => _projects = p);
  }

  /// What went wrong is shown, not lost.
  Future<void> _do(Future<void> Function() what) async {
    try {
      await what();
    } catch (e) {
      if (mounted) toast(context, '$e'.replaceFirst('Exception: ', ''), error: true);
    }
  }

  Future<void> _edit([GrabberProject? p]) async {
    final saved = await showGrabberEditor(context, ref, project: p);
    if (saved) await _load();
  }

  String _status(BuildContext context, GrabberProject p, GrabberEvent? e) {
    final l = context.l;
    if (e != null) {
      return switch (e.state) {
        'running' => l.grabberRunning(e.pages, e.files),
        'failed' => l.grabberFailed(e.message ?? ''),
        'stopped' => l.grabberFailed(l.grabberStop),
        _ => l.grabberDone(e.added, e.pages),
      };
    }
    if (p.lastRun == 0) return l.grabberNever;
    final d = DateTime.fromMillisecondsSinceEpoch(p.lastRun * 1000);
    return l.grabberLastRun('${MaterialLocalizations.of(context).formatShortDate(d)} ${TimeOfDay.fromDateTime(d).format(context)}');
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final status = ref.watch(grabberStatusProvider);
    return DialogFrame(
      title: l.grabberTitle,
      maxWidth: 720,
      body: _projects.isEmpty
          ? Padding(padding: const EdgeInsets.symmetric(vertical: 24), child: Text(l.grabberEmpty, key: const Key('grabber-empty'), style: ui(13.5, c.muted)))
          : ListView(
              shrinkWrap: true,
              children: [
                for (final p in _projects)
                  Container(
                    key: Key('grabber-project-${p.id}'),
                    padding: const EdgeInsets.symmetric(vertical: 10),
                    decoration: BoxDecoration(border: Border(bottom: BorderSide(color: c.line))),
                    child: Row(
                      children: [
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(p.name.isEmpty ? p.startUrl : p.name, style: ui(13.5, c.text, weight: FontWeight.w500), maxLines: 1, overflow: TextOverflow.ellipsis),
                              const SizedBox(height: 2),
                              Text(p.startUrl, style: mono(12, c.muted), maxLines: 1, overflow: TextOverflow.ellipsis),
                              const SizedBox(height: 2),
                              Text(_status(context, p, status[p.id]), key: Key('grabber-status-${p.id}'), style: ui(12, status[p.id]?.state == 'failed' ? c.danger : c.muted)),
                            ],
                          ),
                        ),
                        if (status[p.id]?.state == 'running')
                          FButton(compact: true, label: l.grabberStop, onPressed: () => _do(() => _adv.stopGrabber(p.id)))
                        else
                          FButton(key: Key('grabber-run-${p.id}'), compact: true, primary: true, label: l.grabberRun, onPressed: () => _do(() => _adv.startGrabber(p.id))),
                        const SizedBox(width: 6),
                        FButton(compact: true, label: l.grabberEdit, onPressed: () => _edit(p)),
                        IconButton(
                          tooltip: l.delete,
                          onPressed: () => _do(() async {
                            await _adv.deleteGrabberProject(p.id);
                            await _load();
                          }),
                          icon: Icon(Icons.delete_outline_rounded, size: 18, color: c.muted),
                        ),
                      ],
                    ),
                  ),
              ],
            ),
      actions: [
        const Spacer(),
        FButton(key: const Key('grabber-new'), icon: Icons.add_rounded, label: l.grabberNew, primary: true, onPressed: () => _edit()),
      ],
    );
  }
}

/// New or edited project. Returns true when saved.
Future<bool> showGrabberEditor(BuildContext context, WidgetRef ref, {GrabberProject? project}) async {
  final l = context.l;
  final s = ref.read(settingsProvider);
  final p0 = project ?? GrabberProject(startUrl: '', destDir: s.downloadDir, fileTypes: const ['pdf', 'zip']);
  final name = TextEditingController(text: p0.name);
  final start = TextEditingController(text: p0.startUrl);
  final types = TextEditingController(text: p0.fileTypes.join(' '));
  final exclude = TextEditingController(text: p0.exclude.join(' '));
  final pages = TextEditingController(text: '${p0.maxPages}');
  var depth = p0.maxDepth;
  var sameSite = p0.sameSite;
  var offline = p0.offlineCopy;
  var dir = p0.destDir;
  var repeat = const [0, 6, 24, 168].contains(p0.repeatHours) ? p0.repeatHours : 0;
  var queueId = p0.queueId;
  String? error;
  final queues = ref.read(queuesProvider);
  final ok = await showDialog<bool>(
    context: context,
    builder: (ctx) => StatefulBuilder(
      builder: (ctx, set) {
        final c = ctx.fc;
        return DialogFrame(
          title: project == null ? l.grabberNew : l.grabberEdit,
          maxWidth: 620,
          body: SingleChildScrollView(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                fieldLabel(ctx, l.gStart),
                TextField(key: const Key('g-start'), controller: start, autofocus: true, style: mono(13, c.text), decoration: const InputDecoration(hintText: 'https://')),
                fieldLabel(ctx, l.gName),
                TextField(key: const Key('g-name'), controller: name, style: ui(13.5, c.text)),
                fieldLabel(ctx, l.gTypes),
                TextField(key: const Key('g-types'), controller: types, style: mono(13, c.text), decoration: InputDecoration(hintText: l.gTypesHint)),
                const SizedBox(height: 8),
                Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [Text(l.gDepth, style: ui(13.5, c.text)), Text(l.gDepthSub, style: ui(12, c.muted))],
                      ),
                    ),
                    IconButton(onPressed: depth > 0 ? () => set(() => depth--) : null, icon: const Icon(Icons.remove_rounded, size: 18)),
                    SizedBox(width: 32, child: Text('$depth', key: const Key('g-depth'), textAlign: TextAlign.center, style: mono(13.5, c.text))),
                    IconButton(onPressed: depth < 6 ? () => set(() => depth++) : null, icon: const Icon(Icons.add_rounded, size: 18)),
                  ],
                ),
                SwitchListTile(contentPadding: EdgeInsets.zero, title: Text(l.gSameSite, style: ui(13.5, c.text)), value: sameSite, onChanged: (v) => set(() => sameSite = v)),
                SwitchListTile(key: const Key('g-offline'), contentPadding: EdgeInsets.zero, title: Text(l.gOffline, style: ui(13.5, c.text)), value: offline, onChanged: (v) => set(() => offline = v)),
                fieldLabel(ctx, l.gExclude),
                TextField(controller: exclude, style: mono(13, c.text)),
                fieldLabel(ctx, l.gMaxPages),
                SizedBox(width: 140, child: TextField(controller: pages, keyboardType: TextInputType.number, style: mono(13, c.text))),
                fieldLabel(ctx, l.folder),
                Row(
                  children: [
                    Expanded(child: Text(dir, style: mono(12.5, c.text), maxLines: 1, overflow: TextOverflow.ellipsis)),
                    FButton(
                      compact: true,
                      label: l.browse,
                      onPressed: () async {
                        final d = await getDirectoryPath(initialDirectory: dir);
                        if (d != null) set(() => dir = d);
                      },
                    ),
                  ],
                ),
                Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          fieldLabel(ctx, l.queue),
                          DropdownButtonFormField<int>(
                            initialValue: queues.any((q) => q.id == queueId) ? queueId : null,
                            items: [for (final q in queues) DropdownMenuItem(value: q.id, child: Text(q.name, style: ui(13.5, c.text)))],
                            onChanged: (v) => set(() => queueId = v ?? 1),
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(width: 16),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          fieldLabel(ctx, l.gRepeat),
                          DropdownButtonFormField<int>(
                            initialValue: repeat,
                            items: [
                              for (final (v, t) in [(0, l.repeatNever), (6, l.repeat6h), (24, l.repeatDaily), (168, l.repeatWeekly)])
                                DropdownMenuItem(value: v, child: Text(t, style: ui(13.5, c.text))),
                            ],
                            onChanged: (v) => set(() => repeat = v ?? 0),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 12),
                Text(l.gRobotsNote, style: ui(12, c.muted)),
                if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: ui(12.5, c.danger))),
              ],
            ),
          ),
          actions: [
            const Spacer(),
            FButton(label: l.cancel, onPressed: () => Navigator.pop(ctx, false)),
            const SizedBox(width: 8),
            FButton(
              key: const Key('g-save'),
              label: l.save,
              primary: true,
              onPressed: () async {
                final u = Uri.tryParse(start.text.trim());
                if (u == null || !(u.scheme == 'http' || u.scheme == 'https') || u.host.isEmpty) {
                  set(() => error = l.gStart);
                  return;
                }
                List<String> words(String t) => [for (final w in t.split(RegExp(r'[\s,;]+'))) if (w.trim().isNotEmpty) w.trim().replaceFirst(RegExp(r'^\.'), '')];
                final p = GrabberProject(
                  id: p0.id,
                  name: name.text.trim().isEmpty ? u.host : name.text.trim(),
                  startUrl: start.text.trim(),
                  maxDepth: depth,
                  sameSite: sameSite,
                  fileTypes: words(types.text),
                  exclude: words(exclude.text),
                  maxPages: (int.tryParse(pages.text.trim()) ?? 500).clamp(1, 100000),
                  offlineCopy: offline,
                  destDir: dir,
                  queueId: queueId,
                  delayMs: p0.delayMs,
                  repeatHours: repeat,
                  lastRun: p0.lastRun,
                );
                try {
                  await ref.read(advancedProvider)!.saveGrabberProject(p);
                  if (ctx.mounted) Navigator.pop(ctx, true);
                } catch (e) {
                  set(() => error = '$e');
                }
              },
            ),
          ],
        );
      },
    ),
  );
  return ok == true;
}
