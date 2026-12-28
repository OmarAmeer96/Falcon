import 'dart:async';
import 'dart:collection';
import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../desktop/burst.dart';
import '../engine/engine_api.dart';
import '../engine/providers.dart';
import '../l10n/gen/app_localizations.dart';
import '../settings/app_settings.dart';
import '../ui/dialogs/links_dialog.dart';
import '../ui/dialogs/new_download_dialog.dart';
import '../ui/dialogs/video_dialog.dart';

/// Handles what comes from outside Falcon: the browser extension (a download the browser was about to
/// start, "Download all links", a video on a page), and addresses from the clipboard or another
/// `falcon.exe`.
///
/// Requests are information from web pages, so nothing starts without the user unless they turned off
/// "Ask for each download" in Falcon. And whatever comes, and however much of it, Falcon shows one
/// window at a time: what arrives meanwhile waits, up to a limit, and the rest is refused.
///
/// Every request gets an answer. The browser gives up its copy of a download only when the answer says
/// Falcon took it.
class BrowserBridge {
  BrowserBridge(this.container, this.engine, {required this.context, required this.show, this.present, this.notice});
  final ProviderContainer container;
  final EngineApi engine;

  /// Where dialogs open (the app's navigator).
  final BuildContext? Function() context;

  /// Brings the window to the front (from the tray if needed).
  final Future<void> Function() show;

  /// Opens a dialog the desktop way: a small popup window when Falcon is in the tray, or inside the
  /// main window when it's open. Without it, [show] then [context] are used.
  final Future<void> Function(Future<void> Function(BuildContext ctx) open)? present;

  /// Tells the user that a limit was reached or that something went wrong.
  final void Function(String message)? notice;

  /// Downloads that wait while a window is open; they come together in one list after it closes.
  static const maxWaiting = 500;

  /// Other windows (links, videos) that wait.
  static const maxDialogs = 20;

  /// Links taken from one page.
  static const maxLinks = 5000;

  /// With "Ask for each download" off: more than this in a minute isn't someone clicking, so ask.
  static const unaskedPerMinute = 50;

  /// The same address again this soon after its window closed: whoever sends it doesn't take the
  /// user's answer, so the browser keeps it.
  static const closedFor = Duration(seconds: 10);

  final waiting = <PageLink>[];
  final _dialogs = Queue<(String, Future<void> Function(BuildContext ctx))>();

  /// Accepted, but the answer isn't through yet.
  int _reserved = 0, _reservedDialogs = 0;

  /// Downloads refused because too many were waiting.
  int dropped = 0;
  bool _toldFull = false;
  bool _showing = false;

  /// Addresses in the open window or waiting.
  final _inSession = <String>{};
  final _closed = <String, DateTime>{};
  final _unasked = Burst(unaskedPerMinute, const Duration(minutes: 1));
  StreamSubscription<BrowserRequest>? _sub;

  S get _l => lookupS(Locale(container.read(settingsProvider).locale));

  void start() {
    _sub ??= engine.browserRequests().listen(handle);
  }

  Future<void> stop() async {
    // don't wait for the cancel: a Rust stream ends on Rust's side, and its cancel can take until
    // the next request arrives
    final sub = _sub;
    _sub = null;
    unawaited(sub?.cancel());
  }

  // ------------------------------------------------------------------ windows

  Future<void> _open(Future<void> Function(BuildContext ctx) open) async {
    final p = present;
    if (p != null) return p(open);
    await show();
    final ctx = context();
    if (ctx == null || !ctx.mounted) throw StateError('Falcon has no window yet');
    await open(ctx);
  }

  Future<void> _showDownload(BuildContext ctx, PageLink d) =>
      showBrowserDownloadDialog(ctx, url: d.url, fileName: d.title, referer: d.referer, cookie: d.cookie, userAgent: d.userAgent);

  /// Shows what waits, one window after another.
  Future<void> _run() async {
    if (_showing) return;
    _showing = true;
    try {
      while (true) {
        final List<String> shown;
        final Future<void> Function(BuildContext ctx) dialog;
        if (waiting.isNotEmpty) {
          final batch = List.of(waiting);
          waiting.clear();
          shown = [for (final d in batch) d.url];
          dialog = batch.length == 1 ? (ctx) => _showDownload(ctx, batch.single) : (ctx) => showLinksDialog(ctx, links: batch, fromBrowser: true);
        } else if (_dialogs.isNotEmpty) {
          final (key, open) = _dialogs.removeFirst();
          shown = [key];
          dialog = open;
        } else {
          break;
        }
        try {
          await _open(dialog);
        } catch (e) {
          notice?.call('$e');
        }
        final now = DateTime.now();
        for (final u in shown) {
          _inSession.remove(u);
          _closed[u] = now;
        }
      }
    } finally {
      _showing = false;
      _toldFull = false;
    }
  }

  bool _justClosed(String key) {
    final now = DateTime.now();
    _closed.removeWhere((_, t) => now.difference(t) > closedFor);
    return _closed.containsKey(key);
  }

  void _full() {
    dropped++;
    if (_toldFull) return;
    _toldFull = true;
    notice?.call(_l.browserFull(maxWaiting));
  }

  /// An address that didn't come from the browser (clipboard, another `falcon.exe`): offered to the user
  /// under the same limits.
  Future<void> offer(PageLink d) => _ask(null, d);

