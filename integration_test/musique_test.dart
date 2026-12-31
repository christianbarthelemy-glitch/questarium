// La musique (faux lecteur, puis le vrai) et la reprise d'un téléchargement coupé.
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';
import 'dart:typed_data';
import 'dart:ui' show ImageByteFormat;

import 'package:flutter/rendering.dart' show OffsetLayer;
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/fichiers_en_place.dart';
import 'package:questarium/ia/modeles.dart';
import 'package:questarium/ia/telechargement_ia.dart';
import 'package:questarium/jeu.dart';
import 'package:questarium/main.dart' as app;
import 'package:questarium/musique.dart';
import 'package:questarium/musique_sources.dart';
import 'package:questarium/musique_copie.dart';
import 'package:questarium/reglages.dart';

class FauxLecteur implements Lecteur {
  FauxLecteur() {
    tous.add(this);
  }
  static final tous = <FauxLecteur>[];
  static FauxLecteur get dernier => tous.last;
  late String nom;
  late bool boucle;
  Duration depuis = Duration.zero;
  double son = -1;
  bool joue = false, ferme = false;
  final finir = StreamController<void>.broadcast();
  @override
  Duration position = Duration.zero;
  @override
  Stream<Duration> get avancement => const Stream.empty();
  @override
  Stream<void> get fin => finir.stream;
  @override
  Future<void> jouer(Morceau m, {required double volume, required Duration depuis, required bool boucle}) async {
    nom = m.nom;
    this.boucle = boucle;
    this.depuis = position = depuis;
    son = volume;
    joue = true;
  }

  @override
  Future<void> volume(double v) async => son = v;
  @override
  Future<void> pause() async => joue = false;
  @override
  Future<void> reprendre() async => joue = true;
  @override
  Future<Duration?> duree() async => null;
  @override
  Future<void> fermer() async => ferme = true;
}

/// Un son d'une seconde.
Uint8List sinus() {
  const n = 22050;
  final d = ByteData(44 + n * 2);
  void mot(int o, String s) => [for (var i = 0; i < 4; i++) d.setUint8(o + i, s.codeUnitAt(i))];
  mot(0, 'RIFF');
  d.setUint32(4, 36 + n * 2, Endian.little);
  mot(8, 'WAVE');
  mot(12, 'fmt ');
  d.setUint32(16, 16, Endian.little);
  d.setUint16(20, 1, Endian.little);
  d.setUint16(22, 1, Endian.little);
  d.setUint32(24, n, Endian.little);
  d.setUint32(28, n * 2, Endian.little);
  d.setUint16(32, 2, Endian.little);
  d.setUint16(34, 16, Endian.little);
  mot(36, 'data');
  d.setUint32(40, n * 2, Endian.little);
  for (var i = 0; i < n; i++) {
    d.setInt16(44 + i * 2, (3000 * sin(i * 0.1)).round(), Endian.little);
  }
  return d.buffer.asUint8List();
}

