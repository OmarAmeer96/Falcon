import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart' show kReleaseMode;
import 'package:material_ui/material_ui.dart';
import 'package:cupertino_ui/cupertino_ui.dart' show GlobalCupertinoLocalizations;
import 'package:flutter_localizations/flutter_localizations.dart' show GlobalWidgetsLocalizations;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:window_manager/window_manager.dart';

import 'src/desktop/desktop.dart';
import 'src/engine/advanced_api.dart';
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
import 'src/ui/widgets.dart';

String appDataDir() {
  final base = Platform.environment['LOCALAPPDATA'] ?? Platform.environment['HOME'] ?? Directory.systemTemp.path;
  return '$base${Platform.pathSeparator}Falcon';
}

/// Builds made for measuring and testing. Others ignore Falcon's environment variables.
const testBuild = bool.fromEnvironment('FALCON_TEST_BUILD') || !kReleaseMode;

Future<EngineApi> startEngine({String? dataDir}) async {
  await RustLib.init();
  final engine = RustEngine();
  final dir = dataDir ?? (testBuild ? Platform.environment['FALCON_DATA_DIR'] : null) ?? appDataDir();
  startNotice.value = await engine.start(dbPath: '$dir${Platform.pathSeparator}falcon.db', connections: 16);
  return engine;
}

/// After repeated crashes the browser keeps its downloads until the user turns that on again.
Future<AppSettings> safeSettings(EngineApi engine, AppSettings s, StartInfo start) async {
  if (!start.safe || !s.browserTakeover) return s;
  final safe = s.copyWith(browserTakeover: false);
  await engine.setSetting('settings', safe.encode());
  return safe;
}

/// Reads the saved settings and applies the engine-side ones (limits, quota, adaptive mode).
Future<AppSettings> loadSettings(EngineApi engine) async {
  final s = AppSettings.decode(await engine.getSetting('settings'));
  await applyToEngine(engine, s);
  return s;
}

/// The proxy and the virus scanner, then the waiting downloads may start. If one of those can't be set,
/// nothing starts: a download must not go past the proxy the user chose.
Future<void> applyRest(EngineApi engine, AdvancedApi advanced, AppSettings settings) async {
  try {
    await applyAdvanced(advanced, settings);
    await engine.settingsApplied();
  } catch (e) {
    startNotice.value = StartInfo(safe: startNotice.value.safe, repaired: startNotice.value.repaired, problem: '$e');
  }
}

Future<void> main(List<String> args) async {
  final started = DateTime.now();
  WidgetsFlutterBinding.ensureInitialized();
  final EngineApi engine;
  final AppSettings settings;
  try {
    engine = await startEngine();
    settings = await safeSettings(engine, await loadSettings(engine), startNotice.value);
  } catch (e) {
    // without this Falcon would stay behind as a process that nobody sees and that keeps
    // the next one from starting
    await showStartFailure('$e');
    return;
  }
  final advanced = RustAdvanced();
  await applyRest(engine, advanced, settings);
  final container = ProviderContainer(
    overrides: [engineProvider.overrideWithValue(engine), advancedProvider.overrideWithValue(advanced), initialSettingsProvider.overrideWithValue(settings)],
  );
  runApp(UncontrolledProviderScope(container: container, child: const FalconApp()));
  _markFirstFrame();
  if (Desktop.supported) {
    // tray, notifications, taskbar progress, clipboard watcher, command line
    await Desktop(container, engine, started: started).init(startHidden: args.contains('--minimized'), args: args);
  }
  // still drawing after a minute: whatever made earlier starts fail didn't happen
  Timer(const Duration(minutes: 1), () => unawaited(engine.startWentWell().catchError((_) {})));
}

/// A window that says why Falcon can't start. Closing it ends Falcon.
Future<void> showStartFailure(String error) async {
  runApp(StartFailedApp(error: error));
  if (!Desktop.supported) return;
  await windowManager.ensureInitialized();
  await windowManager.setSize(const Size(560, 320));
  await windowManager.center();
  await windowManager.show();
  await windowManager.focus();
}

const localizations = <LocalizationsDelegate<Object?>>[S.delegate, GlobalMaterialLocalizations.delegate, GlobalWidgetsLocalizations.delegate, GlobalCupertinoLocalizations.delegate];

class StartFailedApp extends StatelessWidget {
  const StartFailedApp({super.key, required this.error});
  final String error;

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'Falcon',
    debugShowCheckedModeBanner: false,
    theme: falconTheme(Brightness.dark),
    supportedLocales: S.supportedLocales,
    localizationsDelegates: localizations,
    home: Builder(
      builder: (context) => Scaffold(
        backgroundColor: context.fc.bg,
        body: Padding(
          padding: const EdgeInsets.all(28),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(context.l.startFailed, style: ui(18, context.fc.text, weight: FontWeight.w600)),
              const SizedBox(height: 12),
              Expanded(child: SingleChildScrollView(child: SelectableText(error, key: const Key('start-error'), style: ui(13.5, context.fc.muted)))),
              Text(context.l.startFailedSub, style: ui(13, context.fc.muted)),
            ],
          ),
        ),
      ),
    ),
  );
}

/// For the cold-start benchmark: when FALCON_BENCH_DIR is set, write a marker after the first frame.
void _markFirstFrame() {
  final dir = Platform.environment['FALCON_BENCH_DIR'];
  if (!testBuild || dir == null) return;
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
      localizationsDelegates: localizations,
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
