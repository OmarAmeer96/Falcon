import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../engine/advanced_api.dart';
import '../engine/providers.dart';
import '../settings/app_settings.dart';
import 'download_table.dart' show columnTitle;
import 'theme.dart';
import 'widgets.dart';
import 'actions.dart';

part 'settings_advanced.dart';

Future<void> showSettings(BuildContext context, {String section = 'general'}) => showDialog<void>(
  context: context,
  builder: (_) => SettingsDialog(initial: section),
);

class SettingsDialog extends ConsumerStatefulWidget {
  const SettingsDialog({super.key, this.initial = 'general'});
  final String initial;
  @override
  ConsumerState<SettingsDialog> createState() => _SettingsDialogState();
}

class _SettingsDialogState extends ConsumerState<SettingsDialog> {
  late String _section = widget.initial;

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final sections = <(String, IconData, String)>[
      ('general', Icons.tune_rounded, l.setGeneral),
      ('connections', Icons.bolt_outlined, l.setConnections),
      ('speed', Icons.speed_rounded, l.setSpeed),
      ('browser', Icons.public_rounded, l.setBrowser),
      if (ref.watch(advancedProvider) != null) ...[
        ('network', Icons.lan_outlined, l.setNetwork),
        ('safety', Icons.shield_outlined, l.setSafety),
        ('updates', Icons.system_update_alt_rounded, l.setUpdates),
      ],
      ('categories', Icons.folder_outlined, l.setCategories),
      ('appearance', Icons.view_column_outlined, l.setAppearance),
    ];
    return Dialog(
      insetPadding: const EdgeInsets.all(32),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 980, maxHeight: 680),
        child: Row(
          children: [
            Container(
              width: 220,
              decoration: BoxDecoration(
                color: c.surface2,
                borderRadius: const BorderRadiusDirectional.horizontal(start: Radius.circular(12)).resolve(Directionality.of(context)),
              ),
              padding: const EdgeInsets.fromLTRB(10, 16, 10, 16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Padding(
                    padding: const EdgeInsetsDirectional.only(start: 10, bottom: 12),
                    child: Text(l.settings, style: ui(15, c.text, weight: FontWeight.w600)),
                  ),
                  for (final (key, icon, label) in sections)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 2),
                      child: Material(
                        color: _section == key ? c.accentSoft : Colors.transparent,
                        borderRadius: BorderRadius.circular(8),
                        child: InkWell(
                          key: Key('set-$key'),
                          borderRadius: BorderRadius.circular(8),
                          onTap: () => setState(() => _section = key),
                          child: Padding(
                            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
                            child: Row(
                              children: [
                                Icon(icon, size: 17, color: _section == key ? c.accent : c.muted),
                                const SizedBox(width: 12),
                                Flexible(
                                  child: Text(
                                    label,
                                    overflow: TextOverflow.ellipsis,
                                    style: ui(13.5, _section == key ? c.text : c.muted, weight: _section == key ? FontWeight.w500 : FontWeight.w400),
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
            Expanded(
              child: Column(
                children: [
                  Align(
                    alignment: AlignmentDirectional.topEnd,
                    child: IconButton(
                      onPressed: () => Navigator.pop(context),
                      icon: Icon(Icons.close_rounded, size: 18, color: c.muted),
                    ),
                  ),
                  Expanded(
                    child: SingleChildScrollView(
                      padding: const EdgeInsets.fromLTRB(28, 0, 28, 24),
                      child: switch (_section) {
                        'connections' => const _Connections(),
                        'speed' => const _Speed(),
                        'browser' => const _Browser(),
                        'network' => const _Network(),
                        'safety' => const _Safety(),
                        'updates' => const _Updates(),
                        'categories' => const _Categories(),
                        'appearance' => const _Appearance(),
                        _ => const _General(),
                      },
                    ),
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

class _Title extends StatelessWidget {
  const _Title(this.title, this.subtitle);
  final String title, subtitle;
  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    return Padding(
      padding: const EdgeInsets.only(bottom: 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(title, style: ui(20, c.text, weight: FontWeight.w600)),
          const SizedBox(height: 4),
          Text(subtitle, style: ui(13, c.muted)),
        ],
      ),
    );
  }
}

class _Row extends StatelessWidget {
  const _Row({required this.title, this.subtitle, required this.control});
  final String title;
  final String? subtitle;
  final Widget control;
  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    return Container(
      padding: const EdgeInsets.symmetric(vertical: 14),
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: c.line)),
      ),
      child: Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(title, style: ui(13.5, c.text, weight: FontWeight.w500)),
                if (subtitle != null) ...[const SizedBox(height: 3), Text(subtitle!, style: ui(12.5, c.muted))],
              ],
            ),
          ),
          const SizedBox(width: 24),
          control,
        ],
      ),
    );
  }
}

class _Stepper extends StatelessWidget {
  const _Stepper({required this.value, required this.min, required this.max, required this.onChanged, this.zeroLabel, super.key});
  final int value, min, max;
  final ValueChanged<int> onChanged;
  final String? zeroLabel;
  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    return Container(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: c.line),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          IconButton(
            visualDensity: VisualDensity.compact,
            onPressed: value > min ? () => onChanged(value - 1) : null,
            icon: const Icon(Icons.remove_rounded, size: 16),
          ),
          SizedBox(
            width: 56,
            child: Text(value == 0 && zeroLabel != null ? zeroLabel! : '$value', textAlign: TextAlign.center, style: mono(13, c.text)),
          ),
          IconButton(
            visualDensity: VisualDensity.compact,
            onPressed: value < max ? () => onChanged(value + 1) : null,
            icon: const Icon(Icons.add_rounded, size: 16),
          ),
        ],
      ),
    );
  }
}