void main() {
  final liaison = IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  Future<void> capturer(WidgetTester t, String nom) async {
    final dossier = Platform.environment['QUESTARIUM_CAPTURES'];
    if (dossier == null) return;
    await liaison.setSurfaceSize(const Size(744, 1133));
    await t.pump(const Duration(milliseconds: 600));
    await t.pump(const Duration(milliseconds: 600));
    final image = await (liaison.renderViews.first.debugLayer! as OffsetLayer).toImage(Offset.zero & liaison.renderViews.first.flutterView.physicalSize);
    await File('$dossier/$nom.png').writeAsBytes((await image.toByteData(format: ImageByteFormat.png))!.buffer.asUint8List());
    await liaison.setSurfaceSize(null);
    await t.pump(const Duration(milliseconds: 300));
  }

  Future<void> jusqua(WidgetTester t, bool Function() vrai, [String quoi = '']) async {
    for (var i = 0; i < 400 && !vrai(); i++) {
      await t.pump(const Duration(milliseconds: 50));
    }
    expect(vrai(), isTrue, reason: '$quoi ${Musique.instance.erreur}');
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);
  }

  testWidgets('musique et reprise', (t) async {
    expect(Platform.isIOS || Platform.environment['QUESTARIUM_DOSSIER'] != null, isTrue, reason: 'le test ne doit pas toucher aux vraies parties');
    final d = await Directory.systemTemp.createTemp('musiques');
    for (final n in ['10 - Village.wav', '2 - Forêt.wav', 'notes.txt', '.cache.wav']) {
      await File('${d.path}/$n').writeAsBytes(sinus());
    }
    await Directory('${d.path}/combat').create();
    await File('${d.path}/combat/Bataille.wav').writeAsBytes(sinus());

    final web = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    final gros = Uint8List.fromList([for (var i = 0; i < 300000; i++) i % 251]);
    var demandes = 0;
    web.listen((r) async {
      final rep = r.response, c = r.uri.path;
      if (c == '/modele.gguf') {
        // Coupe la connexion deux fois en route, et sait reprendre.
        final debut = int.parse(RegExp(r'bytes=(\d+)-').firstMatch(r.headers.value('range') ?? '')?[1] ?? '0');
        demandes++;
        final s = await rep.detachSocket(writeHeaders: false);
        s.write('HTTP/1.1 ${debut > 0 ? '206 Partial Content\r\nContent-Range: bytes $debut-${gros.length - 1}/${gros.length}' : '200 OK'}\r\nContent-Length: ${gros.length - debut}\r\nConnection: close\r\n\r\n');
        final fin = demandes < 3 ? min(gros.length, debut + 100000) : gros.length;
        for (var i = debut; i < fin; i += 20000) {
          s.add(gros.sublist(i, min(fin, i + 20000)));
          await s.flush();
          await Future<void>.delayed(const Duration(milliseconds: 150));
        }
        await s.close();
        return s.destroy();
      }
      if (c == '/liste/') {
        rep.headers.contentType = ContentType.html;
        rep.write('<a href="b%20deux.mp3">b</a> <a href="a.mp3">a</a> <a href="lire.txt">x</a>');
      } else if (c == '/radio.m3u') {
        rep.headers.contentType = ContentType('audio', 'x-mpegurl');
        rep.write('#EXTM3U\n#EXTINF:-1,Radio\n/z.mp3\n/a.mp3\n');
      } else if (c == '/public.php/webdav/' && r.method == 'PROPFIND') {
        rep.statusCode = r.headers.value('authorization') == 'Basic ${base64Encode(utf8.encode('AbC123:'))}' ? 207 : 401;
        rep.write('<d:multistatus xmlns:d="DAV:"><d:response><d:href>/public.php/webdav/</d:href></d:response><d:response><d:href>/public.php/webdav/%C3%89t%C3%A9.mp3</d:href></d:response></d:multistatus>');
      } else if (c.endsWith('.mp3') || c == '/s/AbC123/download') {
        rep.add(sinus());
      } else {
        rep.statusCode = 404;
      }
      await rep.close();
    });
    final adresse = 'http://127.0.0.1:${web.port}';

    await app.main();
    final jeu = Jeu.instance, m = Musique.instance, reg = Reglages.instance;

    // Le téléchargement coupé repart tout seul, et le fichier est entier.
    await t.runAsync(() => telechargerFichier('$adresse/modele.gguf', '${d.path}/modele.gguf', taille: gros.length, avance: (_, _) {}));
    expect(await File('${d.path}/modele.gguf').readAsBytes(), gros);
    expect(demandes, 3);

    // Un modèle déjà présent sert là où il est ; le retirer de la liste ne l'efface pas.
    final voisin = Platform.environment['XDG_DATA_HOME'];
    if (Platform.isLinux && voisin != null) {
      final f = File('$voisin/com.atelierroman.atelier_roman/modeles-ia/depot/modele-voisin.gguf');
      await f.create(recursive: true);
      await f.writeAsBytes(gros);
      expect([for (final x in (await t.runAsync(FichiersEnPlace.modelesPresents))!) x.path], contains(f.path));
      final voisinIa = FichierModele(depot: FichierModele.local_, fichier: f.path, taille: gros.length);
      expect(voisinIa.local, isTrue);
      await TelechargementsIa.instance.importer(voisinIa);
      expect((await t.runAsync(TelechargementsIa.instance.installes))!.map((m) => m.fichier), contains(f.path));
      await TelechargementsIa.instance.supprimer(voisinIa);
      expect(reg.iaInstalles, isEmpty);
      expect(await f.length(), gros.length);
    }

    // Sources en ligne.
    Future<List<String>> noms(String a) async => [for (final x in await morceauxDeSource(SourceMusique(genre: 'en_ligne', adresse: a))) x.nom];
    await t.runAsync(() async {
      expect(await noms('$adresse/liste/'), ['a', 'b deux']);
      expect(await noms('$adresse/radio.m3u'), ['z', 'a']);
      expect(await noms('$adresse/s/AbC123'), ['Été']);
      final p = (await morceauxDeSource(SourceMusique(genre: 'en_ligne', adresse: '$adresse/s/AbC123'))).single;
      final garde = await enReserve(p);
      expect(garde.enLigne, isFalse);
      expect(await File(garde.chemin).length(), sinus().length);
      await expectLater(noms('$adresse/absent'), throwsA(isA<MusiqueException>()));
    });

    Musique.nouveauLecteur = FauxLecteur.new;
    await reg.modifier((r) {
      r.iaSource = 'aucune';
      r.musiqueFondu = 0;
      r.musiqueVolume = 0.5;
      r.musique = ReglagesMusique(
        principale: SourceMusique(genre: 'dossier', lieu: EnPlace(d.path)),
        ambiances: {'combat': SourceMusique(genre: 'fichier', lieu: EnPlace('${d.path}/combat/Bataille.wav'), volume: 0.8)},
      );
    });
    await t.pumpAndSettle();
    expect(FauxLecteur.tous, isEmpty); // pas de musique hors de la partie
    await t.tap(find.text('Nouvelle partie'));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('commencer')));
    await jusqua(t, () => jeu.vue != null && !jeu.occupe && m.morceau != null, 'début');
    expect(FauxLecteur.dernier.nom, '2 - Forêt'); // ordre alphabétique, le 2 avant le 10
    expect(FauxLecteur.dernier.boucle, isFalse);
    expect(FauxLecteur.dernier.son, 0.5);

    // Fin du morceau, puis retour au premier.
    FauxLecteur.dernier.finir.add(null);
    await jusqua(t, () => m.morceau?.nom == '10 - Village', 'deuxième');
    FauxLecteur.dernier.finir.add(null);
    await jusqua(t, () => m.morceau?.nom == '2 - Forêt', 'retour');

    // La dictée baisse le son.
    m.dictee(true);
    await t.pump();
    expect(FauxLecteur.dernier.son, closeTo(0.075, 0.001));
    m.dictee(false);
    await t.pump();
    expect(FauxLecteur.dernier.son, 0.5);

    // Combat, par la commande de l'écran, puis reprise où l'on en était.
    FauxLecteur.dernier.position = const Duration(seconds: 42);
    await t.tap(find.byTooltip('Musique : 2 - Forêt'));
    await t.pumpAndSettle();
    await t.tap(find.widgetWithText(ChoiceChip, 'Combat'));
    await jusqua(t, () => m.morceau?.nom == 'Bataille', 'combat');
    expect(FauxLecteur.dernier.boucle, isTrue);
    expect(FauxLecteur.dernier.son, closeTo(0.4, 0.001));
    await t.tap(find.text('Selon le jeu'));
    await jusqua(t, () => m.morceau?.nom == '2 - Forêt', 'après le combat');
    expect(FauxLecteur.dernier.depuis, const Duration(seconds: 42));
    await t.tap(find.byTooltip('Mettre la musique en pause'));
    await t.pumpAndSettle();
    expect(FauxLecteur.dernier.joue, isFalse);
    await t.tap(find.byTooltip('Reprendre la musique'));
    await t.pumpAndSettle();
    expect(FauxLecteur.dernier.joue, isTrue);

    // Une musique propre à cette partie, depuis les réglages.
    await t.tap(find.text('Réglages de la musique'));
    await t.pumpAndSettle();
    await jusqua(t, () => find.byKey(const Key('propre-musique')).evaluate().isNotEmpty, 'réglages'); // le dossier est lu à part
    await t.ensureVisible(find.byKey(const Key('propre-musique')).last);
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('propre-musique')).last);
    await t.pumpAndSettle();
    expect(reg.propre('musique'), isTrue);
    final generale = reg.musique.principale.lieu?.nom;
    await reg.modifier((r) => r.musiqueChoisie = ReglagesMusique(principale: SourceMusique(genre: 'fichier', lieu: EnPlace('${d.path}/disparu.mp3'))));
    expect(reg.musique.principale.lieu?.nom, generale); // les réglages généraux ne changent pas
    await jusqua(t, () => m.erreur != null);
    expect(m.erreur, contains('introuvable')); // et le jeu continue
    // Sauver les musiques avec l'aventure : des copies, lues à la place des originaux.
    await reg.modifier((r) => r.musiqueChoisie = r.musique);
    final sauver = find.byKey(const Key('sauver-musiques'));
    await t.ensureVisible(sauver.last);
    await t.pumpAndSettle();
    await t.tap(sauver.last);
    await jusqua(t, () => CopieMusiques.active && reg.musiqueChoisie.fichiers!.length == 3 && CopieMusiques.instance.avancement == null, 'copie');
    expect(CopieMusiques.instance.erreur, isNull);
    await t.pumpAndSettle();
    expect(t.widget<SwitchListTile>(sauver.last).value, isTrue);
    final copies = '${jeu.vue!['dossier']}/$dossierMusiques';
    expect(reg.musiqueChoisie.principale.chemin, startsWith(copies));
    expect(File('$copies/Bataille.wav').lengthSync(), sinus().length);
    expect(reg.musiqueChoisie.ambiances['combat']!.volume, 0.8);
    expect(reg.musique.principale.copie, isNull);
    await jusqua(t, () => FauxLecteur.dernier.nom == '2 - Forêt', 'lecture de la copie');
    // L'aventure se rouvre avec ses copies, même sans les originaux.
    await d.rename('${d.path}-ailleurs');
    reg.ouvrirAventure(jeu.vue!['dossier'] as String);
    expect((await morceauxDeSource(reg.musiqueChoisie.principale)).length, 2);
    await Directory('${d.path}-ailleurs').rename(d.path);
    // Une musique abandonnée n'est plus gardée ; l'original reste.
    await reg.modifier((r) => r.musiqueChoisie = ReglagesMusique(principale: r.musiqueChoisie.principale, fichiers: r.musiqueChoisie.fichiers));
    await CopieMusiques.instance.accorder();
    expect(File('$copies/Bataille.wav').existsSync(), isFalse);
    expect(File('${d.path}/combat/Bataille.wav').existsSync(), isTrue);
    await t.pumpAndSettle();
    await capturer(t, 'musique-sauvee');
    // Revenir en arrière demande un accord, puis retire les copies.
    await t.ensureVisible(sauver.last);
    await t.pumpAndSettle();
    await t.tap(sauver.last);
    await t.pumpAndSettle();
    await t.tap(find.text('Retirer la copie'));
    await jusqua(t, () => !CopieMusiques.active && !Directory(copies).existsSync(), 'copies retirées');
    expect(reg.musiqueChoisie.principale.chemin, d.path);
    await t.pumpAndSettle();
    expect(t.widget<SwitchListTile>(sauver.last).value, isFalse);

    await reg.modifier((r) => r.rendrePropre('musique', false));
    await jusqua(t, () => m.morceau?.nom == '2 - Forêt', 'réglages généraux');
    await t.tap(find.byType(BackButton).last);
    await t.pumpAndSettle();

    // Le jeu choisit l'ambiance.
    final vue = jeu.vue!;
    expect(Musique.ambianceDe(vue), 'ville');
    expect(Musique.ambianceDe(vue, repos: true), 'repos');
    expect(Musique.ambianceDe({...vue, 'combat': <String, dynamic>{}}), 'combat');
    expect(Musique.ambianceDe({...vue, 'donjon': <String, dynamic>{}}), 'donjon');
    expect(Musique.ambianceDe({...vue, 'perdue': true}), 'dramatique');

    // En quittant la partie, tout s'arrête.
    await t.tap(find.byType(BackButton).last);
    await t.pumpAndSettle();
    await jusqua(t, () => FauxLecteur.tous.every((l) => l.ferme));

    // Le vrai lecteur de l'appareil, s'il y a une sortie audio.
    Musique.nouveauLecteur = nouveauLecteurAppareil;
    if (Platform.isIOS || Platform.environment['QUESTARIUM_SON'] != null) {
      final l = nouveauLecteurAppareil();
      await t.runAsync(() async {
        await l.jouer(Morceau('x', '${d.path}/2 - Forêt.wav'), volume: 0.2, depuis: Duration.zero, boucle: false);
        await l.fin.first.timeout(const Duration(seconds: 15));
      });
      await l.fermer();
    }
    await web.close(force: true);
    await d.delete(recursive: true);
  });
}
