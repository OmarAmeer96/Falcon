import 'dart:convert';

/// What `falcon.exe` was started with: `falcon.exe <url>... [--dir D] [--name N] [--silent] [--minimized]`
/// or `--quit`. Anything may stand there (other programs start Falcon too): what isn't known is ignored.
class Args {
  Args(List<String> args) {
    for (var i = 0; i < args.length; i++) {
      final a = args[i].trim();
      if (a == '--quit') {
        quit = true;
      } else if (a == '--silent' || a == '/s') {
        silent = true;
      } else if (a == '--dir' && i + 1 < args.length) {
        dir = _text(args[++i]);
      } else if (a == '--name' && i + 1 < args.length) {
        name = _text(args[++i]);
      } else if (urls.length < maxUrls && _url.hasMatch(a)) {
        urls.add(a);
      }
    }
  }

  /// The arguments a second start left in the inbox, one per line.
  Args.read(List<int> file) : this(const LineSplitter().convert(utf8.decode(file, allowMalformed: true)));

  static const maxUrls = 2000;
  static final _url = RegExp(r'^(https?|ftp)://\S+$', caseSensitive: false);

  static String? _text(String s) => s.trim().isEmpty ? null : s.trim();

  final urls = <String>[];
  String? dir, name;
  bool silent = false, quit = false;
}
