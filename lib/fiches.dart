// Ce que les écrans partagent sur les fiches d'une partie.
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import 'modele.dart';
import 'src/rust/api/projet.dart';

/// Fiches du roman par chemin : nom et type (au singulier).
class AnnuaireFiches {
  AnnuaireFiches(ProjetInfo projet) {
    for (final t in projet.typesFiches) {
      final m = Modele.depuisJson(t.modeleJson);
      for (final f in t.fiches) {
        fiches[f.chemin] = (nom: f.nom, type: m.titreSingulier, typeId: t.id);
      }
    }
  }

  final Map<String, ({String nom, String type, String typeId})> fiches = {};

  String nom(String chemin) => fiches[chemin]?.nom ?? chemin.split('/').last.replaceAll('.md', '');

  static IconData icone(String typeId) => switch (typeId) {
        'personnages' => Icons.person_outline,
        'lieux' => Icons.place_outlined,
        'quetes' => Icons.flag_outlined,
        'races' => Icons.groups_outlined,
        _ => Icons.badge_outlined,
      };
}

/// Images de la partie, chargées une fois.
final Map<String, Future<Uint8List>> _cacheImages = {};
Future<Uint8List> imageDuProjet(String racine, String chemin) =>
    _cacheImages.putIfAbsent('$racine::$chemin', () => lireMedia(racine: racine, chemin: chemin));
