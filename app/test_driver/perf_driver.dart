import 'dart:convert';
import 'dart:io';

import 'package:integration_test/integration_test_driver.dart';

/// Writes the frame timing summary to FALCON_PERF_OUT (or build/perf.json).
Future<void> main() => integrationDriver(
  responseDataCallback: (data) async {
    final out = Platform.environment['FALCON_PERF_OUT'] ?? 'build/perf.json';
    await File(out).writeAsString(const JsonEncoder.withIndent('  ').convert(data));
  },
);
