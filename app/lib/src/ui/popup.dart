import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';

/// Popup mode: when a download comes in from the browser (or the tray) while Falcon's main window is
/// hidden, the one Falcon window turns into a small window that shows only that dialog, the way other
/// download managers show their "new download" box. The main window's content stays offstage.
final popupMode = ValueNotifier<bool>(false);

/// The natural size of the dialog shown in popup mode, in logical pixels; the window follows it.
final popupSize = ValueNotifier<Size?>(null);

/// The largest size a popup may take (the screen's work area); set before a popup opens.
Size popupMaxSize = const Size(1000, 1000);

/// Shows a Falcon dialog: inside the main window normally, or filling the popup window in popup mode.
Future<T?> showFalconDialog<T>({required BuildContext context, required WidgetBuilder builder, bool barrierDismissible = true}) {
  if (!popupMode.value) return showDialog<T>(context: context, barrierDismissible: barrierDismissible, builder: builder);
  return showGeneralDialog<T>(
    context: context,
    barrierDismissible: false,
    barrierColor: Colors.transparent,
    transitionDuration: Duration.zero,
    pageBuilder: (ctx, _, _) => PopupFrame(child: Builder(builder: builder)),
  );
}

/// Lays the dialog out at its natural size in the top-left corner and reports that size.
class PopupFrame extends StatelessWidget {
  const PopupFrame({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final mq = MediaQuery.of(context);
    return MediaQuery(
      // dialogs size themselves against the screen, not against the small window they're in
      data: mq.copyWith(size: popupMaxSize, viewInsets: EdgeInsets.zero, padding: EdgeInsets.zero),
      child: OverflowBox(
        alignment: Alignment.topLeft,
        minWidth: 0,
        minHeight: 0,
        maxWidth: popupMaxSize.width,
        maxHeight: popupMaxSize.height,
        child: _Measure(onSize: (s) => popupSize.value = s, child: child),
      ),
    );
  }
}

/// The dialog's surface: Flutter's Dialog normally, a plain sheet that fills the window in popup mode.
class FalconDialogShell extends StatelessWidget {
  const FalconDialogShell({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (!popupMode.value) return Dialog(insetPadding: const EdgeInsets.all(24), child: child);
    final t = Theme.of(context);
    return Material(color: t.dialogTheme.backgroundColor ?? t.colorScheme.surfaceContainerHigh, child: child);
  }
}

class _Measure extends SingleChildRenderObjectWidget {
  const _Measure({required this.onSize, super.child});
  final ValueChanged<Size> onSize;

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderMeasure(onSize);

  @override
  void updateRenderObject(BuildContext context, _RenderMeasure renderObject) => renderObject.onSize = onSize;
}

class _RenderMeasure extends RenderProxyBox {
  _RenderMeasure(this.onSize);
  ValueChanged<Size> onSize;
  Size? _last;

  @override
  void performLayout() {
    super.performLayout();
    final s = size;
    if (_last == s) return;
    _last = s;
    WidgetsBinding.instance.addPostFrameCallback((_) => onSize(s));
  }
}
