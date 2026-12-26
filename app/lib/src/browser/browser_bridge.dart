import 'dart:async';
import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../engine/engine_api.dart';
import '../engine/providers.dart';
import '../settings/app_settings.dart';
import '../ui/dialogs/links_dialog.dart';
import '../ui/dialogs/new_download_dialog.dart';
import '../ui/dialogs/video_dialog.dart';

/// Handles what the browser extension sends through the native messaging host:
/// a download the browser was about to start, "Download all links", or a video on a page.
///
/// Requests are information from web pages, so nothing starts without the user unless they
/// turned off "Ask for each download" (then plain files start right away, like IDM).
class BrowserBridge {
  BrowserBridge(this.container, this.engine, {required this.context, required this.show});
  final ProviderContainer container;
  final EngineApi engine;

  /// Where dialogs open (the app's navigator).
  final BuildContext? Function() context;

  /// Brings the window to the front (from the tray if needed).
  final Future<void> Function() show;

  StreamSubscription<BrowserRequest>? _sub;

  void start() {
    _sub ??= engine.browserRequests().listen((r) => handle(r).catchError((_) {}));
  }

  Future<void> stop() async {
    // don't wait for the cancel: a Rust stream ends on Rust's side, and its cancel can take until
    // the next request arrives
    final sub = _sub;
    _sub = null;
    unawaited(sub?.cancel());
  }

  static String? _s(Map<String, dynamic> m, String k) {
    final v = m[k];
    return v is String && v.isNotEmpty ? v : null;
  }

  Future<void> handle(BrowserRequest r) async {
    final j = jsonDecode(r.json);
    if (j is! Map<String, dynamic>) return;
    final page = _s(j, 'page');
    switch (r.kind) {
      case 'download':
        final item = j['item'];
        if (item is! Map<String, dynamic>) return;
        final url = _s(item, 'final_url') ?? _s(item, 'url');
        if (url == null) return;
        final s = container.read(settingsProvider);
        final silent = j['silent'] == true || !s.browserAsk;
        if (silent) {
          final name = _s(item, 'filename');
          final cat = await engine.classify(name ?? Uri.tryParse(url)?.pathSegments.lastOrNull ?? '', contentType: _s(item, 'mime'));
          await engine.add(
            AddArgs(
              url: url,
              dir: s.folderFor(cat, categoryFolderNames[cat] ?? ''),
              fileName: name,
              connections: s.connections,
              start: true,
              category: cat,
              referer: _s(item, 'referrer'),
              cookie: _s(item, 'cookies'),
              userAgent: _s(item, 'user_agent'),
            ),
          );
          await container.read(downloadsProvider.notifier).reload();
          return;
        }
        await show();
        final ctx = context();
        if (ctx == null || !ctx.mounted) return;
        await showBrowserDownloadDialog(
          ctx,
          url: url,
          fileName: _s(item, 'filename'),
          referer: _s(item, 'referrer'),
          cookie: _s(item, 'cookies'),
          userAgent: _s(item, 'user_agent'),
        );
      case 'links':
        final items = j['items'];
        if (items is! List) return;
        final links = [
          for (final i in items)
            if (i is Map<String, dynamic> && _s(i, 'url') != null)
              PageLink(url: _s(i, 'url')!, title: _s(i, 'title'), cookie: _s(i, 'cookies'), referer: _s(i, 'referrer') ?? page, userAgent: _s(i, 'user_agent')),
        ];
        if (links.isEmpty) return;
        await show();
        final ctx = context();
        if (ctx == null || !ctx.mounted) return;
        await showLinksDialog(ctx, links: links, page: page);
      case 'media':
        final items = j['items'];
        if (items is! List || items.isEmpty || items.first is! Map<String, dynamic>) return;
        final m = items.first as Map<String, dynamic>;
        final url = _s(m, 'url');
        if (url == null) return;
        await show();
        final ctx = context();
        if (ctx == null || !ctx.mounted) return;
        final kind = _s(m, 'kind') ?? 'file';
        if (kind == 'hls' || kind == 'dash') {
          await showVideoDialog(ctx, url: url, title: _s(m, 'title'), referer: _s(m, 'referrer') ?? page, cookie: _s(m, 'cookies'), userAgent: _s(m, 'user_agent'));
        } else {
          final title = _s(m, 'title');
          final ext = Uri.tryParse(url)?.pathSegments.lastOrNull?.split('.').lastOrNull;
          final name = _s(m, 'filename') ?? (title != null && ext != null && ext.length <= 4 ? videoFileName(title).replaceFirst(RegExp(r'\.mp4$'), '.$ext') : null);
          await showBrowserDownloadDialog(ctx, url: url, fileName: name, referer: _s(m, 'referrer') ?? page, cookie: _s(m, 'cookies'), userAgent: _s(m, 'user_agent'));
        }
    }
  }
}
