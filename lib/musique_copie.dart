// Sauver les musiques avec l'aventure : une copie dans son dossier (<aventure>/.musiques), qui la
// suit sur tous les appareils synchronisés. Les fichiers d'origine ne bougent jamais.
import 'dart:io';

import 'package:flutter/foundation.dart';

import 'musique_sources.dart';
import 'reglages.dart';

class CopieMusiques extends ChangeNotifier {
  CopieMusiques._();
  static final CopieMusiques instance = CopieMusiques._();

  /// Fichiers copiés et total pendant une copie.
  (int, int)? avancement;
  String? erreur;
  bool _enCours = false, _encore = false;

  /// Les musiques de cette aventure sont-elles sauvées avec elle ?
  static bool get active => Reglages.instance.propre('musique') && Reglages.instance.musiqueChoisie.fichiers != null;

  /// Taille des fichiers choisis, copiés ou non.
  static Future<int> octets(ReglagesMusique m) async {
    var total = 0;
    for (final s in {for (final s in m.toutes) if (s.deFichiers && !s.vide) s.cle: s}.values) {
      try {
        for (final x in await morceauxDeSource(s)) {
          total += await File(x.chemin).length();
        }
      } catch (_) {}
    }
    return total;
  }

  /// Copie ce qui manque, et retire les copies de ce qui n'est plus choisi.
  Future<void> accorder() async {
    if (_enCours) {
      _encore = true;
      return;
    }
    _enCours = true;
    erreur = null;
    try {
      do {
        _encore = false;
        await _accorder();
      } while (_encore);
    } catch (e) {
      erreur = 'La copie des musiques a échoué : ${e is FileSystemException ? (e.osError?.message ?? e.message) : e}';
    } finally {
      _enCours = false;
      avancement = null;
      notifyListeners();
    }
  }

  Future<void> _accorder() async {
    final r = Reglages.instance, a = r.aventure;
    if (a == null || !active) return;
    final racine = '${a.dossier}/$dossierMusiques';
    final aCopier = {for (final s in r.musiqueChoisie.toutes) if (s.deFichiers && !s.vide && s.copie == null) s.cleOrigine: s};
    for (final e in aCopier.entries) {
      final List<Morceau> morceaux;
      try {
        morceaux = await morceauxDeSource(e.value);
      } on MusiqueException catch (x) {
        erreur = x.message; // les autres musiques sont copiées quand même
        continue;
      }
      final nom = await _nomLibre(racine, e.value.lieu!.nom);
      final copies = <String, int>{};
      avancement = (0, morceaux.length);
      notifyListeners();
      try {
        for (final (i, m) in morceaux.indexed) {
          final chemin = e.value.genre == 'fichier' ? nom : '$nom/${_propre(m.chemin.split(RegExp(r'[/\\]')).last)}';
          final f = File('$racine/$chemin');
          await f.parent.create(recursive: true);
          await File(m.chemin).copy(f.path);
          copies[chemin] = await f.length();
          avancement = (i + 1, morceaux.length);
          notifyListeners();
        }
      } catch (_) {
        await _supprimer(racine, copies.keys.followedBy([nom]));
        rethrow;
      }
      // L'aventure a pu être quittée, ou la musique changée, pendant la copie.
      if (r.aventure?.dossier != a.dossier || !active || !r.musiqueChoisie.toutes.any((s) => s.cleOrigine == e.key)) {
        await _supprimer(racine, copies.keys);
        return;
      }
      await r.modifier((r) {
        final m = r.musiqueChoisie;
        r.musiqueChoisie = m.changer((s) => s.cleOrigine == e.key && s.copie == null ? s.copiee(nom, '$racine/$nom') : s, fichiers: {...m.fichiers!, ...copies});
      });
    }
    if (r.aventure?.dossier != a.dossier || !active) return;
    final m = r.musiqueChoisie;
    final servent = {for (final s in m.toutes) ?s.copie};
    final vieux = m.fichiers!.keys.where((c) => !servent.contains(c.split('/').first)).toList();
    if (vieux.isEmpty) return;
    await r.modifier((r) => r.musiqueChoisie = m.changer((s) => s, fichiers: {for (final e in m.fichiers!.entries) if (!vieux.contains(e.key)) e.key: e.value}));
    await _supprimer(racine, vieux);
  }

  Future<void> activer() async {
    await Reglages.instance.modifier((r) {
      r.rendrePropre('musique', true);
      final m = r.musiqueChoisie;
      r.musiqueChoisie = m.changer((s) => s, fichiers: m.fichiers ?? {});
    });
    await accorder();
  }

  /// Retire les copies : la musique est de nouveau lue à sa place d'origine.
  Future<void> desactiver() async {
    final r = Reglages.instance, a = r.aventure;
    if (a == null || !active) return;
    final m = r.musiqueChoisie;
    await r.modifier((r) => r.musiqueChoisie = m.changer((s) => s.copiee(null, null)));
    await _supprimer('${a.dossier}/$dossierMusiques', m.fichiers!.keys);
  }

  /// Seulement ce que Questarium a copié lui-même.
  static Future<void> _supprimer(String racine, Iterable<String> chemins) async {
    final dossiers = {racine};
    for (final c in chemins.toList()) {
      final f = File('$racine/$c');
      if (await f.exists()) await f.delete();
      if (c.contains('/')) dossiers.add('$racine/${c.split('/').first}');
    }
    for (final d in dossiers.toList().reversed) {
      try {
        await Directory(d).delete(); // refusé s'il y reste quelque chose
      } catch (_) {}
    }
  }

  static String _propre(String nom) {
    final s = nom.replaceAll(RegExp(r'[/\\:*?"<>|\x00-\x1f]'), '-').replaceFirst(RegExp(r'^[. ]+'), '').trim();
    return s.isEmpty ? 'Musique' : s;
  }

  static Future<String> _nomLibre(String racine, String nom) async {
    final n = _propre(nom), point = n.lastIndexOf('.');
    final (base, fin) = point > 0 ? (n.substring(0, point), n.substring(point)) : (n, '');
    for (var k = 1;; k++) {
      final essai = k == 1 ? n : '$base $k$fin';
      if (await FileSystemEntity.type('$racine/$essai') == FileSystemEntityType.notFound) return essai;
    }
  }
}
