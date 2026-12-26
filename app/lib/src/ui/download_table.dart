import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../engine/engine_api.dart';
import '../engine/providers.dart';
import '../settings/app_settings.dart';
import 'actions.dart';
import 'format.dart';
import 'theme.dart';
import 'widgets.dart';

const double rowHeight = 48;

/// Column widths; the name column takes the rest.
const Map<String, double> columnWidths = {
  'size': 84,
  'progress': 190,
  'speed': 104,
  'eta': 92,
  'status': 150,
  'added': 112,
  'category': 112,
  'connections': 76,
  'folder': 180,
};

String columnTitle(BuildContext context, String key) {
  final l = context.l;
  return switch (key) {
    'name' => l.colName,
    'size' => l.colSize,
    'progress' => l.colProgress,
    'speed' => l.colSpeed,
    'eta' => l.colEta,
    'status' => l.colStatus,
    'added' => l.colAdded,
    'category' => l.colCategory,
    'connections' => l.colConnections,
    'folder' => l.colFolder,
    _ => key,
  };
}

/// The download list: sortable, searchable, multi-select, with live progress.
/// Only the rows on screen are built, so 1,000+ downloads stay smooth.
class DownloadTable extends ConsumerWidget {
  const DownloadTable({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.fc;
    final rows = ref.watch(visibleDownloadsProvider);
    final columns = ref.watch(settingsProvider.select((s) => s.columns));
    final view = ref.watch(viewProvider);
    final reorderable = view is QueueView && ref.watch(searchProvider).isEmpty;

    final body = rows.isEmpty
        ? const _EmptyState()
        : reorderable
        ? ReorderableListView.builder(
            key: const Key('download-list'),
            itemExtent: rowHeight,
            buildDefaultDragHandles: false,
            itemCount: rows.length,
            onReorder: (from, to) async {
              final ids = [for (final d in rows) d.id];
              final id = ids.removeAt(from);
              ids.insert(to > from ? to - 1 : to, id);
              await ref.read(engineProvider).reorderQueue(view.id, ids);
              await ref.read(downloadsProvider.notifier).reload();
            },
            itemBuilder: (ctx, i) => _Row(key: ValueKey(rows[i].id), item: rows[i], index: i, columns: columns, dragHandle: true),
          )
        : ListView.builder(
            key: const Key('download-list'),
            itemExtent: rowHeight,
            itemCount: rows.length,
            itemBuilder: (ctx, i) => _Row(key: ValueKey(rows[i].id), item: rows[i], index: i, columns: columns, dragHandle: false),
          );

    return Container(
      color: c.bg,
      child: Column(
        children: [
          _Header(columns: columns, queueOrder: view is QueueView),
          Expanded(child: Scrollbar(child: body)),
        ],
      ),
    );
  }
}

class _Header extends ConsumerWidget {
  const _Header({required this.columns, required this.queueOrder});
  final List<String> columns;
  final bool queueOrder;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.fc;
    final s = ref.watch(settingsProvider.select((s) => (s.sortColumn, s.sortAscending)));

    Widget cell(String key) {
      final active = !queueOrder && s.$1 == key;
      final label = Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Flexible(
            child: Text(
              columnTitle(context, key),
              overflow: TextOverflow.ellipsis,
              style: ui(12, active ? c.text : c.muted, weight: active ? FontWeight.w600 : FontWeight.w400),
            ),
          ),
          if (active) Icon(s.$2 ? Icons.keyboard_arrow_up_rounded : Icons.keyboard_arrow_down_rounded, size: 15, color: c.text),
        ],
      );
      final tap = InkWell(
        key: Key('col-$key'),
        onTap: queueOrder
            ? null
            : () => ref
                  .read(settingsProvider.notifier)
                  .update((st) => st.copyWith(sortColumn: key, sortAscending: st.sortColumn == key ? !st.sortAscending : key == 'name')),
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          child: Padding(padding: const EdgeInsetsDirectional.only(start: 16), child: label),
        ),
      );
      return key == 'name' ? Expanded(child: tap) : SizedBox(width: columnWidths[key] ?? 100, child: tap);
    }

    return GestureDetector(
      onSecondaryTapDown: (d) => _columnsMenu(context, ref, d.globalPosition),
      child: Container(
        height: 34,
        decoration: BoxDecoration(
          color: c.bg,
          border: Border(bottom: BorderSide(color: c.line)),
        ),
        child: Row(children: [for (final k in columns) cell(k), const SizedBox(width: 8)]),
      ),
    );
  }

  Future<void> _columnsMenu(BuildContext context, WidgetRef ref, Offset at) async {
    final current = ref.read(settingsProvider).columns;
    final v = await showMenu<String>(
      context: context,
      position: RelativeRect.fromLTRB(at.dx, at.dy, at.dx + 1, at.dy + 1),
      items: [
        for (final k in AppSettings.allColumns)
          CheckedPopupMenuItem(value: k, enabled: k != 'name', checked: current.contains(k), child: Text(columnTitle(context, k))),
      ],
    );
    if (v == null) return;
    await ref.read(settingsProvider.notifier).update((s) {
      final cols = List<String>.of(s.columns);
      if (cols.contains(v)) {
        cols.remove(v);
      } else {
        // keep the standard order
        cols.add(v);
        cols.sort((a, b) => AppSettings.allColumns.indexOf(a).compareTo(AppSettings.allColumns.indexOf(b)));
      }
      return s.copyWith(columns: cols);
    });
  }
}

