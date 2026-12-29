import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../engine/engine_api.dart';
import '../engine/providers.dart';
import '../settings/app_settings.dart';
import 'actions.dart';
import 'dialogs/queue_dialog.dart';
import 'dialogs/scheduler_dialog.dart';
import 'format.dart';
import 'settings_page.dart';
import 'theme.dart';
import 'widgets.dart';

class Sidebar extends ConsumerWidget {
  const Sidebar({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.fc;
    final l = context.l;
    final view = ref.watch(viewProvider);
    final counts = ref.watch(countsProvider);
    final queues = ref.watch(queuesProvider);

    Widget item(SideView v, IconData icon, String label, {Key? key, Widget? trailing, void Function(Offset)? onSecondary}) => _SideItem(
      key: key,
      icon: icon,
      label: label,
      count: counts[v] ?? 0,
      selected: view == v,
      trailing: trailing,
      onTap: () {
        ref.read(viewProvider.notifier).set(v);
        ref.read(selectionProvider.notifier).clear();
      },
      onSecondaryTapDown: onSecondary,
    );

    return Container(
      width: 240,
      decoration: BoxDecoration(
        color: c.surface,
        border: BorderDirectional(end: BorderSide(color: c.line)),
      ),
      child: Column(
        children: [
          Expanded(
            child: ListView(
              padding: const EdgeInsets.fromLTRB(12, 14, 12, 8),
              children: [
                SizedBox(
                  height: 34,
                  child: FButton(
                    key: const Key('new-download'),
                    label: l.newDownload,
                    icon: Icons.add_rounded,
                    primary: true,
                    onPressed: () => FalconActions(ref, context).newDownload(),
                  ),
                ),
                SectionLabel(l.sideDownloads),
                item(const StatusView('all'), Icons.download_outlined, l.sideAll, key: const Key('side-all')),
                item(const StatusView('downloading'), Icons.bolt_outlined, l.sideDownloading, key: const Key('side-downloading')),
                item(const StatusView('unfinished'), Icons.pause_outlined, l.sideUnfinished, key: const Key('side-unfinished')),
                item(const StatusView('completed'), Icons.check_rounded, l.sideCompleted, key: const Key('side-completed')),
                item(const StatusView('failed'), Icons.error_outline_rounded, l.sideFailed, key: const Key('side-failed')),
                SectionLabel(l.sideCategories),
                for (final k in categoryOrder) item(CategoryView(k), categoryIcon(k), categoryName(context, k), key: Key('side-cat-$k')),
                Row(
                  children: [
                    Expanded(child: SectionLabel(l.sideQueues)),
                    IconButton(
                      key: const Key('add-queue'),
                      tooltip: l.queueAdd,
                      visualDensity: VisualDensity.compact,
                      iconSize: 16,
                      color: c.muted,
                      onPressed: () => showQueueDialog(context, ref),
                      icon: const Icon(Icons.add_rounded),
                    ),
                  ],
                ),
                for (final q in queues)
                  item(
                    QueueView(q.id),
                    q.id == 1 ? Icons.format_list_bulleted_rounded : Icons.schedule_rounded,
                    q.name,
                    key: Key('side-queue-${q.id}'),
                    trailing: q.running ? Icon(Icons.play_arrow_rounded, size: 14, color: c.success) : null,
                    onSecondary: (at) => _queueMenu(context, ref, q, at),
                  ),
              ],
            ),
          ),
          const Padding(padding: EdgeInsets.fromLTRB(12, 0, 12, 12), child: _LimiterCard()),
        ],
      ),
    );
  }

  Future<void> _queueMenu(BuildContext context, WidgetRef ref, QueueInfo q, Offset at) async {
    final l = context.l;
    final v = await showMenu<String>(
      context: context,
      position: RelativeRect.fromLTRB(at.dx, at.dy, at.dx + 1, at.dy + 1),
      items: [
        PopupMenuItem(value: 'toggle', child: Text(q.running ? l.queueStop : l.queueStart)),
        PopupMenuItem(value: 'edit', child: Text(l.queueEdit)),
        if (ref.read(advancedProvider) != null) PopupMenuItem(value: 'schedule', child: Text(l.tbScheduler)),
        if (q.id != 1) PopupMenuItem(value: 'delete', child: Text(l.queueDelete)),
      ],
    );
    if (!context.mounted) return;
    switch (v) {
      case 'toggle':
        await ref.read(queuesProvider.notifier).save(q.copyWith(running: !q.running));
      case 'edit':
        await showQueueDialog(context, ref, queue: q);
      case 'schedule':
        await showSchedulerDialog(context, queueId: q.id);
      case 'delete':
        if (await confirm(context, title: l.queueDeleteTitle(q.name), body: l.queueDeleteBody, yes: l.delete, danger: true)) {
          await ref.read(queuesProvider.notifier).delete(q.id);
          ref.read(viewProvider.notifier).set(const StatusView('all'));
        }
    }
  }
}

class _SideItem extends StatefulWidget {
  const _SideItem({
    super.key,
    required this.icon,
    required this.label,
    required this.count,
    required this.selected,
    required this.onTap,
    this.trailing,
    this.onSecondaryTapDown,
  });
  final IconData icon;
  final String label;
  final int count;
  final bool selected;
  final VoidCallback onTap;
  final Widget? trailing;
  final void Function(Offset)? onSecondaryTapDown;

