// Fichiers et dossiers du joueur utilisés là où ils sont : modèle d'IA, musiques.
// Rien n'est copié, déplacé ni supprimé.
//
// Sur iPad, une application n'a le droit de relire un fichier choisi dans Fichiers que
// grâce à un « signet » remis par le système (ios/Runner/FichiersEnPlace.swift). Le chemin
// peut changer d'un lancement à l'autre : on le redemande au démarrage.
import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/services.dart';

/// Un fichier ou un dossier choisi par le joueur.
class EnPlace {
  const EnPlace(this.chemin, [this.signet = '']);
  final String chemin;
  final String signet;

  /// Où il est aujourd'hui.
  String get actuel => FichiersEnPlace._chemins[signet] ?? chemin;
  String get nom => actuel.split(RegExp(r'[/\\]')).lastWhere((s) => s.isNotEmpty, orElse: () => actuel);

  Map<String, dynamic> versJson() => {'chemin': chemin, if (signet.isNotEmpty) 'signet': signet};
  static EnPlace? depuisJson(Object? j) =>
      j is Map && j['chemin'] is String ? EnPlace(j['chemin'] as String, (j['signet'] as String?) ?? '') : null;
}

class FichiersEnPlace {
  static const _canal = MethodChannel('questarium/fichiers');
  static final Map<String, String> _chemins = {};

  static String cheminDe(String chemin, String signet) => _chemins[signet] ?? chemin;

  /// Au démarrage, puis pour chaque nouveau signet reçu.
  static Future<void> retrouver(Iterable<String> signets) async {
    if (!Platform.isIOS) return;
    for (final s in signets.where((s) => s.isNotEmpty && !_chemins.containsKey(s))) {
      try {
        final c = await _canal.invokeMethod<String>('retrouver', {'signet': s});
        if (c != null) _chemins[s] = c;
      } catch (_) {
        // Fichier supprimé ou disque débranché : il manquera, tout simplement.
      }
    }
  }

  static Future<EnPlace?> fichier(String libelle, List<String> extensions) async {
    if (Platform.isIOS) return _choisir({'extensions': extensions});
    final f = await openFile(acceptedTypeGroups: [
      XTypeGroup(label: libelle, extensions: [...extensions, for (final e in extensions) e.toUpperCase()]),
      const XTypeGroup(label: 'Tous les fichiers'),
    ]);
    return f == null ? null : EnPlace(f.path);
  }

  static Future<EnPlace?> dossier() async {
    if (Platform.isIOS) return _choisir({'dossier': true});
    final d = await getDirectoryPath();
    return d == null ? null : EnPlace(d);
  }

  static Future<EnPlace?> _choisir(Map<String, Object> demande) async {
    final r = await _canal.invokeMapMethod<String, String>('choisir', demande);
    if (r == null) return null;
    _chemins[r['signet']!] = r['chemin']!;
    return EnPlace(r['chemin']!, r['signet']!);
  }

  /// Modèles de texte déjà rangés sur cet ordinateur par d'autres logiciels.
  static Future<List<File>> modelesPresents() async {
    final maison = Platform.environment['HOME'];
    if (maison == null || !Platform.isLinux) return const [];
    final donnees = Platform.environment['XDG_DATA_HOME'] ?? '$maison/.local/share';
    final vus = <String>{}, trouves = <File>[];
    for (final d in [
      // Graphiarium, puis LM Studio, Hugging Face, llama.cpp, GPT4All et Jan.
      '$donnees/com.atelierroman.atelier_roman/modeles-ia',
      '$maison/.lmstudio/models',
      '$maison/.cache/lm-studio/models',
      '$maison/.cache/huggingface/hub',
      '$maison/.cache/llama.cpp',
      '$donnees/nomic.ai/GPT4All',
      '$donnees/Jan/data',
      '$maison/.config/Jan/data',
      '$maison/jan',
    ]) {
      try {
        await for (final e in Directory(d).list(recursive: true, followLinks: true)) {
          final nom = e.path.split('/').last.toLowerCase();
          if (e is! File || !nom.endsWith('.gguf') || nom.contains('mmproj')) continue;
          // Un modèle en plusieurs morceaux se choisit par le premier.
          if (RegExp(r'-\d{5}-of-').hasMatch(nom) && !nom.contains('-00001-of-')) continue;
          if (vus.add(await e.resolveSymbolicLinks())) trouves.add(e);
        }
      } on FileSystemException {
        continue; // absent ou interdit
      }
    }
    return trouves;
  }
}
