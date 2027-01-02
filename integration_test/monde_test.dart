// La planète, les règles du jeu et les portraits réglés : avec le vrai noyau.
import 'dart:io';
import 'dart:ui' show ImageByteFormat;

import 'package:flutter/rendering.dart' show OffsetLayer;
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/ecrans/partie.dart';
import 'package:questarium/ecrans/regles_jeu.dart';
import 'package:questarium/jeu.dart';
import 'package:questarium/main.dart' as app;
import 'package:questarium/reglages.dart';
import 'package:questarium/regles.dart';
import 'package:questarium/widgets/planete.dart';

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

  testWidgets('régler un monde, le créer, le regarder', (t) async {
    expect(Platform.isIOS || Platform.environment['QUESTARIUM_DOSSIER'] != null, isTrue, reason: 'le test ne doit pas toucher aux vraies parties');
    if (!Platform.isIOS) await liaison.setSurfaceSize(const Size(744, 1133));
    await app.main();
    await Reglages.instance.modifier((r) => r.iaSource = 'aucune');
    await t.pumpAndSettle();
    await t.tap(find.text('Nouvelle partie'));
    await calme(t);

    // Un numéro de monde, puis les règles, avec l'aperçu.
    await t.ensureVisible(find.byKey(const Key('numero-monde')));
    await t.enterText(find.byKey(const Key('numero-monde')), '4242');
    await attendre(t, () => find.textContaining('région de départ').evaluate().isNotEmpty);
    await calme(t);
    await capturer(t, 'creation-monde');
    final avant = (find.textContaining('région de départ').evaluate().single.widget as Text).data;
    await t.ensureVisible(find.byKey(const Key('regles-creation')));
    await t.pump();
    await t.tap(find.byKey(const Key('regles-creation')));
    await calme(t);
    expect(find.byType(EditeurRegles), findsOneWidget);
    await capturer(t, 'regles-essentiel');
    await t.tap(find.text('Tout'));
    await calme(t, 8);
    // (Le clavier d'essai n'écrit pas deux fois de suite dans le même champ.)
    t.widget<TextField>(find.byKey(const Key('chercher-regle')))
      ..controller!.text = 'soif'
      ..onChanged!('soif');
    await calme(t, 8);
    await t.ensureVisible(find.byKey(const Key('regle-besoins')));
    await t.tap(find.byKey(const Key('regle-besoins')));
    await calme(t, 8);
    await capturer(t, 'regles-besoins');
    // (Le clavier d'essai n'écrit pas deux fois de suite dans le même champ.)
    t.widget<TextField>(find.byKey(const Key('chercher-regle')))
      ..controller!.text = 'foret'
      ..onChanged!('foret');
    await calme(t, 8);
    final curseur = find.byKey(const Key('regle-forets'));
    expect(curseur, findsOneWidget);
    await t.ensureVisible(curseur);
    await t.drag(curseur, const Offset(200, 0));
    await calme(t, 60);
    await capturer(t, 'regles-tout');
    await t.drag(find.byType(Scrollable).last, const Offset(0, 900));
    await calme(t, 8);
    await t.tap(find.byKey(const Key('enregistrer-difficulte')));
    await calme(t, 8);
    await t.enterText(find.byType(TextField).last, 'Forêts profondes');
    await t.testTextInput.receiveAction(TextInputAction.done);
    await calme(t, 8);
    if (find.text('OK').evaluate().isNotEmpty) await t.tap(find.text('OK'));
    await calme(t, 8);
    expect(Reglages.instance.difficultesPerso, hasLength(1));
    expect(find.byKey(const Key('difficulte-perso-Forêts profondes')), findsWidgets);
    await t.tap(find.text('Armes et adversaires'));
    await calme(t, 8);
    await capturer(t, 'regles-tableaux');
    await t.ensureVisible(find.byKey(const Key('armes-baton')));
    await t.tap(find.byKey(const Key('armes-baton')));
    await calme(t, 8);
    await capturer(t, 'regles-arme');
    await t.enterText(find.byKey(const Key('nombre-prix')).last, '7');
    await calme(t, 4);
    await t.tap(find.byKey(const Key('valider-ligne')));
    await calme(t, 8);
    await t.tap(find.text('Donjon'));
    await calme(t, 20);
    await capturer(t, 'regles-donjon');
    await t.tap(find.byType(BackButton).last);
    await calme(t, 40);
    final apres = (find.textContaining('région de départ').evaluate().single.widget as Text).data;
    expect(apres, isNot(avant));

    // Un portrait qui suit la description, puis la main du joueur.
    final desc = find.widgetWithText(TextField, 'Apparence, passé, caractère (facultatif)').first;
    await t.ensureVisible(desc);
    await t.enterText(desc, 'Une femme blonde aux cheveux coupés court, en armure de plaques.');
    await t.pump();
    await t.ensureVisible(find.byKey(const Key('apparence')).first);
    await t.tap(find.byKey(const Key('apparence')).first);
    await calme(t, 12);
    await capturer(t, 'creation-apparence');
    expect(find.text('Décrit : blonds'), findsOneWidget);
    expect(find.text('Décrit : plaques'), findsOneWidget);

    await t.tap(find.byKey(const Key('commencer')));
    final jeu = Jeu.instance;
    await attendre(t, () => jeu.vue != null && !jeu.occupe);
    expect(jeu.vue!['numero_monde'], '4242');
    expect(((jeu.vue!['regles'] as Map)['valeurs'] as Map)['forets'], greaterThan(100));
    expect(((jeu.vue!['regles'] as Map)['armes'] as List).single['prix'], 7);
    expect((jeu.vue!['eau'] as Map)['nombre'], greaterThan(0));
    expect((listeDe(jeu.vue!['groupe']).first['besoins'] as Map)['niveaux'], hasLength(3));
    final traits = listeDe(jeu.vue!['groupe']).first['traits'] as Map;
    expect((traits['cheveux'], traits['tenue']), ('blonds', 'plaques'));
    expect(find.byType(EcranPartie), findsOneWidget);
    await calme(t);
    await capturer(t, 'partie-09');

    // La planète : du globe à la région.
    if (!Platform.isIOS && Platform.environment['QUESTARIUM_DEBOUT'] == null) await liaison.setSurfaceSize(const Size(1133, 744));
    await calme(t, 10);
    // Debout, comme sur l'iPad simulé, la carte est dans son onglet.
    if (find.byKey(const Key('voir-planete')).evaluate().isEmpty) {
      await t.tap(find.text('Carte').last);
      await calme(t, 15);
    }
    await t.ensureVisible(find.byKey(const Key('voir-planete')));
    await t.tap(find.byKey(const Key('voir-planete')));
    await calme(t, 40);
    await capturer(t, 'globe');
    await t.drag(find.byKey(const Key('planete')), const Offset(120, 40));
    await calme(t, 20);
    await capturer(t, 'globe-tourne');
    await t.tap(find.byKey(const Key('ici')));
    await calme(t, 12);
    await capturer(t, 'zoom-milieu');
    await calme(t, 50);
    await capturer(t, 'zoom-region');
    await t.tap(find.byKey(const Key('approcher')));
    await calme(t, 50);
    await capturer(t, 'zoom-village');
    final centre = t.getCenter(find.byKey(const Key('planete')));
    await t.tapAt(centre + const Offset(130, 60));
    await calme(t, 20);
    await capturer(t, 'zoom-explique');
    await t.tap(find.byKey(const Key('nommer')));
    await calme(t, 10);
    await t.enterText(find.byType(TextField).last, 'Le Coin Perdu');
    await t.testTextInput.receiveAction(TextInputAction.done);
    await calme(t, 10);
    if (find.text('OK').evaluate().isNotEmpty) await t.tap(find.text('OK'));
    await attendre(t, () => !jeu.occupe);
    await t.tapAt(centre);
    await calme(t, 15);
    await t.tap(find.byKey(const Key('dangers')));
    await calme(t, 15);
    await capturer(t, 'dangers');
    await t.drag(find.byKey(const Key('regle-danger_route')), const Offset(-300, 0));
    await calme(t, 5);
    await t.tap(find.byKey(const Key('valider-dangers')));
    await attendre(t, () => !jeu.occupe && ((jeu.vue!['carte'] as Json)['reglages'] as Map).isNotEmpty);
    await t.tap(find.byKey(const Key('eloigner')));
    await calme(t, 30);
    await t.tap(find.byKey(const Key('eloigner')));
    await calme(t, 40);
    await capturer(t, 'zoom-pays');
    await t.tap(find.byKey(const Key('brume')));
    await calme(t, 60);
    await capturer(t, 'zoom-pays-sans-brume');
    await t.tap(find.byKey(const Key('globe')));
    await calme(t, 20);
    await capturer(t, 'globe-vite');
    await calme(t, 100);
    await capturer(t, 'globe-sans-brume');
    expect(find.byType(EcranMonde), findsOneWidget);
    await t.tap(find.byType(BackButton).last);
    await calme(t, 20);

    // Les règles de l'aventure, sur un grand écran, enregistrées avec elle.
    await t.tap(find.byIcon(Icons.settings_outlined).first);
    await calme(t, 30);
    await t.tap(find.byKey(const Key('onglet-regles')));
    await calme(t, 60);
    await capturer(t, 'regles-aventure');
    changerReglesDeLAventure(reglesDeLAventure().avecValeur(Regle.toutes.firstWhere((r) => r.cle == 'repos_dehors'), 100));
    await calme(t, 20);
    await t.tap(find.byType(BackButton).last);
    await attendre(t, () => !jeu.occupe && '${((jeu.vue!['regles'] as Map)['valeurs'] as Map)['repos_dehors']}' == '100');
    await jeu.fermer();
  });
}
