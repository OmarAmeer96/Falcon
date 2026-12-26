import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'src/desktop/desktop.dart';
import 'src/engine/engine_api.dart';
import 'src/engine/providers.dart';
import 'src/engine/rust_advanced.dart';
import 'src/engine/rust_engine.dart';
import 'src/l10n/gen/app_localizations.dart';
import 'src/rust/frb_generated.dart';
import 'src/settings/app_settings.dart';
import 'src/ui/popup.dart';
import 'src/ui/shell.dart';
import 'src/ui/theme.dart';

String appDataDir() {
  final base = Platform.environment['LOCALAPPDATA'] ?? Platform.environment['HOME'] ?? Directory.systemTemp.path;
  return '$base${Platform.pathSeparator}Falcon';
}

Future<EngineApi> startEngine({String? dataDir}) async {
  await RustLib.init();
  final engine = RustEngine();
  final dir = dataDir ?? Platform.environment['FALCON_DATA_DIR'] ?? appDataDir();
  await engine.start(dbPath: '$dir${Platform.pathSeparator}falcon.db', connections: 16);
  return engine;
}

/// Reads the saved settings and applies the engine-side ones (limits, quota, adaptive mode).
Future<AppSettings> loadSettings(EngineApi engine) async {
  final s = AppSettings.decode(await engine.getSetting('settings'));
  await applyToEngine(engine, s);
  return s;
}

Future<void> main(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();
  final engine = await startEngine();
  final settings = await loadSettings(engine);
  final advanced = RustAdvanced();
  try {
    await applyAdvanced(advanced, settings);
  } catch (_) {}
  final container = ProviderContainer(
    overrides: [engineProvider.overrideWithValue(engine), advancedProvider.overrideWithValue(advanced), initialSettingsProvider.overrideWithValue(settings)],
  );
  runApp(UncontrolledProviderScope(container: container, child: const FalconApp()));
  _markFirstFrame();
  if (Desktop.supported) {
    // tray, notifications, taskbar progress, clipboard watcher, command line
    await Desktop(container, engine).init(startHidden: args.contains('--minimized'), args: args);
  }
}

/// For the cold-start benchmark: when FALCON_BENCH_DIR is set, write a marker after the first frame.
void _markFirstFrame() {
  final dir = Platform.environment['FALCON_BENCH_DIR'];
  if (dir == null) return;
  WidgetsBinding.instance.addPostFrameCallback((_) {
    File('$dir${Platform.pathSeparator}first_frame.txt').writeAsStringSync(DateTime.now().microsecondsSinceEpoch.toString());
  });
}

class FalconApp extends ConsumerWidget {
  const FalconApp({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final theme = ref.watch(settingsProvider.select((s) => s.theme));
    final locale = ref.watch(settingsProvider.select((s) => s.locale));
    return MaterialApp(
      title: 'Falcon',
      navigatorKey: navigatorKey,
      debugShowCheckedModeBanner: false,
      themeMode: switch (theme) {
        'light' => ThemeMode.light,
        'system' => ThemeMode.system,
        _ => ThemeMode.dark, // dark is the default
      },
      theme: falconTheme(Brightness.light),
      darkTheme: falconTheme(Brightness.dark),
      locale: Locale(locale),
      supportedLocales: S.supportedLocales,
      localizationsDelegates: const [
        S.delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
      ],
      // in popup mode (a download from the browser while Falcon is in the tray) the window shows only
      // that dialog; the main content waits offstage
      home: ValueListenableBuilder<bool>(
        valueListenable: popupMode,
        builder: (_, popup, child) => Offstage(offstage: popup, child: TickerMode(enabled: !popup, child: child!)),
        child: const MainWindow(),
      ),
    );
  }
}
