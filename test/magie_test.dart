// « Lancer un sort » : d'abord ce que le magicien peut lancer, puis la cible. Et l'éditeur de sorts.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/ecrans/tableaux_magie.dart';
import 'package:questarium/jeu.dart';
import 'package:questarium/magie.dart';
import 'package:questarium/regles.dart';
import 'package:questarium/widgets/choix.dart';

Json sort(String id, String nom, int cout, {String raison = '', List<Json> cibles = const []}) =>
    {'id': id, 'nom': nom, 'niveau': 1, 'cout': cout, 'description': '', 'effet': 'Blesser : 3 à 12 PV (un adversaire)', 'raison': raison, 'cibles': cibles};

Json visee(Json vise, String nom, int? chance) => {'vise': vise, 'nom': nom, 'chance': chance};

final Json theme = {
  'armes': [
    {'id': 'epee', 'nom': 'Épée'},
    {'id': 'arc', 'nom': 'Arc'},
  ],
  'armures': <Json>[],
  'sorts': [
    {'id': 'feu', 'nom': 'Trait de feu', 'niveau': 1, 'effets': [{'type': 'blesser', 'force': 2, 'cible': 'adversaire'}]},
  ],
  'objets_magiques': <Json>[],
  'magie': {
    'familles': [
      {'type': 'ameliorer', 'nom': 'Améliorer', 'aide': '', 'force_max': 20, 'sur': true, 'cibles': ['soi', 'allie', 'groupe']},
      {'type': 'blesser', 'nom': 'Blesser', 'aide': '', 'force_max': 5, 'sur': false, 'cibles': ['adversaire', 'adversaires']},
      {'type': 'soigner', 'nom': 'Soigner', 'aide': '', 'force_max': 6, 'sur': false, 'cibles': ['soi', 'allie', 'groupe']},
      {'type': 'ouvrir', 'nom': 'Ouvrir', 'aide': '', 'force_max': 1, 'sur': false, 'cibles': ['lieu']},
    ],
    'sur': [
      {'id': 'force', 'nom': 'Force', 'max': 3},
      {'id': 'defense', 'nom': 'Défense', 'max': 20},
    ],
    'cibles': [
      for (final (a, b) in const [('soi', 'celui qui lance'), ('allie', 'un membre du groupe'), ('groupe', 'tout le groupe'), ('adversaire', 'un adversaire'), ('adversaires', 'tous les adversaires'), ('lieu', 'l\'endroit')]) {'id': a, 'nom': b},
    ],
    'genres': [
      {'id': 'arme', 'nom': 'Arme'},
      {'id': 'bijou', 'nom': 'Bijou'},
    ],
    'recharges': [
      {'id': 'jamais', 'nom': 'ne se recharge pas'},
      {'id': 'nuit', 'nom': 'se recharge la nuit'},
    ],
    'couts': [2, 3, 4, 6, 8],
  },
};

void main() {
  void ipad(WidgetTester t) {
    t.view.physicalSize = const Size(744, 1133);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
  }

  testWidgets('un sort, puis sa cible', (t) async {
    ipad(t);
    final faits = <Json>[];
    final magie = <String, dynamic>{
      'magiciens': [
        {
          'numero': 1, 'nom': 'Hilda', 'energie': 3, 'energie_max': 13, 'peut_agir': true, 'a_apprendre': 0, 'possibles': <Json>[], 'lecons': <Json>[],
          'sorts': [
            sort('feu', 'Trait de feu', 2, cibles: [visee({'type': 'adversaire', 'numero': 3}, 'Loup 1 (8/12 PV)', 62), visee({'type': 'adversaire', 'numero': 4}, 'Loup 2 (12/12 PV)', 62)]),
            sort('lumiere', 'Lumière', 2, cibles: [visee({'type': 'rien'}, '', 75)]),
            sort('eclair', 'Éclair', 4, raison: 'Pas assez d\'énergie'),
          ],
        },
      ],
      'sac': <Json>[], 'portes': <Json>[], 'enchanteur': false, 'etal': <Json>[], 'a_garder': null,
    };
    Widget ecran(Json? m) => MaterialApp(home: Scaffold(body: PanneauChoix(choix: const [], magie: m, agir: faits.add, occupe: false)));
    await t.pumpWidget(ecran({...magie, 'magiciens': <Json>[]}));
    expect(find.text('Magie'), findsNothing);
    await t.pumpWidget(ecran(magie));
    await t.tap(find.byKey(const Key('lancer-sort')));
    await t.pumpAndSettle();
    // Ce que l'on ne peut pas lancer reste replié.
    expect(find.text('Éclair'), findsNothing);
    expect(find.text('75 %'), findsOneWidget);
    await t.tap(find.byKey(const Key('sort-feu')));
    await t.pumpAndSettle();
    await t.tap(find.textContaining('Loup 2'));
    await t.pumpAndSettle();
    expect(faits.removeLast(), {'type': 'magie', 'faire': {'geste': 'lancer', 'personnage': 1, 'sort': 'feu', 'vise': {'type': 'adversaire', 'numero': 4}}});
    // Sans cible à choisir, un seul appui suffit.
    await t.tap(find.byKey(const Key('lancer-sort')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('sort-lumiere')));
    await t.pumpAndSettle();
    expect((faits.single['faire'] as Json)['vise'], {'type': 'rien'});
  });

  testWidgets('inventer un sort et un objet dans les règles', (t) async {
    ipad(t);
    var regles = ReglesJeu();
    await t.pumpWidget(MaterialApp(
      home: Scaffold(body: StatefulBuilder(builder: (c, maj) => SingleChildScrollView(child: TableauxMagie(regles: regles, theme: theme, changer: (r) => maj(() => regles = r))))),
    ));
    await t.tap(find.byKey(const Key('ajouter-sorts')));
    await t.pumpAndSettle();
    await t.enterText(find.byKey(const Key('magie-nom')), 'Clé du vent');
    await t.tap(find.byKey(const Key('ajouter-effet')));
    await t.pumpAndSettle();
    await t.tap(find.text('Soigner').first);
    await t.pumpAndSettle();
    await t.tap(find.text('Ouvrir').last);
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('valider-magie')));
    await t.pumpAndSettle();
    final s = listeDe(regles.regles['sorts']).single;
    expect(s['nom'], 'Clé du vent');
    expect(listeDe(s['effets']).single, {'type': 'ouvrir', 'force': 1, 'cible': 'lieu'});
    expect(sortsDuTheme(theme, regles.regles).map((s) => s['nom']), containsAll(['Trait de feu', 'Clé du vent']));

    await t.tap(find.byKey(const Key('ajouter-objets_magiques')));
    await t.pumpAndSettle();
    await t.enterText(find.byKey(const Key('magie-nom')), 'Bague d\'ours');
    await t.ensureVisible(find.byKey(const Key('ajouter-effet')));
    await t.tap(find.byKey(const Key('ajouter-effet')));
    await t.pumpAndSettle();
    await t.ensureVisible(find.byKey(const Key('force-0-plus')));
    await t.tap(find.byKey(const Key('force-0-plus')));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('valider-magie')));
    await t.pumpAndSettle();
    expect(find.textContaining('Bijou, rang 1, Force +2'), findsOneWidget);
    // Retirer ce que l'on a ajouté ne laisse rien dans les règles.
    await t.ensureVisible(find.byTooltip('Retirer').last);
    await t.tap(find.byTooltip('Retirer').last);
    await t.pumpAndSettle();
    expect(regles.regles.containsKey('objets_magiques'), isFalse);
    expect(t.takeException(), isNull);
  });
}
