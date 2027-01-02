// Les dernières pannes de l'IA locale, pour en connaître la cause après coup : une panne
// réparée toute seule ne s'affiche pas pendant la partie.
import 'dart:convert';
import 'dart:io';

import '../reglages.dart';

class PannesIa {
  static const gardees = 10;

  static Future<File> _fichier() async => File('${await dossierApplication()}/pannes-ia.json');

  /// De la plus ancienne à la plus récente.
  static Future<List<Map<String, dynamic>>> lire() async {
    try {
      return (jsonDecode(await (await _fichier()).readAsString()) as List).cast<Map<String, dynamic>>();
    } catch (_) {
      return [];
    }
  }

  /// [reparee] : la demande a réussi au second essai.
  static Future<void> noter(String message, {required bool reparee}) async {
    final l = await lire()
      ..add({'date': DateTime.now().toIso8601String(), 'message': message, 'reparee': reparee});
    try {
      await (await _fichier()).writeAsString(jsonEncode(l.sublist(l.length > gardees ? l.length - gardees : 0)), flush: true);
    } catch (_) {}
  }
}
