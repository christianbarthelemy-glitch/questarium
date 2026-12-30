// Réglages de cet appareil : seulement l'IA pour le moment.
// Les parties sont ailleurs (voir jeu.dart) ; les clés d'accès aussi (cles-ia.json).
import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

/// Dossier privé de l'application. QUESTARIUM_DOSSIER permet d'en choisir un autre (essais).
Future<String> dossierApplication() async {
  final e = Platform.environment['QUESTARIUM_DOSSIER'];
  if (e != null && e.isNotEmpty) return '$e${Platform.pathSeparator}.reglages';
  return (await getApplicationSupportDirectory()).path;
}

class Reglages extends ChangeNotifier {
  Reglages._();
  static final Reglages instance = Reglages._();

  /// « en_ligne », « local » ou « aucune ».
  String iaSource = 'en_ligne';

  /// L'IA raconte chaque action. Sinon, elle comprend seulement ce qu'on écrit.
  bool iaRecits = true;

  /// Service en ligne choisi, adresses et modèles par service.
  String iaFournisseur = 'anthropic';
  Map<String, String> iaUrlEnLigne = {};
  Map<String, String> iaModelesEnLigne = {};
  int iaContexteEnLigne = 8000;

  /// Modèle local utilisé, modèles téléchargés, mémoire de lecture (jetons).
  Map<String, dynamic>? iaModele;
  List<Map<String, dynamic>> iaInstalles = [];
  int iaContexte = 6144;

  bool get iaEnLigne => iaSource == 'en_ligne';
  bool get iaCoupee => iaSource == 'aucune';

  Future<File> _fichier() async => File('${await dossierApplication()}${Platform.pathSeparator}reglages.json');

  Future<void> charger() async {
    try {
      final f = await _fichier();
      if (!await f.exists()) return;
      final j = (jsonDecode(await f.readAsString()) as Map).cast<String, dynamic>();
      Map<String, String> textes(Object? m) => ((m as Map?) ?? const {}).map((k, v) => MapEntry('$k', '$v'));
      iaSource = (j['iaSource'] as String?) ?? iaSource;
      iaRecits = (j['iaRecits'] as bool?) ?? iaRecits;
      iaFournisseur = (j['iaFournisseur'] as String?) ?? iaFournisseur;
      iaUrlEnLigne = textes(j['iaUrlEnLigne']);
      iaModelesEnLigne = textes(j['iaModelesEnLigne']);
      iaContexteEnLigne = (j['iaContexteEnLigne'] as int?) ?? iaContexteEnLigne;
      iaModele = (j['iaModele'] as Map?)?.cast<String, dynamic>();
      iaInstalles = [for (final m in (j['iaInstalles'] as List? ?? const [])) (m as Map).cast<String, dynamic>()];
      iaContexte = (j['iaContexte'] as int?) ?? iaContexte;
    } catch (_) {
      // Fichier abîmé : on repart des valeurs par défaut.
    }
  }

  Future<void> modifier(void Function(Reglages r) changement) async {
    changement(this);
    notifyListeners();
    try {
      final f = await _fichier();
      await f.parent.create(recursive: true);
      final tmp = File('${f.path}.tmp');
      await tmp.writeAsString(
          const JsonEncoder.withIndent('  ').convert({
            'iaSource': iaSource,
            'iaRecits': iaRecits,
            'iaFournisseur': iaFournisseur,
            'iaUrlEnLigne': iaUrlEnLigne,
            'iaModelesEnLigne': iaModelesEnLigne,
            'iaContexteEnLigne': iaContexteEnLigne,
            'iaModele': iaModele,
            'iaInstalles': iaInstalles,
            'iaContexte': iaContexte,
          }),
          flush: true);
      await tmp.rename(f.path);
    } catch (_) {}
  }
}
