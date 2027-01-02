import 'package:flutter/foundation.dart' show mapEquals;
import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import 'apparence.dart';
import 'blocs.dart';
import 'image_partie.dart';
import 'magie.dart';
import 'visages.dart';

/// Une barre lisible aussi sans la couleur : les nombres sont toujours écrits.
/// Faim, soif et fatigue : ce qui reste avant d'être à bout.
class Besoins extends StatelessWidget {
  const Besoins(this.besoins, {super.key});
  final Json besoins;
  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), s = t.colorScheme, n = (besoins['niveaux'] as List).cast<int>(), gene = besoins['gene'] as int;
    return Padding(
      padding: const EdgeInsets.only(top: 8),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          for (final (i, icone, nom) in const [(0, Icons.restaurant, 'Faim'), (1, Icons.water_drop, 'Soif'), (2, Icons.bedtime, 'Fatigue')])
            Expanded(
              child: Tooltip(
                message: '$nom : ${n[i]} %',
                child: Semantics(
                  label: '$nom : ${n[i]} %',
                  child: Row(children: [
                    Icon(icone, size: 15, color: n[i] >= 50 ? s.error : s.onSurfaceVariant),
                    const SizedBox(width: 4),
                    Expanded(
                      child: LinearProgressIndicator(
                        value: n[i] / 100,
                        minHeight: 6,
                        borderRadius: BorderRadius.circular(3),
                        color: n[i] >= 75 ? s.error : n[i] >= 50 ? s.tertiary : s.outline,
                        backgroundColor: s.surfaceContainerHighest,
                      ),
                    ),
                    const SizedBox(width: 8),
                  ]),
                ),
              ),
            ),
        ]),
        if (gene > 0) Text('-$gene % à toutes les actions : ${(besoins['mots'] as List).join(', ')}', style: t.textTheme.bodySmall?.copyWith(color: s.error)),
      ]),
    );
  }
}

class Barre extends StatelessWidget {
  const Barre({super.key, required this.nom, required this.valeur, required this.max, this.couleur});
  final String nom;
  final int valeur, max;
  final Color? couleur;
  @override
  Widget build(BuildContext context) {
    final s = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.only(top: 6),
      child: Row(children: [
        SizedBox(width: 56, child: Text(nom, style: Theme.of(context).textTheme.bodySmall)),
        Expanded(
          child: LinearProgressIndicator(
            value: max == 0 ? 0 : valeur / max,
            minHeight: 8,
            borderRadius: BorderRadius.circular(4),
            color: couleur ?? (valeur * 3 <= max ? s.error : s.primary),
            backgroundColor: s.surfaceContainerHighest,
          ),
        ),
        SizedBox(width: 52, child: Text('$valeur/$max', textAlign: TextAlign.end, style: Theme.of(context).textTheme.bodySmall)),
      ]),
    );
  }
}

