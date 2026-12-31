// Consignes envoyées à l'IA, modifiables par le joueur, d'après Graphiarium.
//
// Celles du jeu sont écrites dans le noyau (noyau/src/consignes.rs). Deux niveaux de
// modifications, qui ne gardent que ce qui diffère :
//  - pour toutes les aventures : <dossier des parties>/_consignes-questarium/consignes.json
//    (dans le dossier des parties, donc synchronisé) ;
//  - pour une aventure : <aventure>/partie/consignes.json (synchronisé avec elle).
// L'aventure l'emporte sur le niveau commun, qui l'emporte sur la consigne du jeu.
import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../src/rust/api/jeu.dart' as noyau;
import '../src/rust/api/ia.dart';
import '../stockage.dart';
import 'assistant.dart' show lireMessages;

@immutable
class Consigne {
  const Consigne({required this.systeme, required this.demande});
  final String systeme, demande;

  factory Consigne.depuisJson(Map j) => Consigne(systeme: '${j['systeme'] ?? ''}', demande: '${j['demande'] ?? ''}');
  Map<String, dynamic> versJson() => {'systeme': systeme, 'demande': demande};

  @override
  bool operator ==(Object other) => other is Consigne && other.systeme == systeme && other.demande == demande;
  @override
  int get hashCode => Object.hash(systeme, demande);
}

class ActionConsigne {
  ActionConsigne(Map<String, dynamic> j)
      : id = j['id'] as String,
        nom = j['nom'] as String,
        description = j['description'] as String,
        avertissement = j['avertissement'] as String,
        defaut = Consigne.depuisJson(j),
        variables = {for (final v in j['variables'] as List) v['nom'] as String: v['description'] as String},
        obligatoires = (j['obligatoires'] as List).cast<String>();
  final String id, nom, description, avertissement;
  final Consigne defaut;

  /// Nom, et ce qui prendra sa place.
  final Map<String, String> variables;

  /// Variables sans lesquelles l'IA ne reçoit pas ce qu'elle doit traiter.
  final List<String> obligatoires;
}

enum NiveauConsigne { toutes, aventure }

class ConsignesIa extends ChangeNotifier {
  ConsignesIa._();
  static final ConsignesIa instance = ConsignesIa._();
  static const nomDossier = '_consignes-questarium';

  late final List<ActionConsigne> actions = [for (final a in jsonDecode(noyau.consignesDefaut()) as List) ActionConsigne(a as Map<String, dynamic>)];

  /// Dossier de l'aventure ouverte.
  String? aventure;
  final Map<NiveauConsigne, Map<String, Consigne>> _modifiees = {for (final n in NiveauConsigne.values) n: {}};

  Future<File?> _fichier(NiveauConsigne n) async => switch (n) {
        NiveauConsigne.toutes => File('${(await dossierRomans()).path}/$nomDossier/consignes.json'),
        NiveauConsigne.aventure => aventure == null ? null : File('$aventure/partie/consignes.json'),
      };

  /// Relit les fichiers (la synchronisation a pu les changer) et donne les consignes au noyau.
  Future<void> relire({String? dossier}) async {
    aventure = dossier ?? aventure;
    for (final n in NiveauConsigne.values) {
      final f = await _fichier(n);
      try {
        _modifiees[n] = f == null || !await f.exists() ? {} : _lire(await f.readAsString());
      } catch (_) {
        _modifiees[n] = {}; // fichier abîmé : les consignes du jeu servent
      }
    }
    _poser();
  }

  Future<void> fermerAventure() async {
    aventure = null;
    _modifiees[NiveauConsigne.aventure] = {};
    _poser();
  }

  Map<String, Consigne> _lire(String texte) {
    final j = jsonDecode(texte);
    final c = j is Map ? j['consignes'] : null;
    if (c is! Map) throw const FormatException("ce fichier ne contient pas de consignes de Questarium");
    return {
      for (final e in c.entries)
        if (e.value is Map && actions.any((a) => a.id == e.key)) '${e.key}': Consigne.depuisJson(e.value as Map),
    };
  }

  String _ecrire(Map<String, Consigne> c) => const JsonEncoder.withIndent('  ').convert({'consignes': {for (final e in c.entries) e.key: e.value.versJson()}});

  void _poser() {
    noyau.poserConsignes(
        consignes: jsonEncode({
      for (final n in NiveauConsigne.values)
        for (final e in _modifiees[n]!.entries) e.key: e.value.versJson(),
    }));
    notifyListeners();
  }

