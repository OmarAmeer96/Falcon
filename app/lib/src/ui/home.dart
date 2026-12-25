import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../engine/engine_api.dart';
import '../engine/providers.dart';
import 'format.dart';
import 'segment_bar.dart';
import 'theme.dart';

String defaultDownloadDir() {
  final home = Platform.environment['USERPROFILE'] ?? Platform.environment['HOME'] ?? Directory.systemTemp.path;
  return '$home${Platform.pathSeparator}Downloads${Platform.pathSeparator}Falcon';
}

/// M1 test screen: add a link, watch the engine work. The full app UI comes in M2.
class HomeScreen extends ConsumerStatefulWidget {
  const HomeScreen({super.key, this.downloadDir});
  final String? downloadDir;

  @override
  ConsumerState<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends ConsumerState<HomeScreen> {
  final _url = TextEditingController();
  final _sha = TextEditingController();
  int _connections = 16;
  bool _busy = false;
  String? _message;

  Future<void> _add() async {
    final url = _url.text.trim();
    if (url.isEmpty) return;
    setState(() {
      _busy = true;
      _message = null;
    });
    try {
      await ref.read(engineProvider).add(url, widget.downloadDir ?? defaultDownloadDir(), connections: _connections, sha256: _sha.text.trim());
      _url.clear();
      _sha.clear();
      await ref.read(downloadsProvider.notifier).reload();
    } catch (e) {
      setState(() => _message = '$e');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final items = ref.watch(downloadsProvider).values.toList()..sort((a, b) => b.id.compareTo(a.id));
    final totalSpeed = items.fold<int>(0, (s, d) => s + d.speed);
    return Scaffold(
      body: Column(
        children: [
          Container(
            color: c.surface2,
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
            child: Row(children: [
              Icon(Icons.south_rounded, color: c.accent, size: 22),
              const SizedBox(width: 8),
              Text('Falcon', style: TextStyle(fontWeight: FontWeight.w600, fontSize: 15, color: c.text)),
              const SizedBox(width: 10),
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                decoration: BoxDecoration(color: c.queuedSoft, borderRadius: BorderRadius.circular(99)),
                child: Text('Engine test build · M1', style: TextStyle(color: c.queued, fontSize: 11, fontWeight: FontWeight.w500)),
              ),
              const Spacer(),
              Text('↓ ${formatSpeed(totalSpeed)}', key: const Key('total-speed'), style: TextStyle(color: c.muted, fontFeatures: const [FontFeature.tabularFigures()])),
            ]),
          ),
          Padding(
            padding: const EdgeInsets.all(16),
            child: Row(children: [
              Expanded(
                flex: 5,
                child: TextField(
                  key: const Key('url-field'),
                  controller: _url,
                  decoration: const InputDecoration(hintText: 'Paste a link (http, https or ftp)', prefixIcon: Icon(Icons.link, size: 18)),
                  onSubmitted: (_) => _add(),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                flex: 2,
                child: TextField(key: const Key('sha-field'), controller: _sha, decoration: const InputDecoration(hintText: 'SHA-256 (optional)')),
              ),
              const SizedBox(width: 8),
              DropdownButton<int>(
                key: const Key('connections'),
                value: _connections,
                underline: const SizedBox(),
                items: [for (final n in [1, 2, 4, 8, 16, 32]) DropdownMenuItem(value: n, child: Text('$n conn.'))],
                onChanged: (v) => setState(() => _connections = v ?? 16),
              ),
              const SizedBox(width: 8),
              FilledButton.icon(
                key: const Key('add-button'),
                onPressed: _busy ? null : _add,
                icon: const Icon(Icons.download_rounded, size: 18),
                label: const Text('Download'),
              ),
            ]),
          ),
          if (_message != null)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: Text(_message!, key: const Key('error-text'), style: TextStyle(color: c.danger)),
            ),
          Expanded(
            child: items.isEmpty
                ? Center(child: Text('No downloads yet', style: TextStyle(color: c.muted)))
                : ListView.builder(
                    key: const Key('download-list'),
                    itemCount: items.length,
                    itemExtent: 92,
                    itemBuilder: (context, i) => DownloadTile(item: items[i]),
                  ),
          ),
        ],
      ),
    );
  }
}

class DownloadTile extends ConsumerWidget {
  const DownloadTile({super.key, required this.item});
  final DownloadItem item;

