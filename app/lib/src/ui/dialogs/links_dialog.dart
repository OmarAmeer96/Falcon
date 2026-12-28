import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../engine/engine_api.dart';
import '../../engine/providers.dart';
import '../../settings/app_settings.dart';
import '../format.dart';
import '../theme.dart';
import '../widgets.dart';
import 'dialog_frame.dart';
import '../popup.dart';

/// A link from the browser's "Download all links".
class PageLink {
  const PageLink({required this.url, this.title, this.cookie, this.referer, this.userAgent});
  final String url;
  final String? title;
  final String? cookie;
  final String? referer;
  final String? userAgent;

  String get fileName {
    final n = nameInUrl(url);
    return n.isEmpty ? url : n;
  }
}

/// [fromBrowser]: downloads that came from the browser while another download window was open.
Future<void> showLinksDialog(BuildContext context, {required List<PageLink> links, String? page, bool fromBrowser = false}) =>
    showFalconDialog<void>(context: context, builder: (_) => LinksDialog(links: links, page: page, fromBrowser: fromBrowser));

class LinksDialog extends ConsumerStatefulWidget {
  const LinksDialog({super.key, required this.links, this.page, this.fromBrowser = false});
  final List<PageLink> links;
  final String? page;
  final bool fromBrowser;

  @override
  ConsumerState<LinksDialog> createState() => _LinksDialogState();
}

class _LinksDialogState extends ConsumerState<LinksDialog> {
  final _filter = TextEditingController();
  final _folder = TextEditingController();
  late final List<PageLink> _links = _dedupe(widget.links);
  final Map<int, String> _cats = {};
  final Set<int> _picked = {};
  String? _catFilter;
  bool _adding = false;
  String? _error;

  static List<PageLink> _dedupe(List<PageLink> l) {
    final seen = <String>{};
    return [
      for (final x in l)
        if (seen.add(x.url)) x,
    ];
  }

  @override
  void initState() {
    super.initState();
    _folder.text = ref.read(settingsProvider).effectiveDownloadDir;
    _classify();
  }

  /// What the file will be called. (The title of a page's link is its text.)
  String _name(int i) => (widget.fromBrowser ? _links[i].title : null) ?? _links[i].fileName;

  Future<void> _classify() async {
    final engine = ref.read(engineProvider);
    for (var i = 0; i < _links.length; i++) {
      _cats[i] = await engine.classify(_name(i));
    }
    if (!mounted) return;
    setState(() {
      // files are picked; ordinary pages ("general" without an extension) are not
      for (var i = 0; i < _links.length; i++) {
        if (_cats[i] != 'general' || _name(i).contains('.')) _picked.add(i);
      }
    });
  }

  @override
  void dispose() {
    _filter.dispose();
    _folder.dispose();
    super.dispose();
  }

  List<int> get _visible {
    final f = _filter.text.trim().toLowerCase();
    return [
      for (var i = 0; i < _links.length; i++)
        if ((_catFilter == null || _cats[i] == _catFilter) &&
            (f.isEmpty || _links[i].url.toLowerCase().contains(f) || (_links[i].title ?? '').toLowerCase().contains(f)))
          i,
    ];
  }