  Future<void> _enregistrer(NiveauConsigne n) async {
    _poser();
    final f = await _fichier(n);
    if (f == null) return;
    if (_modifiees[n]!.isEmpty) {
      if (await f.exists()) await f.delete();
      return;
    }
    await f.parent.create(recursive: true);
    final tmp = File('${f.path}.tmp');
    await tmp.writeAsString(_ecrire(_modifiees[n]!), flush: true);
    await tmp.rename(f.path);
  }

  bool modifiee(String id, NiveauConsigne n) => _modifiees[n]!.containsKey(id);

  Consigne _defaut(String id) => actions.firstWhere((a) => a.id == id).defaut;

  /// La consigne qui sert à ce niveau.
  Consigne effective(String id, NiveauConsigne n) => (n == NiveauConsigne.aventure ? _modifiees[n]![id] : null) ?? _modifiees[NiveauConsigne.toutes]![id] ?? _defaut(id);

  /// Ce que « Rétablir » redonne à ce niveau.
  Consigne reference(String id, NiveauConsigne n) => n == NiveauConsigne.aventure ? effective(id, NiveauConsigne.toutes) : _defaut(id);

  /// Enregistre [c], ou revient à la consigne d'avant si elle est nulle ou identique.
  Future<void> modifier(String id, NiveauConsigne n, Consigne? c) async {
    if (c == null || c == reference(id, n)) {
      _modifiees[n]!.remove(id);
    } else {
      _modifiees[n]![id] = c;
    }
    await _enregistrer(n);
  }

  Future<void> toutRetablir(NiveauConsigne n) async {
    _modifiees[n]!.clear();
    await _enregistrer(n);
  }

  /// Toutes les consignes en vigueur à ce niveau.
  String exporter(NiveauConsigne n) => _ecrire({for (final a in actions) a.id: effective(a.id, n)});

  /// Renvoie le nombre de consignes qui ont changé.
  Future<int> importer(String texte, NiveauConsigne n) async {
    final lues = _lire(texte);
    var changees = 0;
    for (final e in lues.entries) {
      if (e.value == effective(e.key, n)) continue;
      changees++;
      if (e.value == reference(e.key, n)) {
        _modifiees[n]!.remove(e.key);
      } else {
        _modifiees[n]![e.key] = e.value;
      }
    }
    await _enregistrer(n);
    return changees;
  }

  /// La consigne [id] remplie, prête à envoyer.
  static List<MessageIa> messages(String id, Map<String, String> valeurs) => lireMessages(jsonDecode(noyau.redigerConsigne(id: id, valeurs: jsonEncode(valeurs))));

  static List<MessageIa> apercu(String id, Consigne c) => lireMessages(jsonDecode(noyau.apercuConsigne(id: id, systeme: c.systeme, demande: c.demande)));
}

/// Variables écrites dans une consigne.
Set<String> variablesDe(Consigne c) => {for (final m in RegExp(r'\{([a-z_]+)\}').allMatches('${c.systeme}\n${c.demande}')) m[1]!};

/// Différences mot à mot entre deux textes : (texte, 0 = commun, -1 = retiré, 1 = ajouté).
List<(String, int)> differences(String avant, String apres) {
  final a = RegExp(r'\s+|[^\s]+').allMatches(avant).map((m) => m[0]!).toList();
  final b = RegExp(r'\s+|[^\s]+').allMatches(apres).map((m) => m[0]!).toList();
  // Plus longue sous-suite commune (textes courts : tableau complet).
  if (a.length * b.length > 4000000) return [(avant, -1), (apres, 1)];
  final l = List.generate(a.length + 1, (_) => List<int>.filled(b.length + 1, 0));
  for (var i = a.length - 1; i >= 0; i--) {
    for (var j = b.length - 1; j >= 0; j--) {
      l[i][j] = a[i] == b[j] ? l[i + 1][j + 1] + 1 : (l[i + 1][j] >= l[i][j + 1] ? l[i + 1][j] : l[i][j + 1]);
    }
  }
  final sortie = <(String, int)>[];
  void ajouter(String t, int genre) {
    if (sortie.isNotEmpty && sortie.last.$2 == genre) {
      sortie[sortie.length - 1] = (sortie.last.$1 + t, genre);
    } else {
      sortie.add((t, genre));
    }
  }

  var i = 0, j = 0;
  while (i < a.length && j < b.length) {
    if (a[i] == b[j]) {
      ajouter(a[i], 0);
      i++;
      j++;
    } else if (l[i + 1][j] >= l[i][j + 1]) {
      ajouter(a[i++], -1);
    } else {
      ajouter(b[j++], 1);
    }
  }
  while (i < a.length) {
    ajouter(a[i++], -1);
  }
  while (j < b.length) {
    ajouter(b[j++], 1);
  }
  return sortie;
}
