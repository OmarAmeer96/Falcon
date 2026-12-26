import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../engine/providers.dart';
import 'actions.dart';
import 'details_panel.dart';
import 'download_table.dart';
import 'sidebar.dart';
import 'status_bar.dart';
import 'theme.dart';
import 'toolbar.dart';

/// The main window, laid out like the approved Figma design.
class MainWindow extends ConsumerStatefulWidget {
  const MainWindow({super.key});

  @override
  ConsumerState<MainWindow> createState() => _MainWindowState();
}

class _MainWindowState extends ConsumerState<MainWindow> {
  final _searchFocus = FocusNode();
  final _listFocus = FocusNode();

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
          body: Column(
            children: [
              Expanded(
                child: Row(
                  children: [
                    const Sidebar(),
                    Expanded(
                      child: Column(
                        children: [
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
        ),
      ),
    );
  }
}
