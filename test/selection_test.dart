import 'dart:math';
import 'package:flutter/foundation.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/widgets/recit.dart';

void main() {
  for (final nb in [1, 3, 30]) {
    for (final genre in [PointerDeviceKind.touch]) {
      testWidgets('sélection jusqu\'au bout, $nb entrées', (t) async {
        debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
        t.view.physicalSize = const Size(744, 1133);
        t.view.devicePixelRatio = 1;
        final hasard = Random(3);
        String phrase(int i) => List.generate(60, (k) => 'mot${i}x$k${hasard.nextInt(5) == 0 ? '.' : ''}').join(' ');
        final journal = [
          for (var i = 0; i < nb; i++) {'n': i, 'genre': i.isEven ? 'recit' : 'info', 'texte': phrase(i), 'tirage': null},
        ];
        await t.pumpWidget(MaterialApp(
          home: Scaffold(
            body: Column(children: [
              Expanded(
                child: PanneauRecit(
                  journal: journal,
                  pied: Column(children: [TextButton(onPressed: () {}, child: const Text('Raconter autrement'))]),
                ),
              ),
              const TextField(),
            ]),
          ),
        ));
        await t.pumpAndSettle();
        final dernier = find.text(journal.last['texte'] as String);
        final r = t.getRect(dernier);
        // Appui long, puis on tire la poignée de fin vers le bas, au-delà du texte.
        final g = await t.startGesture(r.topLeft + const Offset(30, 10), kind: genre);
        await t.pump(const Duration(milliseconds: 700));
        for (var y = 0; y < 60; y++) {
          await g.moveTo(r.topLeft + Offset(30 + y * 8, 10 + y * 20));
          await t.pump(const Duration(milliseconds: 16));
        }
        for (var k = 0; k < 60; k++) {
          await t.pump(const Duration(milliseconds: 16));
        }
        await g.up();
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        // Puis les poignées elles-mêmes, dans tous les sens.
        for (final cible in [const Offset(700, 1100), const Offset(10, 5), const Offset(740, 1130), const Offset(300, 600), const Offset(10, 1000)]) {
          final poignees = find.byWidgetPredicate((w) => w is CompositedTransformFollower);
          if (poignees.evaluate().isEmpty) break;
          for (var p = 0; p < poignees.evaluate().length; p++) {
            final c = t.getRect(poignees.at(p));
            final h = await t.startGesture(c.center, kind: genre);
            for (var k = 1; k <= 30; k++) {
              await h.moveTo(Offset.lerp(c.center, cible, k / 30)!);
              await t.pump(const Duration(milliseconds: 16));
            }
            for (var k = 0; k < 40; k++) {
              await t.pump(const Duration(milliseconds: 16));
            }
            await h.up();
            await t.pumpAndSettle();
            expect(t.takeException(), isNull);
          }
        }
        debugDefaultTargetPlatformOverride = null;
      });
    }
  }
}
