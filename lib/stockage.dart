// Où sont rangées les parties (chacune est un roman de Graphiarium) et leurs modèles de fiches.
import 'dart:convert';
import 'dart:io';

import 'package:path_provider/path_provider.dart';

import 'reglages.dart';
import 'src/rust/api/jeu.dart' show poserModeles;
import 'src/rust/api/projet.dart';

/// Dossier des parties : celui choisi dans les réglages, sinon Documents/Questarium.
/// Sur iPad, toujours Documents/Questarium, visible dans l'app Fichiers : le chemin complet
/// change à chaque mise à jour, un dossier retenu dans les réglages ne serait plus valable.
/// QUESTARIUM_DOSSIER permet d'en choisir un autre (essais).
Future<Directory> dossierRomans() async {
  final essai = Platform.environment['QUESTARIUM_DOSSIER'];
  final choisi = essai != null && essai.isNotEmpty ? essai : Platform.isIOS ? null : Reglages.instance.dossierRomans;
  if (choisi != null && choisi.isNotEmpty) {
    final d = Directory(choisi);
    if (!await d.exists()) await d.create(recursive: true);
    dernierDossierRomans = d.path;
    return d;
  }
  final d = await dossierRomansParDefaut();
  dernierDossierRomans = d.path;
  return d;
}

/// Dernier dossier des parties trouvé par [dossierRomans] (pour un accès sans attente).
String? dernierDossierRomans;

/// Chemin à montrer à l'utilisateur. Sur iPad, l'endroit où le trouver dans l'app
/// Fichiers ; ailleurs, le chemin lui-même.
String cheminLisible(String chemin) {
  final parties = dernierDossierRomans;
  if (!Platform.isIOS || parties == null) return chemin;
  final documents = Directory(parties).parent.path;
  if (!chemin.startsWith('$documents/')) return chemin;
  return 'Fichiers › Sur mon iPad › Questarium${chemin.substring(documents.length).replaceAll('/', ' › ')}';
}

Future<Directory> dossierRomansParDefaut() async {
  final sep = Platform.pathSeparator;
  final candidats = <String>[];
  String? documents;
  try {
    documents = (await getApplicationDocumentsDirectory()).path;
  } catch (_) {
    // Certains Linux n'ont pas de dossier « Documents » déclaré (xdg-user-dirs absent).
  }
  final maison = Platform.environment['USERPROFILE'] ?? Platform.environment['HOME'];
  if (Platform.isWindows && maison != null) {
    // Windows peut rediriger « Documents » vers OneDrive (parfois vers un dossier
    // OneDrive qui n'existe pas) : les romans restent sur le PC, hors OneDrive.
    final local = '$maison${sep}Documents';
    // Des romans déjà rangés sous OneDrive y restent.
    final dejaSurOneDrive = documents != null && await Directory('$documents${sep}Questarium').exists();
    if (documents == null || (documents.toLowerCase().contains('${sep}onedrive') && !dejaSurOneDrive)) {
      candidats.add(local);
    }
  }
  if (documents != null) candidats.add(documents);
  if (maison != null) candidats.addAll(['$maison${sep}Documents', maison]);
  Object? derniere;
  for (final base in candidats) {
    final d = Directory('$base${sep}Questarium');
    try {
      if (!await d.exists()) await d.create(recursive: true);
      return d;
    } catch (e) {
      derniere = e;
    }
  }
  final secours = Directory('${(await getApplicationSupportDirectory()).path}${sep}Questarium');
  try {
    if (!await secours.exists()) await secours.create(recursive: true);
  } catch (_) {
    throw derniere ?? FileSystemException('Dossier des parties introuvable');
  }
  return secours;
}

/// Nom de dossier sûr à partir d'un titre.
String nomDeDossier(String titre) {
  final t = titre.trim().replaceAll(RegExp(r'[\\/:*?"<>|]'), '-');
  return t.isEmpty ? 'Ma partie' : t;
}

// ------------------------------------------------------------ modèles de fiches

/// Nom du dossier des modèles de l'application, rangé avec les parties
/// (il les suit donc dans le cloud).
const nomDossierModeles = '_modeles';

/// Dossier des modèles de fiches communs à toutes les parties ; créé avec les modèles
/// de Questarium (personnages, lieux, quêtes) s'il est vide.
Future<String> dossierModelesAppli() async {
  final d = '${(await dossierRomans()).path}${Platform.pathSeparator}$nomDossierModeles';
  await poserModeles(dossier: d);
  await initialiserModeles(dossier: d);
  return d;
}

/// Dossier des modèles propres à une partie.
String dossierModelesRoman(String racine) => '$racine${Platform.pathSeparator}modeles';

Future<ProjetInfo> ouvrirRoman(String racine) async =>
    ouvrirProjet(dossier: racine, modelesAppli: await dossierModelesAppli());

/// Modèles (identifiant → JSON) d'un dossier.
Future<Map<String, Map<String, dynamic>>> lireModeles(String dossier) async {
  final sortie = <String, Map<String, dynamic>>{};
  final d = Directory(dossier);
  if (!await d.exists()) return sortie;
  final fichiers = await d.list().where((e) => e is File && e.path.endsWith('.schema.json')).cast<File>().toList();
  fichiers.sort((a, b) => a.path.compareTo(b.path));
  for (final f in fichiers) {
    final nom = f.uri.pathSegments.last;
    try {
      sortie[nom.substring(0, nom.length - '.schema.json'.length)] = (jsonDecode(await f.readAsString()) as Map)
          .cast<String, dynamic>();
    } catch (_) {
      // Un modèle illisible est ignoré ici ; l'ouverture du roman le signalera.
    }
  }
  return sortie;
}

Future<void> ecrireModele(String dossier, String id, Map<String, dynamic> json) async {
  await Directory(dossier).create(recursive: true);
  final f = File('$dossier${Platform.pathSeparator}$id.schema.json');
  final tmp = File('${f.path}.tmp');
  await tmp.writeAsString('${const JsonEncoder.withIndent('  ').convert(json)}\n', flush: true);
  await tmp.rename(f.path);
}

Future<void> supprimerModele(String dossier, String id) async {
  final f = File('$dossier${Platform.pathSeparator}$id.schema.json');
  if (await f.exists()) await f.delete();
}

/// Identifiant de fichier sûr (minuscules, sans accents) à partir d'un nom.
String identifiant(String nom) {
  const accents = {
    'à': 'a',
    'â': 'a',
    'ä': 'a',
    'ç': 'c',
    'é': 'e',
    'è': 'e',
    'ê': 'e',
    'ë': 'e',
    'î': 'i',
    'ï': 'i',
    'ô': 'o',
    'ö': 'o',
    'ù': 'u',
    'û': 'u',
    'ü': 'u',
    'ÿ': 'y',
    'œ': 'oe',
    'æ': 'ae',
  };
  final b = StringBuffer();
  for (final c in nom.toLowerCase().split('')) {
    final r = accents[c] ?? c;
    b.write(RegExp(r'^[a-z0-9]+$').hasMatch(r) ? r : '-');
  }
  final id = b.toString().replaceAll(RegExp(r'-+'), '-').replaceAll(RegExp(r'^-|-$'), '');
  return id.isEmpty ? 'sans-nom' : id;
}
