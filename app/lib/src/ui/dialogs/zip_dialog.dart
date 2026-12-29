import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../engine/advanced_api.dart';
import '../../engine/providers.dart';
import '../format.dart';
import '../theme.dart';
import '../widgets.dart';
import 'dialog_frame.dart';
import '../actions.dart';

/// Lists the files inside a ZIP on the server (reading only its directory) and downloads just
/// the chosen ones into `dir`.
Future<void> showZipPreview(BuildContext context, {required String url, required String name, required String dir, String? referer, String? cookie}) => showDialog<void>(
  context: context,
  builder: (_) => ZipPreviewDialog(url: url, name: name, dir: dir, referer: referer, cookie: cookie),
);

class ZipPreviewDialog extends ConsumerStatefulWidget {
  const ZipPreviewDialog({super.key, required this.url, required this.name, required this.dir, this.referer, this.cookie});
  final String url, name, dir;
  final String? referer, cookie;
  @override
  ConsumerState<ZipPreviewDialog> createState() => _ZipPreviewDialogState();
}

class _ZipPreviewDialogState extends ConsumerState<ZipPreviewDialog> {
  List<ZipEntryInfo>? _entries;
  final _picked = <String>{};
  String? _error;
  bool _busy = false;
  String? _done;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final e = await ref.read(advancedProvider)!.zipList(widget.url, referer: widget.referer, cookie: widget.cookie);
      if (mounted) setState(() => _entries = e.where((x) => !x.isDir).toList());
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    }
  }

  String get _target {
    final stem = widget.name.toLowerCase().endsWith('.zip') ? widget.name.substring(0, widget.name.length - 4) : widget.name;
    return '${widget.dir}${Platform.pathSeparator}$stem';
  }

  Future<void> _download() async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final saved = await ref.read(advancedProvider)!.zipExtract(widget.url, _picked.toList(), _target, referer: widget.referer, cookie: widget.cookie);
      if (mounted) setState(() => _done = context.l.zipSaved(saved.length));
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final entries = _entries;
    final free = {for (final e in entries ?? const <ZipEntryInfo>[]) if (!e.encrypted) e.name};
    final size = entries == null ? 0 : entries.where((e) => _picked.contains(e.name)).fold<int>(0, (a, e) => a + e.size);
    return DialogFrame(
      title: l.zipTitle(widget.name),
      maxWidth: 680,
      body: entries == null
          ? Padding(
              padding: const EdgeInsets.all(20),
              child: _error != null
                  ? Text(_error!, key: const Key('zip-error'), style: ui(13, c.danger))
                  : Row(children: [const SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2)), const SizedBox(width: 12), Text(l.zipLoading, style: ui(13, c.muted))]),
            )
          : Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  children: [
                    Checkbox(
                      key: const Key('zip-all'),
                      value: _picked.isNotEmpty && _picked.length == free.length,
                      onChanged: (v) => setState(() => v == true ? _picked.addAll(free) : _picked.clear()),
                    ),
                    Text(l.zipSelectAll, style: ui(13, c.text)),
                    const Spacer(),
                    Text(l.zipSelected(_picked.length, formatBytes(size)), key: const Key('zip-count'), style: ui(12.5, c.muted)),
                  ],
                ),
                const Divider(height: 1),
                Flexible(
                  child: ListView.builder(
                    shrinkWrap: true,
                    itemCount: entries.length,
                    itemBuilder: (_, i) {
                      final e = entries[i];
                      return CheckboxListTile(
                        key: Key('zip-entry-$i'),
                        dense: true,
                        controlAffinity: ListTileControlAffinity.leading,
                        value: _picked.contains(e.name),
                        onChanged: e.encrypted ? null : (v) => setState(() => v == true ? _picked.add(e.name) : _picked.remove(e.name)),
                        title: Text(e.name, style: mono(12.5, c.text), maxLines: 1, overflow: TextOverflow.ellipsis),
                        secondary: Text(e.encrypted ? l.zipProtected : formatBytes(e.size), style: ui(12, c.muted)),
                      );
                    },
                  ),
                ),
                if (_error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(_error!, style: ui(12.5, c.danger))),
                if (_done != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(_done!, key: const Key('zip-done'), style: ui(12.5, c.success))),
              ],
            ),
      actions: [
        if (_done != null) FButton(label: l.openFolder, onPressed: () => FalconActions(ref, context).openInShell(_target)),
        const Spacer(),
        FButton(label: l.cancel, onPressed: () => Navigator.pop(context)),
        const SizedBox(width: 8),
        FButton(key: const Key('zip-download'), label: l.zipDownloadSelected, primary: true, onPressed: _picked.isEmpty || _busy ? null : _download),
      ],
    );
  }
}