mixin _Upd on ConsumerWidget {
  void upd(WidgetRef ref, AppSettings Function(AppSettings) f) => ref.read(settingsProvider.notifier).update(f);
}

class _General extends ConsumerWidget with _Upd {
  const _General();
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.fc;
    final l = context.l;
    final s = ref.watch(settingsProvider);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Title(l.setGeneral, l.setGeneralSub),
        _Row(
          title: l.theme,
          control: SegmentedButton<String>(
            key: const Key('theme'),
            showSelectedIcon: false,
            segments: [
              ButtonSegment(value: 'dark', label: Text(l.themeDark)),
              ButtonSegment(value: 'light', label: Text(l.themeLight)),
              ButtonSegment(value: 'system', label: Text(l.themeSystem)),
            ],
            selected: {s.theme},
            onSelectionChanged: (v) => upd(ref, (s) => s.copyWith(theme: v.first)),
          ),
        ),
        _Row(
          title: l.language,
          control: SegmentedButton<String>(
            key: const Key('language'),
            showSelectedIcon: false,
            // each language is named in itself
            segments: const [
              ButtonSegment(value: 'en', label: Text('English')),
              ButtonSegment(value: 'ar', label: Text('العربية')),
            ],
            selected: {s.locale},
            onSelectionChanged: (v) => upd(ref, (s) => s.copyWith(locale: v.first)),
          ),
        ),
        _Row(
          title: l.downloadFolder,
          subtitle: s.effectiveDownloadDir,
          control: FButton(
            compact: true,
            label: l.change,
            onPressed: () async {
              final p = await getDirectoryPath(initialDirectory: s.effectiveDownloadDir);
              if (p != null) upd(ref, (s) => s.copyWith(downloadDir: p));
            },
          ),
        ),
        _Row(
          title: l.categoryFolders,
          subtitle: l.categoryFoldersSub,
          control: Switch(
            value: s.useCategoryFolders,
            onChanged: (v) => upd(ref, (s) => s.copyWith(useCategoryFolders: v)),
          ),
        ),
        _Row(
          title: l.showDetails,
          subtitle: l.showDetailsSub,
          control: Switch(
            value: s.showDetails,
            onChanged: (v) => upd(ref, (s) => s.copyWith(showDetails: v)),
          ),
        ),
        _Row(
          title: l.clipboardWatch,
          subtitle: l.clipboardWatchSub,
          control: Switch(
            key: const Key('set-clipboard'),
            value: s.clipboardWatch,
            onChanged: (v) => upd(ref, (s) => s.copyWith(clipboardWatch: v)),
          ),
        ),
        _Row(
          title: l.closeToTray,
          subtitle: l.closeToTraySub,
          control: Switch(
            value: s.minimizeToTray,
            onChanged: (v) => upd(ref, (s) => s.copyWith(minimizeToTray: v)),
          ),
        ),
        _Row(
          title: l.startWithWindows,
          subtitle: l.startWithWindowsSub,
          control: Switch(
            key: const Key('set-startup'),
            value: s.startWithWindows,
            onChanged: (v) => upd(ref, (s) => s.copyWith(startWithWindows: v)),
          ),
        ),
        _Row(
          title: l.notifyComplete,
          control: Switch(
            value: s.notifyOnComplete,
            onChanged: (v) => upd(ref, (s) => s.copyWith(notifyOnComplete: v)),
          ),
        ),
        _Row(
          title: l.notifyError,
          control: Switch(
            value: s.notifyOnError,
            onChanged: (v) => upd(ref, (s) => s.copyWith(notifyOnError: v)),
          ),
        ),
        if (s.siteRules.isNotEmpty)
          _Row(
            title: l.siteRules,
            subtitle: s.siteRules.keys.join(', '),
            control: FButton(
              compact: true,
              label: l.forgetAll,
              onPressed: () => upd(ref, (s) => s.copyWith(siteRules: const {})),
            ),
          ),
        const SizedBox(height: 12),
        Text(l.changesApply, style: ui(12, c.muted)),
      ],
    );
  }
}

