import 'package:falcon/src/desktop/burst.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('a burst allows a few, then waits until the first ones are old', () {
    final b = Burst(3, const Duration(seconds: 10));
    final t = DateTime(2026);
    expect([for (var i = 0; i < 1000; i++) b.allow(t)].where((x) => x), hasLength(3));
    expect(b.allow(t.add(const Duration(seconds: 9))), isFalse);
    expect(b.allow(t.add(const Duration(seconds: 10))), isTrue);
  });
}