class _Row extends ConsumerStatefulWidget {
  const _Row({super.key, required this.item, required this.index, required this.columns, required this.dragHandle});
  final DownloadItem item;
  final int index;
  final List<String> columns;
  final bool dragHandle;

  @override
  ConsumerState<_Row> createState() => _RowState();
}

class _RowState extends ConsumerState<_Row> {
  bool _hover = false;

  void _tap() {
    final sel = ref.read(selectionProvider.notifier);
    final keys = HardwareKeyboard.instance;
    if (keys.isControlPressed) {
      sel.toggle(widget.item.id);
    } else if (keys.isShiftPressed) {
      sel.range(widget.item.id, [for (final d in ref.read(visibleDownloadsProvider)) d.id]);
    } else {
      sel.only(widget.item.id);
    }
  }

  Future<void> _menu(Offset at) async {
    final d = widget.item;
    if (!ref.read(selectionProvider).ids.contains(d.id)) ref.read(selectionProvider.notifier).only(d.id);
    final a = FalconActions(ref, context);
    final l = context.l;
    final queues = ref.read(queuesProvider);
    final v = await showMenu<String>(
      context: context,
      position: RelativeRect.fromLTRB(at.dx, at.dy, at.dx + 1, at.dy + 1),
      items: [
        if (d.isFinished) PopupMenuItem(value: 'open', child: Text(l.openFile)),
        PopupMenuItem(value: 'folder', child: Text(l.openFolder)),
        const PopupMenuDivider(),
        if (d.canResume && d.state != 'needs_new_address') PopupMenuItem(value: 'resume', child: Text(l.resume)),
        if (d.isActive || d.state == 'queued') PopupMenuItem(value: 'pause', child: Text(l.pause)),
        if (d.canResume && d.state != 'queued') PopupMenuItem(value: 'enqueue', child: Text(l.addToQueue)),
        if (!d.isFinished) PopupMenuItem(value: 'refresh', child: Text(l.refreshLink)),
        if (!d.isFinished) PopupMenuItem(value: 'limit', child: Text(l.limitThis)),
        PopupMenuItem(value: 'copy', child: Text(l.copyAddress)),
        const PopupMenuDivider(),
        for (final q in queues) PopupMenuItem(value: 'q${q.id}', child: Text(l.moveToQueue(q.name))),
        const PopupMenuDivider(),
        PopupMenuItem(
          value: 'delete',
          child: Text(l.delete, style: TextStyle(color: context.fc.danger)),
        ),
      ],
    );
    switch (v) {
      case 'open':
        a.openFile(d);
      case 'folder':
        a.openFolder(d);
      case 'resume':
        await a.resume();
      case 'pause':
        await a.pause();
      case 'enqueue':
        await a.enqueue();
      case 'refresh':
        await a.refreshLink(d);
      case 'limit':
        await a.setDownloadLimit(d);
      case 'copy':
        await a.copyAddress(d);
      case 'delete':
        await a.delete();
      case final s? when s.startsWith('q'):
        await a.moveToQueue(int.parse(s.substring(1)));
    }
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final d = widget.item;
    final selected = ref.watch(selectionProvider.select((s) => s.ids.contains(d.id)));

    Widget cell(String key) {
      final Widget child = switch (key) {
        'name' => Row(
          children: [
            if (widget.dragHandle)
              ReorderableDragStartListener(
                index: widget.index,
                child: MouseRegion(
                  cursor: SystemMouseCursors.grab,
                  child: Padding(
                    padding: const EdgeInsetsDirectional.only(end: 8),
                    child: Icon(Icons.drag_indicator_rounded, size: 16, color: c.muted),
                  ),
                ),
              ),
            CategoryBadge(d.category),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    d.fileName,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: ui(13.5, c.text, weight: FontWeight.w500),
                  ),
                  Text(d.host, maxLines: 1, overflow: TextOverflow.ellipsis, style: ui(11.5, c.muted)),
                ],
              ),
            ),
          ],
        ),
        'size' => Text(formatBytes(d.total), style: mono(12.5, c.muted)),
        'progress' => _ProgressCell(item: d),
        'speed' => Text(d.isActive ? formatSpeed(d.speed) : '—', style: mono(12.5, d.isActive ? c.text : c.muted)),
        'eta' => Text(d.isActive ? formatEta(d.etaSecs) : '—', style: mono(12.5, c.muted)),
        'status' => Align(alignment: AlignmentDirectional.centerStart, child: StatusChip(d)),
        'added' => Text(formatAdded(context, d.createdAt), style: ui(12.5, c.muted)),
        'category' => Text(categoryName(context, d.category), style: ui(12.5, c.muted)),
        'connections' => Text(d.isActive ? '${d.connections}/${d.maxConnections}' : '—', style: mono(12.5, c.muted)),
        'folder' => Text(d.folder, maxLines: 1, overflow: TextOverflow.ellipsis, style: ui(12, c.muted)),
        _ => const SizedBox(),
      };
      final padded = Padding(
        padding: const EdgeInsetsDirectional.only(start: 16),
        child: Align(alignment: AlignmentDirectional.centerStart, child: child),
      );
      return key == 'name' ? Expanded(child: padded) : SizedBox(width: columnWidths[key] ?? 100, child: padded);
    }

    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      // Select on pointer down (no wait for a possible double click); open on double click.
      child: Listener(
        onPointerDown: (e) {
          if (e.buttons == kPrimaryMouseButton) _tap();
        },
        child: GestureDetector(
          key: Key('row-${d.id}'),
          behavior: HitTestBehavior.opaque,
          onDoubleTap: () {
            final a = FalconActions(ref, context);
            d.isFinished ? a.openFile(d) : (d.canResume ? a.resume() : a.pause());
          },
          onSecondaryTapDown: (e) => _menu(e.globalPosition),
          child: Container(
            height: rowHeight,
            decoration: BoxDecoration(
              color: selected ? c.accentSoft : (_hover ? c.surface : Colors.transparent),
              border: Border(bottom: BorderSide(color: c.line.withValues(alpha: 0.6))),
            ),
            child: Row(children: [for (final k in widget.columns) cell(k), const SizedBox(width: 8)]),
          ),
        ),
      ),
    );
  }
}