class _Connections extends ConsumerWidget with _Upd {
  const _Connections();
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.fc;
    final l = context.l;
    final s = ref.watch(settingsProvider);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Title(l.setConnections, l.setConnectionsSub),
        _Row(
          title: l.mostConnections,
          subtitle: l.mostConnectionsSub,
          control: SizedBox(
            width: 240,
            child: Row(
              children: [
                Expanded(
                  child: Slider(
                    key: const Key('set-conns'),
                    value: s.connections.toDouble(),
                    min: 1,
                    max: 32,
                    divisions: 31,
                    onChanged: (v) => upd(ref, (s) => s.copyWith(connections: v.round())),
                  ),
                ),
                SizedBox(
                  width: 28,
                  child: Text('${s.connections}', textAlign: TextAlign.end, style: mono(13, c.text)),
                ),
              ],
            ),
          ),
        ),
        _Row(
          title: l.adaptive,
          subtitle: l.adaptiveSub,
          control: Switch(
            key: const Key('set-adaptive'),
            value: s.adaptive,
            onChanged: (v) => upd(ref, (s) => s.copyWith(adaptive: v)),
          ),
        ),
        _Row(
          title: l.atOnce,
          subtitle: l.atOnceSub,
          control: _Stepper(
            key: const Key('set-at-once'),
            value: s.maxActive,
            min: 0,
            max: 32,
            zeroLabel: l.noLimitShort,
            onChanged: (v) => upd(ref, (s) => s.copyWith(maxActive: v)),
          ),
        ),
        _Row(
          title: l.retries,
          subtitle: l.retriesSub,
          control: Text(l.retriesValue, style: ui(13, c.muted)),
        ),
        _Row(
          title: l.expiredLinks,
          subtitle: l.expiredLinksSub,
          control: Icon(Icons.check_circle_rounded, color: c.success, size: 20),
        ),
      ],
    );
  }
}

class _Speed extends ConsumerStatefulWidget {
  const _Speed();
  @override
  ConsumerState<_Speed> createState() => _SpeedState();
}

class _SpeedState extends ConsumerState<_Speed> {
  late final _limit = TextEditingController(text: '${ref.read(settingsProvider).speedLimitKBps}');
  late final _quota = TextEditingController(text: '${ref.read(settingsProvider).quotaMBPerHour}');

  @override
  void dispose() {
    _limit.dispose();
    _quota.dispose();
    super.dispose();
  }

