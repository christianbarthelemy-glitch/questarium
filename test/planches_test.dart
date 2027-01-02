// Décors, visages et plans se peignent partout sans erreur. Avec QUESTARIUM_CAPTURES, les
// planches sont aussi écrites en images, pour les regarder.
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/widgets/ambiance.dart';
import 'package:questarium/widgets/cartes.dart';
import 'package:questarium/widgets/des.dart';
import 'package:questarium/widgets/visages.dart';

Future<void> planche(WidgetTester t, String nom, List<(CustomPainter, Size)> dessins, double largeur) async {
  final e = ui.PictureRecorder(), c = Canvas(e);
  var x = 0.0, y = 0.0, haut = 0.0;
  for (final (p, s) in dessins) {
    if (x + s.width > largeur) {
      x = 0;
      y += haut + 6;
      haut = 0;
    }
    c.save();
    c.translate(x, y);
    p.paint(c, s);
    c.restore();
    x += s.width + 6;
    haut = s.height > haut ? s.height : haut;
  }
  final dossier = Platform.environment['QUESTARIUM_CAPTURES'];
  if (dossier == null) return;
  await t.runAsync(() async {
    final image = await e.endRecording().toImage(largeur.ceil(), (y + haut).ceil());
    await File('$dossier/$nom.png').writeAsBytes((await image.toByteData(format: ui.ImageByteFormat.png))!.buffer.asUint8List());
  });
}

