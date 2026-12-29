import 'package:material_ui/material_ui.dart';

/// "Cobalt Sky" from the Figma page "falcon" (variables "Falcon", Light/Dark). Dark is the default.
class FalconColors extends ThemeExtension<FalconColors> {
  const FalconColors({
    required this.bg,
    required this.surface,
    required this.surface2,
    required this.line,
    required this.text,
    required this.muted,
    required this.track,
    required this.accent,
    required this.accentSoft,
    required this.success,
    required this.successSoft,
    required this.warning,
    required this.warningSoft,
    required this.danger,
    required this.dangerSoft,
    required this.queued,
    required this.queuedSoft,
  });

  final Color bg, surface, surface2, line, text, muted, track, accent, accentSoft;
  final Color success, successSoft, warning, warningSoft, danger, dangerSoft, queued, queuedSoft;

  static const dark = FalconColors(
    bg: Color(0xFF0C0E13),
    surface: Color(0xFF12151B),
    surface2: Color(0xFF181C23),
    line: Color(0xFF1E232B),
    text: Color(0xFFF5F6F8),
    muted: Color(0xFF9AA2AF),
    track: Color(0xFF1E232B),
    accent: Color(0xFF6F8FFF),
    accentSoft: Color(0xFF141B3A),
    success: Color(0xFF3CC283),
    successSoft: Color(0xFF123826),
    warning: Color(0xFFF0B53A),
    warningSoft: Color(0xFF3A2B0B),
    danger: Color(0xFFF26A6E),
    dangerSoft: Color(0xFF3D1719),
    queued: Color(0xFFA385FF),
    queuedSoft: Color(0xFF2A1F4D),
  );

  static const light = FalconColors(
    bg: Color(0xFFEDEFF3),
    surface: Color(0xFFFFFFFF),
    surface2: Color(0xFFF5F6F8),
    line: Color(0xFFE1E4EA),
    text: Color(0xFF12151B),
    muted: Color(0xFF6B7381),
    track: Color(0xFFE1E4EA),
    accent: Color(0xFF3D6BFF),
    accentSoft: Color(0xFFE7EDFF),
    success: Color(0xFF1E9E62),
    successSoft: Color(0xFFDDF5E9),
    warning: Color(0xFFC98A0B),
    warningSoft: Color(0xFFFCEFCF),
    danger: Color(0xFFD93F45),
    dangerSoft: Color(0xFFFDE3E3),
    queued: Color(0xFF7A52E8),
    queuedSoft: Color(0xFFEDE6FE),
  );

  @override
  FalconColors copyWith() => this;

  @override
  FalconColors lerp(ThemeExtension<FalconColors>? other, double t) => t < 0.5 ? this : (other as FalconColors? ?? this);
}

ThemeData falconTheme(Brightness b) {
  final c = b == Brightness.dark ? FalconColors.dark : FalconColors.light;
  final base = ThemeData(
    brightness: b,
    useMaterial3: true,
    colorScheme: ColorScheme.fromSeed(seedColor: c.accent, brightness: b, surface: c.surface, primary: c.accent),
    scaffoldBackgroundColor: c.bg,
    fontFamily: 'Readex Pro',
    fontFamilyFallback: const ['Segoe UI', 'Tahoma'],
    extensions: [c],
  );
  return base.copyWith(
    dividerColor: c.line,
    splashFactory: NoSplash.splashFactory,
    tooltipTheme: TooltipThemeData(
      waitDuration: const Duration(milliseconds: 500),
      decoration: BoxDecoration(
        color: c.surface2,
        borderRadius: BorderRadius.circular(6),
        border: Border.all(color: c.line),
      ),
      textStyle: TextStyle(color: c.text, fontSize: 12),
    ),
    popupMenuTheme: PopupMenuThemeData(
      color: c.surface2,
      surfaceTintColor: Colors.transparent,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(8),
        side: BorderSide(color: c.line),
      ),
      textStyle: TextStyle(color: c.text, fontSize: 13),
    ),
    dialogTheme: DialogThemeData(
      backgroundColor: c.surface,
      surfaceTintColor: Colors.transparent,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: BorderSide(color: c.line),
      ),
    ),
    scrollbarTheme: ScrollbarThemeData(
      thumbColor: WidgetStatePropertyAll(c.muted.withValues(alpha: 0.35)),
      radius: const Radius.circular(4),
      thickness: const WidgetStatePropertyAll(6),
    ),
    sliderTheme: SliderThemeData(
      activeTrackColor: c.accent,
      inactiveTrackColor: c.track,
      thumbColor: c.accent,
      overlayShape: SliderComponentShape.noOverlay,
      trackHeight: 4,
    ),
    switchTheme: SwitchThemeData(
      thumbColor: WidgetStateProperty.resolveWith((s) => s.contains(WidgetState.selected) ? c.bg : c.muted),
      trackColor: WidgetStateProperty.resolveWith((s) => s.contains(WidgetState.selected) ? c.accent : c.track),
      trackOutlineColor: const WidgetStatePropertyAll(Colors.transparent),
    ),
    checkboxTheme: CheckboxThemeData(
      fillColor: WidgetStateProperty.resolveWith((s) => s.contains(WidgetState.selected) ? c.accent : Colors.transparent),
      side: BorderSide(color: c.muted),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(4)),
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: c.surface2,
      isDense: true,
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(8),
        borderSide: BorderSide(color: c.line),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(8),
        borderSide: BorderSide(color: c.line),
      ),
    ),
  );
}

extension FalconTheme on BuildContext {
  FalconColors get fc => Theme.of(this).extension<FalconColors>()!;
}

/// Readex Pro is a variable font: weight is set through its 'wght' axis as well.
TextStyle ui(double size, Color color, {FontWeight weight = FontWeight.w400, double? height}) => TextStyle(
  fontFamily: 'Readex Pro',
  fontFamilyFallback: const ['Segoe UI', 'Tahoma'],
  fontSize: size,
  color: color,
  fontWeight: weight,
  fontVariations: [FontVariation('wght', weight.value.toDouble())],
  height: height,
);

/// Numbers (sizes, speeds, times) in Geist Mono so columns don't jitter.
TextStyle mono(double size, Color color, {FontWeight weight = FontWeight.w400}) => TextStyle(
  fontFamily: 'Geist Mono',
  fontFamilyFallback: const ['Cascadia Mono', 'Consolas'],
  fontSize: size,
  color: color,
  fontWeight: weight,
  fontVariations: [FontVariation('wght', weight.value.toDouble())],
  fontFeatures: const [FontFeature.tabularFigures()],
);
