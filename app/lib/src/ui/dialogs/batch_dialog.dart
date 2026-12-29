import 'dart:async';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../engine/engine_api.dart';
import '../../engine/providers.dart';
import '../../settings/app_settings.dart';
import '../actions.dart';
import '../format.dart';
import '../theme.dart';
import '../widgets.dart';

/// Batch download: a pattern like https://site/pic[001-120].jpg, or a pasted list of links.
Future<void> showBatchDialog(BuildContext context, WidgetRef ref) => showDialog<void>(context: context, builder: (_) => const BatchDialog());

class BatchDialog extends ConsumerStatefulWidget {
  const BatchDialog({super.key});
  @override
  ConsumerState<BatchDialog> createState() => _BatchDialogState();
}

class _BatchDialogState extends ConsumerState<BatchDialog> with SingleTickerProviderStateMixin {
  late final TabController _tabs = TabController(length: 2, vsync: this);
  final _pattern = TextEditingController();
  final _list = TextEditingController();
  final _folder = TextEditingController();
  List<String> _urls = const [];
  String? _error;
  bool _adding = false;
  bool _startNow = false;
  int _queueId = 1;
  Timer? _debounce;

  @override
  void initState() {
    super.initState();
    _folder.text = ref.read(settingsProvider).effectiveDownloadDir;
    _tabs.addListener(_recompute);
  }

  @override
  void dispose() {
    _debounce?.cancel();
    _tabs.dispose();
    _pattern.dispose();
    _list.dispose();
    _folder.dispose();
    super.dispose();
  }

  void _changed(String _) {
    _debounce?.cancel();
    _debounce = Timer(const Duration(milliseconds: 250), _recompute);
  }

  int _asked = 0;

  Future<void> _recompute() async {
    final asked = ++_asked; // an older answer that comes later is not shown
    final engine = ref.read(engineProvider);
    try {
      final urls = _tabs.index == 0
          ? (_pattern.text.trim().isEmpty ? <String>[] : await engine.expandBatch(_pattern.text.trim()))
          : await engine.findLinks(_list.text);
      if (mounted && asked == _asked) {
        setState(() {
          _urls = urls.where((u) => u.contains('://')).toList();
          _error = null;
        });
      }
    } catch (e) {
      if (mounted && asked == _asked) {
        setState(() {
          _urls = const [];
          _error = '$e';
        });
      }
    }
  }