  void upd(AppSettings Function(AppSettings) f) => ref.read(settingsProvider.notifier).update(f);

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final s = ref.watch(settingsProvider);
    Widget num(TextEditingController ctl, String suffix, Key key, void Function(int) set) => SizedBox(
      width: 150,
      child: TextField(
        key: key,
        controller: ctl,
        keyboardType: TextInputType.number,
        style: mono(13, c.text),
        decoration: InputDecoration(suffixText: suffix),
        onSubmitted: (v) => set(int.tryParse(v.trim()) ?? 0),
        onTapOutside: (_) => set(int.tryParse(ctl.text.trim()) ?? 0),
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Title(l.setSpeed, l.setSpeedSub),
        _Row(
          title: l.speedLimit,
          subtitle: l.speedLimitSub,
          control: Switch(
            key: const Key('set-limit-on'),
            value: s.speedLimitOn,
            onChanged: (v) => upd((s) => s.copyWith(speedLimitOn: v)),
          ),
        ),
        _Row(
          title: l.limitValue,
          control: num(_limit, 'KB/s', const Key('set-limit'), (v) => upd((s) => s.copyWith(speedLimitKBps: v.clamp(1, 10000000)))),
        ),
        _Row(
          title: l.quota,
          subtitle: l.quotaSub,
          control: Switch(
            key: const Key('set-quota-on'),
            value: s.quotaOn,
            onChanged: (v) => upd((s) => s.copyWith(quotaOn: v)),
          ),
        ),
        _Row(
          title: l.quotaValue,
          control: num(_quota, l.mbPerHour, const Key('set-quota'), (v) => upd((s) => s.copyWith(quotaMBPerHour: v.clamp(1, 100000000)))),
        ),
      ],
    );
  }
}

/// Where the extension folders are: next to falcon.exe (the installer puts them there).
String extensionFolder(String browser) {
  final exe = File(Platform.resolvedExecutable).parent.path;
  return '$exe${Platform.pathSeparator}extension${Platform.pathSeparator}$browser';
}

class _Browser extends ConsumerStatefulWidget {
  const _Browser();
  @override
  ConsumerState<_Browser> createState() => _BrowserState();
}

class _BrowserState extends ConsumerState<_Browser> {
  late final s0 = ref.read(settingsProvider);
  late final _types = TextEditingController(text: s0.takeoverTypes);
  late final _min = TextEditingController(text: '${s0.takeoverMinKB}');
  late final _skip = TextEditingController(text: s0.takeoverSkipSites.join(', '));
  late final _always = TextEditingController(text: s0.takeoverAlwaysSites.join(', '));
  String? _ffmpeg;
  int _lastSeen = 0;
  String? _problem;

  @override
  void initState() {
    super.initState();
    _refresh();
  }

  Future<void> _refresh() async {
    final e = ref.read(engineProvider);
    final ff = await e.ffmpegLocation();
    final seen = await e.browserLastSeen();
    final problem = await e.browserProblem();
    if (mounted) {
      setState(() {
        _ffmpeg = ff;
        _lastSeen = seen;
        _problem = problem;
      });
    }
  }

  @override
  void dispose() {
    _types.dispose();
    _min.dispose();
    _skip.dispose();
    _always.dispose();
    super.dispose();
  }

  void upd(AppSettings Function(AppSettings) f) => ref.read(settingsProvider.notifier).update(f);

