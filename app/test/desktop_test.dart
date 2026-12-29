import 'dart:convert';
import 'dart:math';

import 'package:falcon/src/desktop/args.dart';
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

  test('command line', () {
    var a = Args(['https://a.test/x.zip', '--dir', r'D:\Files', '--name', 'y.zip', '--silent']);
    expect([a.urls, a.dir, a.name, a.silent, a.quit], [['https://a.test/x.zip'], r'D:\Files', 'y.zip', true, false]);
    a = Args(['--minimized', 'javascript:alert(1)', 'file:///C:/x', 'https://a.test/x --silent', '--name', ' ', '--dir']);
    expect([a.urls, a.dir, a.name, a.silent], [<String>[], null, null, false]);
    expect(Args(['--quit']).quit, isTrue);
    expect(Args(List.filled(100000, 'https://a.test/')).urls, hasLength(Args.maxUrls));
  });

  test('a file in the inbox may hold anything', () {
    final r = Random(1);
    final seed = utf8.encode('--silent\nhttps://a.test/\u0645.zip\r\n--dir\nC:\\x\n--name\ny\n--quit\n');
    for (var i = 0; i < 20000; i++) {
      final f = [...seed];
      for (var n = r.nextInt(6); n > 0; n--) {
        f[r.nextInt(f.length)] = r.nextInt(256);
      }
      final a = Args.read(f.sublist(0, r.nextInt(f.length + 1)));
      for (final u in a.urls) {
        expect(u, matches(RegExp(r'^(https?|ftp)://\S+$', caseSensitive: false)));
      }
      expect('${a.dir}${a.name}', isNot(contains('\n')));
    }
  });
}
