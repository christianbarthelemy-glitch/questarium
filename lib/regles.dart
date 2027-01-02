// Les valeurs internes du jeu, telles que le noyau les décrit, et ce que le joueur en a changé.
import 'dart:convert';

import 'src/rust/api/jeu.dart' as noyau;

/// Le contenu d'un fichier JSON, comme ailleurs dans l'application.
typedef ObjetJson = Map<String, dynamic>;

class Regle {
  Regle(ObjetJson j)
      : cle = j['cle'] as String,
        famille = j['famille'] as String,
        nom = j['nom'] as String,
        aide = j['aide'] as String,
        unite = j['unite'] as String,
        min = j['min'] as int,
        max = j['max'] as int,
        pas = j['pas'] as int,
        valeurs = (j['valeurs'] as List).cast<int>(),
        portee = j['portee'] as String,
        essentiel = j['essentiel'] == true,
        zone = j['zone'] == true;
  final String cle, famille, nom, aide, unite, portee;
  final int min, max, pas;
  final List<int> valeurs;
  final bool essentiel, zone;

  static final List<Regle> toutes = [for (final j in (jsonDecode(noyau.catalogueRegles()) as List).cast<ObjetJson>()) Regle(j)];
  static List<String> get familles => {for (final r in toutes) r.famille}.toList();

  static const _rangs = ['tranquille', 'facile', 'normal', 'difficile', 'surhumain'];

  /// Ce que vaut cette règle dans une difficulté du jeu.
  int origine(String difficulte) => valeurs[_rangs.indexOf(difficulte).clamp(0, 4)];

  String afficher(int v) => unite.isEmpty ? '$v' : '$v $unite';
}

/// Une difficulté et ce que le joueur y a changé. Ne s'écrivent que les écarts.
class ReglesJeu {
  ReglesJeu({this.difficulte = 'normal', ObjetJson? regles}) : regles = regles ?? {};
  factory ReglesJeu.depuisJson(Object? j) => j is Map
      ? ReglesJeu(difficulte: '${j['difficulte'] ?? 'normal'}', regles: ((j['regles'] as Map?) ?? const {}).cast<String, dynamic>())
      : ReglesJeu();

  String difficulte;

  /// Comme le noyau les lit : « nom », « valeurs », « armes », « armures », « adversaires », « prix_remede ».
  final ObjetJson regles;

  String get nom => '${regles['nom'] ?? ''}';
  Map<String, int> get valeurs => ((regles['valeurs'] as Map?) ?? const {}).cast<String, int>();
  bool get vides => valeurs.isEmpty && !regles.keys.any((k) => k != 'nom' && k != 'valeurs');
  int valeur(Regle r) => (valeurs[r.cle] ?? r.origine(difficulte)).clamp(r.min, r.max);

  ReglesJeu copie() => ReglesJeu.depuisJson(jsonDecode(jsonEncode(versJson())));
  ObjetJson versJson() => {'difficulte': difficulte, 'regles': regles};

  ReglesJeu avecValeur(Regle r, int? v) {
    final n = copie(), l = {...valeurs};
    v == null || v == r.origine(difficulte) ? l.remove(r.cle) : l[r.cle] = v;
    n.regles['valeurs'] = l;
    return n;
  }

  ReglesJeu avec(String cle, Object? v) {
    final n = copie();
    v == null ? n.regles.remove(cle) : n.regles[cle] = v;
    return n;
  }
}