  static List<String> _sites(String t) =>
      t.split(RegExp(r'[\s,;]+')).map((e) => e.trim().toLowerCase().replaceFirst(RegExp(r'^https?://'), '').split('/').first).where((e) => e.isNotEmpty).toList();

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final s = ref.watch(settingsProvider);
    Widget field(TextEditingController ctl, Key key, void Function(String) set, {int lines = 1, String? hint, double width = 360}) => SizedBox(
      width: width,
      child: TextField(
        key: key,
        controller: ctl,
        minLines: lines,
        maxLines: lines,
        style: mono(12.5, c.text),
        decoration: InputDecoration(hintText: hint),
        onSubmitted: set,
        onTapOutside: (_) => set(ctl.text),
      ),
    );
    final seen = _lastSeen == 0 ? null : DateTime.fromMillisecondsSinceEpoch(_lastSeen * 1000);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Title(l.setBrowser, l.setBrowserSub),
        Container(
          padding: const EdgeInsets.all(14),
          decoration: BoxDecoration(color: c.surface2, borderRadius: BorderRadius.circular(10)),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Icon(seen == null ? Icons.link_off_rounded : Icons.link_rounded, size: 17, color: seen == null ? c.muted : c.success),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      seen == null ? l.browserNotSeen : l.browserSeen(TimeOfDay.fromDateTime(seen).format(context)),
                      key: const Key('set-browser-seen'),
                      style: ui(13, c.text, weight: FontWeight.w500),
                    ),
                  ),
                  TextButton(onPressed: _refresh, child: Text(l.check, style: ui(12.5, c.accent))),
                ],
              ),
              if (_problem != null) Text(l.browserProblem(_problem!), key: const Key('set-browser-problem'), style: ui(12.5, c.danger)),
              const SizedBox(height: 6),
              Text(l.installExtensionChrome, style: ui(12.5, c.muted)),
              const SizedBox(height: 4),
              Text(l.installExtensionFirefox, style: ui(12.5, c.muted)),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                children: [
                  FButton(compact: true, icon: Icons.folder_open_rounded, label: l.chromeEdgeFolder, onPressed: () => FalconActions(ref, context).openInShell(extensionFolder('chromium'))),
                  FButton(compact: true, icon: Icons.folder_open_rounded, label: l.firefoxFolder, onPressed: () => FalconActions(ref, context).openInShell(extensionFolder('firefox'))),
                ],
              ),
            ],
          ),
        ),
        _Row(
          title: l.takeover,
          subtitle: l.takeoverSub,
          control: Switch(key: const Key('set-takeover'), value: s.browserTakeover, onChanged: (v) => upd((s) => s.copyWith(browserTakeover: v))),
        ),
        _Row(
          title: l.askEachDownload,
          subtitle: l.askEachDownloadSub,
          control: Switch(key: const Key('set-browser-ask'), value: s.browserAsk, onChanged: (v) => upd((s) => s.copyWith(browserAsk: v))),
        ),
        _Row(
          title: l.takeoverTypes,
          subtitle: l.takeoverTypesSub,
          control: field(_types, const Key('set-types'), (v) => upd((s) => s.copyWith(takeoverTypes: v.trim().isEmpty ? AppSettings.defaultTakeoverTypes : v.trim())), lines: 3),
        ),
        _Row(
          title: l.takeoverMin,
          control: field(_min, const Key('set-min-kb'), (v) => upd((s) => s.copyWith(takeoverMinKB: (int.tryParse(v.trim()) ?? 0).clamp(0, 100000000))), width: 150),
        ),
        _Row(
          title: l.skipSites,
          subtitle: l.skipSitesSub,
          control: field(_skip, const Key('set-skip'), (v) => upd((s) => s.copyWith(takeoverSkipSites: _sites(v))), hint: 'example.com, intranet.local'),
        ),
        _Row(
          title: l.alwaysSites,
          subtitle: l.alwaysSitesSub,
          control: field(_always, const Key('set-always'), (v) => upd((s) => s.copyWith(takeoverAlwaysSites: _sites(v))), hint: 'files.example.com'),
        ),
        _Row(
          title: l.videoButton,
          subtitle: l.videoButtonSub,
          control: Switch(key: const Key('set-video-button'), value: s.videoButton, onChanged: (v) => upd((s) => s.copyWith(videoButton: v))),
        ),
        _Row(
          title: l.ffmpeg,
          subtitle: _ffmpeg == null ? l.ffmpegMissing : l.ffmpegFound(_ffmpeg!),
          control: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (s.ffmpegPath.isNotEmpty)
                TextButton(
                  onPressed: () async {
                    await ref.read(settingsProvider.notifier).update((s) => s.copyWith(ffmpegPath: ''));
                    _refresh();
                  },
                  child: Text(l.reset, style: ui(12.5, c.muted)),
                ),
              FButton(
                compact: true,
                label: l.chooseFfmpeg,
                onPressed: () async {
                  final f = await openFile(acceptedTypeGroups: const [XTypeGroup(label: 'ffmpeg', extensions: ['exe'])]);
                  if (f != null) {
                    await ref.read(settingsProvider.notifier).update((s) => s.copyWith(ffmpegPath: f.path));
                    _refresh();
                  }
                },
              ),
            ],
          ),
        ),
        const SizedBox(height: 8),
        Text(l.ffmpegWhere, style: ui(12, c.muted)),
        const SizedBox(height: 4),
        Text(l.noDrmNote, style: ui(12, c.muted)),
      ],
    );
  }
}

