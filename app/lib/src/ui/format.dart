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
