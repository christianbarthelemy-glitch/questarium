// L'IA au service des fiches, d'après Graphiarium : remplir ou compléter une fiche à partir
// d'une idée et de ce que la partie a déjà raconté, décrire une image.
import 'dart:convert';

import '../modele.dart';
import '../src/rust/api/ia.dart';
import '../src/rust/api/projet.dart';
import 'assistant.dart';
import 'consignes.dart';

/// Passages de la partie où ce nom apparaît, dans la limite de [taille] caractères.
Future<String> passagesSur(ProjetInfo projet, String nom, int taille) async {
  final mots = nom.trim().split(RegExp(r'\s+')).where((m) => m.length >= 3).toList();
  if (mots.isEmpty) return '';
  final motif = RegExp('(?<![\\p{L}])(?:${{nom.trim(), mots.first}.map(RegExp.escape).join('|')})(?![\\p{L}])', caseSensitive: false, unicode: true);
  final sb = StringBuffer();
  for (final s in projet.chapitres.expand((c) => c.scenes)) {
    final String corps;
    try {
      corps = (await lireDocument(racine: projet.racine, chemin: s.chemin)).corps;
    } catch (_) {
      continue;
    }
    for (final ligne in corps.split('\n')) {
      final t = ligne.replaceAll(RegExp(r'[*\\]'), '').trim();
      if (t.isEmpty || t.startsWith('![') || !motif.hasMatch(t)) continue;
      if (sb.length + t.length > taille) return sb.toString().trim();
      sb.writeln(t);
    }
  }
  return sb.toString().trim();
}

/// Champs que l'IA peut remplir (ni image, ni lien vers une autre fiche).
List<Champ> champsPourIa(Modele modele) => [for (final c in modele.champs) if (!c.estImage && !c.estLienFiche) c];

String _descriptionChamp(Champ c) {
  final type = c.estNombre
      ? 'nombre entier'
      : c.estCase
          ? 'true ou false'
          : c.estChoix
              ? 'une valeur parmi : ${c.choix.map((e) => '"$e"').join(', ')}'
              : c.estTexteLong
                  ? 'texte de quelques phrases'
                  : 'texte court';
  return '- "${c.cle}" (${c.titre}${c.description.isEmpty ? '' : ' : ${c.description}'}) : $type';
}

/// Consigne pour remplir ou compléter une fiche ; la réponse attendue est un objet JSON.
List<MessageIa> consigneFiche({
  required String univers,
  required Modele modele,
  required Map<String, dynamic> actuel,
  required String notes,
  required String idee,
  required String passages,
  required bool preserver,
}) {
  final remplis = {
    for (final c in champsPourIa(modele))
      if ('${actuel[c.cle] ?? ''}'.trim().isNotEmpty) c.cle: actuel[c.cle],
  };
  // En ne demandant que les champs vides, un petit modèle répond plus vite et ne se perd pas.
  final demandes = [for (final c in champsPourIa(modele)) if (!preserver || !remplis.containsKey(c.cle)) c];
  return ConsignesIa.messages('fiche', {
    'type_fiche': modele.titre.toLowerCase(),
    'nom_fiche': modele.titreSingulier,
    'univers': univers,
    'contenu': remplis.isEmpty ? '' : const JsonEncoder.withIndent('  ').convert(remplis),
    'notes': notes.trim(),
    'demande': idee.trim(),
    'passages': passages,
    'champs': demandes.map(_descriptionChamp).join('\n'),
  });
}

/// Lit la réponse de l'IA selon les champs du modèle. Les clés inconnues et les valeurs
/// impossibles sont ignorées.
Map<String, dynamic> lireReponseFiche(String reponse, Modele modele) {
  final texte = reponse.split('</think>').last;
  final debut = texte.indexOf('{'), fin = texte.lastIndexOf('}');
  if (debut < 0 || fin <= debut) throw const IaException("L'IA n'a pas répondu sous la forme attendue. Réessayez.");
  final Map<String, dynamic> brut;
  try {
    brut = (jsonDecode(texte.substring(debut, fin + 1)) as Map).cast<String, dynamic>();
  } catch (_) {
    throw const IaException("La réponse de l'IA est incomplète. Réessayez, ou choisissez un modèle plus grand.");
  }
  final sortie = <String, dynamic>{};
  for (final c in champsPourIa(modele)) {
    final v = brut[c.cle];
    if (v == null) continue;
    if (c.estNombre) {
      final n = v is num ? v : num.tryParse('$v'.replaceAll(',', '.').replaceAll(RegExp(r'[^0-9.\-]'), ''));
      if (n != null) sortie[c.cle] = n.round();
    } else if (c.estCase) {
      if (v == true || const {'true', 'oui'}.contains('$v'.toLowerCase())) sortie[c.cle] = true;
    } else if (c.estChoix) {
      final choix = c.choix.where((e) => e.toLowerCase() == '$v'.trim().toLowerCase()).firstOrNull;
      if (choix != null) sortie[c.cle] = choix;
    } else {
      final t = (v is List ? v.join(', ') : '$v').trim();
      if (t.isNotEmpty && t != 'null') sortie[c.cle] = t;
    }
  }
  return sortie;
}

/// Décrire l'image d'une fiche. [demande] : ce que le joueur veut précisément.
List<MessageIa> consigneDecrireImage({required String univers, required String sujet, required String demande}) =>
    ConsignesIa.messages('decrire_image', {'univers': univers, 'sujet': sujet.trim(), 'demande': demande.trim()});
