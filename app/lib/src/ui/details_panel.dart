import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../engine/engine_api.dart';
import '../engine/providers.dart';
import 'actions.dart';
import 'format.dart';
import 'segment_bar.dart';
import 'theme.dart';
import 'widgets.dart';

/// Bottom panel for the focused download: segment map and one tile per connection.
class DetailsPanel extends ConsumerWidget {
  const DetailsPanel({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.fc;
    final l = context.l;
    final focused = ref.watch(selectionProvider.select((s) => s.focused));
    final d = focused == null ? null : ref.watch(downloadsProvider.select((m) => m[focused]));
    if (d == null) return const SizedBox.shrink();

    final facts = <String>[
      if (d.isActive) l.nConnections(d.connections) else l.upToConnections(d.maxConnections),
      d.resumable ? l.resumable : l.notResumable,
      if (d.hasValidator) l.validatorChecked,
      if (d.speedLimit > 0) l.limitedTo(formatSpeed(d.speedLimit)),
    ];
    final segs = d.segments;
    return Container(
      key: const Key('details'),
      padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
      decoration: BoxDecoration(
        color: c.surface,
        border: Border(top: BorderSide(color: c.line)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              Flexible(
                child: Text(
                  d.fileName,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: ui(13.5, c.text, weight: FontWeight.w600),
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Text(facts.join(' · '), maxLines: 1, overflow: TextOverflow.ellipsis, style: ui(12, c.muted)),
              ),
              if (d.isActive) Text(formatSpeed(d.speed), style: mono(13, c.accent, weight: FontWeight.w600)),
            ],
          ),
          if (d.error != null) ...[
            const SizedBox(height: 8),
            Row(
              children: [
                Icon(Icons.info_outline_rounded, size: 15, color: c.danger),
                const SizedBox(width: 6),
                Expanded(child: Text(d.error!, style: ui(12.5, c.danger))),
                if (d.state == 'needs_new_address')
                  FButton(compact: true, label: l.refreshLink, icon: Icons.link_rounded, onPressed: () => FalconActions(ref, context).refreshLink(d)),
              ],
            ),
          ],
          const SizedBox(height: 10),
          SegmentBar(item: d, height: 12),
          if (segs.isNotEmpty && d.total != null) ...[
            const SizedBox(height: 10),
            SizedBox(
              height: 44,
              child: ListView.separated(
                scrollDirection: Axis.horizontal,
                itemCount: segs.length,
                separatorBuilder: (_, _) => const SizedBox(width: 8),
                itemBuilder: (ctx, i) => _ConnTile(index: i, seg: segs[i], active: d.isActive),
              ),
            ),
          ],
        ],
      ),
    );
  }
}

class _ConnTile extends StatelessWidget {
  const _ConnTile({required this.index, required this.seg, required this.active});
  final int index;
  final Segment seg;
  final bool active;

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    return Container(
      width: 119,
      padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 4),
      decoration: BoxDecoration(
        color: c.bg,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: c.line),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          Row(
            children: [
              Text('#${index + 1}', style: mono(11, c.muted)),
              const SizedBox(width: 6),
              Text(seg.done ? l.done : '${(seg.fraction * 100).floor()}%', style: ui(11.5, seg.done ? c.success : c.text, weight: FontWeight.w600)),
            ],
          ),
          const SizedBox(height: 2),
          Text(active && seg.speed > 0 ? formatSpeed(seg.speed) : '—', style: mono(11, c.muted)),
        ],
      ),
    );
  }
}