class _ProgressCell extends StatelessWidget {
  const _ProgressCell({required this.item});
  final DownloadItem item;

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final d = item;
    final color = switch (d.state) {
      'completed' => c.success,
      'paused' => c.warning,
      'queued' => c.queued,
      _ when d.isFailed => c.danger,
      _ => c.accent,
    };
    final pct = d.fraction == null ? '' : '${(d.fraction! * 100).floor()}%';
    final String detail;
    if (d.state == 'completed') {
      detail = '100%';
    } else if (d.isFailed && d.state != 'failed') {
      detail = '$pct · ${stateText(context, d)}';
    } else if (d.total == null && d.downloaded > 0) {
      detail = formatBytes(d.downloaded);
    } else {
      detail = d.downloaded > 0 ? '$pct · ${formatBytes(d.downloaded)}' : (pct.isEmpty ? '' : pct);
    }
    return Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.only(end: 12),
          child: ThinBar(value: d.fraction, color: color),
        ),
        const SizedBox(height: 5),
        Text(detail, maxLines: 1, overflow: TextOverflow.ellipsis, style: mono(11, c.muted)),
      ],
    );
  }
}

class _EmptyState extends ConsumerWidget {
  const _EmptyState();
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = context.fc;
    final l = context.l;
    final searching = ref.watch(searchProvider).isNotEmpty;
    return Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(searching ? Icons.search_off_rounded : Icons.download_for_offline_outlined, size: 40, color: c.muted),
          const SizedBox(height: 12),
          Text(searching ? l.noMatches : l.emptyTitle, style: ui(15, c.text, weight: FontWeight.w500)),
          const SizedBox(height: 6),
          if (!searching) Text(l.emptyBody, style: ui(13, c.muted)),
          if (!searching) ...[
            const SizedBox(height: 16),
            FButton(label: l.newDownload, icon: Icons.add_rounded, primary: true, onPressed: () => FalconActions(ref, context).newDownload()),
          ],
        ],
      ),
    );
  }
}