void main() {
  testWidgets('tous les décors', (t) async {
    const lieux = [
      ('ville', ''), ('ville', 'port'), ('village', ''), ('sauvage', 'foret'), ('sauvage', 'marais'), ('sauvage', 'montagne'), ('sauvage', 'landes'), //
      ('frontiere', 'desert'), ('frontiere', 'lac'), ('donjon', 'forteresse'), ('donjon', 'grotte'), ('donjon', 'donjon'), ('frontiere', ''),
    ];
    const moments = [(11.0, 'ciel clair'), (19.5, 'vent froid'), (23.5, 'ciel clair'), (14.0, 'pluie fine')];
    const s = Size(620, 190);
    await planche(t, 'decors', [
      for (final (g, m) in lieux)
        for (final (h, temps) in moments) (PeintreDecor(Ambiance(genre: g, milieu: m, heure: h, meteo: temps, graine: m.length + 3)), s),
      for (final temps in ['brouillard', 'orage', 'nuages bas']) (PeintreDecor(Ambiance(genre: 'village', milieu: '', heure: 9, meteo: temps, graine: 8)), s),
      (const PeintreDecorSousTerre(), s),
    ], 2498);
    await planche(t, 'decors-neufs', [
      for (final m in ['neige', 'savane', 'jungle', 'cote', 'plaine', 'desert']) (PeintreDecor(Ambiance(genre: 'sauvage', milieu: m, heure: 11, meteo: 'ciel clair', graine: m.length + 3)), s),
      for (final w in ['neige', 'tempête de neige', 'vent de sable', 'chaleur écrasante', 'averses', 'pluie battante', 'ciel étoilé', 'froid mordant'])
        (PeintreDecor(Ambiance(genre: 'village', milieu: '', heure: w == 'ciel étoilé' ? 23 : 13, meteo: w, graine: 8, saison: w.contains('froid') ? 'hiver' : 'été', nature: w == 'vent de sable' ? 'desert' : w == 'chaleur écrasante' ? 'savane' : w == 'averses' ? 'jungle' : '')), s),
      (PeintreDecor(const Ambiance(genre: 'sauvage', milieu: 'foret', heure: 12, meteo: 'ciel clair', graine: 4, saison: 'automne')), s),
      (PeintreDecor(const Ambiance(genre: 'sauvage', milieu: 'foret', heure: 16.6, meteo: 'ciel clair', graine: 4, saison: 'hiver', lever: 8.5, coucher: 16.5)), s),
    ], 1880);
  });

  testWidgets('tous les visages', (t) async {
    const s = Size(150, 150);
    const races = ['humain', 'elfe', 'nain', 'halfelin', 'gnome', 'demi-orc', 'sang-dragon', 'felide'];
    const roles = ['guerrier', 'rodeur', 'mage', 'voleur', 'soigneur', 'barde', 'aubergiste', 'forgeron', 'marchand', 'pretre', 'erudit', 'meunier'];
    const monstres = ['gobelin', 'bandit', 'loup', 'araignee', 'squelette', 'orque', 'troll', 'capitaine', 'liche', 'reine-araignee', 'drake', 'garde', 'grand-adversaire', 'inconnu', 'scorpion', 'hyene', 'serpent', 'fauve', 'ours-blanc', 'loup-blanc', 'crabe'];
    Visage decrit(String nom, String genre, String role, Map<String, String> traits, [String espece = 'humain']) => Visage(nom: nom, espece: espece, genre: genre, role: role, traits: traits);
    await planche(t, 'visages-decrits', [
      for (final v in [
        decrit('Hildegarde', 'feminin', 'guerriere', const {'cheveux': 'blonds', 'coiffure': 'courts', 'tenue': 'plaques', 'yeux': 'bleus'}),
        decrit('Aldric', 'masculin', 'guerrier', const {'cheveux': 'gris', 'barbe': 'longue', 'age': 'vieux', 'tenue': 'mailles', 'cicatrice': 'oeil'}),
        decrit('Mira', 'feminin', 'voleuse', const {'cheveux': 'noirs', 'coiffure': 'tresses', 'peau': 'brune', 'tenue': 'cuir', 'cicatrice': 'bandeau'}),
        decrit('Yves', 'masculin', 'mage', const {'coiffure': 'chauve', 'barbe': 'courte', 'cheveux': 'blancs', 'tenue': 'tissu', 'coiffe': 'aucune'}),
        decrit('Lina', 'feminin', 'barde', const {'cheveux': 'roux', 'coiffure': 'boucles', 'yeux': 'verts', 'coiffe': 'aucune', 'tenue': 'tissu'}),
        decrit('Bran', 'masculin', 'rodeur', const {'cheveux': 'bruns', 'coiffure': 'attaches', 'barbe': 'moustache', 'tenue': 'cuir', 'cicatrice': 'joue'}),
        decrit('Oda', 'feminin', 'guerriere', const {'coiffure': 'ras', 'cheveux': 'noirs', 'peau': 'noire', 'tenue': 'plaques'}),
        decrit('Garde', 'masculin', 'garde', const {'coiffe': 'casque', 'tenue': 'mailles', 'barbe': 'aucune'}),
        decrit('Syl', 'feminin', 'rodeuse', const {'cheveux': 'violets', 'coiffure': 'longs', 'peau': 'pale', 'coiffe': 'capuche', 'tenue': 'cuir'}, 'elfe'),
        decrit('Rok', 'masculin', 'guerrier', const {'peau': 'rouge', 'tenue': 'plaques', 'yeux': 'bleus'}, 'sang-dragon'),
      ])
        (PeintreVisage(v), const Size(220, 220)),
      for (final m in ['scorpion', 'hyene', 'serpent', 'fauve', 'ours-blanc', 'loup-blanc', 'crabe']) (PeintreVisage(Visage.adversaire(m, m)), const Size(220, 220)),
    ], 1350);
    await planche(t, 'visages', [
      for (final r in races)
        for (final (i, m) in roles.indexed) (PeintreVisage(Visage(nom: '$r$m', espece: r, genre: i.isEven ? 'feminin' : 'masculin', role: m)), s),
      for (final m in monstres) ...[(PeintreVisage(Visage.adversaire('$m 1', m)), s), if (m != 'inconnu') (PeintreVisage(Visage.adversaire('$m 2', m)), s)],
      (PeintreVisage(const Visage(nom: 'Ysaline', role: 'rodeur', etat: 'mort')), s),
    ], 1872);
  });

  testWidgets('le plan du donjon et les dés', (t) async {
    List<List<int>> salle(int x, int y, int l, int h) => [for (var j = y; j < y + h; j++) for (var i = x; i < x + l; i++) [i, j]];
    Map<String, dynamic> s(int n, int x, int y, int l, int h, String signe, {bool ici = false}) => {'numero': n, 'cases': salle(x, y, l, h), 'centre': [x + l ~/ 2, y + h ~/ 2 - 1], 'signe': signe, 'ici': ici};
    final d = {
      'largeur': 44, 'hauteur': 32,
      'salles': [s(1, 3, 20, 8, 7, 'entree'), s(2, 16, 19, 7, 6, 'coffre', ici: true), s(3, 15, 4, 9, 7, 'gardien_vaincu'), s(4, 30, 4, 8, 6, 'danger'), s(5, 30, 20, 6, 6, 'piege'), s(6, 4, 5, 6, 6, 'cle'), s(7, 30, 12, 6, 5, 'coffre_vide')],
      'passages': [
        {'cases': salle(11, 22, 5, 1), 'verrouille': false, 'vers': null},
        {'cases': salle(19, 11, 1, 8), 'verrouille': false, 'vers': null},
        {'cases': salle(24, 7, 6, 1), 'verrouille': true, 'vers': null},
        {'cases': salle(23, 22, 7, 1), 'verrouille': false, 'vers': null},
        {'cases': salle(10, 8, 5, 1), 'verrouille': false, 'vers': null},
        {'cases': salle(32, 17, 1, 3), 'verrouille': false, 'vers': null},
        {'cases': salle(36, 23, 6, 1), 'verrouille': false, 'vers': {'numero': 9, 'case': [41, 23]}},
      ],
    };
    await planche(t, 'donjon', [
      (PeintreDonjon(d), const Size(880, 640)),
      (PeintreDonjon(d), const Size(320, 233)),
      for (final (v, i, a) in [(4, 'exceptionnelle', 1.0), (37, 'reussite', 1.0), (81, 'echec', 1.0), (100, 'echec_critique', 1.0), (50, 'reussite', 0.2), (50, 'reussite', 0.5), (50, 'reussite', 0.8)])
        (PeintreDe(valeur: v, issue: i, avance: a, graine: v), const Size(120, 120)),
    ], 1300);
  });
}

class PeintreDecorSousTerre extends CustomPainter {
  const PeintreDecorSousTerre();
  @override
  void paint(Canvas c, Size s) => PeintreDecor(const Ambiance(genre: 'donjon', milieu: 'forteresse', heure: 12, meteo: '', donjon: true)).paint(c, s);
  @override
  bool shouldRepaint(covariant CustomPainter o) => false;
}
