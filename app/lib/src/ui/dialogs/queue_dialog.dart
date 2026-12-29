import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../engine/engine_api.dart';
import '../../engine/providers.dart';
import '../theme.dart';
import '../widgets.dart';

/// Create or edit a queue: name and how many of its downloads run at once.
Future<void> showQueueDialog(BuildContext context, WidgetRef ref, {QueueInfo? queue}) async {
  final l = context.l;
  final name = TextEditingController(text: queue?.name ?? '');
  var max = queue?.maxActive ?? 2;
  final ok = await showDialog<bool>(
    context: context,
    builder: (ctx) => StatefulBuilder(
      builder: (ctx, set) {
        final c = ctx.fc;
        return AlertDialog(
          title: Text(queue == null ? l.queueAdd : l.queueEdit, style: ui(16, c.text, weight: FontWeight.w600)),
          content: SizedBox(
            width: 400,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(l.queueName, style: ui(12.5, c.muted)),
                const SizedBox(height: 6),
                TextField(key: const Key('queue-name'), controller: name, autofocus: true, style: ui(13.5, c.text)),
                const SizedBox(height: 16),
                Row(
                  children: [
                    Expanded(child: Text(l.queueAtOnce, style: ui(13.5, c.text))),
                    IconButton(onPressed: max > 0 ? () => set(() => max--) : null, icon: const Icon(Icons.remove_rounded, size: 18)),
                    SizedBox(
                      width: 56,
                      child: Text(max == 0 ? l.noLimitShort : '$max', textAlign: TextAlign.center, style: mono(13.5, c.text)),
                    ),
                    IconButton(onPressed: max < 32 ? () => set(() => max++) : null, icon: const Icon(Icons.add_rounded, size: 18)),
                  ],
                ),
                Text(l.queueAtOnceHint, style: ui(12, c.muted)),
              ],
            ),
          ),
          actions: [
            FButton(label: l.cancel, onPressed: () => Navigator.pop(ctx, false)),
            FButton(key: const Key('queue-save'), label: l.save, primary: true, onPressed: () => Navigator.pop(ctx, true)),
          ],
        );
      },
    ),
  );
  if (ok != true) return;
  final n = name.text.trim().isEmpty ? l.queueDefaultName : name.text.trim();
  final qn = ref.read(queuesProvider.notifier);
  if (queue == null) {
    await qn.add(n, max);
  } else {
    await qn.save(queue.copyWith(name: n, maxActive: max));
  }
}