  Future<void> _ask(int? token, PageLink d) async {
    Future<bool> answer(bool accepted, [String? message]) async => token == null ? accepted : engine.answerBrowser(token, accepted: accepted, message: message);
    // the address that's open now or already waiting: once is enough
    if (_inSession.contains(d.url)) {
      await answer(true);
      return;
    }
    if (token != null && _justClosed(d.url)) {
      await answer(false, _l.browserAgain);
      return;
    }
    if (waiting.length + _reserved >= maxWaiting + (_showing ? 0 : 1)) {
      _full();
      await answer(false, _l.browserFull(maxWaiting));
      return;
    }
    _inSession.add(d.url);
    _reserved++;
    var ok = false;
    try {
      ok = await answer(true);
    } finally {
      _reserved--;
      if (!ok) _inSession.remove(d.url);
    }
    if (!ok) return;
    waiting.add(d);
    await _run();
  }

  /// A window for something other than plain downloads.
  Future<void> _askWith(int token, String key, Future<void> Function(BuildContext ctx) open) async {
    if (_inSession.contains(key)) {
      await engine.answerBrowser(token, accepted: true);
      return;
    }
    if (_dialogs.length + _reservedDialogs >= maxDialogs + (_showing ? 0 : 1)) {
      _full();
      await engine.answerBrowser(token, accepted: false, message: _l.browserFull(maxDialogs));
      return;
    }
    _inSession.add(key);
    _reservedDialogs++;
    var ok = false;
    try {
      ok = await engine.answerBrowser(token, accepted: true);
    } finally {
      _reservedDialogs--;
      if (!ok) _inSession.remove(key);
    }
    if (!ok) return;
    _dialogs.add((key, open));
    await _run();
  }

  /// "Ask for each download" is off: put it in the list, then answer.
  Future<void> _addUnasked(int token, PageLink d, String? mime) async {
    final s = container.read(settingsProvider);
    final cat = await engine.classify(d.title ?? d.fileName, contentType: mime);
    final id = await engine.add(
      AddArgs(
        url: d.url,
        dir: s.folderFor(cat, categoryFolderNames[cat] ?? ''),
        fileName: d.title,
        connections: s.connections,
        start: true,
        category: cat,
        referer: d.referer,
        cookie: d.cookie,
        userAgent: d.userAgent,
        deferProbe: true, // the browser waits for the answer, so don't ask the server first
      ),
    );
    if (!await engine.answerBrowser(token, accepted: true, stored: true)) {
      // too late: the browser downloads it itself
      await engine.remove(id);
      return;
    }
    if (container.read(windowVisibleProvider)) await container.read(downloadsProvider.notifier).reload();
  }

  // ----------------------------------------------------------------- requests

  static String? _s(Map<String, dynamic> m, String k) {
    final v = m[k];
    return v is String && v.isNotEmpty ? v : null;
  }

  static final _address = RegExp(r'^(https?|ftps?)://', caseSensitive: false);

  static PageLink? _link(Object? item, {String? page, String nameKey = 'filename'}) {
    if (item is! Map<String, dynamic>) return null;
    final url = _s(item, 'final_url') ?? _s(item, 'url');
    if (url == null || !_address.hasMatch(url)) return null;
    return PageLink(url: url, title: _s(item, nameKey), cookie: _s(item, 'cookies'), referer: _s(item, 'referrer') ?? page, userAgent: _s(item, 'user_agent'));
  }

  Future<void> handle(BrowserRequest r) async {
    try {
      if (await _handle(r)) return;
      await engine.answerBrowser(r.token, accepted: false, message: 'Falcon could not read this request');
    } catch (e) {
      await engine.answerBrowser(r.token, accepted: false, message: '$e');
    }
  }

  /// False when the request makes no sense.
  Future<bool> _handle(BrowserRequest r) async {
    final j = jsonDecode(r.json);
    if (j is! Map<String, dynamic>) return false;
    final page = _s(j, 'page');
    final items = j['items'];
    switch (r.kind) {
      case 'download':
        final item = j['item'];
        final d = _link(item);
        if (d == null) return false;
        if (container.read(settingsProvider).browserAsk || _inSession.contains(d.url) || !_unasked.allow()) {
          await _ask(r.token, d);
        } else {
          await _addUnasked(r.token, d, _s(item as Map<String, dynamic>, 'mime'));
        }
      case 'links':
        if (items is! List) return false;
        final links = [for (final i in items.take(maxLinks)) ?_link(i, page: page, nameKey: 'title')];
        if (links.isEmpty) return false;
        await _askWith(r.token, 'links:$page:${links.first.url}:${links.length}', (ctx) => showLinksDialog(ctx, links: links, page: page));
      case 'media':
        if (items is! List || items.isEmpty) return false;
        final d = _link(items.first, page: page);
        if (d == null) return false;
        final m = items.first as Map<String, dynamic>;
        final title = _s(m, 'title');
        final kind = _s(m, 'kind') ?? 'file';
        if (kind == 'hls' || kind == 'dash') {
          await _askWith(r.token, d.url, (ctx) => showVideoDialog(ctx, url: d.url, title: title, referer: d.referer, cookie: d.cookie, userAgent: d.userAgent));
        } else {
          final ext = Uri.tryParse(d.url)?.pathSegments.lastOrNull?.split('.').lastOrNull;
          final name = d.title ?? (title != null && ext != null && ext.length <= 4 ? videoFileName(title).replaceFirst(RegExp(r'\.mp4$'), '.$ext') : null);
          await _ask(r.token, PageLink(url: d.url, title: name, cookie: d.cookie, referer: d.referer, userAgent: d.userAgent));
        }
      default:
        return false;
    }
    return true;
  }
}
