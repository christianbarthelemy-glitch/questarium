// L'IA de bout en bout, avec un faux service qui parle comme l'API de Claude :
// débuts proposés, texte libre, récit, réponses illisibles, pannes, « raconter autrement ».
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:ui' show ImageByteFormat;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart' show rootBundle;
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/ecrans/reglages.dart';
import 'package:questarium/ia/consignes.dart';
import 'package:questarium/ia/dessin_local.dart';
import 'package:questarium/ia/en_ligne.dart';
import 'package:questarium/ia/images.dart';
import 'package:questarium/jeu.dart';
import 'package:questarium/main.dart' as app;
import 'package:questarium/reglages.dart';
import 'package:questarium/src/rust/api/ia.dart';

/// Faux service : [repondre] reçoit la demande et rend le texte, ou un code d'erreur.
class FauxClaude {
  late HttpServer serveur;
  final demandes = <Map<String, dynamic>>[];
  Object Function(String systeme, String texte) repondre = (_, _) => '';
  Future<void>? attente;

  Future<void> ouvrir() async {
    serveur = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    serveur.listen((r) async {
      final corps = jsonDecode(await utf8.decodeStream(r)) as Map<String, dynamic>;
      demandes.add(corps);
      await attente;
      final cle = r.headers.value('x-api-key'), version = r.headers.value('anthropic-version');
      final o = cle != 'cle-essai' || version == null ? 401 : repondre((corps['system'] ?? '') as String, _texte(((corps['messages'] as List).last as Map)['content']));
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

/// Le texte d'un message, qu'il soit seul ou accompagné d'une image.
String _texte(Object? contenu) => contenu is String ? contenu : ((contenu as List).firstWhere((p) => p['type'] == 'text') as Map)['text'] as String;

/// Faux services d'images : chacun répond dans sa propre forme.
class FauxDessinateur {
  late HttpServer serveur;
  final demandes = <(String, Map<String, dynamic>)>[];
  int panne = 0;

  Future<void> ouvrir() async {
    final image = base64Encode((await rootBundle.load('assets/icone.png')).buffer.asUint8List());
    serveur = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    serveur.listen((r) async {
      final texte = await utf8.decodeStream(r), chemin = r.uri.path;
      if (texte.isNotEmpty) demandes.add((chemin, jsonDecode(texte) as Map<String, dynamic>));
      final cle = r.headers.value('x-goog-api-key') ?? r.headers.value('authorization');
      final Object reponse;
      if (panne > 0) {
        panne--;
        r.response.statusCode = 429;
        reponse = {'error': {'message': 'plus de crédit'}};
      } else if (chemin.endsWith(':generateContent')) {
        reponse = cle == 'cle-images'
            ? {'candidates': [{'content': {'parts': [{'text': 'Voici.'}, {'inlineData': {'mimeType': 'image/png', 'data': image}}]}}]}
            : {'candidates': []};
      } else if (chemin.endsWith('/models')) {
        reponse = {'models': [{'name': 'models/gemini-3.1-flash-image'}, {'name': 'models/gemini-3.1-pro'}]};
      } else {
        reponse = {'data': [{'b64_json': image}]};
      }
      r.response.headers.contentType = ContentType.json;
      r.response.write(jsonEncode(reponse));
      await r.response.close();
    });
  }
}

void main() {
  final liaison = IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  /// Remonte en haut de la fiche : ce qui est hors de l'écran n'existe pas.
  Future<void> enHaut(WidgetTester t) async {
    for (final e in find.byType(ListView).evaluate()) {
      final s = find.descendant(of: find.byWidget(e.widget), matching: find.byType(Scrollable));
      final p = t.state<ScrollableState>(s.first).position;
      if (p.axis == Axis.vertical) p.jumpTo(0);
    }
    await t.pumpAndSettle();
  }

  /// Sans passer par le clavier du système, qui se dispute la zone de texte avec celui des essais.
  Future<void> ecrire(WidgetTester t, String texte) async {
    t.widget<TextField>(find.byKey(const Key('texte'))).controller!.text = texte;
    await t.pump();
  }

  Future<void> jusqua(WidgetTester t, bool Function() vrai) async {
    for (var i = 0; i < 600 && !vrai(); i++) {
      await t.pump(const Duration(milliseconds: 50));
    }
    expect(vrai(), isTrue, reason: 'erreur IA : ${Jeu.instance.erreurIa}, travail : ${Jeu.instance.travailIa}, '
        'journal : ${[for (final e in listeDe(Jeu.instance.vue?['journal'])) '${e['genre']} ${e['texte']}']}');
    await t.pump(const Duration(milliseconds: 400));
    expect(t.takeException(), isNull);
  }

  /// Attend que [f] soit à l'écran : sur un appareil lent, une page peut s'ouvrir après
  /// une lecture de fichiers, pendant laquelle rien ne bouge et pumpAndSettle n'attend pas.
  Future<void> voir(WidgetTester t, Finder f) async {
    await jusqua(t, () => f.evaluate().isNotEmpty);
    await t.pumpAndSettle();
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
    await liaison.setSurfaceSize(const Size(744, 1133));
    await t.pump(const Duration(milliseconds: 300));
  }

  /// Sur ordinateur : télécharger un modèle, puis dessiner avec un faux programme à la place de sd-cli.
  Future<void> dessinerSurPlace(WidgetTester t) async {
    final hf = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    const depots = {
      'leejet/FLUX.2-klein-4B-GGUF': ['README.md', 'flux-2-klein-4b-Q2_K.gguf', 'flux-2-klein-4b-Q4_0.gguf'],
      'unsloth/Qwen3-4B-GGUF': ['Qwen3-4B-Q4_K_M.gguf', 'Qwen3-4B-Q8_0.gguf'],
      'Comfy-Org/flux2-dev': ['split_files/text_encoders/autre.safetensors', 'split_files/vae/flux2-vae.safetensors'],
    };
    hf.listen((r) async {
      if (r.uri.path.startsWith('/api/models/')) {
        final d = depots.entries.firstWhere((d) => r.uri.path.contains(d.key));
        r.response.write(jsonEncode([for (final f in d.value) {'type': 'file', 'path': f, 'size': 1000}]));
      } else {
        r.response.contentLength = 1000;
        r.response.add(List.filled(1000, 65));
      }
      await r.response.close();
    });
    final d = await Directory.systemTemp.createTemp('faux-dessinateur');
    await File('${d.path}/icone.png').writeAsBytes((await rootBundle.load('assets/icone.png')).buffer.asUint8List());
    await File('${d.path}/sd-cli').writeAsString('#!/bin/sh\necho "\$@" > "${d.path}/demande"\nwhile [ \$# -gt 0 ]; do [ "\$1" = -o ] && cp "${d.path}/icone.png" "\$2"; shift; done\n');
    await Process.run('chmod', ['+x', '${d.path}/sd-cli']);
    DessinLocal.programme = '${d.path}/sd-cli';
    DessinLocal.depots = 'http://127.0.0.1:${hf.port}';
    final local = DessinLocal.instance;
    final klein = modelesDessin.firstWhere((m) => m.id == 'klein4');
    await Reglages.instance.modifier((r) => r.imageSource = 'local');
    expect(await ImagesIa.instance.pret(), isFalse);
    await t.runAsync(() => local.telecharger(klein));
    expect(local.erreur, isNull);
    expect(await ImagesIa.instance.pret(), isTrue);
    expect(await Jeu.instance.dessiner({'type': 'scene'}), isNull);
    final demande = await File('${d.path}/demande').readAsString();
    expect(demande, allOf(contains('klein-4b-Q4_0.gguf'), contains('--llm'), contains('Q4_K_M.gguf'), contains('flux2-vae'), contains('--steps 4')));
    if (Platform.environment['QUESTARIUM_CAPTURES'] != null) {
      await t.tap(find.byIcon(Icons.settings_outlined).first);
      await t.pumpAndSettle();
      DefaultTabController.of(t.element(find.byType(TabBarView))).animateTo(OngletReglages.images.index);
      await t.pumpAndSettle();
      await capturer(t, 'images-locales');
      await t.tap(find.byType(BackButton));
      await t.pumpAndSettle();
    }
    // Un programme qui échoue : le jeu le dit et continue.
    await File('${d.path}/sd-cli').writeAsString('#!/bin/sh\necho "[ERROR] out of memory" >&2\nexit 1\n');
    expect(await Jeu.instance.dessiner({'type': 'scene'}), contains('out of memory'));
    await local.supprimer(klein);
    await hf.close(force: true);
    await d.delete(recursive: true);
    await Reglages.instance.modifier((r) => r.imageSource = 'serveur');
  }

  testWidgets('écrire librement et lire le récit de l\'IA', (t) async {
    expect(Platform.isIOS || Platform.environment['QUESTARIUM_DOSSIER'] != null, isTrue, reason: 'le test ne doit pas toucher aux vraies parties');
    final claude = FauxClaude();
    await claude.ouvrir();
    // La taille d'un iPad mini, pour trouver ici ce qui n'y tiendrait pas.
    if (!Platform.isIOS) await liaison.setSurfaceSize(const Size(744, 1133));
    await app.main();
    await Reglages.instance.modifier((r) => r.iaSource = 'en_ligne');
    await t.pump(const Duration(seconds: 1));
    final jeu = Jeu.instance;
    expect((await architecturesPrisesEnCharge()), contains('gemma3'));

    // Réglages : le service proposé est Claude ; la clé suffit.
    expect(find.text("Configurer l'IA"), findsNothing);
    await t.tap(find.byTooltip('Réglages'));
    await t.pumpAndSettle();
    DefaultTabController.of(t.element(find.byType(TabBarView))).animateTo(OngletReglages.assistant.index - 1);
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

    // Les consignes de l'IA se lisent et se réécrivent.
    await t.scrollUntilVisible(find.byKey(const Key('consignes')), 300, scrollable: find.descendant(of: find.byType(ListView).last, matching: find.byType(Scrollable)).first);
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('consignes')));
    await t.pumpAndSettle();
    await capturer(t, 'consignes');
    await t.tap(find.byKey(const Key('consigne-raconter')));
    await t.pumpAndSettle();
    final demande = t.widget<TextField>(find.byKey(const Key('demande'))).controller!, origine = demande.text;
    demande.text = 'Raconte.'; // sans les faits, l'IA ne saurait rien
    await t.pump();
    expect(find.textContaining('Il manque'), findsOneWidget);
    expect(t.widget<FilledButton>(find.widgetWithText(FilledButton, 'Enregistrer')).onPressed, isNull);
    demande.text = '$origine\nÉcris comme un vieux marin.';
    await t.pump();
    await t.scrollUntilVisible(find.text("Voir ce que l'IA recevra"), 300, scrollable: find.descendant(of: find.byType(ListView).last, matching: find.byType(Scrollable)).first);
    await t.pumpAndSettle();
    await t.tap(find.text("Voir ce que l'IA recevra"));
    await t.pumpAndSettle();
    // Dans l'aperçu, et pas seulement dans le champ.
    await t.scrollUntilVisible(find.byWidgetPredicate((w) => w is Text && (w.data ?? '').contains('vieux marin')), 300,
        scrollable: find.descendant(of: find.byType(ListView).last, matching: find.byType(Scrollable)).first);
    await capturer(t, 'consigne');
    await t.tap(find.text('Enregistrer'));
    await t.pumpAndSettle();
    await jusqua(t, () => find.textContaining('Modifiée par vous.').evaluate().isNotEmpty);
    await t.tap(find.byType(BackButton).last);
    await t.pumpAndSettle();
    for (final o in OngletReglages.values.skip(1)) {
      DefaultTabController.of(t.element(find.byType(TabBarView))).animateTo(o.index - 1);
      await t.pumpAndSettle();
      expect(t.takeException(), isNull, reason: o.name);
      if (o != OngletReglages.assistant) await capturer(t, 'reglages-${o.name}');
    }
    // Images : choisir une autre source change l'écran tout de suite.
    DefaultTabController.of(t.element(find.byType(TabBarView))).animateTo(OngletReglages.images.index - 1);
    await t.pumpAndSettle();
    await t.tap(find.text(Platform.isIOS ? 'Sur cet iPad' : 'Un autre ordinateur'));
    await t.pumpAndSettle();
    expect(find.text(Platform.isIOS ? 'Un modèle que vous avez déjà' : 'Adresse'), findsOneWidget);
    await t.tap(find.text('Aucune'));
    await t.pumpAndSettle();
    await t.tap(find.byType(BackButton));
    await t.pumpAndSettle();
    expect(jeu.iaPrete, isTrue);

    // Création : l'IA invente l'héroïne, puis propose trois débuts.
    const debut = 'Vous marchez depuis trois jours sous une pluie fine, liés par une promesse que personne n\'ose rappeler.';
    claude.repondre = (s, _) => s.contains('débuts') ? '$debut\n---\nDeux $debut\n---\nTrois $debut' : 'La pluie cesse enfin. Le premier récit commence ici.';
    await t.tap(find.text('Nouvelle partie'));
    await t.pumpAndSettle();
    claude.repondre = (s, _) => s.contains('Tu crées un personnage')
        ? '{"nom":"Ysaline","genre":"feminin","archetype":"rodeur","description":"Une chasseuse discrète, vêtue de vert.","caracs":{"force":9,"agilite":9},"competences":{"perception":3}}'
        : 'ERREUR';
    final inventer = find.text("Créer ou compléter avec l'IA").first;
    await t.ensureVisible(inventer);
    await t.pumpAndSettle();
    await t.tap(inventer);
    await t.pumpAndSettle();
    await capturer(t, 'inventer');
    if (find.byType(AlertDialog).evaluate().isNotEmpty) {
      await t.tap(find.descendant(of: find.byType(AlertDialog), matching: find.byType(FilledButton)));
    }
    await jusqua(t, () => find.text('Ysaline').evaluate().isNotEmpty);
    expect(find.text('Une chasseuse discrète, vêtue de vert.'), findsOneWidget);
    claude.repondre = (s, _) => s.contains('débuts') ? '$debut\n---\nDeux $debut\n---\nTrois $debut' : 'La pluie cesse enfin. Le premier récit commence ici.';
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

    expect(jsonEncode(claude.demandes.last), contains('vieux marin'));
    await ConsignesIa.instance.toutRetablir(NiveauConsigne.toutes);

    // Texte libre : compris, joué, raconté.
    final heros = listeDe(jeu.vue!['groupe']).first['nom'] as String;
    expect(heros, 'Ysaline');
    expect(listeDe(jeu.vue!['groupe']).first['genre'], 'feminin');
    expect(jsonEncode(claude.demandes.last), contains('Ysaline, femme, humaine, rôdeuse')); // le conteur sait accorder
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

    // Un personnage du jeu se présente, retient ce qui s'est passé et se joint au groupe.
    final pnj = listeDe(jeu.vue!['habitants']).first['nom'] as String;
    claude.repondre = (s, texte) => s.contains('arbitre')
        ? '{"choix":0,"personnage":"$heros","competence":"persuasion","epreuve":"sans","duree":10,"reussite":[],"echec":[],"souvenir_reussite":"","souvenir_echec":""}'
        : '$pnj ferme sa boutique et vous emboîte le pas.\n===PNJ===\n[{"nom":"$pnj","decision":"accompagner","cible":"","souvenir":"Ils ont demandé mon aide.",'
            '"apparence":"Une cicatrice au menton, un tablier de cuir.","voix":"Lente et grave.","but":"Retrouver son frère.","secret":"A volé la cloche."}]';
    await ecrire(t, 'Je demande à $pnj de venir avec nous');
    await t.tap(find.byKey(const Key('envoyer')));
    await jusqua(t, () => find.textContaining('vous emboîte le pas').evaluate().isNotEmpty && !jeu.occupe);
    expect(find.textContaining('===PNJ'), findsNothing);
    final compagnon = listeDe(jeu.vue!['habitants']).firstWhere((h) => h['nom'] == pnj);
    expect(compagnon['suit'], isTrue);
    expect(compagnon['apparence'], contains('cicatrice'));
    expect(jsonEncode(jeu.vue), isNot(contains('volé la cloche'))); // son secret reste au conteur

    // Images : Gemini, avec la description écrite par l'IA de texte, puis un ordinateur de la maison.
    final dessin = FauxDessinateur();
    await dessin.ouvrir();
    final adresse = 'http://127.0.0.1:${dessin.serveur.port}';
    ImagesIa.instance.adresses = {'gemini': adresse, 'openrouter': adresse, 'openai': adresse};
    await IaEnLigne.instance.enregistrerCle('gemini', 'cle-images');
    await Reglages.instance.modifier((r) => r.imageSource = 'en_ligne');
    await jusqua(t, () => jeu.imagesPretes);
    expect(await ImagesIa.instance.listerModeles(), ['gemini-3.1-flash-image']);
    claude.repondre = (s, _) => s.contains('image generator') ? 'A tall woman in a leather apron, scar on the chin, warm forge light.' : 'ERREUR';
    expect(await jeu.dessiner({'type': 'heros', 'numero': 0}), isNull);
    expect(dessin.demandes.last.$1, '/models/gemini-3.1-flash-image:generateContent');
    expect(jsonEncode(dessin.demandes.last.$2), contains('leather apron'));
    expect(jsonEncode(dessin.demandes.last.$2), contains('oil painting'));
    expect(await jeu.dessiner({'type': 'habitant', 'numero': compagnon['numero']}), isNull);
    expect(await jeu.dessiner({'type': 'scene'}), isNull);
    expect(jsonEncode(dessin.demandes.last.$2), contains('inline_data')); // les portraits servent de modèles
    expect(listeDe(jeu.vue!['journal']).last['genre'], 'image');
    for (final (source, service) in [('en_ligne', 'openai'), ('en_ligne', 'openrouter'), ('serveur', 'gemini')]) {
      await IaEnLigne.instance.enregistrerCle('openai', 'cle-images');
      await IaEnLigne.instance.enregistrerCle('openrouter', 'cle-images');
      await Reglages.instance.modifier((r) {
        r.imageSource = source;
        r.imageFournisseur = service;
        r.imageServeur = adresse.substring(7);
        r.imageModeles = {'openrouter': 'un/modele'};
      });
      expect(await ImagesIa.instance.pret(), isTrue);
      expect(await jeu.dessiner({'type': 'lieu', 'numero': (jeu.vue!['lieu'] as Json)['numero']}), isNull, reason: '$source $service');
    }
    expect(dessin.demandes.map((d) => d.$1), containsAllInOrder(['/images/generations', '/images', '/v1/images/generations']));
    dessin.panne = 1;
    expect(await jeu.dessiner({'type': 'scene'}), contains('plus de crédit')); // le jeu continue
    if (Platform.isLinux) await dessinerSurPlace(t);
    // De lui-même : les portraits qui manquent, et rien de plus.
    await Reglages.instance.modifier((r) => r.imageAuto = true);
    claude.repondre = (_, _) => 'La soirée passe.';
    expect(await jeu.agir({'type': 'attendre'}), anything);
    await jeu.raconter();
    await jusqua(t, () => jeu.dessin == null && listeDe(jeu.vue!['groupe']).every((h) => h['portrait'] != ''));
    await Reglages.instance.modifier((r) => r.imageAuto = false);
    await jusqua(t, () => jeu.dessin == null);
    await capturer(t, 'images');

    // La fiche corrigée par le joueur entre dans la partie.
    await t.tap(find.byTooltip('Univers : fiches des personnages, lieux et quêtes'));
    await voir(t, find.text('Personnages'));
    await capturer(t, 'univers');
    // Toutes les fiches ne tiennent pas à l'écran d'un iPad : ne garder que les personnages.
    await t.ensureVisible(find.text('Personnages'));
    await t.pumpAndSettle();
    await t.tap(find.text('Personnages'));
    await jusqua(t, () => find.text(heros).evaluate().isNotEmpty);
    await t.ensureVisible(find.text(heros).last);
    await t.pumpAndSettle();
    await t.tap(find.text(heros).last);
    await t.pumpAndSettle();
    await jusqua(t, () => find.widgetWithText(TextField, heros).evaluate().isNotEmpty);
    await capturer(t, 'fiche');
    // L'IA lit le portrait et le décrit, complète la fiche, puis redessine.
    claude.repondre = (s, _) => 'Une femme au regard clair, une mèche blanche.';
    await voir(t, find.text("Décrire avec l'IA"));
    await t.ensureVisible(find.text("Décrire avec l'IA"));
    await t.pumpAndSettle();
    await t.tap(find.text("Décrire avec l'IA"));
    await t.pumpAndSettle();
    await voir(t, find.text('Décrire'));
    await t.tap(find.text('Décrire'));
    await jusqua(t, () => find.textContaining('mèche blanche').evaluate().isNotEmpty);
    expect(jsonEncode(claude.demandes.last['messages']), contains('"media_type":"image/png"'));
    await capturer(t, 'decrire');
    await t.tap(find.text(find.text('Remplacer').evaluate().isEmpty ? 'Mettre dans la fiche' : 'Remplacer'));
    await t.pumpAndSettle();
    claude.repondre = (s, _) => '```json\n{"nom":"Autre","voix":"Basse et lente.","but":"Retrouver sa sœur.","inconnu":1}\n```';
    await enHaut(t);
    await t.tap(find.text('Générer / compléter'));
    await t.pumpAndSettle();
    await voir(t, find.text('Compléter'));
    await t.tap(find.text('Compléter'));
    await jusqua(t, () => find.text('Remplir la fiche').evaluate().isNotEmpty);
    await capturer(t, 'completer');
    await t.tap(find.text('Remplir la fiche'));
    await t.pumpAndSettle();
    claude.repondre = (s, _) => s.contains('image generator') ? 'A woman with a white lock of hair.' : 'ERREUR';
    final dessins = dessin.demandes.length;
    await enHaut(t);
    await voir(t, find.text('Redessiner'));
    await t.ensureVisible(find.text('Redessiner'));
    await t.pumpAndSettle();
    await t.tap(find.text('Redessiner'));
    await jusqua(t, () => jeu.dessin == null && dessin.demandes.length > dessins);
    expect(jeu.erreurImage, isNull);
    await enHaut(t);
    await t.tap(find.text('Jeu'));
    await t.pumpAndSettle();
    await capturer(t, 'fiche-jeu');
    await enHaut(t);
    await t.tap(find.byType(Tab).first);
    await t.pumpAndSettle();
    await voir(t, find.widgetWithText(TextField, heros));
    await t.ensureVisible(find.widgetWithText(TextField, heros).first);
    await t.enterText(find.widgetWithText(TextField, heros).first, 'Marguerite');
    await t.pump(const Duration(seconds: 2));
    await t.tap(find.byType(BackButton).last);
    await t.pumpAndSettle();
    await t.tap(find.byType(BackButton).last);
    await t.pumpAndSettle();
    await jusqua(t, () => listeDe(jeu.vue!['groupe']).first['nom'] == 'Marguerite');
    await jusqua(t, () => find.byType(TextField).evaluate().length == 1);
    expect(listeDe(jeu.vue!['groupe']).first['description'], contains('mèche blanche'));

    // Raconter autrement : le nouveau récit remplace l'ancien.
    claude.repondre = (_, texte) => texte.contains('emboîte le pas') ? 'Autre version de la rencontre.' : 'ERREUR';
    await t.tap(find.text('Raconter autrement'));
    await jusqua(t, () => find.textContaining('Autre version de la rencontre.').evaluate().isNotEmpty && !jeu.occupe);
    expect(find.textContaining('vous emboîte le pas'), findsNothing);

    // L'ancien texte n'est plus montré pendant que l'IA en écrit un autre.
    claude.repondre = (_, _) => 'Une troisième version, avec un chien roux.';
    final reponse = Completer<void>();
    claude.attente = reponse.future;
    await t.tap(find.text('Raconter autrement'));
    await jusqua(t, () => jeu.reprise != null);
    expect(find.textContaining('Autre version de la rencontre.'), findsNothing);
    reponse.complete();
    claude.attente = null;
    await jusqua(t, () => find.textContaining('un chien roux').evaluate().isNotEmpty && !jeu.occupe);

    // Un récit qui répète le précédent : redemandé une fois, puis laissé de côté.
    const redite = 'Le vent tourne sur la place et les volets claquent un à un, tandis que le forgeron range ses outils sans un mot.';
    var recits = 0;
    claude.repondre = (s, _) {
      if (s.contains('arbitre')) {
        return '{"choix":0,"personnage":"Marguerite","competence":"perception","epreuve":"sans","duree":10,"reussite":[],"echec":[],"souvenir_reussite":"","souvenir_echec":""}';
      }
      recits++;
      return redite;
    };
    expect(await jeu.dire('Je regarde autour de nous'), isNull);
    await jusqua(t, () => !jeu.occupe && jeu.travailIa == null);
    expect(recits, 1);
    expect(await jeu.dire('Je regarde autour de nous'), isNull);
    await jusqua(t, () => !jeu.occupe && jeu.travailIa == null);
    expect(recits, 3);
    expect(listeDe(jeu.vue!['journal']).where((e) => (e['texte'] as String).contains('les volets claquent')), hasLength(1));
    expect(find.textContaining('les volets claquent'), findsOneWidget);
    await capturer(t, 'redite');

    // Réponse illisible : redemandée une fois, puis l'action est tentée quand même.
    var essais = 0;
    claude.repondre = (s, _) {
      if (!s.contains('arbitre')) return 'Le saut est raconté.';
      essais++;
      return 'Je préfère ne pas répondre.';
    };
    await ecrire(t, 'Marguerite saute par-dessus le puits');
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

    // L'accueil montre la partie et sa dernière image.
    await t.tap(find.byType(BackButton).last);
    await t.pumpAndSettle();
    await jusqua(t, () => find.text('Mes parties').evaluate().isNotEmpty);
    await capturer(t, 'accueil');
    await dessin.serveur.close(force: true);
    await claude.serveur.close(force: true);
  });
}
