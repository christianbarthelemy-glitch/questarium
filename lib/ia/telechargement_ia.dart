// Repris de Graphiarium. Téléchargements de modèles en cours (ils continuent si l'on quitte les réglages).
import 'dart:async';
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../reglages.dart';
import '../src/rust/api/ia.dart';
import 'assistant.dart' show IaException;
import 'modeles.dart';

bool _interrompu = false;

/// Arrête le téléchargement en cours ; ce qui est reçu est gardé pour la reprise.
void interrompreTelechargement() {
  _interrompu = true;
  annulerTelechargementIa();
}

/// Télécharge un fichier en reprenant là où il s'était arrêté. Une coupure (tablette en
/// veille, réseau perdu) est rattrapée toute seule tant que quelque chose arrive encore.
Future<void> telechargerFichier(String url, String destination, {int taille = 0, required void Function(int recus, int total) avance}) async {
  _interrompu = false;
  final partiel = File('$destination.partiel');
  // Tout était reçu, mais l'application a été fermée juste avant la fin.
  if (taille > 0 && await partiel.exists()) {
    final l = await partiel.length();
    if (l == taille) {
      await partiel.rename(destination);
      return;
    }
    if (l > taille) await partiel.delete();
  }
  var echecs = 0, record = 0, avance1 = false;
  while (true) {
    String? erreur;
    try {
      await for (final a in telechargerModeleIa(url: url, destination: destination).timeout(attenteReseau)) {
        if (a.fini) {
          erreur = a.erreur;
          if (erreur == null) return;
          break;
        }
        final recus = a.recus.toInt();
        if (recus > record) {
          if (record > 0) {
            avance1 = true;
            echecs = 0;
          }
          record = recus;
        }
        avance(recus, a.total.toInt());
      }
      erreur ??= 'la connexion a été coupée';
    } on TimeoutException {
      annulerTelechargementIa();
      erreur = 'le serveur ne répond plus';
    }
    if (_interrompu) throw const IaException('téléchargement interrompu');
    if (!avance1 || ++echecs > 4 || erreur.contains('http status: 4')) throw IaException(erreur);
    await Future<void>.delayed(Duration(seconds: 2 * echecs));
    if (_interrompu) throw const IaException('téléchargement interrompu');
  }
}

/// Sans aucune donnée pendant ce temps, la connexion est considérée comme perdue.
Duration attenteReseau = const Duration(seconds: 60);

class TelechargementIa {
  TelechargementIa(this.modele);
  final FichierModele modele;
  int recus = 0;
  int total = 0;
  String? erreur;
  bool fini = false;

  /// Débit moyen sur les dernières secondes (octets par seconde).
  double debit = 0;
  final List<(DateTime, int)> _mesures = [];

  double? get fraction => total > 0 ? (recus / total).clamp(0, 1) : null;

  void mesurer(int octets) {
    final maintenant = DateTime.now();
    recus = octets;
    _mesures.add((maintenant, octets));
    _mesures.removeWhere((m) => maintenant.difference(m.$1) > const Duration(seconds: 8));
    if (_mesures.length >= 2) {
      final (t0, o0) = _mesures.first;
      final ms = maintenant.difference(t0).inMilliseconds;
      if (ms > 500) debit = (octets - o0) * 1000 / ms;
    }
  }

  /// Temps restant estimé, ou null s'il n'est pas encore connu.
  Duration? get restant =>
      total > 0 && debit > 0 ? Duration(seconds: ((total - recus) / debit).round()) : null;

  /// « 37 % · 1,2 Go sur 3,4 Go · 12,5 Mo/s · encore 3 min »
  String get resume {
    final parties = <String>[
      if (fraction != null) '${(fraction! * 100).floor()} %',
      total > 0 ? '${enOctets(recus)} sur ${enOctets(total)}' : enOctets(recus),
      if (debit > 0) '${enOctets(debit.round())}/s',
      if (restant != null) 'encore ${dureeLisible(restant!)}',
    ];
    return parties.join(' · ');
  }
}

/// Taille lisible : « 850 Mo », « 3,4 Go ».
String enOctets(int o) {
  if (o >= 1000 * 1000 * 1000) return '${(o / 1e9).toStringAsFixed(2).replaceAll('.', ',')} Go';
  if (o >= 1000 * 1000) return '${(o / 1e6).toStringAsFixed(o >= 1e8 ? 0 : 1).replaceAll('.', ',')} Mo';
  return '${(o / 1000).ceil()} ko';
}

String dureeLisible(Duration d) {
  if (d.inHours >= 1) return '${d.inHours} h ${(d.inMinutes % 60).toString().padLeft(2, '0')}';
  if (d.inMinutes >= 1) return '${d.inMinutes} min';
  return '${d.inSeconds} s';
}

class FichierSurDisque {
  const FichierSurDisque({
    required this.chemin,
    required this.nom,
    required this.dossier,
    required this.taille,
    required this.partiel,
    this.modele,
  });
  final String chemin;
  final String nom;

  /// Dépôt Hugging Face d'origine (« ggml-org/gemma-4-E2B-it-GGUF »).
  final String dossier;
  final int taille;

  /// Téléchargement interrompu.
  final bool partiel;

  /// Modèle installé auquel appartient ce fichier.
  final FichierModele? modele;
}

class TelechargementsIa extends ChangeNotifier {
  TelechargementsIa._();
  static final TelechargementsIa instance = TelechargementsIa._();

  final Map<String, TelechargementIa> enCours = {};

  TelechargementIa? de(FichierModele m) => enCours[m.cle];