class PanneauGroupe extends StatelessWidget {
  const PanneauGroupe({super.key, required this.vue});
  final Json vue;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    // Ce qui reste à faire d'abord.
    bool faite(Json q) => q['etat'] == 'rendue' || q['etat'] == 'perdue';
    final toutes = listeDe(vue['quetes']), quetes = [...toutes.where((q) => !faite(q)), ...toutes.where(faite)];
    final souvenirs = (vue['souvenirs'] as List).cast<String>();
    final informations = listeDe(vue['informations']);
    const rien = Padding(padding: EdgeInsets.all(4), child: Text('Rien pour le moment.'));
    return PanneauBlocs(blocs: [
      Bloc('groupe', 'Personnages', part: 4, [
      for (final h in listeDe(vue['groupe']).where((h) => h['etat'] != 'parti' && h['retire'] != true))
        Card(
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            onTap: () => showDialog<void>(context: context, builder: (_) => FicheHeros(h['numero'] as int)),
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Row(children: [
                  Portrait.de(h, rayon: 29),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                      Text(h['nom'] as String, style: t.textTheme.titleMedium),
                Text(
                  switch (h['etat']) { 'mort' => 'Mort au combat', 'hors_de_combat' => 'À terre', _ => [h['archetype'], if (h['race'] != '') h['race']].join(', ') },
                  style: t.textTheme.bodySmall?.copyWith(color: h['etat'] == 'debout' ? null : t.colorScheme.error),
                ),
                    ]),
                  ),
                ]),
                if (h['etat'] != 'mort') ...[
                  Barre(nom: 'Vie', valeur: h['pv'] as int, max: h['pv_max'] as int),
                  if ((h['energie_max'] as int) > 0) Barre(nom: 'Énergie', valeur: h['energie'] as int, max: h['energie_max'] as int, couleur: t.colorScheme.tertiary),
                  if (h['besoins'] case final Json b) Besoins(b),
                  for (final b in listeDe(h['blessures']))
                    Padding(
                      padding: const EdgeInsets.only(top: 6),
                      child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                        Icon(Icons.healing, size: 16, color: t.colorScheme.error),
                        const SizedBox(width: 6),
                        Expanded(child: Text(blessure(b), style: t.textTheme.bodySmall)),
                      ]),
                    ),
                ],
              ]),
            ),
          ),
        ),
      for (final h in listeDe(vue['habitants']).where((h) => h['suit'] == true))
        ListTile(
          contentPadding: const EdgeInsets.symmetric(horizontal: 12),
          leading: Portrait.de(h),
          title: Text(h['nom'] as String),
          subtitle: const Text('Vous accompagne'),
          trailing: BoutonSeparer(nom: h['nom'] as String, action: {'type': 'congedier', 'habitant': h['numero']}),
        ),
      ]),
      Bloc('sac', 'Bourse et objets', part: 1.4, [
        // D'abord le bouton : ce bloc est petit, et le reste défile.
        if (vue['magie'] != null)
          Align(
            alignment: Alignment.centerLeft,
            child: TextButton.icon(key: const Key('ouvrir-sac'), onPressed: () => showDialog<void>(context: context, builder: (_) => const EcranSac()), icon: const Icon(Icons.backpack_outlined, size: 18), label: Text('Objets magiques (${listeDe((vue['magie'] as Json)['sac']).length + listeDe((vue['magie'] as Json)['portes']).length})')),
          ),
        Padding(
          padding: const EdgeInsets.all(4),
          child: Text('${vue['or']} ${vue['monnaie']}\n${vue['nom_remede']} : ${vue['remedes']}${vue['vivres'] is Map ? '\nVivres : ${vue['vivres']['nombre']} rations, pour ${vue['vivres']['jours']} jours hors des villages' : ''}${vue['eau'] is Map ? '\nEau : ${vue['eau']['nombre']} gourdes sur ${vue['eau']['max']}' : ''}${[for (final o in vue['objets'] as List) '\n$o'].join()}'),
        ),
        for (final o in listeDe((vue['magie'] as Json?)?['sac']))
          Padding(
            padding: const EdgeInsets.fromLTRB(4, 0, 4, 4),
            child: Row(children: [Icon(iconeObjet('${o['genre']}'), size: 16, color: t.colorScheme.primary), const SizedBox(width: 6), Expanded(child: Text('${o['nom']}'))]),
          ),
      ]),
      Bloc('quetes', 'Quêtes', part: 1.6, [
        if (quetes.isEmpty) rien,
      for (final q in quetes)
        ListTile(
          dense: true,
          contentPadding: const EdgeInsets.symmetric(horizontal: 4),
          title: Text(q['titre'] as String),
          subtitle: Text(switch (q['etat']) {
            'proposee' => 'Proposée par ${q['donneur']} (${q['lieu']})',
            'acceptee' => 'En cours, pour ${q['donneur']} (${q['lieu']})',
            'accomplie' => 'Accomplie : prévenir ${q['donneur']} (${q['lieu']})',
            'perdue' => 'Perdue',
            _ => 'Terminée',
          } + ((q['aggravee'] as int? ?? 0) > 0 && !faite(q) ? '. La situation empire.' : '')),
        ),
      ]),
      Bloc('destin', 'Menaces et réputation', part: 1.6, _destin(context, vue['destin'] as Json?)),
      Bloc('appris', 'Ce que vous avez appris', part: 1.6, [
        if (informations.isEmpty) rien,
        for (final i in informations.take(40))
          Padding(
            padding: const EdgeInsets.fromLTRB(4, 0, 4, 8),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(i['texte'] as String),
              Text('${i['source']}, jour ${i['jour']}', style: t.textTheme.bodySmall),
            ]),
          ),
      ]),
      Bloc('monde', 'Ce que le monde retient', [
        if (souvenirs.isEmpty) rien,
        for (final s in souvenirs.reversed.take(30)) Padding(padding: const EdgeInsets.fromLTRB(4, 0, 4, 6), child: Text(s)),
      ]),
    ]);
  }
}

