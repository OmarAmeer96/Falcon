import 'package:flutter/material.dart';

import '../theme.dart';

/// The frame shared by Falcon's dialogs: title bar, scrolling body, footer with buttons.
class DialogFrame extends StatelessWidget {
  const DialogFrame({super.key, required this.title, required this.body, required this.actions, this.maxWidth = 600, this.maxHeight = 680});
  final String title;
  final Widget body;
  final List<Widget> actions;
  final double maxWidth;
  final double maxHeight;

  @override
  Widget build(BuildContext context) {
    final c = context.fc;
    return Dialog(
      insetPadding: const EdgeInsets.all(24),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: maxWidth, maxHeight: maxHeight),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 14, 8, 6),
              child: Row(
                children: [
                  Expanded(child: Text(title, maxLines: 1, overflow: TextOverflow.ellipsis, style: ui(15, c.text, weight: FontWeight.w600))),
                  IconButton(
                    onPressed: () => Navigator.pop(context),
                    icon: Icon(Icons.close_rounded, size: 18, color: c.muted),
                  ),
                ],
              ),
            ),
            Flexible(
              child: Padding(padding: const EdgeInsets.fromLTRB(20, 0, 20, 16), child: body),
            ),
            Container(
              padding: const EdgeInsets.fromLTRB(20, 14, 20, 14),
              decoration: BoxDecoration(
                color: c.surface2,
                borderRadius: const BorderRadius.vertical(bottom: Radius.circular(12)),
              ),
              child: Row(children: actions),
            ),
          ],
        ),
      ),
    );
  }
}

Widget fieldLabel(BuildContext context, String t, {Widget? trailing}) {
  final c = context.fc;
  return Padding(
    padding: const EdgeInsets.only(bottom: 6, top: 14),
    child: Row(
      children: [
        Expanded(child: Text(t, style: ui(12.5, c.muted))),
        ?trailing,
      ],
    ),
  );
}
