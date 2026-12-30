// Le vrai programme, avec le vrai noyau : créer une partie, jouer, quitter, reprendre.
import 'dart:io';
import 'dart:math';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/jeu.dart';
import 'package:questarium/main.dart' as app;
import 'package:questarium/reglages.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  /// Le noyau travaille à part : sur une machine lente, l'écran est calme avant que ce soit fini.
  Future<void> jusqua(WidgetTester t, bool Function() vrai) async {
    for (var i = 0; i < 600 && !vrai(); i++) {
      await t.pump(const Duration(milliseconds: 50));
    }
    expect(vrai(), isTrue);
    await t.pumpAndSettle();
  }

  testWidgets('créer, jouer, reprendre', (t) async {
    expect(Platform.isIOS || Platform.environment['QUESTARIUM_DOSSIER'] != null, isTrue, reason: 'le test ne doit pas toucher aux vraies parties');
    await app.main();
    await Reglages.instance.modifier((r) => r.iaSource = 'aucune');
    await t.pumpAndSettle();
    await t.tap(find.text('Nouvelle partie'));
    await t.pumpAndSettle();
    await t.tap(find.text('Facile'));
    await t.tap(find.byKey(const Key('commencer')));
    final jeu = Jeu.instance;
    await jusqua(t, () => jeu.vue != null && !jeu.occupe && find.textContaining('Accepter :').evaluate().isNotEmpty);
    expect(jeu.vue!['difficulte'], 'facile');
    expect(find.textContaining('Accepter :'), findsOneWidget);
    await t.tap(find.textContaining('Accepter :'));
    await jusqua(t, () => !jeu.occupe && listeDe(jeu.vue!['quetes']).first['etat'] == 'acceptee');
    expect(listeDe(jeu.vue!['quetes']).first['etat'], 'acceptee');

    // Des choix au hasard : l'écran doit suivre partout, combats et donjons compris.
    final hasard = Random(7);
    var combats = 0, donjons = 0;
    for (var i = 0; i < 600 && (i < 100 || combats == 0 || donjons == 0) && jeu.vue!['perdue'] != true; i++) {
      final choix = listeDe(jeu.vue!['choix']);
      final entrer = choix.where((c) => (c['action'] as Json)['type'] == 'entrer_donjon').toList();
      final bouger = choix.where((c) => c['categorie'] == 'voyager' || c['categorie'] == 'avancer').toList();
      final c = entrer.isNotEmpty && donjons == 0
          ? entrer.first
          : bouger.isNotEmpty && hasard.nextBool()
              ? bouger[hasard.nextInt(bouger.length)]
              : choix[hasard.nextInt(choix.length)];
      expect(await jeu.agir(c['action'] as Json), isNull);
      await t.pump();
      expect(t.takeException(), isNull);
      if (jeu.vue!['combat'] != null) combats++;
      if (jeu.vue!['donjon'] != null) donjons++;
    }
    expect(combats, greaterThan(0));
    expect(donjons, greaterThan(0));
    await t.pumpAndSettle();
    final jour = jeu.vue!['jour'], titre = jeu.vue!['titre'] as String;
    await t.tap(find.byType(BackButton));
    await jusqua(t, () => find.text('Mes parties').evaluate().isNotEmpty && find.text(titre).evaluate().isNotEmpty);
    jeu.vue = null;
    await t.tap(find.text(titre));
    await jusqua(t, () => jeu.vue != null && !jeu.occupe);
    expect(jeu.vue!['jour'], jour);
  });
}