/// « Côtes cassées : 8 % de chances en moins pour ce qui dépend de Force, encore 5 jours ».
String blessure(Json b) => '${b['nom']} : -${(b['malus'] as int).abs()} % aux jets de ${b['carac']}, encore ${b['jours']} jour${b['jours'] == 1 ? '' : 's'}';

/// Ce que le groupe sait de son adversaire, des factions et de ce qu'on pense de lui.
List<Widget> _destin(BuildContext context, Json? d) {
  if (d == null) return const [];
  final t = Theme.of(context), a = d['adversaire'] as Json?;
  Widget ligne(String titre, List<String> textes, {Widget? devant}) => Padding(
        padding: const EdgeInsets.fromLTRB(4, 0, 4, 10),
        child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          if (devant != null) Padding(padding: const EdgeInsets.only(right: 10), child: devant),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(titre, style: t.textTheme.titleSmall),
              for (final x in textes) Text(x, style: t.textTheme.bodySmall),
            ]),
          ),
        ]),
      );
  String majuscule(String s) => s.isEmpty ? s : s[0].toUpperCase() + s.substring(1);
  return [
    ligne('Réputation dans la contrée', [majuscule('${d['renom_texte']}')]),
    if (a != null)
      ligne(
        a['nom'] == null ? 'Quelqu\'un dans l\'ombre' : '${a['nom']}, ${a['titre']}',
        [
          'Son signe : ${a['signe']}',
          if (a['but'] != null) 'Son but : ${a['but']}',
          for (final p in a['parts'] as List) majuscule('$p'),
          '${(a['parts'] as List).length} indice${(a['parts'] as List).length > 1 ? 's' : ''} sur ${a['total']}',
          if (a['repaire'] != null) 'Son repaire : ${a['repaire']}',
        ],
        devant: a['nom'] == null ? null : Portrait(visage: Visage.adversaire('${a['nom']}', 'grand-adversaire')),
      ),
    for (final f in listeDe(d['factions']))
      ligne(majuscule('${f['nom']}'), [
        'Veut ${f['but']}',
        majuscule([
          switch (f['faveur'] as int) { <= -3 => 'vous est hostile', < 0 => 'se méfie de vous', 0 => 'ne vous connaît pas', < 3 => 'vous apprécie', _ => 'vous considère comme des alliés' },
          if (f['tient'] == true) 'tient la contrée',
        ].join(', ')),
      ]),
  ];
}

