import 'dart:io';

import 'package:file_selector/file_selector.dart' as fs;
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../engine/engine_api.dart';
import '../engine/providers.dart';
import 'dialogs/batch_dialog.dart';
import 'dialogs/new_download_dialog.dart';
import 'theme.dart';
import 'widgets.dart';

/// Commands shared by the toolbar, the right-click menu and keyboard shortcuts.
class FalconActions {
  FalconActions(this.ref, this.context);
  final WidgetRef ref;
  final BuildContext context;

  EngineApi get engine => ref.read(engineProvider);
  Map<int, DownloadItem> get all => ref.read(downloadsProvider);
  List<DownloadItem> get selected {
    final ids = ref.read(selectionProvider).ids;
    return [
      for (final id in ids)
        if (all[id] != null) all[id]!,
    ];
  }

  Future<void> _guard(Future<void> Function() f) async {
    try {
      await f();
    } catch (e) {
      if (context.mounted) toast(context, '$e', error: true);
    }
  }

  Future<void> newDownload({String? url}) => showNewDownloadDialog(context, ref, initialUrl: url);
  Future<void> batch() => showBatchDialog(context, ref);

  Future<void> resume() => _guard(() async {
    await engine.resumeMany([for (final d in selected) if (d.canResume && d.state != 'needs_new_address') d.id]);
  });

  Future<void> pause() => _guard(() async {
    await engine.pauseMany([for (final d in selected) if (d.isActive || d.state == 'queued') d.id]);
  });

  Future<void> stopAll() => _guard(() async {
    // stop the queues too, so they don't start the next ones
    for (final q in ref.read(queuesProvider).where((q) => q.running)) {
      await ref.read(queuesProvider.notifier).save(q.copyWith(running: false));
    }
    await engine.pauseMany([for (final d in all.values) if (d.isActive) d.id]);
  });

  Future<void> enqueue() => _guard(() async {
    for (final d in selected.where((d) => d.canResume)) {
      await engine.enqueue(d.id);
    }
  });