  (Color, Color) _chip(FalconColors c) => switch (item.state) {
        'downloading' || 'verifying' => (c.accentSoft, c.accent),
        'completed' => (c.successSoft, c.success),
        'paused' => (c.warningSoft, c.warning),
        'queued' => (c.queuedSoft, c.queued),
        _ => (c.dangerSoft, c.danger),
      };

  Future<void> _refresh(BuildContext context, WidgetRef ref) async {
    final ctl = TextEditingController();
    final url = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Give Falcon a fresh link'),
        content: TextField(controller: ctl, autofocus: true, decoration: const InputDecoration(hintText: 'New address for the same file')),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx), child: const Text('Cancel')),
          FilledButton(onPressed: () => Navigator.pop(ctx, ctl.text.trim()), child: const Text('Continue')),
        ],
      ),
    );
    if (url != null && url.isNotEmpty) {
      await ref.read(engineProvider).refreshUrl(item.id, url);
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.fc;
    final engine = ref.read(engineProvider);
    final (bg, fg) = _chip(c);
    final mono = TextStyle(color: c.muted, fontSize: 12, fontFeatures: const [FontFeature.tabularFigures()]);
    return Container(
      key: Key('row-${item.id}'),
      margin: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
      padding: const EdgeInsets.fromLTRB(14, 10, 8, 10),
      decoration: BoxDecoration(color: c.surface, border: Border.all(color: c.line), borderRadius: BorderRadius.circular(10)),
      child: Row(children: [
        Expanded(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisAlignment: MainAxisAlignment.center, children: [
            Row(children: [
              Expanded(child: Text(item.fileName, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(color: c.text, fontWeight: FontWeight.w500))),
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                decoration: BoxDecoration(color: bg, borderRadius: BorderRadius.circular(99)),
                child: Text(stateLabel(item.state), key: Key('state-${item.id}'), style: TextStyle(color: fg, fontSize: 11.5, fontWeight: FontWeight.w500)),
              ),
            ]),
            const SizedBox(height: 8),
            SegmentBar(item: item),
            const SizedBox(height: 6),
            Row(children: [
              Text('${formatBytes(item.downloaded)} of ${formatBytes(item.total)}', style: mono),
              const SizedBox(width: 14),
              Text(formatSpeed(item.speed), style: mono),
              const SizedBox(width: 14),
              Text(formatEta(item.etaSecs), style: mono),
              const SizedBox(width: 14),
              Text('${item.connections} connections', style: mono),
              if (item.error != null) ...[
                const SizedBox(width: 14),
                Expanded(child: Text(item.error!, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(color: c.danger, fontSize: 12))),
              ],
            ]),
          ]),
        ),
        const SizedBox(width: 8),
        if (item.isActive)
          IconButton(key: Key('pause-${item.id}'), tooltip: 'Pause', icon: const Icon(Icons.pause_rounded), onPressed: () => engine.pause(item.id))
        else if (item.state == 'needs_new_address')
          IconButton(key: Key('refresh-${item.id}'), tooltip: 'Give a fresh link', icon: const Icon(Icons.link_rounded), onPressed: () => _refresh(context, ref))
        else if (item.state != 'completed')
          IconButton(key: Key('resume-${item.id}'), tooltip: 'Resume', icon: const Icon(Icons.play_arrow_rounded), onPressed: () => engine.resume(item.id)),
        IconButton(
          key: Key('remove-${item.id}'),
          tooltip: 'Remove from list',
          icon: Icon(Icons.close_rounded, color: c.muted),
          onPressed: () async {
            await engine.remove(item.id);
            ref.read(downloadsProvider.notifier).removeLocal(item.id);
          },
        ),
      ]),
    );
  }
}
