import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../engine/providers.dart';
import 'actions.dart';
import 'dialogs/grabber_dialog.dart';
import 'dialogs/scheduler_dialog.dart';
import 'settings_page.dart';
import 'theme.dart';
import 'widgets.dart';

/// Toolbar: buttons chosen in Settings (customizable), then the search box.
class FalconToolbar extends ConsumerStatefulWidget {
  const FalconToolbar({super.key, required this.searchFocus});
  final FocusNode searchFocus;

  @override
  ConsumerState<FalconToolbar> createState() => _FalconToolbarState();
}

class _FalconToolbarState extends ConsumerState<FalconToolbar> {
  final _search = TextEditingController();

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final items = ref.watch(settingsProvider.select((s) => s.toolbar));
    final sel = ref.watch(selectionProvider).ids;
    final all = ref.watch(downloadsProvider);
    final selected = [
      for (final id in sel)
        if (all[id] != null) all[id]!,
    ];
    final a = FalconActions(ref, context);
    final view = ref.watch(viewProvider);
    final queues = ref.watch(queuesProvider);
    final queueId = view is QueueView ? view.id : 1;
    final queueRunning = queues.any((q) => q.id == queueId && q.running);

    Widget? button(String key) => switch (key) {
      'resume' => _TbButton(
        key: const Key('tb-resume'),
        icon: Icons.play_arrow_outlined,
        label: l.resume,
        onTap: selected.any((d) => d.canResume) ? a.resume : null,
      ),
      'pause' => _TbButton(
        key: const Key('tb-pause'),
        icon: Icons.pause_outlined,
        label: l.pause,
        onTap: selected.any((d) => d.isActive || d.state == 'queued') ? a.pause : null,
      ),
      'stopAll' => _TbButton(
        key: const Key('tb-stop-all'),
        icon: Icons.stop_outlined,
        label: l.stopAll,
        onTap: all.values.any((d) => d.isActive) || queues.any((q) => q.running) ? a.stopAll : null,
      ),
      'delete' => _TbButton(
        key: const Key('tb-delete'),
        icon: Icons.delete_outline_rounded,
        label: l.delete,
        danger: true,
        onTap: selected.isNotEmpty ? a.delete : null,
      ),
      'startQueue' =>
        queueRunning
            ? _TbButton(key: const Key('tb-stop-queue'), icon: Icons.stop_circle_outlined, label: l.stopQueue, onTap: () => a.setQueueRunning(false))
            : _TbButton(key: const Key('tb-start-queue'), icon: Icons.format_list_bulleted_rounded, label: l.startQueue, onTap: () => a.setQueueRunning(true)),
      'stopQueue' => _TbButton(icon: Icons.stop_circle_outlined, label: l.stopQueue, onTap: queueRunning ? () => a.setQueueRunning(false) : null),
      'batch' => _TbButton(key: const Key('tb-batch'), icon: Icons.dynamic_feed_outlined, label: l.batch, onTap: a.batch),
      'scheduler' =>
        ref.watch(advancedProvider) == null
            ? null
            : _TbButton(
                key: const Key('tb-scheduler'),
                icon: Icons.schedule_rounded,
                label: l.tbScheduler,
                onTap: () => showSchedulerDialog(context, queueId: queueId),
              ),
      'grabber' =>
        ref.watch(advancedProvider) == null
            ? null
            : _TbButton(key: const Key('tb-grabber'), icon: Icons.travel_explore_rounded, label: l.tbGrabber, onTap: () => showGrabberDialog(context)),
      'import' => _TbButton(icon: Icons.file_download_outlined, label: l.importList, onTap: a.importList),
      'export' => _TbButton(icon: Icons.file_upload_outlined, label: l.exportList, onTap: a.exportList),
      'openFolder' => _TbButton(icon: Icons.folder_open_outlined, label: l.openFolder, onTap: selected.length == 1 ? () => a.openFolder(selected.first) : null),
      'settings' => _TbButton(key: const Key('tb-settings'), icon: Icons.tune_rounded, label: l.settings, onTap: () => showSettings(context)),
      '|' => Container(width: 1, height: 20, margin: const EdgeInsets.symmetric(horizontal: 4), color: c.line),
      _ => null,
    };

    final compact = MediaQuery.sizeOf(context).width < _compactWidth;
    return _Compact(
      compact: compact,
      child: Container(
        height: 52,
        padding: const EdgeInsetsDirectional.only(start: 12, end: 12),
        decoration: BoxDecoration(
          color: c.bg,
          border: Border(bottom: BorderSide(color: c.line)),
        ),
        child: Row(
          children: [
            Expanded(
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(children: [for (final k in items) ?button(k)]),
              ),
            ),
            const SizedBox(width: 12),
            SizedBox(
              width: compact ? 180 : 220,
              height: 32,
              child: TextField(
                key: const Key('search'),
                controller: _search,
                focusNode: widget.searchFocus,
                style: ui(13, c.text),
                onChanged: (v) => ref.read(searchProvider.notifier).set(v),
                decoration: InputDecoration(
                  contentPadding: const EdgeInsets.symmetric(vertical: 6),
                  prefixIcon: Icon(Icons.search_rounded, size: 17, color: c.muted),
                  prefixIconConstraints: const BoxConstraints(minWidth: 36),
                  hintText: l.search,
                  hintStyle: ui(13, c.muted),
                  suffixIcon: Padding(
                    padding: const EdgeInsets.all(6),
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 6),
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(4),
                        border: Border.all(color: c.line),
                      ),
                      child: Text('Ctrl F', style: mono(10, c.muted)),
                    ),
                  ),
                  suffixIconConstraints: const BoxConstraints(maxHeight: 32),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Below this window width the toolbar shows icons only (the label becomes a tooltip), so every
/// button stays visible next to the search box.
const _compactWidth = 1400.0;

class _Compact extends InheritedWidget {
  const _Compact({required this.compact, required super.child});
  final bool compact;
  static bool of(BuildContext c) => c.dependOnInheritedWidgetOfExactType<_Compact>()?.compact ?? false;
  @override
  bool updateShouldNotify(_Compact old) => old.compact != compact;
}

class _TbButton extends StatelessWidget {
  const _TbButton({super.key, required this.icon, required this.label, this.onTap, this.danger = false});
  final IconData icon;
  final String label;
  final VoidCallback? onTap;
  final bool danger;

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final enabled = onTap != null;
    final iconColor = danger ? c.danger : c.text;
    final compact = _Compact.of(context);
    final button = Opacity(
      opacity: enabled ? 1 : 0.4,
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(6),
        hoverColor: c.surface2,
        child: Padding(
          padding: EdgeInsets.symmetric(horizontal: compact ? 9 : 10, vertical: 6),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(icon, size: 17, color: iconColor),
              if (!compact) ...[const SizedBox(width: 7), Text(label, style: ui(13, c.text))],
            ],
          ),
        ),
      ),
    );
    return compact ? Tooltip(message: label, child: button) : button;
  }
}
