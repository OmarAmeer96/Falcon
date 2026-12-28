import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:super_drag_and_drop/super_drag_and_drop.dart';

import 'drop_links.dart';

import '../engine/engine_api.dart';
import '../engine/providers.dart';
import '../l10n/gen/app_localizations.dart';
import 'actions.dart';
import 'details_panel.dart';
import 'download_table.dart';
import 'sidebar.dart';
import 'status_bar.dart';
import 'theme.dart';
import 'toolbar.dart';
import 'widgets.dart';

/// What was unusual about this start (shown above the list until it's closed).
final startNotice = ValueNotifier(const StartInfo());

String? startNoticeText(S l, StartInfo s) {
  final parts = [
    if (s.safe) l.startSafe,
    if (s.repaired == 'backup') l.startRestored,
    if (s.repaired == 'empty') l.startEmpty,
    if (s.problem != null) l.startSettingsProblem(s.problem!),
  ];
  return parts.isEmpty ? null : parts.join(' ');
}

class StartNotice extends StatelessWidget {
  const StartNotice({super.key});

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: startNotice,
    builder: (context, s, _) {
      final text = startNoticeText(context.l, s);
      if (text == null) return const SizedBox.shrink();
      final c = context.fc;
      return Container(
        key: const Key('start-notice'),
        color: c.surface,
        padding: const EdgeInsetsDirectional.fromSTEB(16, 8, 8, 8),
        child: Row(
          children: [
            Icon(Icons.info_outline_rounded, size: 18, color: c.danger),
            const SizedBox(width: 10),
            Expanded(child: Text(text, style: ui(13, c.text))),
            IconButton(key: const Key('start-notice-close'), onPressed: () => startNotice.value = const StartInfo(), icon: Icon(Icons.close_rounded, size: 18, color: c.muted)),
          ],
        ),
      );
    },
  );
}

/// The main window, laid out like the approved Figma design.
class MainWindow extends ConsumerStatefulWidget {
  const MainWindow({super.key});

  @override
  ConsumerState<MainWindow> createState() => _MainWindowState();
}

class _MainWindowState extends ConsumerState<MainWindow> {
  final _searchFocus = FocusNode();
  final _listFocus = FocusNode();
  bool _dropping = false;

  @override
  void dispose() {
    _searchFocus.dispose();
    _listFocus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    final showDetails = ref.watch(settingsProvider.select((s) => s.showDetails));
    final hasFocused = ref.watch(selectionProvider.select((s) => s.focused != null));
    final a = FalconActions(ref, context);
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.keyN, control: true): () => a.newDownload(),
        const SingleActivator(LogicalKeyboardKey.keyF, control: true): () => _searchFocus.requestFocus(),
        const SingleActivator(LogicalKeyboardKey.keyB, control: true): () => a.batch(),
        const SingleActivator(LogicalKeyboardKey.keyA, control: true): () {
          if (_searchFocus.hasFocus) return;
          ref.read(selectionProvider.notifier).all([for (final d in ref.read(visibleDownloadsProvider)) d.id]);
        },
        const SingleActivator(LogicalKeyboardKey.delete): () {
          if (!_searchFocus.hasFocus) a.delete();
        },
        const SingleActivator(LogicalKeyboardKey.escape): () {
          _searchFocus.unfocus();
          ref.read(selectionProvider.notifier).clear();
        },
      },
      child: Focus(
        focusNode: _listFocus,
        autofocus: true,
        child: Scaffold(
          backgroundColor: c.bg,
          body: DropRegion(
            formats: const [Formats.uri, Formats.fileUri, Formats.plainText],
            hitTestBehavior: HitTestBehavior.opaque,
            onDropOver: (e) => DropOperation.copy,
            onDropEnter: (_) => setState(() => _dropping = true),
            onDropLeave: (_) => setState(() => _dropping = false),
            onPerformDrop: (e) async {
              setState(() => _dropping = false);
              await handleDrop(context, ref, e.session.items);
            },
            child: Stack(
              children: [
                Column(
                  children: [
                    Expanded(
                      child: Row(
                        children: [
                          const Sidebar(),
                          Expanded(
                            child: Column(
                              children: [
                                const StartNotice(),
                                FalconToolbar(searchFocus: _searchFocus),
                                const Expanded(child: DownloadTable()),
                                if (showDetails && hasFocused) const DetailsPanel(),
                              ],
                            ),
                          ),
                        ],
                      ),
                    ),
                    const FalconStatusBar(),
                  ],
                ),
                if (_dropping) const DropOverlay(),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
