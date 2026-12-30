// L'IA de bout en bout, avec un faux service qui parle comme l'API de Claude :
// débuts proposés, texte libre, récit, réponses illisibles, pannes, « raconter autrement ».
import 'dart:convert';
import 'dart:io';
import 'dart:ui' show ImageByteFormat;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/ia/en_ligne.dart';
import 'package:questarium/jeu.dart';
import 'package:questarium/main.dart' as app;
import 'package:questarium/reglages.dart';
import 'package:questarium/src/rust/api/ia.dart';

/// Faux service : [repondre] reçoit la demande et rend le texte, ou un code d'erreur.
class FauxClaude {
  late HttpServer serveur;
  final demandes = <Map<String, dynamic>>[];
  Object Function(String systeme, String texte) repondre = (_, _) => '';

  Future<void> ouvrir() async {
    serveur = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    serveur.listen((r) async {
      final corps = jsonDecode(await utf8.decodeStream(r)) as Map<String, dynamic>;
      demandes.add(corps);
      final cle = r.headers.value('x-api-key'), version = r.headers.value('anthropic-version');
      final o = cle != 'cle-essai' || version == null ? 401 : repondre((corps['system'] ?? '') as String, ((corps['messages'] as List).last as Map)['content'] as String);
      if (o is int) {
        r.response.statusCode = o;
        r.response.write(jsonEncode({'type': 'error', 'error': {'type': 'x', 'message': 'panne simulée'}}));
      } else {
        r.response.headers.contentType = ContentType('text', 'event-stream', charset: 'utf-8');
        void evt(Map<String, dynamic> j) => r.response.write('event: ${j['type']}\ndata: ${jsonEncode(j)}\n\n');
        evt({'type': 'message_start', 'message': {'id': 'm'}});
        evt({'type': 'content_block_delta', 'index': 0, 'delta': {'type': 'thinking_delta', 'thinking': ''}});
        for (final m in (o as String).split(' ')) {
          evt({'type': 'content_block_delta', 'index': 1, 'delta': {'type': 'text_delta', 'text': '$m '}});
        }
        evt({'type': 'message_delta', 'delta': {'stop_reason': 'end_turn'}});
        evt({'type': 'message_stop'});
      }
      await r.response.close();
    });
  }
}

