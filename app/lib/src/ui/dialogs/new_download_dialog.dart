import 'dart:async';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../engine/engine_api.dart';
import '../../engine/providers.dart';
import '../../settings/app_settings.dart';
import '../format.dart';
import '../theme.dart';
import '../widgets.dart';
import 'zip_dialog.dart';
import '../popup.dart';

/// "New download": paste an address, Falcon checks the file, then download now or add to a queue.
Future<void> showNewDownloadDialog(BuildContext context, WidgetRef ref, {String? initialUrl}) => showFalconDialog<void>(
  context: context,
  builder: (_) => NewDownloadDialog(initialUrl: initialUrl),
);

/// The same dialog for a download handed over by the browser, with the browser's cookies,
/// referrer and user agent (so links that need a signed-in session work).
Future<void> showBrowserDownloadDialog(BuildContext context, {required String url, String? fileName, String? referer, String? cookie, String? userAgent}) =>
    showFalconDialog<void>(
      context: context,
      builder: (_) => NewDownloadDialog(initialUrl: url, suggestedName: fileName, referer: referer, cookie: cookie, userAgent: userAgent),
    );

class NewDownloadDialog extends ConsumerStatefulWidget {
  const NewDownloadDialog({super.key, this.initialUrl, this.suggestedName, this.referer, this.cookie, this.userAgent});
  final String? initialUrl;
  final String? suggestedName;
  final String? referer;
  final String? cookie;
  final String? userAgent;

  bool get fromBrowser => referer != null || cookie != null || userAgent != null;

  @override
  ConsumerState<NewDownloadDialog> createState() => _NewDownloadDialogState();
}

class _NewDownloadDialogState extends ConsumerState<NewDownloadDialog> {
  late final TextEditingController _url = TextEditingController(text: widget.initialUrl ?? '');
  late final _name = TextEditingController(text: widget.suggestedName ?? '');
  final _sum = TextEditingController();
  final _folder = TextEditingController();
  String _category = 'general';
  bool _folderTouched = false;
  late bool _nameTouched = (widget.suggestedName ?? '').isNotEmpty;
  late int _connections = ref.read(settingsProvider).connections;
  bool _remember = false, _rememberTouched = false;
  ProbeInfo? _info;
  String? _error;
  bool _probing = false;
  bool _adding = false;
  Timer? _debounce;
  int _probeSeq = 0;

  @override
  void initState() {
    super.initState();
    _applyCategory('general');
    if (_url.text.isNotEmpty) {
      _probe();
    } else {
      _fromClipboard();
    }
  }

  /// Offers the link on the clipboard, if there is one and the field is still empty.
  Future<void> _fromClipboard() async {
    try {
      final clip = await Clipboard.getData(Clipboard.kTextPlain);
      final t = clip?.text?.trim() ?? '';
      if (t.isEmpty || t.length > 4000 || !mounted) return;
      final found = await ref.read(engineProvider).findLinks(t);
      if (found.isNotEmpty && mounted && _url.text.isEmpty) {
        _url.text = found.first;
        _url.selection = TextSelection(baseOffset: 0, extentOffset: _url.text.length);
        _probe();
      }
    } catch (_) {
      // no clipboard text: start empty
    }
  }

  @override
  void dispose() {
    _debounce?.cancel();
    _url.dispose();
    _name.dispose();
    _sum.dispose();
    _folder.dispose();
    super.dispose();
  }

  String get _host => Uri.tryParse(_url.text.trim())?.host ?? '';

  void _applyCategory(String cat) {
    final s = ref.read(settingsProvider);
    _category = cat;
    if (!_folderTouched) _folder.text = s.folderFor(cat, categoryFolderNames[cat] ?? '');
  }

  void _onUrlChanged(String _) {
    _debounce?.cancel();
    _debounce = Timer(const Duration(milliseconds: 450), _probe);
  }

  Future<void> _probe() async {
    final u = _url.text.trim();
    final seq = ++_probeSeq;
    if (u.isEmpty) {
      setState(() {
        _info = null;
        _error = null;
      });
      return;
    }
    setState(() {
      _probing = true;
      _error = null;
    });
    try {
      final info = await ref.read(engineProvider).probe(u, referer: widget.referer, cookie: widget.cookie, userAgent: widget.userAgent);
      if (!mounted || seq != _probeSeq) return;
      final rule = ref.read(settingsProvider).siteRules[_host];
      setState(() {
        _info = info;
        if (!_nameTouched) _name.text = info.fileName;
        // an address of another site must not inherit the choice
        if (!_rememberTouched) _remember = rule != null;
        if (rule != null) {
          _applyCategory(rule.category);
          if (!_folderTouched && rule.folder.isNotEmpty) _folder.text = rule.folder;
        } else {
          _applyCategory(info.category);
        }
      });
    } catch (e) {
      if (!mounted || seq != _probeSeq) return;
      setState(() {
        _info = null;
        _error = '$e';
      });
    } finally {
      if (mounted && seq == _probeSeq) setState(() => _probing = false);
    }
  }

