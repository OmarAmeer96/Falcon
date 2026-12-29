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

/// A video found by the browser (HLS or DASH): pick a quality and download it.
Future<void> showVideoDialog(
  BuildContext context, {
  required String url,
  String? title,
  String? referer,
  String? cookie,
  String? userAgent,
}) => showFalconDialog<void>(
  context: context,
  builder: (_) => VideoDialog(url: url, title: title, referer: referer, cookie: cookie, userAgent: userAgent),
);

/// A file name from the page title: no characters Windows refuses, ends in .mp4.
String videoFileName(String? title) {
  var t = (title ?? '').replaceAll(RegExp(r'[\\/:*?"<>|\x00-\x1f]'), ' ').replaceAll(RegExp(r'\s+'), ' ').trim();
  if (t.length > 120) t = t.substring(0, 120).trim();
  if (t.isEmpty) t = 'video';
  return t.toLowerCase().endsWith('.mp4') ? t : '$t.mp4';
}

class VideoDialog extends ConsumerStatefulWidget {
  const VideoDialog({super.key, required this.url, this.title, this.referer, this.cookie, this.userAgent});
  final String url;
  final String? title;
  final String? referer;
  final String? cookie;
  final String? userAgent;

  @override
  ConsumerState<VideoDialog> createState() => _VideoDialogState();
}

class _VideoDialogState extends ConsumerState<VideoDialog> {
  late final _name = TextEditingController(text: videoFileName(widget.title));
  final _folder = TextEditingController();
  MediaInfo? _info;
  int _choice = 0;
  String? _error;
  bool _loading = true;
  bool _adding = false;
  String? _ffmpeg;

  @override
  void initState() {
    super.initState();
    _folder.text = ref.read(settingsProvider).folderFor('video', categoryFolderNames['video']!);
    _load();
  }

  @override
  void dispose() {
    _name.dispose();
    _folder.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    final engine = ref.read(engineProvider);
    try {
      final info = await engine.probeMedia(widget.url, referer: widget.referer, cookie: widget.cookie, userAgent: widget.userAgent);
      final ff = await engine.ffmpegLocation();
      if (!mounted) return;
      setState(() {
        _info = info;
        _ffmpeg = ff;
        _loading = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e'.replaceFirst('Exception: ', '');
        _loading = false;
      });
    }
  }

  /// Video and sound come separately: FFmpeg joins them.
  bool get _needsJoin {
    final info = _info;
    if (info == null || info.variants.isEmpty) return false;
    return info.kind == 'dash' ? info.audio.isNotEmpty : info.variants[_choice].audio != null;
  }

  Future<void> _add({required bool start}) async {
    final info = _info;
    if (info == null || info.variants.isEmpty) return;
    setState(() => _adding = true);
    final v = info.variants[_choice];
    final s = ref.read(settingsProvider);
    try {
      await ref
          .read(engineProvider)
          .add(
            AddArgs(
              url: widget.url,
              dir: _folder.text.trim(),
              fileName: _name.text.trim().isEmpty ? null : _name.text.trim(),
              connections: s.connections.clamp(1, 16),
              start: start,
              category: 'video',
              referer: widget.referer,
              cookie: widget.cookie,
              userAgent: widget.userAgent,
              mediaKind: info.kind,
              mediaVideo: v.id,
              mediaAudio: info.kind == 'dash' ? info.audio.firstOrNull?.id : v.audio,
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

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final info = _info;
    final dur = info?.durationSecs;
    return DialogFrame(
      title: l.downloadVideo,
      body: SingleChildScrollView(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (_loading)
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 28),
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    const SizedBox(width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2)),
                    const SizedBox(width: 10),
                    Text(l.readingVideo, style: ui(13, c.muted)),
                  ],
                ),
              ),
            if (_error != null) ...[const SizedBox(height: 10), Text(_error!, key: const Key('vd-error'), style: ui(13, c.danger))],
            if (info != null) ...[
              fieldLabel(context, l.quality, trailing: dur == null ? null : Text(formatEta(dur.round()), style: mono(12, c.muted))),
              for (var i = 0; i < info.variants.length; i++)
                _QualityTile(
                  key: Key('vd-q-$i'),
                  q: info.variants[i],
                  selected: i == _choice,
                  estimate: dur == null || info.variants[i].bandwidth == 0 ? null : (info.variants[i].bandwidth * dur / 8).round(),
                  onTap: () => setState(() => _choice = i),
                ),
              if (_needsJoin && _ffmpeg == null) ...[
                const SizedBox(height: 10),
                Container(
                  padding: const EdgeInsets.all(12),
                  decoration: BoxDecoration(color: c.warningSoft, borderRadius: BorderRadius.circular(8)),
                  child: Row(
                    children: [
                      Icon(Icons.info_outline_rounded, size: 16, color: c.warning),
                      const SizedBox(width: 8),
                      Expanded(child: Text(l.needsFfmpeg, key: const Key('vd-ffmpeg'), style: ui(12.5, c.text))),
                    ],
                  ),
                ),
              ],
              fieldLabel(context, l.saveAs),
              TextField(key: const Key('vd-name'), controller: _name, style: ui(13.5, c.text)),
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
              const SizedBox(height: 8),
              Text(l.noDrmNote, style: ui(11.5, c.muted)),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel, style: ui(13.5, c.text, weight: FontWeight.w500)),
        ),
        const Spacer(),
        FButton(
          key: const Key('vd-queue'),
          label: l.addToQueue,
          icon: Icons.format_list_bulleted_rounded,
          onPressed: info == null || _adding ? null : () => _add(start: false),
        ),
        const SizedBox(width: 10),
        FButton(
          key: const Key('vd-start'),
          label: l.downloadNow,
          icon: Icons.download_rounded,
          primary: true,
          onPressed: info == null || _adding ? null : () => _add(start: true),
        ),
      ],
    );
  }
}

class _QualityTile extends StatelessWidget {
  const _QualityTile({super.key, required this.q, required this.selected, required this.onTap, this.estimate});
  final MediaQuality q;
  final bool selected;
  final VoidCallback onTap;
  final int? estimate;

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    return Padding(
      padding: const EdgeInsets.only(bottom: 6),
      child: Material(
        color: selected ? c.accentSoft : c.surface2,
        borderRadius: BorderRadius.circular(8),
        child: InkWell(
          borderRadius: BorderRadius.circular(8),
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
            child: Row(
              children: [
                Icon(selected ? Icons.radio_button_checked_rounded : Icons.radio_button_off_rounded, size: 18, color: selected ? c.accent : c.muted),
                const SizedBox(width: 10),
                Expanded(child: Text(q.label, style: ui(13.5, c.text, weight: selected ? FontWeight.w600 : FontWeight.w400))),
                if (estimate != null) Text('≈ ${formatBytes(estimate)}', style: mono(12, c.muted)),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