  Future<void> _add() async {
    if (_urls.isEmpty) return;
    setState(() => _adding = true);
    final engine = ref.read(engineProvider);
    final s = ref.read(settingsProvider);
    final base = _folder.text.trim();
    try {
      final items = <AddArgs>[];
      for (final u in _urls) {
        final cat = await engine.classify(nameInUrl(u));
        final dir = base == s.effectiveDownloadDir ? s.folderFor(cat, categoryFolderNames[cat] ?? '') : base;
        items.add(AddArgs(url: u, dir: dir, connections: s.connections, start: false, category: cat, queueId: _queueId, deferProbe: true));
      }
      final (n, err) = await engine.addMany(items);
      if (_startNow) {
        final q = ref.read(queuesProvider).where((q) => q.id == _queueId).firstOrNull;
        if (q != null && !q.running) await ref.read(queuesProvider.notifier).save(q.copyWith(running: true));
      }
      await ref.read(downloadsProvider.notifier).reload();
      if (!mounted) return;
      Navigator.pop(context);
      toast(context, err == null ? context.l.batchAdded(n) : context.l.importPartly(n, err), error: err != null);
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    } finally {
      if (mounted) setState(() => _adding = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final queues = ref.watch(queuesProvider);
    final preview = _urls.length <= 6 ? _urls : [..._urls.take(3), '…', ..._urls.skip(_urls.length - 2)];
    return Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 620, maxHeight: 640),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 14, 8, 0),
              child: Row(
                children: [
                  Text(l.batchTitle, style: ui(15, c.text, weight: FontWeight.w600)),
                  const Spacer(),
                  IconButton(
                    onPressed: () => Navigator.pop(context),
                    icon: Icon(Icons.close_rounded, size: 18, color: c.muted),
                  ),
                ],
              ),
            ),
            TabBar(
              controller: _tabs,
              isScrollable: true,
              tabAlignment: TabAlignment.start,
              labelColor: c.text,
              unselectedLabelColor: c.muted,
              indicatorColor: c.accent,
              dividerColor: c.line,
              labelStyle: ui(13, c.text, weight: FontWeight.w500),
              tabs: [
                Tab(text: l.batchPatternTab),
                Tab(text: l.batchListTab),
              ],
            ),
            Flexible(
              child: SingleChildScrollView(
                padding: const EdgeInsets.fromLTRB(20, 16, 20, 12),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    AnimatedBuilder(
                      animation: _tabs,
                      builder: (ctx, _) => _tabs.index == 0
                          ? Column(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: [
                                TextField(
                                  key: const Key('batch-pattern'),
                                  controller: _pattern,
                                  autofocus: true,
                                  onChanged: _changed,
                                  style: mono(13, c.text),
                                  decoration: const InputDecoration(hintText: 'https://example.com/photos/img[001-120].jpg'),
                                ),
                                const SizedBox(height: 8),
                                Text(l.batchPatternHint, style: ui(12, c.muted)),
                              ],
                            )
                          : TextField(
                              key: const Key('batch-list'),
                              controller: _list,
                              onChanged: _changed,
                              minLines: 6,
                              maxLines: 10,
                              style: mono(12.5, c.text),
                              decoration: InputDecoration(hintText: l.batchListHint),
                            ),
                    ),
                    const SizedBox(height: 14),
                    Row(
                      children: [
                        Text(
                          l.batchCount(_urls.length),
                          key: const Key('batch-count'),
                          style: ui(13, c.text, weight: FontWeight.w500),
                        ),
                        if (_error != null) ...[const SizedBox(width: 10), Expanded(child: Text(_error!, style: ui(12, c.danger)))],
                      ],
                    ),
                    if (preview.isNotEmpty) ...[
                      const SizedBox(height: 8),
                      Container(
                        padding: const EdgeInsets.all(10),
                        decoration: BoxDecoration(
                          color: c.bg,
                          borderRadius: BorderRadius.circular(8),
                          border: Border.all(color: c.line),
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [for (final u in preview) Text(u, maxLines: 1, overflow: TextOverflow.ellipsis, style: mono(11.5, c.muted))],
                        ),
                      ),
                    ],
                    const SizedBox(height: 14),
                    Text(l.folder, style: ui(12.5, c.muted)),
                    const SizedBox(height: 6),
                    TextField(
                      controller: _folder,
                      style: mono(12.5, c.text),
                      decoration: InputDecoration(
                        helperText: l.batchFolderHint,
                        helperStyle: ui(11.5, c.muted),
                        suffixIcon: TextButton(
                          onPressed: () async {
                            final p = await getDirectoryPath(initialDirectory: _folder.text);
                            if (p != null) setState(() => _folder.text = p);
                          },
                          child: Text(l.browse, style: ui(13, c.accent)),
                        ),
                      ),
                    ),
                    const SizedBox(height: 12),
                    Row(
                      children: [
                        Text(l.queue, style: ui(13, c.text)),
                        const SizedBox(width: 12),
                        DropdownButton<int>(
                          value: queues.any((q) => q.id == _queueId) ? _queueId : null,
                          dropdownColor: c.surface2,
                          style: ui(13, c.text),
                          items: [for (final q in queues) DropdownMenuItem(value: q.id, child: Text(q.name))],
                          onChanged: (v) => setState(() => _queueId = v ?? 1),
                        ),
                        const Spacer(),
                        Checkbox(value: _startNow, onChanged: (v) => setState(() => _startNow = v ?? false)),
                        Text(l.batchStartQueue, style: ui(13, c.text)),
                      ],
                    ),
                  ],
                ),
              ),
            ),
            Container(
              padding: const EdgeInsets.fromLTRB(20, 12, 20, 12),
              decoration: BoxDecoration(
                color: c.surface2,
                borderRadius: const BorderRadius.vertical(bottom: Radius.circular(12)),
              ),
              child: Row(
                children: [
                  TextButton(
                    onPressed: () async {
                      await FalconActions(ref, context).importList();
                      if (context.mounted) Navigator.pop(context);
                    },
                    child: Text(l.importFromFile, style: ui(13, c.accent)),
                  ),
                  const Spacer(),
                  FButton(label: l.cancel, onPressed: () => Navigator.pop(context)),
                  const SizedBox(width: 10),
                  FButton(key: const Key('batch-add'), label: l.batchAddN(_urls.length), primary: true, onPressed: _urls.isEmpty || _adding ? null : _add),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
