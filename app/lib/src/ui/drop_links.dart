import 'dart:async';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:super_drag_and_drop/super_drag_and_drop.dart';

import '../engine/engine_api.dart';
import '../engine/providers.dart';
import '../settings/app_settings.dart';
import 'dialogs/new_download_dialog.dart';
import 'theme.dart';
import 'widgets.dart';

Future<T?> _read<T extends Object>(DropItem item, ValueFormat<T> f) {
  final r = item.dataReader!;
  final c = Completer<T?>();
  final p = r.getValue<T>(f, (v) async => c.isCompleted ? null : c.complete(v), onError: (_) => c.isCompleted ? null : c.complete(null));
  if (p == null && !c.isCompleted) c.complete(null);
  return c.future.timeout(const Duration(seconds: 5), onTimeout: () => null);
}

/// Links dropped on the window (from a browser), or files with links (.txt, .ef2, .json, .url).
/// One link opens "New download"; several go to the main queue.
Future<void> handleDrop(BuildContext context, WidgetRef ref, List<DropItem> items) async {
  final engine = ref.read(engineProvider);
  final links = <String>[];
  final texts = <String>[];
  for (final item in items) {
    final r = item.dataReader;
    if (r == null) continue;
    if (r.canProvide(Formats.fileUri)) {
      final uri = await _read(item, Formats.fileUri);
      if (uri != null) {
        try {
          final f = File.fromUri(uri);
          if (await f.length() < 4 * 1024 * 1024) texts.add(await f.readAsString());
        } catch (_) {}
      }
    } else if (r.canProvide(Formats.uri)) {
      final u = await _read(item, Formats.uri);
      if (u != null) links.add(u.uri.toString());
    } else if (r.canProvide(Formats.plainText)) {
      final t = await _read(item, Formats.plainText);
      if (t != null) texts.add(t);
    }
  }
  for (final t in texts) {
    // .url shortcut files: "URL=https://..."
    final m = RegExp(r'^URL=(\S+)', multiLine: true).firstMatch(t);
    if (m != null) {
      links.add(m.group(1)!);
    } else {
      links.addAll((await engine.parseList(t)).map((i) => i.url));
    }
  }
  final unique = {
    for (final l in links)
      if (l.startsWith(RegExp(r'(https?|ftp)://', caseSensitive: false))) l,
  }.toList();
  if (!context.mounted || unique.isEmpty) return;
  if (unique.length == 1) {
    await showNewDownloadDialog(context, ref, initialUrl: unique.single);
    return;
  }
  final s = ref.read(settingsProvider);
  final args = <AddArgs>[];
  for (final u in unique) {
    final name = Uri.tryParse(u)?.pathSegments.where((p) => p.isNotEmpty).lastOrNull ?? '';
    final cat = await engine.classify(Uri.decodeComponent(name));
    args.add(AddArgs(url: u, dir: s.folderFor(cat, categoryFolderNames[cat] ?? ''), connections: s.connections, start: false, category: cat, deferProbe: true));
  }
  final (n, err) = await engine.addMany(args);
  await ref.read(downloadsProvider.notifier).reload();
  if (context.mounted) toast(context, err == null ? context.l.batchAdded(n) : context.l.importPartly(n, err), error: err != null);
}

class DropOverlay extends StatelessWidget {
  const DropOverlay({super.key});
  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    return Positioned.fill(
      child: IgnorePointer(
        child: Container(
          color: c.bg.withValues(alpha: 0.85),
          alignment: Alignment.center,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 40, vertical: 28),
            decoration: BoxDecoration(
              color: c.accentSoft,
              borderRadius: BorderRadius.circular(16),
              border: Border.all(color: c.accent, width: 2),
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(Icons.download_rounded, size: 36, color: c.accent),
                const SizedBox(height: 10),
                Text(context.l.dropHere, style: ui(16, c.text, weight: FontWeight.w600)),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