  Future<void> _add({required bool start}) async {
    final ids = _visible.where(_picked.contains).toList();
    if (ids.isEmpty) return;
    setState(() => _adding = true);
    final s = ref.read(settingsProvider);
    final base = _folder.text.trim();
    try {
      final items = [
        for (final i in ids)
          AddArgs(
            url: _links[i].url,
            fileName: widget.fromBrowser ? _links[i].title : null,
            dir: base == s.effectiveDownloadDir ? s.folderFor(_cats[i] ?? 'general', categoryFolderNames[_cats[i]] ?? '') : base,
            connections: s.connections,
            start: false,
            category: _cats[i],
            queueId: 1,
            deferProbe: true,
            referer: _links[i].referer ?? widget.page,
            cookie: _links[i].cookie,
            userAgent: _links[i].userAgent,
          ),
      ];
      final (n, err) = await ref.read(engineProvider).addMany(items);
      if (start) {
        final q = ref.read(queuesProvider).where((q) => q.id == 1).firstOrNull;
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
    final vis = _visible;
    final picked = vis.where(_picked.contains).length;
    final cats = {for (final v in _cats.values) v}.toList()..sort((a, b) => categoryOrder.indexOf(a).compareTo(categoryOrder.indexOf(b)));
    return DialogFrame(
      title: widget.fromBrowser ? l.browserWaiting(_links.length) : l.linksOnPage(_links.length),
      maxWidth: 720,
      body: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          TextField(
            key: const Key('ld-filter'),
            controller: _filter,
            onChanged: (_) => setState(() {}),
            style: ui(13.5, c.text),
            decoration: InputDecoration(hintText: l.filterLinks, prefixIcon: Icon(Icons.search_rounded, size: 17, color: c.muted)),
          ),
          const SizedBox(height: 8),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              ChoiceChip(label: Text(l.all), selected: _catFilter == null, onSelected: (_) => setState(() => _catFilter = null)),
              for (final k in cats)
                ChoiceChip(
                  key: Key('ld-cat-$k'),
                  avatar: Icon(categoryIcon(k), size: 15, color: categoryColors(context, k).$1),
                  label: Text(categoryName(context, k)),
                  selected: _catFilter == k,
                  onSelected: (_) => setState(() => _catFilter = _catFilter == k ? null : k),
                ),
            ],
          ),
          const SizedBox(height: 6),
          Row(
            children: [
              Text(l.pickedOf(picked, vis.length), key: const Key('ld-count'), style: ui(12.5, c.muted)),
              const Spacer(),
              TextButton(onPressed: () => setState(() => _picked.addAll(vis)), child: Text(l.selectAll, style: ui(12.5, c.accent))),
              TextButton(onPressed: () => setState(() => _picked.removeAll(vis)), child: Text(l.selectNone, style: ui(12.5, c.accent))),
            ],
          ),
          Flexible(
            child: Container(
              decoration: BoxDecoration(color: c.surface2, borderRadius: BorderRadius.circular(8)),
              child: ListView.builder(
                shrinkWrap: true,
                itemCount: vis.length,
                itemExtent: 44,
                itemBuilder: (_, j) {
                  final i = vis[j];
                  final x = _links[i];
                  return InkWell(
                    key: Key('ld-row-$i'),
                    onTap: () => setState(() => _picked.contains(i) ? _picked.remove(i) : _picked.add(i)),
                    child: Row(
                      children: [
                        Checkbox(value: _picked.contains(i), onChanged: (v) => setState(() => v == true ? _picked.add(i) : _picked.remove(i))),
                        Icon(categoryIcon(_cats[i] ?? 'general'), size: 16, color: categoryColors(context, _cats[i] ?? 'general').$1),
                        const SizedBox(width: 8),
                        Expanded(
                          child: Column(
                            mainAxisAlignment: MainAxisAlignment.center,
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(_name(i), maxLines: 1, overflow: TextOverflow.ellipsis, style: ui(13, c.text)),
                              Text(x.url, maxLines: 1, overflow: TextOverflow.ellipsis, style: mono(11, c.muted)),
                            ],
                          ),
                        ),
                        const SizedBox(width: 8),
                      ],
                    ),
                  );
                },
              ),
            ),
          ),
          fieldLabel(context, l.folder),
          TextField(
            controller: _folder,
            style: mono(12.5, c.text),
            decoration: InputDecoration(
              prefixIcon: Icon(Icons.folder_outlined, size: 17, color: c.muted),
              suffixIcon: TextButton(
                onPressed: () async {
                  final p = await getDirectoryPath(initialDirectory: _folder.text);
                  if (p != null) setState(() => _folder.text = p);
                },
                child: Text(l.browse, style: ui(13, c.accent, weight: FontWeight.w500)),
              ),
            ),
          ),
          Padding(padding: const EdgeInsets.only(top: 6), child: Text(l.categoryFoldersHint, style: ui(11.5, c.muted))),
          if (_error != null) ...[const SizedBox(height: 8), Text(_error!, style: ui(12.5, c.danger))],
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel, style: ui(13.5, c.text, weight: FontWeight.w500)),
        ),
        const Spacer(),
        FButton(key: const Key('ld-queue'), label: l.addToQueue, icon: Icons.format_list_bulleted_rounded, onPressed: picked == 0 || _adding ? null : () => _add(start: false)),
        const SizedBox(width: 10),
        FButton(
          key: const Key('ld-start'),
          label: l.downloadCount(picked),
          icon: Icons.download_rounded,
          primary: true,
          onPressed: picked == 0 || _adding ? null : () => _add(start: true),
        ),
      ],
    );
  }
}
