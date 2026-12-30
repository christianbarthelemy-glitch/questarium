import 'package:material_ui/material_ui.dart';

import '../jeu.dart';

const _categories = <String, String>{
  'combat': 'Combat',
  'quete': 'Quêtes',
  'avancer': 'Avancer',
  'agir': 'Agir',
  'parler': 'Parler',
  'soigner': 'Soigner',
  'voyager': 'Voyager',
  'acheter': 'Acheter',
};

class PanneauChoix extends StatelessWidget {
  const PanneauChoix({super.key, required this.choix, required this.agir, required this.occupe, this.tenter});
  final List<Json> choix;
  final void Function(Json action) agir;
  final bool occupe;
  final VoidCallback? tenter;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final groupes = {for (final c in _categories.keys) c: choix.where((x) => x['categorie'] == c).toList()};
    return ListView(padding: const EdgeInsets.fromLTRB(16, 8, 16, 16), children: [
      for (final e in groupes.entries)
        if (e.value.isNotEmpty) ...[
          Padding(padding: const EdgeInsets.only(top: 8, bottom: 6), child: Text(_categories[e.key]!, style: t.textTheme.labelLarge)),
          Wrap(spacing: 8, runSpacing: 8, children: [for (final c in e.value) _Bouton(choix: c, agir: occupe ? null : agir)]),
        ],
      if (tenter != null)
        Padding(
          padding: const EdgeInsets.only(top: 12),
          child: Align(
            alignment: Alignment.centerLeft,
            child: TextButton.icon(onPressed: occupe ? null : tenter, icon: const Icon(Icons.edit_outlined), label: const Text('Tenter autre chose…')),
          ),
        ),
    ]);
  }
}

class _Bouton extends StatelessWidget {
  const _Bouton({required this.choix, required this.agir});
  final Json choix;
  final void Function(Json action)? agir;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final acteurs = listeDe(choix['acteurs']);
    final action = choix['action'] as Json;
    final detail = choix['detail'] as String, chance = choix['chance'];
    final qui = acteurs.isEmpty ? '' : acteurs.first['nom'] as String;
    final sous = [if (qui.isNotEmpty && choix['categorie'] != 'acheter') qui, if (chance != null) '$chance %'].join(', ');
    final quete = choix['categorie'] == 'quete';
    final bouton = OutlinedButton(
      style: OutlinedButton.styleFrom(
        backgroundColor: quete ? t.colorScheme.primaryContainer : null,
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.horizontal(left: const Radius.circular(10), right: Radius.circular(acteurs.length > 1 ? 0 : 10))),
      ),
      onPressed: agir == null ? null : () => agir!(action),
      child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(choix['libelle'] as String),
        if (sous.isNotEmpty) Text(sous, style: t.textTheme.bodySmall),
      ]),
    );
    final avec = detail.isEmpty ? bouton : Tooltip(message: detail, child: bouton);
    if (acteurs.length < 2) return avec;
    // Le meilleur est proposé d'office ; la flèche permet d'envoyer quelqu'un d'autre.
    return IntrinsicHeight(
      child: Row(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        avec,
        PopupMenuButton<int>(
          tooltip: 'Choisir qui le fait',
          enabled: agir != null,
          onSelected: (p) => agir!({...action, 'personnage': p}),
          itemBuilder: (_) => [
            for (final a in acteurs)
              PopupMenuItem(value: a['personnage'] as int, child: Text(a['chance'] == null ? a['nom'] as String : '${a['nom']}, ${a['chance']} %')),
          ],
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 4),
            decoration: BoxDecoration(
              border: Border.all(color: t.colorScheme.outline),
              borderRadius: const BorderRadius.horizontal(right: Radius.circular(10)),
            ),
            child: const Icon(Icons.arrow_drop_down),
          ),
        ),
      ]),
    );
  }
}

/// Action libre : on décrit, on choisit qui, quelle compétence et quelle difficulté.
class DialogueTenter extends StatefulWidget {
  const DialogueTenter({super.key, required this.groupe});
  final List<Json> groupe;
  @override
  State<DialogueTenter> createState() => _DialogueTenterState();
}

class _DialogueTenterState extends State<DialogueTenter> {
  static const _epreuves = <String, (String, int)>{
    'tres_facile': ('Très facile', 30),
    'facile': ('Facile', 20),
    'normale': ('Normale', 0),
    'difficile': ('Difficile', -20),
    'extreme': ('Extrême', -40),
  };
  final _intention = TextEditingController();
  late int _qui = widget.groupe.indexWhere((h) => h['etat'] == 'debout');
  String _competence = 'athletisme';
  String _epreuve = 'normale';

  @override
  void dispose() {
    _intention.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final competences = listeDe(widget.groupe[_qui]['competences']);
    final pret = _intention.text.trim().isNotEmpty;
    return AlertDialog(
      title: const Text('Tenter autre chose'),
      content: SizedBox(
        width: 460,
        child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
          TextField(
            controller: _intention,
            autofocus: true,
            minLines: 2,
            maxLines: 4,
            onChanged: (_) => setState(() {}),
            decoration: const InputDecoration(labelText: 'Que tentez-vous ?', border: OutlineInputBorder()),
          ),
          const SizedBox(height: 12),
          Wrap(spacing: 16, runSpacing: 8, children: [
            DropdownButton<int>(
              value: _qui,
              items: [
                for (final (i, h) in widget.groupe.indexed)
                  if (h['etat'] == 'debout') DropdownMenuItem(value: i, child: Text(h['nom'] as String)),
              ],
              onChanged: (v) => setState(() => _qui = v!),
            ),
            DropdownButton<String>(
              value: _competence,
              items: [for (final c in competences) DropdownMenuItem(value: c['id'] as String, child: Text('${c['nom']} (${c['chance']} %)'))],
              onChanged: (v) => setState(() => _competence = v!),
            ),
            DropdownButton<String>(
              value: _epreuve,
              items: [
                for (final e in _epreuves.entries)
                  DropdownMenuItem(value: e.key, child: Text(e.value.$2 == 0 ? e.value.$1 : '${e.value.$1} (${e.value.$2 > 0 ? '+' : '−'}${e.value.$2.abs()})')),
              ],
              onChanged: (v) => setState(() => _epreuve = v!),
            ),
          ]),
          const SizedBox(height: 12),
          Text('Pour l\'instant, le résultat est seulement raconté. L\'IA en tirera les conséquences dans une prochaine version.', style: Theme.of(context).textTheme.bodySmall),
        ]),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: const Text('Annuler')),
        FilledButton(
          onPressed: pret
              ? () => Navigator.pop<Json>(context, {'type': 'tenter', 'personnage': _qui, 'competence': _competence, 'epreuve': _epreuve, 'intention': _intention.text})
              : null,
          child: const Text('Lancer le dé'),
        ),
      ],
    );
  }
}