  Future<void> _browse() async {
    final p = await getDirectoryPath(initialDirectory: _folder.text);
    if (p != null) {
      setState(() {
        _folder.text = p;
        _folderTouched = true;
      });
    }
  }

  Future<void> _add({required bool start}) async {
    final u = _url.text.trim();
    if (u.isEmpty || _adding) return;
    setState(() => _adding = true);
    final engine = ref.read(engineProvider);
    try {
      if (_remember && _host.isNotEmpty) {
        await ref
            .read(settingsProvider.notifier)
            .update(
              (s) => s.copyWith(
                siteRules: {
                  ...s.siteRules,
                  _host: SiteRule(category: _category, folder: _folder.text.trim()),
                },
              ),
            );
      } else if (!_remember && ref.read(settingsProvider).siteRules.containsKey(_host)) {
        await ref.read(settingsProvider.notifier).update((s) => s.copyWith(siteRules: {...s.siteRules}..remove(_host)));
      }
      await engine.add(
        AddArgs(
          url: u,
          dir: _folder.text.trim(),
          fileName: _name.text.trim().isEmpty ? null : _name.text.trim(),
          connections: _connections,
          checksum: _sum.text.trim().isEmpty ? null : _sum.text.trim(),
          start: start,
          category: _category,
          queueId: start ? null : _queueForAdd(),
          referer: widget.referer,
          cookie: widget.cookie,
          userAgent: widget.userAgent,
        ),
      );
      await ref.read(downloadsProvider.notifier).reload();
      if (mounted) Navigator.pop(context);
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    } finally {
      if (mounted) setState(() => _adding = false);
    }
  }

