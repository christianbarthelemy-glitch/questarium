// Le vrai programme, avec le vrai noyau : créer une partie, jouer, quitter, reprendre.
import 'dart:async';
import 'dart:io';
import 'dart:math';
import 'dart:ui' show ImageByteFormat;

import 'package:flutter/rendering.dart' show OffsetLayer;
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/jeu.dart';
import 'package:questarium/ecrans/creation.dart';
import 'package:questarium/ecrans/partie.dart';
import 'package:questarium/main.dart' as app;
import 'package:questarium/reglages.dart';
import 'package:questarium/widgets/ambiance.dart';
import 'package:questarium/widgets/choix.dart';
import 'package:questarium/widgets/groupe.dart';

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

  /// Le noyau travaille à part : sur une machine lente, l'écran est calme avant que ce soit fini.
  Future<void> jusqua(WidgetTester t, bool Function() vrai) async {
    for (var i = 0; i < 600 && !vrai(); i++) {
      await t.pump(const Duration(milliseconds: 50));
    }
    expect(vrai(), isTrue);
    await t.pumpAndSettle();
  }

  /// Une page de réglages ne construit que ce qui est près de l'écran, que le clavier raccourcit.
  Future<void> atteindre(WidgetTester t, String cle) async {
    final but = find.byKey(Key(cle));
    for (var i = 0; i < 30 && but.evaluate().isEmpty; i++) {
      await t.drag(find.byType(ListView).last, const Offset(0, -200));
      await t.pumpAndSettle();
    }
    await t.ensureVisible(but);
  }

  testWidgets('créer, jouer, reprendre', (t) async {
    expect(Platform.isIOS || Platform.environment['QUESTARIUM_DOSSIER'] != null, isTrue, reason: 'le test ne doit pas toucher aux vraies parties');
    // La taille d'un iPad mini, pour trouver ici ce qui n'y tiendrait pas.
    if (!Platform.isIOS) await liaison.setSurfaceSize(const Size(744, 1133));
    await app.main();
    await Reglages.instance.modifier((r) => r.iaSource = 'aucune');
    await t.pumpAndSettle();
    await t.tap(find.text('Nouvelle partie'));
    await t.pumpAndSettle();
    await t.tap(find.text('Facile'));
    await t.tap(find.byKey(const Key('monde-iles')));
    // La race du premier personnage, avec ce qu'elle change.
    await t.ensureVisible(find.byKey(const Key('race')).first);
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('race')).first);
    await t.pumpAndSettle();
    await t.tap(find.textContaining(RegExp(r'^Nain')).last);
    await t.pumpAndSettle();
    await capturer(t, 'creation-race');
    await t.ensureVisible(find.text('Ajouter un personnage'));
    await t.pumpAndSettle();
    await t.tap(find.text('Ajouter un personnage'));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('commencer')));
    final jeu = Jeu.instance;
    await jusqua(t, () => jeu.vue != null && !jeu.occupe && find.textContaining('Accepter :').evaluate().isNotEmpty);
    expect(jeu.vue!['difficulte'], 'facile');
    expect(find.textContaining('Accepter :'), findsOneWidget);
    await t.tap(find.textContaining('Accepter :'));
    await jusqua(t, () => !jeu.occupe && listeDe(jeu.vue!['quetes']).first['etat'] == 'acceptee');
    expect(listeDe(jeu.vue!['quetes']).first['etat'], 'acceptee');

    expect(listeDe(jeu.vue!['groupe']).first['race'], startsWith('nain'));

    // L'action choisie reste écrite, en petit, au-dessus de ce qui arrive.
    expect(listeDe(jeu.vue!['journal']).where((e) => e['genre'] == 'geste'), isNotEmpty);

    // Se séparer de quelqu'un : il devient un habitant, et le dernier ne peut pas partir.
    final nombre = listeDe(jeu.vue!['groupe']).length, parti = listeDe(jeu.vue!['groupe']).last['nom'] as String;
    await t.tap(find.text('Groupe').last);
    await t.pumpAndSettle();
    await t.scrollUntilVisible(find.text(parti), 100, scrollable: find.descendant(of: find.byType(PanneauGroupe), matching: find.byType(Scrollable)).at(1));
    await t.pumpAndSettle();
    await t.tap(find.text(parti).first);
    await t.pumpAndSettle();
    await capturer(t, 'fiche-separer');
    await t.tap(find.byKey(const Key('separer')).last);
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('confirmer-separation')));
    await jusqua(t, () => !jeu.occupe && listeDe(jeu.vue!['habitants']).any((h) => h['nom'] == parti));
    expect(listeDe(jeu.vue!['groupe']).where((h) => h['etat'] == 'debout'), hasLength(nombre - 1));
    // Les blocs du panneau : on change leur taille, on les replie, et c'est retenu.
    double haut(String id) => t.getTopLeft(find.byKey(Key('bloc-$id'))).dy;
    final avant = haut('sac');
    await t.drag(find.byKey(const Key('poignee-sac')), const Offset(0, -80));
    await t.pumpAndSettle();
    expect(haut('sac'), lessThan(avant - 30));
    expect(Reglages.instance.blocs, isNotEmpty);
    await capturer(t, 'separe');
    final quetes = haut('quetes');
    await t.tap(find.byKey(const Key('bloc-sac')));
    await t.pumpAndSettle();
    expect(Reglages.instance.blocsFermes, contains('sac'));
    expect(haut('quetes'), isNot(quetes));
    await t.tap(find.byKey(const Key('bloc-sac')));
    await t.pumpAndSettle();
    await t.tap(find.text('Récit').last);
    await t.pumpAndSettle();
    if (nombre == 2) {
      expect(listeDe(jeu.vue!['choix']).any((c) => (c['action'] as Json)['type'] == 'separer'), isFalse);
    }

    // Réglages propres à l'aventure : rangés dans son dossier, sans toucher aux réglages généraux.
    final r = Reglages.instance;
    await t.tap(find.byIcon(Icons.settings_outlined).first);
    await t.pumpAndSettle();
    await jusqua(t, () => find.byKey(const Key('monde')).evaluate().isNotEmpty);
    // Sur l'iPad, le clavier prend une partie de l'écran.
    if (!Platform.isIOS) await liaison.setSurfaceSize(const Size(744, 700));
    await t.pumpAndSettle();
    await t.enterText(find.byKey(const Key('monde')), 'La magie est interdite.');
    // La difficulté et la mort définitive changent en cours de route.
    await atteindre(t, 'mort-definitive');
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('difficulte-difficile')));
    await t.tap(find.byKey(const Key('mort-definitive')));
    await t.pumpAndSettle();
    await capturer(t, 'reglages-difficulte');
    final mortelle = r.aventure!.mortDefinitive;
    await atteindre(t, 'propre-images');
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('propre-images')));
    await t.pumpAndSettle();
    await capturer(t, 'reglages-aventure');
    final general = r.imageStyle;
    await r.modifier((r) => r.imageStyle = 'autre');
    await r.modifier((r) => r.imageStylePerso = 'ink wash');
    expect(r.styleDemande, 'ink wash');
    await t.tap(find.byType(BackButton).last);
    await jusqua(t, () => !jeu.occupe);
    expect(jeu.vue!['difficulte'], 'difficile');
    expect(jeu.vue!['mort_definitive'], mortelle);
    final fichier = File('${jeu.vue!['dossier']}/partie/aventure.json');
    expect(fichier.readAsStringSync(), allOf(contains('ink wash'), contains('La magie est interdite.')));

    // Faim, soif et fatigue : coupées au départ (elles se règlent dans « Règles du jeu »).
    expect(jeu.vue!['eau'], isNull);
    // Des choix au hasard : l'écran doit suivre partout, combats et donjons compris.
    // Sans se séparer de personne, et en allant au donjon de la quête quand un choix y mène.
    final hasard = Random(7);
    final donjon = (listeDe(jeu.vue!['quetes']).first['titre'] as String).split(' : ').last;
    var combats = 0, donjons = 0;
    final captures = <String>{};
    for (var i = 0; i < 1500 && (i < 100 || combats == 0 || donjons == 0); i++) {
      // Tout le groupe est tombé : on reprend, comme le ferait le joueur.
      if (jeu.vue!['perdue'] == true) expect(await jeu.restaurer(0), isNull);
      final choix = listeDe(jeu.vue!['choix']).where((c) => c['categorie'] != 'groupe').toList();
      final entrer = choix.where((c) => (c['action'] as Json)['type'] == 'entrer_donjon').toList();
      final bouger = choix.where((c) => c['categorie'] == 'voyager' || c['categorie'] == 'avancer').toList();
      final c = entrer.isNotEmpty && donjons == 0
          ? entrer.first
          : donjons == 0 && bouger.any((c) => '${c['libelle']}'.contains(donjon))
          ? bouger.firstWhere((c) => '${c['libelle']}'.contains(donjon))
          : bouger.isNotEmpty && hasard.nextBool()
              ? bouger[hasard.nextInt(bouger.length)]
              : choix[hasard.nextInt(choix.length)];
      expect(await jeu.agir(c['action'] as Json), isNull);
      await t.pump();
      expect(t.takeException(), isNull);
      if (jeu.vue!['combat'] != null && combats++ == 0) {
        // Clavier ouvert : la ligne de combat reste ; clavier fermé : le panneau revient seul.
        t.view.viewInsets = FakeViewPadding(bottom: 300 * t.view.devicePixelRatio);
        await t.pump();
        expect(find.byType(ChoixCombat), findsOneWidget);
        expect(find.descendant(of: find.byType(ChoixCombat), matching: find.textContaining(RegExp('fuir', caseSensitive: false))), findsWidgets);
        t.view.resetViewInsets();
        await t.pump();
        expect(find.byType(PanneauChoix), findsOneWidget);
        await capturer(t, 'combat');
      }
      if (jeu.vue!['donjon'] != null) donjons++;
      if (i % 9 == 0 && find.byType(DecorScene).evaluate().isNotEmpty && captures.add(Ambiance.de(jeu.vue!).paysage)) await capturer(t, 'scene-${captures.last}');
      if (jeu.vue!['donjon'] != null && jeu.vue!['combat'] == null && listeDe((jeu.vue!['donjon'] as Map)['salles']).isNotEmpty && captures.add('plan')) {
        // Deux onglets touchés dans la même image laissent Flutter sur le premier : on attend.
        await t.tap(find.text('Carte').last);
        await t.pumpAndSettle();
        await capturer(t, 'plan');
        await t.tap(find.text('Récit').last);
        await t.pumpAndSettle();
      }
    }
    expect(combats > 0 && donjons > 0, isTrue, reason: '$combats combats, $donjons donjons,'  'perdue : ${jeu.vue!['perdue']}, jour ${jeu.vue!['jour']}, $donjon');
    await t.pumpAndSettle();
    final jour = jeu.vue!['jour'], titre = jeu.vue!['titre'] as String;
    await t.tap(find.byType(BackButton));
    await jusqua(t, () => find.text('Mes parties').evaluate().isNotEmpty && find.text(titre).evaluate().isNotEmpty);
    jeu.vue = null;
    await t.tap(find.text(titre));
    await jusqua(t, () => jeu.vue != null && !jeu.occupe);
    expect(jeu.vue!['jour'], jour);
    // « Précédemment… » rappelle où l'on en était.
    expect(find.text('Précédemment…'), findsOneWidget);
    await capturer(t, 'precedemment');
    await t.tap(find.byKey(const Key('reprendre')));
    await t.pumpAndSettle();
    await t.tap(find.text('Groupe').last);
    await t.pumpAndSettle();
    await capturer(t, 'groupe');
    await t.tap(find.text('Récit').last);
    await t.pumpAndSettle();
    expect(r.styleDemande, 'ink wash'); // l'aventure retrouve son style

    // Un mort peut quitter la liste.
    final mort = listeDe(jeu.vue!['groupe']).first;
    if (mort['retirable'] != true) {
      mort['etat'] = 'mort';
      mort['retirable'] = true;
    }
    unawaited(showDialog<void>(context: t.element(find.byType(EcranPartie)), builder: (_) => const FicheHeros(0)));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('retirer')), findsOneWidget);
    await t.tap(find.text('Fermer'));
    await t.pumpAndSettle();

    // Un remplaçant : l'écran s'ouvre et crée le personnage.
    jeu.vue!['accueil'] = true;
    jeu.vue!['a_remplacer'] = 'Essai';
    unawaited(accueillirRemplacant(t.element(find.byType(EcranPartie))));
    await t.pumpAndSettle();
    expect(find.textContaining('Qui prend la place de Essai'), findsOneWidget);
    await capturer(t, 'remplacant');
    await t.tap(find.byType(BackButton).last);
    await t.pumpAndSettle();
    await t.tap(find.byType(BackButton));
    await jusqua(t, () => find.text('Mes parties').evaluate().isNotEmpty);
    expect(r.aventure, isNull);
    expect(r.imageStyle, general);

    // D'une île à l'autre par les ports : la carte de la première reste, et l'on y revient.
    final erreur = await jeu.creer({
      'titre': 'Archipel', 'theme': 'medieval-fantastique', 'tonalite': 'cosy', 'difficulte': 'tranquille', 'mort_definitive': false, 'type_monde': 'iles', 'debut': '', 'graine': 5,
      'groupe': [{'nom': 'Ysaline', 'archetype': 'rodeur'}],
    });
    expect(erreur, isNull);
    unawaited(Navigator.of(t.element(find.text('Mes parties'))).push(MaterialPageRoute<void>(builder: (_) => const EcranPartie())));
    await t.pumpAndSettle();
    final premiere = (jeu.vue!['carte'] as Json)['contree'];
    expect(find.text('Livre 1 : $premiere'), findsOneWidget);
    // Une expédition part des ports et des passages : on y va d'abord.
    Json? expedition() => listeDe(jeu.vue!['choix']).where((c) => (c['action'] as Json)['type'] == 'expedition').firstOrNull;
    for (var i = 0; i < 60 && expedition() == null; i++) {
      final tous = listeDe(jeu.vue!['choix']).where((c) => c['categorie'] != 'groupe' && (c['action'] as Json)['type'] != 'entrer_donjon').toList();
      final route = tous.where((c) => c['categorie'] == 'voyager').toList(), choix = route.isEmpty ? tous : route;
      expect(choix, isNotEmpty);
      await jeu.agir(choix[i * 3 % choix.length]['action'] as Json);
      await t.pump();
    }
    expect(await jeu.agir(expedition()!['action'] as Json), isNull);
    await t.pumpAndSettle();
    expect(listeDe(jeu.vue!['cartes']), hasLength(2));
    expect((jeu.vue!['carte'] as Json)['contree'], isNot(premiere));
    await capturer(t, 'ile');
    await t.tap(find.text('Carte').last);
    await t.pumpAndSettle();
    await capturer(t, 'ile-carte');
    await t.tap(find.byTooltip('Agrandir la carte'));
    await t.pump(const Duration(seconds: 1));
    await jusqua(t, () => find.widgetWithText(ActionChip, '$premiere').evaluate().isNotEmpty);
    await capturer(t, 'cartes-ici');
    await t.tap(find.widgetWithText(ActionChip, '$premiere'));
    await t.pump(const Duration(seconds: 2));
    await t.pumpAndSettle();
    await capturer(t, 'cartes-premiere');
    await t.tap(find.byType(BackButton).last);
    await t.pumpAndSettle();
    for (var i = 0; i < 12 && (jeu.vue!['carte'] as Json)['contree'] != premiere; i++) {
      final choix = listeDe(jeu.vue!['choix']);
      final retour = choix.where((c) => '${c['libelle']}'.contains('etourner') || (c['action'] as Json)['type'] == 'expedition').firstOrNull ?? choix.where((c) => c['categorie'] != 'groupe').elementAt(i % 3);
      await jeu.agir(retour['action'] as Json);
      await t.pumpAndSettle();
    }
    expect((jeu.vue!['carte'] as Json)['contree'], premiere);

    // Sur un grand écran, les blocs et la largeur des panneaux.
    if (!Platform.isIOS) {
      await liaison.setSurfaceSize(const Size(1133, 744));
      await t.pumpAndSettle();
      await t.drag(find.byKey(const Key('largeur-groupe')), const Offset(60, 0));
      await t.pumpAndSettle();
      expect(Reglages.instance.largeurGroupe, greaterThan(300));
      await capturer(t, 'paysage');
    }
  });
}