  Future<void> delete() async {
    final items = selected;
    if (items.isEmpty) return;
    final l = context.l;
    var withFiles = false;
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, set) {
          final c = ctx.fc;
          return AlertDialog(
            title: Text(
              items.length == 1 ? l.deleteOneTitle(items.first.fileName) : l.deleteManyTitle(items.length),
              style: ui(16, c.text, weight: FontWeight.w600),
            ),
            content: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(l.deleteBody, style: ui(13.5, c.muted)),
                const SizedBox(height: 12),
                CheckboxListTile(
                  key: const Key('delete-files'),
                  contentPadding: EdgeInsets.zero,
                  controlAffinity: ListTileControlAffinity.leading,
                  value: withFiles,
                  onChanged: (v) => set(() => withFiles = v ?? false),
                  title: Text(l.deleteFilesToo, style: ui(13.5, c.text)),
                ),
              ],
            ),
            actions: [
              FButton(label: l.cancel, onPressed: () => Navigator.pop(ctx, false)),
              FButton(key: const Key('delete-confirm'), label: l.delete, primary: true, danger: true, onPressed: () => Navigator.pop(ctx, true)),
            ],
          );
        },
      ),
    );
    if (ok != true) return;
    await _guard(() async {
      final ids = [for (final d in items) d.id];
      Object? failed;
      for (final id in ids) {
        try {
          await engine.remove(id, deleteFile: withFiles);
        } catch (e) {
          failed ??= e; // one file that is open somewhere doesn't keep the others
        }
      }
      ref.read(selectionProvider.notifier).drop(ids);
      if (failed == null) {
        ref.read(downloadsProvider.notifier).removeLocal(ids);
      } else {
        await ref.read(downloadsProvider.notifier).reload();
        throw failed;
      }
    });
  }

  Future<void> setQueueRunning(bool running) => _guard(() async {
    final view = ref.read(viewProvider);
    final queues = ref.read(queuesProvider);
    final target = view is QueueView ? queues.where((q) => q.id == view.id) : queues.where((q) => q.id == 1);
    for (final q in target) {
      await ref.read(queuesProvider.notifier).save(q.copyWith(running: running));
    }
  });

  Future<void> moveToQueue(int queueId) => _guard(() async {
    for (final d in selected) {
      await engine.moveToQueue(d.id, queueId);
    }
    await ref.read(downloadsProvider.notifier).reload();
  });

  Future<void> setCategory(String key) => _guard(() async {
    for (final d in selected) {
      await engine.setCategory(d.id, key);
    }
    await ref.read(downloadsProvider.notifier).reload();
  });

  void openInShell(String path) => _guard(() => engine.openPath(path));

  void openFile(DownloadItem d) => _guard(() => engine.openPath(d.filePath));

  void openFolder(DownloadItem d) => _guard(() => d.isFinished ? engine.showInFolder(d.filePath) : engine.openPath(d.folder));

  Future<void> refreshLink(DownloadItem d) async {
    final l = context.l;
    final ctl = TextEditingController();
    final url = await showDialog<String>(
      context: context,
      builder: (ctx) {
        final c = ctx.fc;
        return AlertDialog(
          title: Text(l.refreshTitle, style: ui(16, c.text, weight: FontWeight.w600)),
          content: SizedBox(
            width: 480,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(l.refreshBody(d.fileName), style: ui(13.5, c.muted)),
                const SizedBox(height: 12),
                TextField(
                  key: const Key('refresh-url'),
                  controller: ctl,
                  autofocus: true,
                  style: mono(13, c.text),
                  decoration: InputDecoration(hintText: l.addressHint),
                ),
              ],
            ),
          ),
          actions: [
            FButton(label: l.cancel, onPressed: () => Navigator.pop(ctx)),
            FButton(key: const Key('refresh-ok'), label: l.refreshContinue, primary: true, onPressed: () => Navigator.pop(ctx, ctl.text.trim())),
          ],
        );
      },
    );
    if (url == null || url.isEmpty) return;
    await _guard(() => engine.refreshUrl(d.id, url));
  }

  Future<void> setDownloadLimit(DownloadItem d) async {
    final l = context.l;
    final ctl = TextEditingController(text: d.speedLimit > 0 ? '${d.speedLimit ~/ 1024}' : '');
    final v = await showDialog<int>(
      context: context,
      builder: (ctx) {
        final c = ctx.fc;
        return AlertDialog(
          title: Text(l.limitThisTitle, style: ui(16, c.text, weight: FontWeight.w600)),
          content: SizedBox(
            width: 360,
            child: TextField(
              controller: ctl,
              autofocus: true,
              keyboardType: TextInputType.number,
              style: mono(13, c.text),
              decoration: InputDecoration(suffixText: 'KB/s', hintText: l.noLimit),
            ),
          ),
          actions: [
            FButton(label: l.removeLimit, onPressed: () => Navigator.pop(ctx, 0)),
            FButton(label: l.save, primary: true, onPressed: () => Navigator.pop(ctx, (int.tryParse(ctl.text.trim()) ?? 0) * 1024)),
          ],
        );
      },
    );
    if (v == null) return;
    await _guard(() async {
      await engine.setDownloadSpeedLimit(d.id, v);
      await ref.read(downloadsProvider.notifier).reload();
    });
  }

  Future<void> copyAddress(DownloadItem d) async {
    await Clipboard.setData(ClipboardData(text: d.url));
  }

  Future<void> importList() async {
    final l = context.l;
    final f = await fs.openFile(
      acceptedTypeGroups: [
        fs.XTypeGroup(label: l.importTypes, extensions: const ['txt', 'json', 'ef2', 'lst']),
      ],
    );
    if (f == null) return;
    await _guard(() async {
      final text = await f.readAsString();
      final items = await engine.parseList(text);
      if (!context.mounted) return;
      if (items.isEmpty) {
        toast(context, l.importNone);
        return;
      }
      final settings = ref.read(settingsProvider);
      final args = <AddArgs>[];
      for (final i in items) {
        final cat = i.category ?? await engine.classify(i.fileName ?? Uri.tryParse(i.url)?.pathSegments.lastOrNull ?? '');
        args.add(
          AddArgs(
            url: i.url,
            dir: settings.folderFor(cat, _folderName(cat)),
            fileName: i.fileName,
            connections: settings.connections,
            checksum: i.sha256,
            start: false,
            category: cat,
            referer: i.referer,
            cookie: i.cookie,
            userAgent: i.userAgent,
            deferProbe: true,
          ),
        );
      }
      final (n, err) = await engine.addMany(args);
      await ref.read(downloadsProvider.notifier).reload();
      if (context.mounted) toast(context, err == null ? l.importDone(n) : l.importPartly(n, err), error: err != null);
    });
  }

  Future<void> exportList() async {
    final l = context.l;
    final loc = await fs.getSaveLocation(
      suggestedName: 'falcon-downloads.txt',
      acceptedTypeGroups: [
        fs.XTypeGroup(label: l.exportTxt, extensions: const ['txt']),
        fs.XTypeGroup(label: l.exportJson, extensions: const ['json']),
        fs.XTypeGroup(label: l.exportEf2, extensions: const ['ef2']),
      ],
    );
    if (loc == null) return;
    await _guard(() async {
      final path = loc.path;
      final fmt = path.toLowerCase().endsWith('.json') ? 'json' : (path.toLowerCase().endsWith('.ef2') ? 'ef2' : 'txt');
      final ids = [for (final d in selected) d.id];
      final text = await engine.exportList(ids, fmt);
      await File(path).writeAsString(text);
      if (context.mounted) toast(context, l.exportDone(ids.isEmpty ? all.length : ids.length));
    });
  }
}

String _folderName(String cat) =>
    const {'video': 'Video', 'music': 'Music', 'documents': 'Documents', 'compressed': 'Compressed', 'programs': 'Programs'}[cat] ?? '';