  int _queueForAdd() {
    final v = ref.read(viewProvider);
    return v is QueueView ? v.id : 1;
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final adaptive = ref.watch(settingsProvider.select((s) => s.adaptive));
    final info = _info;
    Widget label(String t, {Widget? trailing}) => Padding(
      padding: const EdgeInsets.only(bottom: 6, top: 14),
      child: Row(
        children: [
          Expanded(child: Text(t, style: ui(12.5, c.muted))),
          ?trailing,
        ],
      ),
    );

    return FalconDialogShell(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 580),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            // title
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 14, 8, 6),
              child: Row(
                children: [
                  Text(l.newDownload, style: ui(15, c.text, weight: FontWeight.w600)),
                  const Spacer(),
                  IconButton(
                    onPressed: () => Navigator.pop(context),
                    icon: Icon(Icons.close_rounded, size: 18, color: c.muted),
                  ),
                ],
              ),
            ),
            Flexible(
              child: SingleChildScrollView(
                padding: const EdgeInsets.fromLTRB(20, 0, 20, 16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    label(l.address),
                    TextField(
                      key: const Key('nd-url'),
                      controller: _url,
                      autofocus: true,
                      onChanged: _onUrlChanged,
                      onSubmitted: (_) => _add(start: true),
                      style: mono(13, c.text),
                      decoration: InputDecoration(
                        hintText: l.addressHint,
                        prefixIcon: Icon(Icons.link_rounded, size: 17, color: c.muted),
                        suffixIcon: _probing
                            ? const Padding(
                                padding: EdgeInsets.all(12),
                                child: SizedBox(width: 14, height: 14, child: CircularProgressIndicator(strokeWidth: 2)),
                              )
                            : null,
                      ),
                    ),
                    if (widget.fromBrowser) ...[
                      const SizedBox(height: 8),
                      Row(
                        children: [
                          Icon(Icons.public_rounded, size: 15, color: c.muted),
                          const SizedBox(width: 6),
                          Expanded(child: Text(l.fromBrowserNote, key: const Key('nd-from-browser'), style: ui(12, c.muted))),
                        ],
                      ),
                    ],
                    if (info != null) ...[
                      const SizedBox(height: 12),
                      Container(
                        padding: const EdgeInsets.all(14),
                        decoration: BoxDecoration(color: c.surface2, borderRadius: BorderRadius.circular(10)),
                        child: Row(
                          children: [
                            CategoryBadge(_category, size: 40),
                            const SizedBox(width: 12),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    info.fileName,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: ui(14, c.text, weight: FontWeight.w600),
                                  ),
                                  const SizedBox(height: 4),
                                  Wrap(
                                    spacing: 6,
                                    runSpacing: 4,
                                    crossAxisAlignment: WrapCrossAlignment.center,
                                    children: [
                                      Text(info.total == null ? l.sizeUnknown : formatBytes(info.total), key: const Key('nd-size'), style: mono(12, c.muted)),
                                      _Pill(
                                        info.resumable ? l.resumable : l.notResumable,
                                        info.resumable ? c.success : c.warning,
                                        info.resumable ? c.successSoft : c.warningSoft,
                                      ),
                                      if (info.resumable) _Pill(l.rangesOk, c.accent, c.accentSoft),
                                      if (info.hasEtag) _Pill('ETag', c.muted, c.bg),
                                    ],
                                  ),
                                ],
                              ),
                            ),
                            if (info.resumable && info.fileName.toLowerCase().endsWith('.zip') && ref.watch(advancedProvider) != null)
                              FButton(
                                key: const Key('nd-zip-preview'),
                                compact: true,
                                icon: Icons.folder_zip_outlined,
                                label: l.zipPreview,
                                onPressed: () => showZipPreview(
                                  context,
                                  url: _url.text.trim(),
                                  name: info.fileName,
                                  dir: _folder.text.trim(),
                                  referer: widget.referer,
                                  cookie: widget.cookie,
                                ),
                              ),
                          ],
                        ),
                      ),
                    ],
                    if (_error != null) ...[const SizedBox(height: 10), Text(_error!, key: const Key('nd-error'), style: ui(12.5, c.danger))],
                    label(l.saveAs),
                    TextField(key: const Key('nd-name'), controller: _name, onChanged: (_) => _nameTouched = true, style: ui(13.5, c.text)),
                    Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        SizedBox(
                          width: 170,
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              label(l.category),
                              DropdownButtonFormField<String>(
                                key: const Key('nd-category'),
                                initialValue: _category,
                                isExpanded: true,
                                dropdownColor: c.surface2,
                                style: ui(13.5, c.text),
                                items: [
                                  for (final k in categoryOrder)
                                    DropdownMenuItem(
                                      value: k,
                                      child: Row(
                                        children: [
                                          Icon(categoryIcon(k), size: 16, color: categoryColors(context, k).$1),
                                          const SizedBox(width: 8),
                                          Text(categoryName(context, k)),
                                        ],
                                      ),
                                    ),
                                ],
                                onChanged: (v) => setState(() => _applyCategory(v ?? 'general')),
                              ),
                            ],
                          ),
                        ),
                        const SizedBox(width: 12),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              label(l.folder),
                              TextField(
                                key: const Key('nd-folder'),
                                controller: _folder,
                                onChanged: (_) => _folderTouched = true,
                                style: mono(12.5, c.text),
                                decoration: InputDecoration(
                                  prefixIcon: Icon(Icons.folder_outlined, size: 17, color: c.muted),
                                  suffixIcon: TextButton(
                                    onPressed: _browse,
                                    child: Text(l.browse, style: ui(13, c.accent, weight: FontWeight.w500)),
                                  ),
                                ),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                    label(
                      l.connections,
                      trailing: Text(adaptive ? l.autoUpTo(_connections) : l.exactly(_connections), style: ui(12.5, c.accent, weight: FontWeight.w500)),
                    ),
                    Slider(
                      key: const Key('nd-connections'),
                      value: _connections.toDouble(),
                      min: 1,
                      max: 32,
                      divisions: 31,
                      onChanged: (v) => setState(() => _connections = v.round()),
                    ),
                    Text(adaptive ? l.adaptiveHint : l.fixedHint, style: ui(12, c.muted)),
                    label(l.checksumOptional),
                    TextField(
                      key: const Key('nd-checksum'),
                      controller: _sum,
                      style: mono(12.5, c.text),
                      decoration: InputDecoration(
                        hintText: l.checksumHint,
                        prefixIcon: Icon(Icons.tag_rounded, size: 16, color: c.muted),
                      ),
                    ),
                    if (_host.isNotEmpty) ...[
                      const SizedBox(height: 10),
                      CheckboxListTile(
                        contentPadding: EdgeInsets.zero,
                        dense: true,
                        controlAffinity: ListTileControlAffinity.leading,
                        value: _remember,
                        onChanged: (v) => setState(() {
                          _rememberTouched = true;
                          _remember = v ?? false;
                        }),
                        title: Text(l.rememberForSite(_host), style: ui(13, c.text)),
                      ),
                    ],
                  ],
                ),
              ),
            ),
            Container(
              padding: const EdgeInsets.fromLTRB(20, 14, 20, 14),
              decoration: BoxDecoration(
                color: c.surface2,
                borderRadius: const BorderRadius.vertical(bottom: Radius.circular(12)),
              ),
              child: Row(
                children: [
                  TextButton(
                    onPressed: () => Navigator.pop(context),
                    child: Text(l.cancel, style: ui(13.5, c.text, weight: FontWeight.w500)),
                  ),
                  const Spacer(),
                  FButton(
                    key: const Key('nd-queue'),
                    label: l.addToQueue,
                    icon: Icons.format_list_bulleted_rounded,
                    onPressed: _adding ? null : () => _add(start: false),
                  ),
                  const SizedBox(width: 10),
                  FButton(
                    key: const Key('nd-start'),
                    label: l.downloadNow,
                    icon: Icons.download_rounded,
                    primary: true,
                    onPressed: _adding ? null : () => _add(start: true),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Pill extends StatelessWidget {
  const _Pill(this.text, this.fg, this.bg);
  final String text;
  final Color fg, bg;
  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
    decoration: BoxDecoration(color: bg, borderRadius: BorderRadius.circular(5)),
    child: Text(text, style: ui(11.5, fg, weight: FontWeight.w500)),
  );
}