  /// Modèles téléchargés (d'après les réglages, vérifiés sur le disque).
  Future<List<FichierModele>> installes() async {
    final racine = await dossierModelesIa();
    final liste = <FichierModele>[];
    for (final j in Reglages.instance.iaInstalles) {
      final m = FichierModele.depuisJson(j);
      if (await File(m.chemin(racine)).exists()) liste.add(await completerDepuisFichier(m, racine));
    }
    return liste;
  }

  Future<bool> estInstalle(FichierModele m) async => File(m.chemin(await dossierModelesIa())).exists();

  Future<void> installer(FichierModele m) async {
    // Un téléchargement échoué reste dans la liste pour montrer son erreur : on peut le reprendre.
    if (actif) return;
    final t = TelechargementIa(m);
    enCours[m.cle] = t;
    notifyListeners();
    // Retenu dans les réglages : la reprise reste proposée après une fermeture de l'application.
    await _retenir(m, true);
    try {
      final racine = await dossierModelesIa();
      var avant = 0;
      t.total = m.taille + m.tailleProjection;
      for (final (url, chemin, taille) in [
        (m.url, m.chemin(racine), m.taille),
        if (m.urlProjection != null) (m.urlProjection!, m.cheminProjection(racine)!, m.tailleProjection),
      ]) {
        if (!await File(chemin).exists()) {
          await telechargerFichier(url, chemin, taille: taille, avance: (recus, total) {
            if (m.taille == 0) t.total = total;
            t.mesurer(avant + recus);
            notifyListeners();
          });
        }
        avant += taille;
      }
    } catch (e) {
      t.erreur = '$e';
    }
    t.fini = true;
    enCours.remove(m.cle);
    if (t.erreur == null) {
      await _retenir(m, false);
      await Reglages.instance.modifier((r) {
        r.iaInstalles = [...r.iaInstalles.where((j) => FichierModele.depuisJson(j).cle != m.cle), m.versJson()];
        if (r.iaModele == null || FichierModele.depuisJson(r.iaModele!).cle == m.cle) r.iaModele = m.versJson();
      });
    } else {
      enCours[m.cle] = t; // garde l'erreur affichée
    }
    notifyListeners();
  }

  bool get actif => enCours.values.any((t) => !t.fini);

  void annuler() => interrompreTelechargement();

  /// Téléchargements commencés et pas finis, à reprendre.
  List<FichierModele> get aReprendre => [
        for (final j in Reglages.instance.iaInterrompus)
          if (FichierModele.depuisJson(j) case final m when enCours[m.cle]?.fini ?? true) m,
      ];

  Future<void> _retenir(FichierModele m, bool oui) => Reglages.instance.modifier((r) => r.iaInterrompus = [
        ...r.iaInterrompus.where((j) => FichierModele.depuisJson(j).cle != m.cle),
        if (oui) m.versJson(),
      ]);

  /// Supprime les fichiers d'un modèle téléchargé (un modèle importé n'est que retiré de la liste).
  Future<void> supprimer(FichierModele m) async {
    final racine = await dossierModelesIa();
    if (!m.local) {
      for (final c in [m.chemin(racine), ?m.cheminProjection(racine)]) {
        for (final f in [File(c), File('$c.partiel')]) {
          if (await f.exists()) await f.delete();
        }
      }
    }
    enCours.remove(m.cle);
    await _retenir(m, false);
    await Reglages.instance.modifier((r) {
      r.iaInstalles = r.iaInstalles.where((j) => FichierModele.depuisJson(j).cle != m.cle).toList();
      if (r.iaModele != null && FichierModele.depuisJson(r.iaModele!).cle == m.cle) r.iaModele = null;
    });
    notifyListeners();
  }

  /// Tout ce qui occupe le dossier des modèles, y compris les téléchargements
  /// interrompus et les modèles oubliés des réglages.
  Future<List<FichierSurDisque>> fichiersSurDisque() async {
    final racine = Directory(await dossierModelesIa());
    if (!await racine.exists()) return [];
    final connus = [for (final j in Reglages.instance.iaInstalles) FichierModele.depuisJson(j)];
    String n(String? c) => (c ?? '').replaceAll('\\', '/');
    final sortie = <FichierSurDisque>[];
    await for (final e in racine.list(recursive: true, followLinks: false)) {
      if (e is! File) continue;
      final nom = e.path.split(Platform.pathSeparator).last;
      final partiel = nom.endsWith('.partiel');
      final modele = connus.where((m) => n(m.chemin(racine.path)) == n(e.path) || n(m.cheminProjection(racine.path)) == n(e.path)).firstOrNull;
      sortie.add(FichierSurDisque(
        chemin: e.path,
        nom: nom.replaceAll('.partiel', ''),
        dossier: e.parent.path == racine.path ? '' : e.parent.path.split(Platform.pathSeparator).last.replaceAll('__', '/'),
        taille: await e.length(),
        partiel: partiel,
        modele: modele,
      ));
    }
    sortie.sort((a, b) => b.taille.compareTo(a.taille));
    return sortie;
  }

  /// Supprime un fichier du dossier des modèles (et le modèle des réglages s'il en faisait partie).
  Future<void> supprimerFichier(FichierSurDisque f) async {
    if (f.modele != null) {
      await supprimer(f.modele!);
    } else {
      final fichier = File(f.chemin);
      if (await fichier.exists()) await fichier.delete();
    }
    final parent = File(f.chemin).parent;
    if (parent.path != await dossierModelesIa() && await parent.exists() && await parent.list().isEmpty) {
      await parent.delete();
    }
    notifyListeners();
  }

  /// Ajoute un modèle déjà présent sur l'appareil.
  Future<void> importer(FichierModele m) async {
    await Reglages.instance.modifier((r) {
      r.iaInstalles = [...r.iaInstalles.where((j) => FichierModele.depuisJson(j).cle != m.cle), m.versJson()];
      r.iaModele = m.versJson();
    });
    notifyListeners();
  }
}
