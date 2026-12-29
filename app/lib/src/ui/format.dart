import 'package:flutter/widgets.dart';

import '../l10n/gen/app_localizations.dart';

String formatBytes(int? b) {
  if (b == null) return '—';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  var v = b.toDouble();
  var i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return i == 0 ? '$b B' : '${v.toStringAsFixed(v >= 100 ? 0 : 1)} ${units[i]}';
}

/// The file name in an address, readable ("" when there is none). Works for any text: an address may hold
/// a % that means nothing.
String nameInUrl(String url) {
  final last = url.split(RegExp('[?#]')).first.replaceFirst(RegExp(r'^[A-Za-z][A-Za-z0-9+.-]*://[^/]*'), '').split('/').lastWhere((p) => p.isNotEmpty, orElse: () => '');
  try {
    return Uri.decodeComponent(last);
  } catch (_) {
    return last;
  }
}

String formatSpeed(int bps) => bps <= 0 ? '—' : '${formatBytes(bps)}/s';

String formatEta(int? s) {
  if (s == null) return '—';
  if (s < 60) return '${s}s';
  if (s < 3600) return '${s ~/ 60}m ${(s % 60).toString().padLeft(2, '0')}s';
  return '${s ~/ 3600}h ${((s % 3600) ~/ 60).toString().padLeft(2, '0')}m';
}

String stateLabel(String s) => switch (s) {
  'downloading' => 'Downloading',
  'paused' => 'Paused',
  'completed' => 'Completed',
  'queued' => 'Queued',
  'failed' => 'Failed',
  'needs_new_address' => 'Needs new link',
  'remote_changed' => 'File changed',
  'disk_full' => 'Disk full',
  'verifying' => 'Verifying',
  'checksum_mismatch' => 'Checksum mismatch',
  _ => s,
};

/// "Today 21:40", "Yesterday", "Dec 23" (localized month names come from the l10n file).
String formatAdded(BuildContext context, int createdAtSecs) {
  if (createdAtSecs <= 0) return '—';
  final t = DateTime.fromMillisecondsSinceEpoch(createdAtSecs * 1000);
  final now = DateTime.now();
  final today = DateTime(now.year, now.month, now.day);
  final day = DateTime(t.year, t.month, t.day);
  final hm = '${t.hour.toString().padLeft(2, '0')}:${t.minute.toString().padLeft(2, '0')}';
  final s = S.of(context);
  if (day == today) return s.todayAt(hm);
  if (day == DateTime(now.year, now.month, now.day - 1)) return s.yesterday;
  final months = s.monthsShort.split(',');
  final m = months.length == 12 ? months[t.month - 1] : '${t.month}';
  return t.year == now.year ? '$m ${t.day}' : '$m ${t.day}, ${t.year}';
}
