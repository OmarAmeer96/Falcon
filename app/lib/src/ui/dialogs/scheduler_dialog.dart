import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../engine/advanced_api.dart';
import '../../engine/providers.dart';
import '../theme.dart';
import '../widgets.dart';
import 'dialog_frame.dart';

/// Start and stop a queue at set times, on chosen days or once, check finished files for
/// changes, and choose what happens when the queue is done.
Future<void> showSchedulerDialog(BuildContext context, {int queueId = 1}) => showDialog<void>(
  context: context,
  builder: (_) => SchedulerDialog(queueId: queueId),
);

class SchedulerDialog extends ConsumerStatefulWidget {
  const SchedulerDialog({super.key, this.queueId = 1});
  final int queueId;
  @override
  ConsumerState<SchedulerDialog> createState() => _SchedulerDialogState();
}

class _SchedulerDialogState extends ConsumerState<SchedulerDialog> {
  late int _queue = widget.queueId;
  List<Schedule> _all = const [];
  Schedule? _s;
  bool _loading = true;
  String? _error;

  AdvancedApi get _adv => ref.read(advancedProvider)!;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      _all = await _adv.schedules();
    } catch (e) {
      _error = '$e';
    }
    if (mounted) _pick();
  }

  void _pick() {
    final existing = _all.where((s) => s.queueId == _queue).firstOrNull;
    setState(() {
      _s = existing ?? Schedule(queueId: _queue, startMin: 2 * 60, stopMin: 7 * 60);
      _loading = false;
    });
  }

  Future<void> _save() async {
    final s = _s!;
    try {
      await _adv.saveSchedule(s);
      if (mounted) Navigator.pop(context);
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    }
  }

  Future<void> _remove() async {
    try {
      await _adv.deleteSchedule(_s!.id);
      if (mounted) Navigator.pop(context);
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    }
  }

  Future<int?> _time(int? current) async {
    final t = await showTimePicker(context: context, initialTime: TimeOfDay(hour: (current ?? 0) ~/ 60, minute: (current ?? 0) % 60));
    return t == null ? null : t.hour * 60 + t.minute;
  }

  String _fmt(int? m) => m == null ? '—' : TimeOfDay(hour: m ~/ 60, minute: m % 60).format(context);

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final queues = ref.watch(queuesProvider);
    final s = _s;
    final days = [l.dayMon, l.dayTue, l.dayWed, l.dayThu, l.dayFri, l.daySat, l.daySun];
    final once = s != null && s.days == 0;
    void set(Schedule n) => setState(() => _s = n);
    Widget timeRow(String label, Key key, int? value, void Function(int?) onChange) => Row(
      children: [
        Switch(key: Key('${(key as ValueKey).value}-on'), value: value != null, onChanged: (v) => onChange(v ? (value ?? 0) : null)),
        const SizedBox(width: 8),
        Expanded(child: Text(label, style: ui(13.5, c.text))),
        TextButton(
          key: key,
          onPressed: value == null
              ? null
              : () async {
                  final t = await _time(value);
                  if (t != null) onChange(t);
                },
          child: Text(_fmt(value), style: mono(13.5, value == null ? c.muted : c.text)),
        ),
      ],
    );
    return DialogFrame(
      title: l.schedTitle,
      maxWidth: 560,
      body: _loading || s == null
          ? const Padding(padding: EdgeInsets.all(24), child: Center(child: CircularProgressIndicator()))
          : SingleChildScrollView(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  fieldLabel(context, l.queue),
                  DropdownButtonFormField<int>(
                    key: const Key('sched-queue'),
                    initialValue: queues.any((q) => q.id == _queue) ? _queue : null,
                    items: [for (final q in queues) DropdownMenuItem(value: q.id, child: Text(q.name, style: ui(13.5, c.text)))],
                    onChanged: (v) {
                      if (v == null) return;
                      _queue = v;
                      _pick();
                    },
                  ),
                  const SizedBox(height: 8),
                  Row(
                    children: [
                      Expanded(child: Text(l.schedEnabled, style: ui(13.5, c.text, weight: FontWeight.w500))),
                      Switch(key: const Key('sched-enabled'), value: s.enabled, onChanged: (v) => set(s.copyWith(enabled: v))),
                    ],
                  ),
                  const Divider(),
                  timeRow(l.schedStartAt, const ValueKey('sched-start'), s.startMin, (v) => set(s.copyWith(startMin: () => v))),
                  timeRow(l.schedStopAt, const ValueKey('sched-stop'), s.stopMin, (v) => set(s.copyWith(stopMin: () => v))),
                  fieldLabel(context, l.schedDays),
                  Wrap(
                    spacing: 6,
                    runSpacing: 6,
                    children: [
                      for (var i = 0; i < 7; i++)
                        FilterChip(
                          key: Key('sched-day-$i'),
                          label: Text(days[i]),
                          selected: !once && (s.days & (1 << i)) != 0,
                          onSelected: (v) => set(s.copyWith(days: v ? (s.days | (1 << i)) : (s.days & ~(1 << i)), onceDate: () => null)),
                        ),
                    ],
                  ),
                  const SizedBox(height: 6),
                  Row(
                    children: [
                      Checkbox(
                        key: const Key('sched-once'),
                        value: once,
                        onChanged: (v) {
                          final today = DateTime.now();
                          final d = '${today.year.toString().padLeft(4, '0')}-${today.month.toString().padLeft(2, '0')}-${today.day.toString().padLeft(2, '0')}';
                          set(v == true ? s.copyWith(days: 0, onceDate: () => s.onceDate ?? d) : s.copyWith(days: 127, onceDate: () => null));
                        },
                      ),
                      Text(l.schedOnce, style: ui(13.5, c.text)),
                      const SizedBox(width: 8),
                      TextButton(
                        onPressed: !once
                            ? null
                            : () async {
                                final now = DateTime.now();
                                final d = await showDatePicker(context: context, firstDate: now, lastDate: now.add(const Duration(days: 365)), initialDate: DateTime.tryParse(s.onceDate ?? '') ?? now);
                                if (d != null) {
                                  set(s.copyWith(onceDate: () => '${d.year.toString().padLeft(4, '0')}-${d.month.toString().padLeft(2, '0')}-${d.day.toString().padLeft(2, '0')}'));
                                }
                              },
                        child: Text(once ? (s.onceDate ?? '') : '—', style: mono(13, c.text)),
                      ),
                    ],
                  ),
                  fieldLabel(context, l.schedAfterDone),
                  DropdownButtonFormField<String>(
                    key: const Key('sched-after'),
                    initialValue: s.afterDone,
                    items: [
                      for (final (v, t) in [('nothing', l.afterNothing), ('quit', l.afterQuit), ('sleep', l.afterSleep), ('hibernate', l.afterHibernate), ('shutdown', l.afterShutdown)])
                        DropdownMenuItem(value: v, child: Text(t, style: ui(13.5, c.text))),
                    ],
                    onChanged: (v) => set(s.copyWith(afterDone: v)),
                  ),
                  fieldLabel(context, l.schedSync),
                  DropdownButtonFormField<int>(
                    key: const Key('sched-sync'),
                    initialValue: const [0, 30, 60, 360, 1440].contains(s.syncMinutes) ? s.syncMinutes : 0,
                    items: [
                      for (final (v, t) in [(0, l.syncOff), (30, l.syncM30), (60, l.syncH1), (360, l.syncH6), (1440, l.syncD1)])
                        DropdownMenuItem(value: v, child: Text(t, style: ui(13.5, c.text))),
                    ],
                    onChanged: (v) => set(s.copyWith(syncMinutes: v)),
                  ),
                  const SizedBox(height: 4),
                  Text(l.schedSyncSub, style: ui(12, c.muted)),
                  if (_error != null) ...[const SizedBox(height: 10), Text(_error!, style: ui(12.5, c.danger))],
                ],
              ),
            ),
      actions: [
        if (s != null && s.id > 0) FButton(key: const Key('sched-remove'), label: l.removeSchedule, danger: true, onPressed: _remove),
        const Spacer(),
        FButton(key: const Key('sched-start-now'), label: l.startNow, onPressed: () => _adv.startQueueNow(_queue)),
        const SizedBox(width: 8),
        FButton(key: const Key('sched-stop-now'), label: l.stopNow, onPressed: () => _adv.stopQueueNow(_queue)),
        const SizedBox(width: 8),
        FButton(key: const Key('sched-save'), label: l.save, primary: true, onPressed: s == null ? null : _save),
      ],
    );
  }
}