class _Categories extends ConsumerWidget with _Upd {
  const _Categories();
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = context.l;
    final s = ref.watch(settingsProvider);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Title(l.setCategories, l.setCategoriesSub),
        for (final k in categoryOrder)
          _Row(
            title: categoryName(context, k),
            subtitle: s.folderFor(k, categoryFolderNames[k] ?? ''),
            control: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (s.categoryFolders.containsKey(k))
                  TextButton(
                    onPressed: () => upd(ref, (s) => s.copyWith(categoryFolders: {...s.categoryFolders}..remove(k))),
                    child: Text(l.reset),
                  ),
                FButton(
                  compact: true,
                  label: l.change,
                  onPressed: () async {
                    final p = await getDirectoryPath(initialDirectory: s.folderFor(k, categoryFolderNames[k] ?? ''));
                    if (p != null) upd(ref, (s) => s.copyWith(categoryFolders: {...s.categoryFolders, k: p}));
                  },
                ),
              ],
            ),
          ),
      ],
    );
  }
}

/// Customizable toolbar and columns.
class _Appearance extends ConsumerWidget with _Upd {
  const _Appearance();
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.fc;
    final l = context.l;
    final s = ref.watch(settingsProvider);
    String tbName(String k) => switch (k) {
      'resume' => l.resume,
      'pause' => l.pause,
      'stopAll' => l.stopAll,
      'delete' => l.delete,
      'startQueue' => l.startQueue,
      'stopQueue' => l.stopQueue,
      'batch' => l.batch,
      'scheduler' => l.tbScheduler,
      'grabber' => l.tbGrabber,
      'import' => l.importList,
      'export' => l.exportList,
      'openFolder' => l.openFolder,
      'settings' => l.settings,
      _ => k,
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Title(l.setAppearance, l.setAppearanceSub),
        Text(l.toolbarButtons, style: ui(13.5, c.text, weight: FontWeight.w500)),
        const SizedBox(height: 8),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            for (final k in AppSettings.allToolbar)
              FilterChip(
                key: Key('tb-opt-$k'),
                label: Text(tbName(k)),
                selected: s.toolbar.contains(k),
                onSelected: (on) => upd(ref, (s) {
                  final t = List<String>.of(s.toolbar);
                  if (on) {
                    t.insert(k == 'settings' ? t.length : (t.contains('settings') ? t.indexOf('settings') : t.length), k);
                  } else {
                    t.remove(k);
                  }
                  // no separators at the edges or doubled
                  final clean = <String>[];
                  for (final e in t) {
                    if (e == '|' && (clean.isEmpty || clean.last == '|')) continue;
                    clean.add(e);
                  }
                  while (clean.isNotEmpty && clean.last == '|') {
                    clean.removeLast();
                  }
                  return s.copyWith(toolbar: clean);
                }),
              ),
          ],
        ),
        const SizedBox(height: 20),
        Text(l.listColumns, style: ui(13.5, c.text, weight: FontWeight.w500)),
        const SizedBox(height: 8),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            for (final k in AppSettings.allColumns)
              FilterChip(
                label: Text(columnTitle(context, k)),
                selected: s.columns.contains(k),
                onSelected: k == 'name'
                    ? null
                    : (on) => upd(ref, (s) {
                        final cols = List<String>.of(s.columns);
                        on ? cols.add(k) : cols.remove(k);
                        cols.sort((a, b) => AppSettings.allColumns.indexOf(a).compareTo(AppSettings.allColumns.indexOf(b)));
                        return s.copyWith(columns: cols);
                      }),
              ),
          ],
        ),
        const SizedBox(height: 20),
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: TextButton.icon(
            onPressed: () => upd(ref, (s) => s.copyWith(toolbar: AppSettings.defaultToolbar, columns: AppSettings.defaultColumns)),
            icon: const Icon(Icons.refresh_rounded, size: 16),
            label: Text(l.restoreDefaults),
          ),
        ),
      ],
    );
  }
}