class FicheHeros extends StatelessWidget {
  const FicheHeros(this.numero, {super.key});
  final int numero;
  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Jeu.instance, builder: (context, _) => _fiche(context, listeDe(Jeu.instance.vue!['groupe'])[numero]));

  /// Ce que la magie y ajoute en ce moment, déjà compté.
  static String _bonus(Json c) => switch (c['bonus'] as int? ?? 0) { 0 => '', > 0 && final b => ' (+$b)', final b => ' ($b)' };

  /// Ses sorts, ce qu'il porte de magique, et ce qui agit sur lui.
  List<Widget> _magie(BuildContext context, Json h) {
    final t = Theme.of(context), m = Jeu.instance.vue!['magie'] as Json?;
    final x = listeDe(m?['magiciens']).where((x) => x['numero'] == numero).firstOrNull;
    final portes = [for (final o in listeDe(m?['portes'])) if (o['porteur'] == numero) o];
    Widget bloc(String titre, List<Widget> lignes) => Padding(
          padding: const EdgeInsets.only(bottom: 12),
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(titre, style: t.textTheme.titleMedium), ...lignes]),
        );
    String duree(int m) => m < 60 ? 'encore $m min' : 'encore ${m ~/ 60} h';
    return [
      if (listeDe(h['charmes']).isNotEmpty) bloc('Sous l\'effet de', [for (final c in listeDe(h['charmes'])) Text('${c['source']} : ${c['texte']}, ${duree(c['minutes'] as int)}')]),
      if (portes.isNotEmpty) bloc('Objets magiques portés', [for (final o in portes) Text('${o['nom']} : ${o['effet']}')]),
      if (x != null)
        bloc('Sorts', [
          for (final s in listeDe(x['sorts'])) Text('${s['nom']}, ${s['cout']} énergie : ${s['effet']}'),
          if ((x['a_apprendre'] as int) > 0)
            TextButton.icon(key: const Key('apprendre'), onPressed: () => ouvrirApprentissage(context, numero), icon: const Icon(Icons.school_outlined, size: 18), label: Text('Choisir un sort de plus (${x['a_apprendre']})')),
        ]),
    ];
  }

  Widget _fiche(BuildContext context, Json h) {
    final t = Theme.of(context), portrait = h['portrait'] as String;
    return AlertDialog(
      title: Text('${h['nom']}, ${(h['archetype'] as String).toLowerCase()}'),
      content: SizedBox(
        width: 520,
        child: SingleChildScrollView(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            if (portrait.isEmpty)
              Padding(padding: const EdgeInsets.only(bottom: 12), child: Center(child: Portrait.de(h, rayon: 76)))
            else
              Padding(
                padding: const EdgeInsets.only(bottom: 12),
                child: Center(
                  child: GestureDetector(
                    onTap: () => montrerImage(context, portrait, h['nom'] as String),
                    child: ClipRRect(borderRadius: BorderRadius.circular(8), child: Image.file(fichierImage(portrait), height: 260, errorBuilder: (_, _, _) => const SizedBox.shrink())),
                  ),
                ),
              ),
            TextButton.icon(key: const Key('apparence'), onPressed: () => ouvrirApparence(context, 'heros:$numero'), icon: const Icon(Icons.face_retouching_natural, size: 18), label: const Text('Régler son apparence')),
            BoutonDessiner(sujet: {'type': 'heros', 'numero': numero}, texte: portrait.isEmpty ? 'Dessiner son portrait' : 'Refaire son portrait'),
            if ((h['description'] as String).isNotEmpty) Padding(padding: const EdgeInsets.only(bottom: 12), child: Text(h['description'] as String)),
            if (h['race'] != '')
              Padding(
                padding: const EdgeInsets.only(bottom: 12),
                child: Text('Race : ${h['race']}${(h['particularites'] as String? ?? '').isEmpty ? '' : '. ${h['particularites']}'}'),
              ),
            for (final (titre, lignes) in [
              ('Blessures', [for (final b in listeDe(h['blessures'])) blessure(b)]),
              ('Compagnons', [for (final l in listeDe(h['liens'])) '${l['nom']} : ${l['texte']}']),
              if (h['quete'] case final Json q) ('Quête personnelle : ${q['titre']}', ['${q['texte']}', if (q['faite'] == true) 'Accomplie.']),
            ])
              if (lignes.isNotEmpty)
                Padding(
                  padding: const EdgeInsets.only(bottom: 12),
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(titre, style: t.textTheme.titleMedium), for (final l in lignes) Text(l)]),
                ),
            ..._magie(context, h),
            Text('Arme : ${h['arme']}\nArmure : ${h['armure']}'),
            const SizedBox(height: 12),
            Wrap(spacing: 20, runSpacing: 4, children: [for (final c in listeDe(h['caracs'])) Text('${c['nom']} ${c['valeur']}${_bonus(c)}')]),
            const SizedBox(height: 16),
            Text('Compétences', style: t.textTheme.titleMedium),
            const SizedBox(height: 4),
            Text('Une réussite exceptionnelle ou un échec critique donne une marque. Assez de marques et une nuit de repos font monter d\'un niveau.', style: t.textTheme.bodySmall),
            const SizedBox(height: 8),
            Table(
              columnWidths: const {0: FlexColumnWidth(3), 1: FlexColumnWidth(2), 2: FlexColumnWidth(), 3: FlexColumnWidth(1.4)},
              children: [
                TableRow(children: [for (final s in const ['', 'Niveau', 'Chance', 'Marques']) Text(s, style: t.textTheme.bodySmall)]),
                for (final c in listeDe(h['competences']))
                  TableRow(children: [
                    Text(c['nom'] as String),
                    Text('${c['rang']}${_bonus(c)}'),
                    Text('${c['chance']} %'),
                    Text(c['niveau'] == 5 ? '' : '${c['marques']}/${c['besoin']}'),
                  ]),
              ],
            ),
          ]),
        ),
      ),
      actions: [
        if (h['retirable'] == true)
          TextButton(
            key: const Key('retirer'),
            onPressed: Jeu.instance.occupe
                ? null
                : () async {
                    final messager = ScaffoldMessenger.of(context);
                    Navigator.pop(context);
                    final erreur = await Jeu.instance.agir({'type': 'retirer', 'heros': numero});
                    if (erreur != null) messager.showSnackBar(SnackBar(content: Text(erreur)));
                  },
            child: const Text('Retirer de la liste'),
          )
        else if (h['etat'] == 'debout')
          BoutonSeparer(nom: h['nom'] as String, action: {'type': 'separer', 'heros': numero}, fermer: true),
        TextButton(onPressed: () => Navigator.pop(context), child: const Text('Fermer')),
      ],
    );
  }
}