/// The countdown before sleeping, hibernating, shutting down or closing when a queue is done.
/// Returns true to go ahead.
Future<bool> showWhenDoneDialog(BuildContext context, String action, {int seconds = 30}) async =>
    await showDialog<bool>(context: context, barrierDismissible: false, builder: (_) => _WhenDone(action: action, seconds: seconds)) ?? false;

class _WhenDone extends StatefulWidget {
  const _WhenDone({required this.action, required this.seconds});
  final String action;
  final int seconds;
  @override
  State<_WhenDone> createState() => _WhenDoneState();
}

class _WhenDoneState extends State<_WhenDone> {
  late int _left = widget.seconds;
  Timer? _t;

  @override
  void initState() {
    super.initState();
    _t = Timer.periodic(const Duration(seconds: 1), (t) {
      if (_left <= 1) {
        t.cancel();
        // close this window, not one that was opened over it meanwhile (a download from the browser)
        final me = ModalRoute.of(context);
        if (me != null) Navigator.of(context).removeRoute(me, true);
      } else {
        setState(() => _left--);
      }
    });
  }

  @override
  void dispose() {
    _t?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final l = context.l;
    final what = switch (widget.action) {
      'sleep' => l.actSleep,
      'hibernate' => l.actHibernate,
      'shutdown' => l.actShutdown,
      _ => l.actQuit,
    };
    return AlertDialog(
      title: Text(l.whenDoneTitle, style: ui(16, c.text, weight: FontWeight.w600)),
      content: Text(l.whenDoneBody(what, _left), key: const Key('when-done-body'), style: ui(13.5, c.text)),
      actions: [
        FButton(key: const Key('when-done-cancel'), label: l.cancel, onPressed: () => Navigator.pop(context, false)),
        FButton(key: const Key('when-done-now'), label: l.doItNow, primary: true, onPressed: () => Navigator.pop(context, true)),
      ],
    );
  }
}
