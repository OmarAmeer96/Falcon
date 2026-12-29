import 'dart:collection';

/// Allows at most [max] things in any [per].
class Burst {
  Burst(this.max, this.per);
  final int max;
  final Duration per;
  final _times = Queue<DateTime>();

  bool allow([DateTime? now]) {
    final t = now ?? DateTime.now();
    while (_times.isNotEmpty && t.difference(_times.first) >= per) {
      _times.removeFirst();
    }
    if (_times.length >= max) return false;
    _times.add(t);
    return true;
  }
}