void main() {
  final liaison = IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  /// Sans passer par le clavier du système, qui se dispute la zone de texte avec celui des essais.
  Future<void> ecrire(WidgetTester t, String texte) async {
    t.widget<TextField>(find.byKey(const Key('texte'))).controller!.text = texte;
    await t.pump();
  }

  Future<void> jusqua(WidgetTester t, bool Function() vrai) async {
    for (var i = 0; i < 300 && !vrai(); i++) {
      await t.pump(const Duration(milliseconds: 50));
    }
    expect(vrai(), isTrue, reason: 'erreur IA : ${Jeu.instance.erreurIa}, travail : ${Jeu.instance.travailIa}');
    await t.pump(const Duration(milliseconds: 400));
    expect(t.takeException(), isNull);
  }

  /// QUESTARIUM_CAPTURES : dossier où garder l'écran, aux deux formats d'un iPad mini.
  Future<void> capturer(WidgetTester t, String nom) async {
    final dossier = Platform.environment['QUESTARIUM_CAPTURES'];
    if (dossier == null) return;
    for (final (sens, taille) in const [('debout', Size(744, 1133)), ('couche', Size(1133, 744))]) {
      await liaison.setSurfaceSize(taille);
      await t.pump(const Duration(milliseconds: 600));
      await t.pump(const Duration(milliseconds: 600));
      expect(t.takeException(), isNull, reason: '$nom $sens');
      final calque = liaison.renderViews.first.debugLayer! as OffsetLayer;
      final image = await calque.toImage(Offset.zero & liaison.renderViews.first.flutterView.physicalSize);
      final octets = await image.toByteData(format: ImageByteFormat.png);
      await File('$dossier/$nom-$sens.png').writeAsBytes(octets!.buffer.asUint8List());
    }
    await liaison.setSurfaceSize(null);
    await t.pump(const Duration(milliseconds: 300));
  }

  testWidgets('écrire librement et lire le récit de l\'IA', (t) async {
    expect(Platform.isIOS || Platform.environment['QUESTARIUM_DOSSIER'] != null, isTrue, reason: 'le test ne doit pas toucher aux vraies parties');
    final claude = FauxClaude();
    await claude.ouvrir();
    await app.main();
    await Reglages.instance.modifier((r) => r.iaSource = 'en_ligne');
    await t.pump(const Duration(seconds: 1));
    final jeu = Jeu.instance;
    expect((await architecturesPrisesEnCharge()), contains('gemma3'));

    // Réglages : le service proposé est Claude ; la clé suffit.
    await t.tap(find.text("Configurer l'IA"));
    await t.pumpAndSettle();
    expect(find.text('Anthropic (Claude)'), findsOneWidget);
    await Reglages.instance.modifier((r) => r.iaUrlEnLigne = {'anthropic': 'http://127.0.0.1:${claude.serveur.port}'});
    await t.enterText(find.byType(TextField).first, 'cle-essai');
    await t.pump(const Duration(milliseconds: 500));
    expect(await IaEnLigne.instance.cle(), 'cle-essai');
    claude.repondre = (_, _) => 'Bonjour, je suis prêt.';
    await t.ensureVisible(find.text('Tester'));
    await t.pumpAndSettle();
    await t.tap(find.text('Tester'));
    await jusqua(t, () => find.textContaining('Bonjour, je suis prêt.').evaluate().isNotEmpty);
    expect(claude.demandes.last['model'], 'claude-sonnet-5-6');
    expect(claude.demandes.last.containsKey('temperature'), isFalse);
    await capturer(t, 'reglages');
    await t.tap(find.byType(BackButton));
    await t.pumpAndSettle();
    expect(jeu.iaPrete, isTrue);

    // Création : trois débuts, on en choisit un.
    const debut = 'Vous marchez depuis trois jours sous une pluie fine, liés par une promesse que personne n\'ose rappeler.';
    claude.repondre = (s, _) => s.contains('débuts') ? '$debut\n---\nDeux $debut\n---\nTrois $debut' : 'La pluie cesse enfin. Le premier récit commence ici.';
    await t.tap(find.text('Nouvelle partie'));
    await t.pumpAndSettle();
    await t.ensureVisible(find.text("Demander trois débuts à l'IA"));
    await t.pumpAndSettle();
    await t.tap(find.text("Demander trois débuts à l'IA"));
    await jusqua(t, () => find.text(debut).evaluate().isNotEmpty);
    await t.ensureVisible(find.text(debut));
    await t.pumpAndSettle();
    await t.tap(find.text(debut));
    await capturer(t, 'creation');
    await t.tap(find.byKey(const Key('commencer')));
    await jusqua(t, () => find.textContaining('Le premier récit commence ici.').evaluate().isNotEmpty && !jeu.occupe);

    // Texte libre : compris, joué, raconté.
    final heros = listeDe(jeu.vue!['groupe']).first['nom'] as String;
    claude.repondre = (s, texte) {
      if (!s.contains('arbitre')) return 'Votre chanson monte dans le soir, et quelqu\'un rit derrière une fenêtre.';
      if (!texte.contains('Je chante sur la place')) return 'texte absent';
      return '```json\n{"choix":0,"personnage":"$heros","competence":"persuasion","epreuve":"sans","duree":10,"reussite":[{"type":"gagner_objet","cible":"une fleur séchée"}],"echec":[],"souvenir_reussite":"$heros a chanté sur la place.","souvenir_echec":""}\n```';
    };
    await ecrire(t, 'Je chante sur la place');
    await t.tap(find.byKey(const Key('envoyer')));
    await jusqua(t, () => find.textContaining('Votre chanson monte').evaluate().isNotEmpty && !jeu.occupe);
    expect(find.text('Je chante sur la place'), findsOneWidget); // au journal, plus dans la zone de texte
    expect(jeu.vue!['objets'], ['une fleur séchée']);
    expect((jeu.vue!['souvenirs'] as List).single, contains('chanté'));

    await capturer(t, 'recit');

    // Raconter autrement : le nouveau récit remplace l'ancien.
    claude.repondre = (_, texte) => texte.contains('Votre chanson monte') ? 'Autre version de la chanson.' : 'ERREUR';
    await t.tap(find.text('Raconter autrement'));
    await jusqua(t, () => find.textContaining('Autre version de la chanson.').evaluate().isNotEmpty && !jeu.occupe);
    expect(find.textContaining('Votre chanson monte'), findsNothing);

    // Réponse illisible : redemandée une fois, puis l'action est tentée quand même.
    var essais = 0;
    claude.repondre = (s, _) {
      if (!s.contains('arbitre')) return 'Le saut est raconté.';
      essais++;
      return 'Je préfère ne pas répondre.';
    };
    await ecrire(t, '$heros saute par-dessus le puits');
    await t.tap(find.byKey(const Key('envoyer')));
    await jusqua(t, () => find.textContaining('Le saut est raconté.').evaluate().isNotEmpty && !jeu.occupe);
    expect(essais, 2);

    // Panne : la partie n'a pas bougé et le texte n'est pas perdu.
    final avant = jsonEncode(jeu.vue);
    claude.repondre = (_, _) => 529;
    await ecrire(t, 'Je creuse un tunnel');
    await t.tap(find.byKey(const Key('envoyer')));
    await jusqua(t, () => find.textContaining('indisponible').evaluate().isNotEmpty && !jeu.occupe);
    expect(jsonEncode(jeu.vue), avant);
    expect(find.text('Je creuse un tunnel'), findsOneWidget);

    // Même en panne, un choix ordinaire se joue ; le récit est redemandé ensuite.
    final accepter = listeDe(jeu.vue!['choix']).firstWhere((c) => (c['action'] as Json)['type'] == 'accepter_quete');
    expect(await jeu.agir(accepter['action'] as Json), isNull);
    await jusqua(t, () => find.text('Redemander le récit').evaluate().isNotEmpty);
    claude.repondre = (_, _) => 'La quête est acceptée, enfin racontée.';
    await t.tap(find.text('Redemander le récit'));
    await jusqua(t, () => find.textContaining('enfin racontée').evaluate().isNotEmpty && !jeu.occupe);

    // Combat : jusqu'à en trouver un, puis une action libre.
    claude.repondre = (s, _) => s.contains('arbitre')
        ? '{"choix":0,"personnage":"","competence":"athletisme","epreuve":"facile","duree":0,"reussite":[{"type":"etourdir","cible":""}],"echec":[],"souvenir_reussite":"","souvenir_echec":""}'
        : 'Récit suivant.';
    await Reglages.instance.modifier((r) => r.iaRecits = false);
    for (var i = 0; i < 400 && jeu.vue!['combat'] == null && jeu.vue!['perdue'] != true; i++) {
      final c = listeDe(jeu.vue!['choix']);
      final bouge = c.where((x) => const {'voyager', 'surprendre', 'explorer'}.contains((x['action'] as Json)['type'])).toList();
      expect(await jeu.agir((bouge.isEmpty ? c.first : bouge[i % bouge.length])['action'] as Json), isNull);
    }
    await Reglages.instance.modifier((r) => r.iaRecits = true);
    await t.pump(const Duration(milliseconds: 500));
    expect(jeu.vue!['combat'], isNotNull);
    await ecrire(t, 'Je lui jette du sable dans les yeux');
    await t.tap(find.byKey(const Key('envoyer')));
    await jusqua(t, () => find.textContaining('Récit suivant.').evaluate().isNotEmpty && !jeu.occupe);
    final journal = listeDe(jeu.vue!['journal']);
    expect(journal.any((e) => e['genre'] == 'action' && (e['texte'] as String).contains('sable')), isTrue);
    await capturer(t, 'combat');
    await claude.serveur.close(force: true);
  });
}
