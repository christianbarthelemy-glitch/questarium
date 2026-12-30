// L'état affiché : ce que le noyau renvoie, sans rien calculer ici.
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'src/rust/api/jeu.dart' as noyau;

typedef Json = Map<String, dynamic>;

List<Json> listeDe(dynamic v) => (v as List? ?? const []).cast<Json>();

const difficultes = <String, (String, String)>{
  'tranquille': ('Tranquille', 'Les dés sont avec vous. Pour suivre l\'histoire.'),
  'facile': ('Facile', 'Un peu de risque, rarement de drame.'),
  'normal': ('Normal', 'Le jeu tel qu\'il a été équilibré.'),
  'difficile': ('Difficile', 'Chaque combat compte, chaque erreur coûte.'),
  'surhumain': ('Surhumain', 'Survivre est déjà une victoire.'),
};

const tonalites = <String, String>{
  'serieuse': 'Sérieuse',
  'humoristique': 'Humoristique',
  'dramatique': 'Dramatique',
  'cosy': 'Cosy',
  'epique': 'Épique',
  'horreur': 'Horreur',
  'mystere': 'Mystère',
};

class Jeu extends ChangeNotifier {
  Jeu._();
  static final instance = Jeu._();

  Json? vue;
  bool occupe = false;

  /// Dossier des parties. QUESTARIUM_DOSSIER permet d'en choisir un autre (essais).
  static Future<String> racine() async {
    final e = Platform.environment['QUESTARIUM_DOSSIER'];
    if (e != null && e.isNotEmpty) return e;
    final d = await getApplicationDocumentsDirectory();
    return '${d.path}${Platform.pathSeparator}Questarium';
  }

  static List<Json> themes() => listeDe(jsonDecode(noyau.themes()));

  static Future<List<Json>> parties() async => listeDe(jsonDecode(await noyau.parties(racine: await racine())));

  /// Lance un appel au noyau ; renvoie le message d'erreur, ou null si tout va bien.
  Future<String?> _appeler(Future<String> Function() appel) async {
    if (occupe) return null;
    occupe = true;
    notifyListeners();
    try {
      vue = jsonDecode(await appel()) as Json;
      return null;
    } catch (e) {
      return e.toString().replaceFirst('AnyhowException(', '').replaceFirst(RegExp(r'\)$'), '');
    } finally {
      occupe = false;
      notifyListeners();
    }
  }

  Future<String?> creer(Json options) async {
    final graine = BigInt.from(Random.secure().nextInt(1 << 32)) << 20 | BigInt.from(Random.secure().nextInt(1 << 20));
    final dossier = await racine();
    return _appeler(() => noyau.nouvellePartie(racine: dossier, options: jsonEncode(options), graine: graine));
  }

  Future<String?> ouvrir(String dossier) => _appeler(() => noyau.ouvrirPartie(dossier: dossier));
  Future<String?> agir(Json action) => _appeler(() => noyau.agir(action: jsonEncode(action)));
  Future<String?> restaurer(int numero) => _appeler(() => noyau.restaurer(numero: numero));
  static Future<List<Json>> sauvegardes() async => listeDe(jsonDecode(await noyau.sauvegardes()));
}

void montrerErreur(BuildContext context, String? message) {
  if (message == null || !context.mounted) return;
  ScaffoldMessenger.of(context)
    ..hideCurrentSnackBar()
    ..showSnackBar(SnackBar(content: Text(message)));
}
