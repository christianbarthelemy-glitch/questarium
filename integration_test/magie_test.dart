// La magie et les objets magiques, du premier choix à l'enchanteur : avec le vrai noyau.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' show ImageByteFormat;

import 'package:flutter/rendering.dart' show OffsetLayer;
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/ecrans/partie.dart';
import 'package:questarium/jeu.dart';
import 'package:questarium/main.dart' as app;
import 'package:questarium/reglages.dart';
import 'package:questarium/widgets/choix.dart';

void main() {
  final liaison = IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  Future<void> capturer(WidgetTester t, String nom) async {
    final dossier = Platform.environment['QUESTARIUM_CAPTURES'];
    if (dossier == null) return;
    await t.pump(const Duration(milliseconds: 600));
    await t.pump(const Duration(milliseconds: 600));
    expect(t.takeException(), isNull, reason: nom);
    final image = await (liaison.renderViews.first.debugLayer! as OffsetLayer).toImage(Offset.zero & liaison.renderViews.first.flutterView.physicalSize);
    await File('$dossier/$nom.png').writeAsBytes((await image.toByteData(format: ImageByteFormat.png))!.buffer.asUint8List());
  }

  Future<void> attendre(WidgetTester t, bool Function() vrai) async {
    for (var i = 0; i < 400 && !vrai(); i++) {
      await t.pump(const Duration(milliseconds: 50));
    }
    expect(vrai(), isTrue);
    await t.pump(const Duration(milliseconds: 300));
  }

  Future<void> calme(WidgetTester t, [int n = 30]) async {
    for (var i = 0; i < n; i++) {
      await t.pump(const Duration(milliseconds: 60));
    }
  }

  testWidgets('apprendre, lancer, trouver, porter, acheter', (t) async {
    expect(Platform.isIOS || Platform.environment['QUESTARIUM_DOSSIER'] != null, isTrue, reason: 'le test ne doit pas toucher aux vraies parties');
    if (!Platform.isIOS) await liaison.setSurfaceSize(const Size(744, 1133));
    Future<void> toucher(String cle, [int n = 12]) async {
      // Une longue liste ne garde que ce qui est près de l'écran : on repart du haut.
      if (find.byKey(Key(cle)).evaluate().isEmpty) {
        final liste = find.byType(find.byType(Dialog).evaluate().isEmpty && find.byType(PanneauChoix).evaluate().isNotEmpty ? PanneauChoix : ListView).last;
        await t.drag(liste, const Offset(0, 5000));
        await calme(t, 4);
        for (var i = 0; i < 25 && find.byKey(Key(cle)).evaluate().isEmpty; i++) {
          await t.drag(liste, const Offset(0, -200));
          await calme(t, 2);
        }
      }
      await t.ensureVisible(find.byKey(Key(cle)).first);
      await calme(t, 3);
      await t.tap(find.byKey(Key(cle)).first);
      await calme(t, n);
    }

    await app.main();
    await Reglages.instance.modifier((r) => r.iaSource = 'aucune');
    await t.pumpAndSettle();
    await t.tap(find.text('Nouvelle partie'));
    await calme(t);

    // Un sort et un objet de son invention, dans les règles de cette aventure.
    await toucher('regles-creation');
    await t.tap(find.text('Magie'));
    await calme(t, 8);
    await capturer(t, 'magie-tableaux');
    await toucher('ajouter-sorts');
    await t.enterText(find.byKey(const Key('magie-nom')), 'Peau d\'écorce');
    await calme(t, 3);
    await toucher('ajouter-effet');
    await t.tap(find.descendant(of: find.byType(AlertDialog), matching: find.text('Soigner')));
    await calme(t, 8);
    await t.tap(find.text('Améliorer').last);
    await calme(t, 8);
    await toucher('force-0-plus');
    await capturer(t, 'magie-editeur-sort');
    await toucher('valider-magie');
    await toucher('ajouter-objets_magiques');
    await t.enterText(find.byKey(const Key('magie-nom')), 'Bague du test');
    await calme(t, 3);
    await toucher('ajouter-effet');
    await capturer(t, 'magie-editeur-objet');
    await toucher('valider-magie');
    await t.tap(find.byType(BackButton).last);
    await calme(t, 20);

    // Les premiers sorts du mage.
    await toucher('sorts-depart', 20);
    final mien = find.byWidgetPredicate((w) => w is CheckboxListTile && '${(w.title! as Text).data}'.startsWith('Peau d\'écorce'));
    await t.ensureVisible(mien);
    await t.tap(mien);
    await calme(t, 4);
    await toucher('depart-lumiere', 4);
    await capturer(t, 'magie-creation');
    await toucher('commencer');
    final jeu = Jeu.instance;
    await attendre(t, () => jeu.vue != null && !jeu.occupe);
    Json magie() => jeu.vue!['magie'] as Json;
    Json mage() => listeDe(magie()['magiciens']).single;
    expect([for (final s in listeDe(mage()['sorts'])) s['nom']], containsAll(['Peau d\'écorce', 'Lumière']));
    expect(mage()['a_apprendre'], 0);

    // Des objets dans le sac, de l'or, une ville, et une place de libre parmi les sorts : par la sauvegarde.
    final dossier = jeu.vue!['dossier'] as String;
    await jeu.fermer();
    final fichier = File('$dossier/partie/etat.json');
    // Dart ne sait pas lire les plus grands nombres du noyau : ils voyagent en texte.
    final etat = jsonDecode((await fichier.readAsString()).replaceAllMapped(RegExp(r'(?<=[:\[,\s])\d{16,}(?=[,\s\]}])'), (m) => '"§${m[0]}"')) as Json;
    final modeles = {for (final o in listeDe(Jeu.themes().first['objets_magiques'])) o['id']: o};
    Json prendre(String id, int n, {bool connu = true}) => {...modeles[id]!, 'n': n, 'connu': connu, 'usages': modeles[id]!['usages_max'] ?? 0, 'reserve': 0};
    etat['sac'] = [prendre('lame-de-braise', 1), prendre('larme-de-chat', 2), prendre('baguette-de-sureau', 3), prendre('anneau-du-renard', 4, connu: false), prendre('parchemin-de-feu', 5)];
    etat['prochain_objet'] = 5;
    etat['or'] = 3000;
    final lieux = listeDe((etat['monde'] as Json)['lieux']);
    etat['lieu'] = lieux.indexWhere((l) => l['genre'] == 'ville');
    final sorcier = listeDe(etat['groupe']).firstWhere((h) => listeDe2(h['sorts']).isNotEmpty);
    final oublie = listeDe2(sorcier['sorts']).removeLast();
    await fichier.writeAsString(jsonEncode(etat).replaceAllMapped(RegExp('"§(\\d+)"'), (m) => m[1]!));
    expect(await jeu.ouvrir(dossier), isNull);
    await calme(t, 20);
    expect(mage()['a_apprendre'], 1);
    expect(magie()['enchanteur'], isTrue);
    expect(find.byType(EcranPartie), findsOneWidget);
    await capturer(t, 'magie-choix');

    // Apprendre, puis lancer.
    await toucher('apprendre-${mage()['numero']}');
    await capturer(t, 'magie-apprendre');
    await toucher('choisir-$oublie', 30);
    expect(mage()['a_apprendre'], 0);
    await toucher('fermer-magie');
    final avant = mage()['energie'] as int;
    await toucher('lancer-sort');
    await capturer(t, 'magie-sorts');
    final sort = listeDe(mage()['sorts']).firstWhere((s) => s['nom'] == 'Peau d\'écorce');
    await toucher('sort-${sort['id']}');
    if (find.byKey(const Key('cible-0')).evaluate().isNotEmpty) await toucher('cible-0');
    await attendre(t, () => !jeu.occupe);
    expect(mage()['energie'], lessThan(avant));
    await capturer(t, 'magie-lancee');

    // Le sac : porter, nommer, essayer.
    await t.tap(find.text('Groupe').last);
    await calme(t);
    await capturer(t, 'magie-groupe');
    await toucher('ouvrir-sac');
    await capturer(t, 'magie-sac');
    await toucher('porter-1');
    await t.tap(find.text('${listeDe(jeu.vue!['groupe']).first['nom']}').last);
    await attendre(t, () => !jeu.occupe && listeDe(magie()['portes']).isNotEmpty);
    await calme(t);
    await toucher('nommer-1');
    await t.enterText(find.byKey(const Key('nom-objet')), 'Tison');
    await calme(t, 3);
    await capturer(t, 'magie-nommer');
    await toucher('valider-nom', 30);
    expect(listeDe(magie()['portes']).single['nom'], 'Tison');
    await toucher('verser-3', 30);
    await capturer(t, 'magie-sac-apres');
    await toucher('fermer-magie');
    await t.tap(find.text('${listeDe(jeu.vue!['groupe']).first['nom']}').first);
    await calme(t);
    await capturer(t, 'magie-fiche');
    await t.tap(find.text('Fermer').last);
    await calme(t);

    // L'enchanteur.
    await t.tap(find.text('Récit').last);
    await calme(t);
    await toucher('objet-magique');
    await capturer(t, 'magie-objets');
    await toucher('fermer-magie');
    await toucher('enchanteur');
    await capturer(t, 'magie-enchanteur');
    final or = jeu.vue!['or'] as int;
    await toucher('expertiser-4', 30);
    expect(jeu.vue!['or'], lessThan(or));
    expect(listeDe(magie()['sac']).firstWhere((o) => o['n'] == 4)['connu'], isTrue);
    await toucher('vendre-4', 30);
    expect(listeDe(magie()['sac']).any((o) => o['n'] == 4), isFalse);
    final etal = listeDe(magie()['etal']).first;
    await toucher('acheter-${etal['numero']}', 30);
    expect(listeDe(magie()['sac']).any((o) => o['nom'] == etal['nom']), isTrue);
    await toucher('fermer-magie');
    expect(t.takeException(), isNull);
    await jeu.fermer();
  });
}

List<String> listeDe2(Object? l) => l is List ? l.cast<String>() : const [];
