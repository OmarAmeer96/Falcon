import 'package:material_ui/material_ui.dart';

import '../engine/engine_api.dart';
import 'theme.dart';

/// Live per-segment map: each connection's part, with its finished share filled in.
class SegmentBar extends StatelessWidget {
  const SegmentBar({super.key, required this.item, this.height = 8});
  final DownloadItem item;
  final double height;

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    return RepaintBoundary(
      child: SizedBox(
        height: height,
        width: double.infinity,
        child: CustomPaint(painter: _SegPainter(item, c, Directionality.of(context) == TextDirection.rtl)),
      ),
    );
  }
}

class _SegPainter extends CustomPainter {
  _SegPainter(this.item, this.c, this.rtl);
  final DownloadItem item;
  final FalconColors c;
  final bool rtl;

  @override
  void paint(Canvas canvas, Size size) {
    if (rtl) {
      // Arabic layout: the file starts on the right
      canvas.translate(size.width, 0);
      canvas.scale(-1, 1);
    }
    final track = Paint()..color = c.track;
    final r = Radius.circular(size.height / 2);
    canvas.drawRRect(RRect.fromRectAndRadius(Offset.zero & size, r), track);
    final total = item.total;
    if (total == null || total == 0) {
      return;
    }
    final done = Paint()..color = item.state == 'completed' ? c.success : (item.isActive ? c.accent : c.muted);
    final fin = Paint()..color = c.success;
    for (final s in item.segments) {
      final x0 = s.start / total * size.width;
      final xp = s.pos / total * size.width;
      if (xp <= x0) continue;
      canvas.drawRect(Rect.fromLTRB(x0, 0, xp, size.height), s.pos >= s.end ? fin : done);
      // thin gap marks where one connection's part ends
      canvas.drawRect(Rect.fromLTRB(s.end / total * size.width - 1, 0, s.end / total * size.width, size.height), track);
    }
  }

  @override
  bool shouldRepaint(_SegPainter old) => old.item != item || old.rtl != rtl;
}
