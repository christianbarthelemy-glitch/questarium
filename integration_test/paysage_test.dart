// Marcher dans le paysage en trois dimensions, revenir, y retourner : avec le vrai programme 3D.
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/ecrans/partie.dart';
import 'package:questarium/jeu.dart';
import 'package:questarium/main.dart' as app;
import 'package:questarium/paysage.dart';
import 'package:questarium/reglages.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('sortir du village à pied, et en revenir', (t) async {
    expect(Platform.isIOS || Platform.environment['QUESTARIUM_DOSSIER'] != null, isTrue, reason: 'le test ne doit pas toucher aux vraies parties');
    await app.main();
    await Reglages.instance.modifier((r) => r
      ..iaSource = 'aucune'
      ..paysageActif = false);
    await t.pumpAndSettle();
    final erreur = await Jeu.instance.creer({
      'titre': 'À pied', 'theme': 'medieval-fantastique', 'tonalite': 'serieuse', 'difficulte': 'normal', 'mort_definitive': false,
      'groupe': [{'nom': 'Mahaut', 'archetype': 'guerrier'}],
      'regles': {'valeurs': {'besoins': 1, 'danger_route': 0}},
    }, 4242);
    expect(erreur, isNull);
    Navigator.of(t.element(find.byType(Scaffold).first)).push(MaterialPageRoute<void>(builder: (_) => const EcranPartie())).ignore();
    for (var i = 0; i < 30; i++) {
      await t.pump(const Duration(milliseconds: 60));
    }
    if (find.text('Carte').evaluate().isNotEmpty) await t.tap(find.text('Carte'));
    for (var i = 0; i < 15; i++) {
      await t.pump(const Duration(milliseconds: 60));
    }
    // L'option est éteinte au départ : rien ne se voit.
    expect(find.byKey(const Key('marcher')), findsNothing);
    await Reglages.instance.modifier((r) => r.paysageActif = true);
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const Key('marcher')), findsOneWidget);
    expect(Jeu.instance.vue!['marchable'], isTrue);
    expect(await Paysage.instance.present(), isTrue, reason: 'le programme 3D doit être là');

    // L'iPad simulé dessine sans carte graphique, une image peut y prendre dix secondes : on n'en dessine qu'une sur quarante.
    Future<void> promenade() async {
      Paysage.instance.mesures = null;
      expect(await Paysage.instance.ouvrir(essai: {'promenade': 15, 'qualite': 0, if (Platform.isIOS) 'rare': 40}), isNull);
      expect(Paysage.instance.ouvert, isTrue);
      for (var i = 0; i < 3600 && Paysage.instance.ouvert; i++) {
        // Sur iPad, le paysage couvre l'application : Flutter ne dessine plus, et attendre une image bloquerait.
        Platform.isIOS ? await Future<void>.delayed(const Duration(milliseconds: 100)) : await t.pump(const Duration(milliseconds: 100));
        if (i % 100 == 0) debugPrint('ESSAI ${i ~/ 10} s');
      }
      if (Platform.isIOS) await Future<void>.delayed(const Duration(seconds: 3));
      expect(Paysage.instance.erreur, isNull);
      expect(Paysage.instance.ouvert, isFalse, reason: 'le héros doit avoir marché puis être revenu');
      debugPrint('MESURES ${Paysage.instance.mesures}');
    }

    await promenade();
    final m = Jeu.instance.vue!['marche'] as Json;
    await t.pump(const Duration(milliseconds: 500));
    expect(find.byKey(const Key('en-nature')), findsOneWidget);
    await promenade();
    final n = Jeu.instance.vue!['marche'] as Json;
    expect((m['x'] as num) == (n['x'] as num) && (m['z'] as num) == (n['z'] as num), isFalse, reason: 'on repart de là où l\'on était, et l\'on avance encore');
    final pas = ((m['x'] as num) - (n['x'] as num)).abs() + ((m['z'] as num) - (n['z'] as num)).abs();
    expect(pas, lessThan(80), reason: "on ne repart pas d'ailleurs");
  }, timeout: const Timeout(Duration(minutes: 15)));
}
