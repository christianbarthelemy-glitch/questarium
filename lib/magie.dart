// La magie telle que le noyau la décrit : ce que fait un sort ou un objet, en mots.
import 'jeu.dart';

/// Les mots de la magie, pour inventer un sort ou un objet sans sortir des règles.
class MotsMagie {
  MotsMagie(Json theme)
      : familles = {for (final f in listeDe(theme['magie']['familles'])) f['type'] as String: f},
        sur = {for (final s in listeDe(theme['magie']['sur'])) s['id'] as String: s},
        cibles = _noms(theme['magie']['cibles']),
        genres = _noms(theme['magie']['genres']),
        recharges = _noms(theme['magie']['recharges']),
        couts = (theme['magie']['couts'] as List).cast<int>();

  final Map<String, Json> familles, sur;
  final Map<String, String> cibles, genres, recharges;

  /// Énergie que demande un sort de chaque niveau, à partir du premier.
  final List<int> couts;

  static Map<String, String> _noms(Object? l) => {for (final x in listeDe(l)) x['id'] as String: x['nom'] as String};

  int cout(Json sort) => couts[((sort['niveau'] as int) - 1).clamp(0, couts.length - 1)];

  int forceMax(Json effet) =>
      familles[effet['type']]!['sur'] == true ? (sur[effet['sur']]?['max'] as int? ?? 3) : familles[effet['type']]!['force_max'] as int;

  String effet(Json e, {bool porte = false}) {
    final f = familles[e['type']];
    if (f == null) return '${e['type']}';
    final cible = porte || e['cible'] == 'lieu' ? '' : ' (${cibles[e['cible']] ?? ''})';
    if (f['sur'] == true) {
      final quoi = '${sur[e['sur']]?['nom'] ?? 'Défense'} +${e['force']}${e['sur'] == 'defense' || e['sur'] == null ? ' %' : ''}';
      return porte ? quoi : '$quoi pendant ${duree(e['minutes'] as int? ?? 0)}$cible';
    }
    return '${f['nom']}${f['force_max'] as int > 1 ? ' ${e['force']}' : ''}$cible';
  }

  String effets(Json x, {bool porte = false}) => [for (final e in listeDe(x['effets'])) effet(e, porte: porte)].join(', ');

  static String duree(int minutes) {
    final m = minutes == 0 ? 60 : minutes;
    return m < 60 ? '$m min' : '${m ~/ 60} h';
  }
}

/// Les sorts de ce thème, avec ce que le joueur a changé ou ajouté dans les règles.
List<Json> sortsDuTheme(Json theme, Json regles) {
  final miens = {for (final s in listeDe(regles['sorts'])) s['id']: s}, base = listeDe(theme['sorts']);
  return [
    for (final s in base) miens.remove(s['id']) ?? s,
    ...miens.values,
  ]..sort((a, b) => (a['niveau'] as int).compareTo(b['niveau'] as int));
}