/// Laisser partir quelqu'un du groupe. Absent quand ce n'est pas possible ici.
class BoutonSeparer extends StatelessWidget {
  const BoutonSeparer({super.key, required this.nom, required this.action, this.fermer = false});
  final String nom;
  final Json action;

  /// Fermer aussi la fiche où se trouve ce bouton.
  final bool fermer;

  Future<void> _demander(BuildContext context) async {
    final navigateur = Navigator.of(context), messager = ScaffoldMessenger.of(context);
    final compagnon = action['type'] == 'congedier';
    final ok = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: Text('Se séparer de $nom ?'),
        content: Text(compagnon
            ? '$nom ne voyagera plus avec vous.'
            : '$nom quittera le groupe et vivra sa vie : vous pourrez retrouver ce personnage, lui parler, et même lui proposer de revenir. Sa fiche passe de « Protagoniste » à « Secondaire ».'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
          FilledButton(key: const Key('confirmer-separation'), onPressed: () => Navigator.pop(c, true), child: const Text('Se séparer')),
        ],
      ),
    );
    if (ok != true) return;
    if (fermer) navigateur.pop();
    final erreur = await Jeu.instance.agir(action);
    if (erreur != null) messager.showSnackBar(SnackBar(content: Text(erreur)));
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Jeu.instance,
        builder: (context, _) {
          final possible = listeDe(Jeu.instance.vue!['choix']).any((c) => c['categorie'] == 'groupe' && mapEquals(c['action'] as Json, action));
          if (!possible) return const SizedBox.shrink();
          return TextButton(key: const Key('separer'), onPressed: Jeu.instance.occupe ? null : () => _demander(context), child: const Text('Se séparer'));
        },
      );
}
