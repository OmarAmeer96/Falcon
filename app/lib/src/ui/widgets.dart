import 'package:material_ui/material_ui.dart';

import '../engine/engine_api.dart';
import '../l10n/gen/app_localizations.dart';
import 'theme.dart';

extension L10n on BuildContext {
  S get l => S.of(this);
}

/// Icon per category, matching the Figma design.
IconData categoryIcon(String key) => switch (key) {
  'video' => Icons.smart_display_outlined,
  'music' => Icons.music_note_outlined,
  'documents' => Icons.description_outlined,
  'compressed' => Icons.inventory_2_outlined,
  'programs' => Icons.web_asset_outlined,
  _ => Icons.insert_drive_file_outlined,
};

(Color, Color) categoryColors(BuildContext context, String key) {
  final c = context.fc;
  return switch (key) {
    'video' => (c.accent, c.accentSoft),
    'music' => (c.queued, c.queuedSoft),
    'documents' => (c.success, c.successSoft),
    'compressed' => (c.warning, c.warningSoft),
    'programs' => (c.accent, c.accentSoft),
    _ => (c.muted, c.surface2),
  };
}

String categoryName(BuildContext context, String key) {
  final l = context.l;
  return switch (key) {
    'video' => l.catVideo,
    'music' => l.catMusic,
    'documents' => l.catDocuments,
    'compressed' => l.catCompressed,
    'programs' => l.catPrograms,
    _ => l.catGeneral,
  };
}

class CategoryBadge extends StatelessWidget {
  const CategoryBadge(this.category, {super.key, this.size = 28});
  final String category;
  final double size;

  @override
  Widget build(BuildContext context) {
    final (fg, bg) = categoryColors(context, category);
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(color: bg, borderRadius: BorderRadius.circular(6)),
      child: Icon(categoryIcon(category), size: size * 0.55, color: fg),
    );
  }
}

/// Status label for a download state.
String stateText(BuildContext context, DownloadItem d) {
  final l = context.l;
  if (d.waitingForQuota) return l.stQuota;
  return switch (d.state) {
    'downloading' => l.stDownloading,
    'paused' => l.stPaused,
    'completed' => l.stCompleted,
    'queued' => l.stQueued,
    'failed' => l.stFailed,
    'needs_new_address' => l.stNeedsLink,
    'remote_changed' => l.stChanged,
    'disk_full' => l.stDiskFull,
    'verifying' => l.stVerifying,
    'checksum_mismatch' => l.stChecksum,
    _ => d.state,
  };
}

class StatusChip extends StatelessWidget {
  const StatusChip(this.item, {super.key});
  final DownloadItem item;

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final (IconData icon, Color fg, Color bg) = switch (item.state) {
      _ when item.waitingForQuota => (Icons.hourglass_bottom_rounded, c.warning, c.warningSoft),
      'downloading' || 'verifying' => (Icons.download_rounded, c.accent, c.accentSoft),
      'completed' => (Icons.check_rounded, c.success, c.successSoft),
      'paused' => (Icons.pause_rounded, c.warning, c.warningSoft),
      'queued' => (Icons.format_list_bulleted_rounded, c.queued, c.queuedSoft),
      'needs_new_address' => (Icons.link_off_rounded, c.danger, c.dangerSoft),
      _ => (Icons.error_outline_rounded, c.danger, c.dangerSoft),
    };
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
      decoration: BoxDecoration(color: bg, borderRadius: BorderRadius.circular(6)),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 13, color: fg),
          const SizedBox(width: 5),
          Flexible(
            child: Text(
              stateText(context, item),
              overflow: TextOverflow.ellipsis,
              style: ui(12, fg, weight: FontWeight.w500),
            ),
          ),
        ],
      ),
    );
  }
}

/// Primary / secondary buttons in the Figma style.
class FButton extends StatelessWidget {
  const FButton({super.key, required this.label, this.icon, this.onPressed, this.primary = false, this.danger = false, this.compact = false});
  final String label;
  final IconData? icon;
  final VoidCallback? onPressed;
  final bool primary;
  final bool danger;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final enabled = onPressed != null;
    final bg = primary ? (danger ? c.danger : c.accent) : c.surface2;
    final fg = primary ? (Theme.of(context).brightness == Brightness.dark ? c.bg : Colors.white) : (danger ? c.danger : c.text);
    return Opacity(
      opacity: enabled ? 1 : 0.45,
      child: Material(
        color: bg,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(8),
          side: primary ? BorderSide.none : BorderSide(color: c.line),
        ),
        child: InkWell(
          borderRadius: BorderRadius.circular(8),
          onTap: onPressed,
          hoverColor: c.text.withValues(alpha: 0.05),
          child: Padding(
            padding: EdgeInsets.symmetric(horizontal: compact ? 12 : 16, vertical: compact ? 6 : 8),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                if (icon != null) ...[Icon(icon, size: 17, color: fg), const SizedBox(width: 8)],
                Flexible(
                  child: Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: ui(13.5, fg, weight: FontWeight.w500),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Section label in the sidebar ("DOWNLOADS").
class SectionLabel extends StatelessWidget {
  const SectionLabel(this.text, {super.key});
  final String text;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.fromSTEB(10, 14, 10, 4),
    child: Text(text.toUpperCase(), style: ui(11, context.fc.muted.withValues(alpha: 0.75), weight: FontWeight.w500).copyWith(letterSpacing: 0.6)),
  );
}

/// A thin progress bar with rounded ends.
class ThinBar extends StatelessWidget {
  const ThinBar({super.key, required this.value, required this.color, this.height = 4});
  final double? value;
  final Color color;
  final double height;
  @override
  Widget build(BuildContext context) => ClipRRect(
    borderRadius: BorderRadius.circular(height),
    child: SizedBox(
      height: height,
      child: Stack(
        fit: StackFit.expand,
        children: [
          ColoredBox(color: context.fc.track),
          if (value != null && value! > 0)
            FractionallySizedBox(
              alignment: AlignmentDirectional.centerStart,
              widthFactor: value!.clamp(0, 1),
              child: ColoredBox(color: color),
            ),
        ],
      ),
    ),
  );
}

Future<bool> confirm(BuildContext context, {required String title, required String body, required String yes, bool danger = false}) async {
  final r = await showDialog<bool>(
    context: context,
    builder: (ctx) {
      final c = ctx.fc;
      return AlertDialog(
        title: Text(title, style: ui(16, c.text, weight: FontWeight.w600)),
        content: Text(body, style: ui(13.5, c.muted)),
        actions: [
          FButton(label: ctx.l.cancel, onPressed: () => Navigator.pop(ctx, false)),
          FButton(label: yes, primary: true, danger: danger, onPressed: () => Navigator.pop(ctx, true)),
        ],
      );
    },
  );
  return r ?? false;
}

void toast(BuildContext context, String message, {bool error = false}) {
  final c = context.fc;
  ScaffoldMessenger.of(context).showSnackBar(
    SnackBar(
      behavior: SnackBarBehavior.floating,
      width: 460,
      backgroundColor: error ? c.dangerSoft : c.surface2,
      content: Text(message, style: ui(13, error ? c.danger : c.text)),
      duration: const Duration(seconds: 4),
    ),
  );
}