  @override
  State<_SideItem> createState() => _SideItemState();
}

class _SideItemState extends State<_SideItem> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final fg = widget.selected ? c.text : c.muted;
    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: GestureDetector(
        onTap: widget.onTap,
        onSecondaryTapDown: widget.onSecondaryTapDown == null ? null : (d) => widget.onSecondaryTapDown!(d.globalPosition),
        child: Container(
          height: 32,
          margin: const EdgeInsets.only(bottom: 2),
          padding: const EdgeInsetsDirectional.symmetric(horizontal: 10),
          decoration: BoxDecoration(color: widget.selected ? c.accentSoft : (_hover ? c.surface2 : Colors.transparent), borderRadius: BorderRadius.circular(8)),
          child: Row(
            children: [
              Icon(widget.icon, size: 17, color: widget.selected ? c.accent : c.muted),
              const SizedBox(width: 12),
              Expanded(
                child: Text(
                  widget.label,
                  overflow: TextOverflow.ellipsis,
                  style: ui(13.5, fg, weight: widget.selected ? FontWeight.w500 : FontWeight.w400),
                ),
              ),
              if (widget.trailing != null) ...[widget.trailing!, const SizedBox(width: 6)],
              if (widget.count > 0) Text('${widget.count}', style: mono(11.5, c.muted)),
            ],
          ),
        ),
      ),
    );
  }
}

/// Speed limit switch and the hourly quota, like the Figma sidebar card.
class _LimiterCard extends ConsumerStatefulWidget {
  const _LimiterCard();
  @override
  ConsumerState<_LimiterCard> createState() => _LimiterCardState();
}

class _LimiterCardState extends ConsumerState<_LimiterCard> {
  QuotaInfo? _quota;
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _poll();
    _timer = Timer.periodic(const Duration(seconds: 5), (_) => _poll());
  }

  Future<void> _poll() async {
    if (!ref.read(windowVisibleProvider) || !ref.read(settingsProvider).quotaOn) {
      if (_quota != null && mounted) setState(() => _quota = null);
      return;
    }
    final q = await ref.read(engineProvider).quotaStatus();
    if (mounted) setState(() => _quota = q);
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final s = ref.watch(settingsProvider);
    final limitText = s.speedLimitOn ? formatSpeed(s.speedLimitKBps * 1024) : l.off;
    final q = _quota;
    final quotaText = s.quotaOn ? l.quotaLine(formatBytes(q?.used ?? 0), formatBytes(s.quotaMBPerHour * 1024 * 1024)) : l.noQuota;
    return InkWell(
      borderRadius: BorderRadius.circular(10),
      onTap: () => showSettings(context, section: 'speed'),
      child: Container(
        padding: const EdgeInsets.all(13),
        decoration: BoxDecoration(
          color: c.surface2,
          borderRadius: BorderRadius.circular(10),
          border: Border.all(color: c.line),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(Icons.speed_rounded, size: 15, color: c.text),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(l.speedLimit, style: ui(13, c.text, weight: FontWeight.w500)),
                ),
                SizedBox(
                  height: 20,
                  child: FittedBox(
                    child: Switch(
                      key: const Key('limit-switch'),
                      value: s.speedLimitOn,
                      onChanged: (v) => ref.read(settingsProvider.notifier).update((s) => s.copyWith(speedLimitOn: v)),
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 6),
            Text('$limitText · $quotaText', style: ui(11.5, c.muted), maxLines: 2, overflow: TextOverflow.ellipsis),
            if (s.quotaOn) ...[const SizedBox(height: 8), ThinBar(value: (q == null || q.limit == 0) ? 0 : q.used / q.limit, color: c.accent)],
          ],
        ),
      ),
    );
  }
}
