import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'src/engine/engine_api.dart';
import 'src/engine/providers.dart';
import 'src/engine/rust_engine.dart';
import 'src/rust/frb_generated.dart';
import 'src/ui/home.dart';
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

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final engine = await startEngine();
  runApp(ProviderScope(overrides: [engineProvider.overrideWithValue(engine)], child: const FalconApp()));
  _markFirstFrame();
}

/// For the cold-start benchmark: when FALCON_BENCH_DIR is set, write a marker after the first frame.
void _markFirstFrame() {
  final dir = Platform.environment['FALCON_BENCH_DIR'];
  if (dir == null) return;
  WidgetsBinding.instance.addPostFrameCallback((_) {
    File('$dir${Platform.pathSeparator}first_frame.txt').writeAsStringSync(DateTime.now().microsecondsSinceEpoch.toString());
  });
}

class FalconApp extends StatelessWidget {
  const FalconApp({super.key, this.downloadDir});
  final String? downloadDir;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Falcon',
      debugShowCheckedModeBanner: false,
      themeMode: ThemeMode.dark, // dark is the default (light comes as a setting in M2)
      theme: falconTheme(Brightness.light),
      darkTheme: falconTheme(Brightness.dark),
      home: HomeScreen(downloadDir: downloadDir),
    );
  }
}
