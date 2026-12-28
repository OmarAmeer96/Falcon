import 'package:falcon/src/ui/format.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('the file name in any address', () {
    for (final (url, name) in [
      ('https://a.example/x/100%25.zip', '100%.zip'),
      ('https://a.example/100%.zip', '100%.zip'),
      ('https://a.example/caf%E9.zip', 'caf%E9.zip'), // not UTF-8
      ('https://a.example/%D9%85%D9%84%D9%81.pdf?x=/y#z', 'ملف.pdf'),
      ('https://a.example/dir/', 'dir'),
      ('https://a.example', ''),
      ('', ''),
      ('::not an address::', '::not an address::'),
    ]) {
      expect(nameInUrl(url), name, reason: url);
    }
  });
}
