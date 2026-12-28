import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../engine/providers.dart';
import 'format.dart';
import 'theme.dart';
import 'widgets.dart';

class FalconStatusBar extends ConsumerStatefulWidget {
  const FalconStatusBar({super.key});
  @override
  ConsumerState<FalconStatusBar> createState() => _FalconStatusBarState();
}

class _FalconStatusBarState extends ConsumerState<FalconStatusBar> {
  int? _free;
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _refresh();
    _timer = Timer.periodic(const Duration(seconds: 30), (_) => _refresh());
  }

  Future<void> _refresh() async {
    if (!ref.read(windowVisibleProvider)) return;
    final dir = ref.read(settingsProvider).effectiveDownloadDir;
    final f = await ref.read(engineProvider).diskFree(dir);
    if (mounted) setState(() => _free = f);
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
    final all = ref.watch(downloadsProvider).values;
    final active = all.where((d) => d.isActive).toList();
    final speed = active.fold<int>(0, (s, d) => s + d.speed);
    final waiting = all.where((d) => d.state == 'queued').length;
    final queues = ref.watch(queuesProvider);
    final running = queues.where((q) => q.running).map((q) => q.name).toList();
    final dir = ref.watch(settingsProvider.select((s) => s.effectiveDownloadDir));
    final drive = dir.length >= 2 && dir[1] == ':' ? dir.substring(0, 2) : '';
    return Container(
      height: 28,
      padding: const EdgeInsets.symmetric(horizontal: 14),
      decoration: BoxDecoration(
        color: c.surface,
        border: Border(top: BorderSide(color: c.line)),
      ),
      child: Row(
        children: [
          Container(
            width: 7,
            height: 7,
            decoration: BoxDecoration(shape: BoxShape.circle, color: active.isEmpty ? c.muted : c.success),
          ),
          const SizedBox(width: 6),
          Text(l.nActive(active.length), key: const Key('status-active'), style: ui(11.5, c.muted)),
          const SizedBox(width: 18),
          Text('↓ ${speed > 0 ? formatSpeed(speed) : '0 B/s'}', key: const Key('total-speed'), style: mono(11.5, c.muted)),
          const SizedBox(width: 18),
          Flexible(
            child: Text(
              running.isEmpty ? l.queuesStopped(waiting) : l.queueRunning(running.join(', '), waiting),
              overflow: TextOverflow.ellipsis,
              style: ui(11.5, c.muted),
            ),
          ),
          const Spacer(),
          if (_free != null && _free! > 0) Text(l.freeSpace(drive, formatBytes(_free)), style: ui(11.5, c.muted)),
        ],
      ),
    );
  }
}
