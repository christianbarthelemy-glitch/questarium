import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import 'magie.dart';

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
  const PanneauChoix({super.key, required this.choix, required this.agir, required this.occupe, this.magie, this.remplacer, this.accueillir});

  /// Nom d'un mort dont la place est libre, là où l'on peut accueillir quelqu'un.
  final String? remplacer;
  final VoidCallback? accueillir;

  /// Ce que la magie permet, tel que le noyau le décrit.
  final Json? magie;
  final List<Json> choix;
  final void Function(Json action) agir;
  final bool occupe;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final groupes = {for (final c in _categories.keys) c: choix.where((x) => x['categorie'] == c).toList()};
    return ListView(padding: const EdgeInsets.fromLTRB(16, 8, 16, 16), children: [
      if (remplacer != null)
        Padding(
          padding: const EdgeInsets.only(top: 8),
          child: Align(
            alignment: Alignment.centerLeft,
            child: FilledButton.tonalIcon(
              key: const Key('remplacer'),
              onPressed: occupe ? null : accueillir,
              icon: const Icon(Icons.person_add_alt),
              label: Text('Créer un personnage pour remplacer $remplacer'),
            ),
          ),
        ),
      for (final e in groupes.entries) ...[
        // Après le combat ou les quêtes : un sort est une action comme une autre.
        if (e.key == 'agir' && BoutonsMagie.utiles(magie)) ...[
          Padding(padding: const EdgeInsets.only(top: 8, bottom: 6), child: Text('Magie', style: t.textTheme.labelLarge)),
          BoutonsMagie(magie: magie!, agir: occupe ? null : agir),
        ],
        if (e.value.isNotEmpty) ...[
          Padding(padding: const EdgeInsets.only(top: 8, bottom: 6), child: Text(_categories[e.key]!, style: t.textTheme.labelLarge)),
          if (e.key == 'voyager')
            Align(alignment: Alignment.centerLeft, child: MenuAller(choix: e.value, agir: occupe ? null : agir))
          else
            Wrap(spacing: 8, runSpacing: 8, children: [for (final c in e.value) _Bouton(choix: c, agir: occupe ? null : agir)]),
        ],
      ],
    ]);
  }
}

/// « Aller à… » : un seul bouton, et dans son menu tous les lieux où l'on peut se rendre.
class MenuAller extends StatelessWidget {
  const MenuAller({super.key, required this.choix, required this.agir});
  final List<Json> choix;
  final void Function(Json action)? agir;

  static const _lieux = {'voyager', 'itineraire', 'rallier'};
  static const _prefixe = 'Aller à : ';

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    String nom(Json c) => c['libelle'] as String;
    bool lieu(Json c) => _lieux.contains((c['action'] as Json)['type']);
    bool piste(Json c) => lieu(c) && (c['action'] as Json)['type'] == 'voyager' && !nom(c).startsWith(_prefixe);
    final groupes = {
      'Lieux connus': choix.where((c) => lieu(c) && !piste(c)),
      'Pistes à suivre': choix.where(piste),
      'Quitter la contrée': choix.where((c) => !lieu(c)),
    };
    return PopupMenuButton<Json>(
      key: const Key('aller'),
      tooltip: 'Choisir où aller',
      enabled: agir != null,
      position: PopupMenuPosition.under,
      constraints: const BoxConstraints(minWidth: 280, maxWidth: 440),
      onSelected: (c) => agir!(c['action'] as Json),
      itemBuilder: (_) => [
        for (final g in groupes.entries)
          if (g.value.isNotEmpty) ...[
            PopupMenuItem(enabled: false, height: 32, child: Text(g.key, style: t.textTheme.labelLarge?.copyWith(color: t.colorScheme.primary))),
            for (final c in g.value)
              PopupMenuItem(
                value: c,
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: 4),
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
                    Text(nom(c).startsWith(_prefixe) ? nom(c).substring(_prefixe.length) : nom(c)),
                    if ((c['detail'] as String).isNotEmpty) Text(c['detail'] as String, style: t.textTheme.bodySmall),
                  ]),
                ),
              ),
          ],
      ],
      child: Container(
        padding: const EdgeInsets.fromLTRB(14, 12, 8, 12),
        decoration: BoxDecoration(border: Border.all(color: t.colorScheme.outline), borderRadius: BorderRadius.circular(10)),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          Icon(Icons.signpost_outlined, size: 18, color: agir == null ? t.disabledColor : t.colorScheme.primary),
          const SizedBox(width: 8),
          Text('Aller à…', style: t.textTheme.labelLarge?.copyWith(color: agir == null ? t.disabledColor : t.colorScheme.primary)),
          Icon(Icons.arrow_drop_down, color: agir == null ? t.disabledColor : t.colorScheme.primary),
        ]),
      ),
    );
  }
}

/// Les choix de combat sur une seule ligne, quand le grand panneau n'a pas la place.
class ChoixCombat extends StatelessWidget {
  const ChoixCombat({super.key, required this.choix, required this.agir, required this.occupe, this.magie});
  final Json? magie;
  final List<Json> choix;
  final void Function(Json action) agir;
  final bool occupe;

  static bool _fuite(Json c) => ((c['action'] as Json)['geste'] as Json?)?['geste'] == 'fuir';

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        padding: const EdgeInsets.fromLTRB(12, 4, 12, 8),
        child: Row(children: [
          // Fuir juste après la première attaque : visible sans faire défiler.
          for (final (i, c) in [...choix.take(1), ...choix.where(_fuite), ...choix.skip(1).where((c) => !_fuite(c))].indexed) ...[
            Padding(padding: const EdgeInsets.only(right: 8), child: _Bouton(choix: c, agir: occupe ? null : agir)),
            if (i == 1 && BoutonsMagie.utiles(magie, combat: true)) Padding(padding: const EdgeInsets.only(right: 8), child: BoutonsMagie(magie: magie!, agir: occupe ? null : agir, combat: true)),
          ],
        ]),
      );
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

/// Action libre sans l'IA : le joueur règle lui-même qui, comment, et ce qu'il en attend.
class DialogueLibre extends StatefulWidget {
  const DialogueLibre({super.key, required this.vue, required this.intention});
  final Json vue;
  final String intention;
  @override
  State<DialogueLibre> createState() => _DialogueLibreState();
}

class _DialogueLibreState extends State<DialogueLibre> {
  static const _epreuves = <String?, String>{
    null: 'Sans dé',
    'tres_facile': 'Très facile (+30)',
    'facile': 'Facile (+20)',
    'normale': 'Normale',
    'difficile': 'Difficile (−20)',
    'extreme': 'Extrême (−40)',
  };
  static const _sansCible = {'fuir', 'information', 'gagner_or', 'perdre_or', 'gagner_remede', 'ouvrir_passage', 'decouvrir_lieu', 'sortir', 'dormir', 'eviter_danger'};
  late final List<Json> _groupe = listeDe(widget.vue['groupe']);
  late final Json? _combat = widget.vue['combat'] as Json?;
  late final _effets = Jeu.effetsPossibles(combat: _combat != null);
  late final _intention = TextEditingController(text: widget.intention);
  final _cible = TextEditingController();
  late int _qui = _combat != null ? _groupe.indexWhere((h) => h['nom'] == _combat['actif']) : _groupe.indexWhere((h) => h['etat'] == 'debout');
  String _competence = 'athletisme';
  String? _epreuve = 'normale';
  String? _effet;

  @override
  void dispose() {
    _intention.dispose();
    _cible.dispose();
    super.dispose();
  }

  Widget _liste<T>(String nom, T valeur, List<DropdownMenuItem<T>> items, void Function(T?) sur) => Padding(
        padding: const EdgeInsets.only(top: 12),
        child: DropdownButtonFormField<T>(
          initialValue: valeur,
          isExpanded: true,
          decoration: InputDecoration(labelText: nom, border: const OutlineInputBorder()),
          items: items,
          onChanged: (v) => setState(() => sur(v)),
        ),
      );

  @override
  Widget build(BuildContext context) {
    final competences = listeDe(_groupe[_qui]['competences']);
    return AlertDialog(
      title: const Text('Action libre, sans l\'IA'),
      content: SizedBox(
        width: 460,
        child: SingleChildScrollView(
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
            const SizedBox(height: 6),
            TextField(
              controller: _intention,
              minLines: 2,
              maxLines: 4,
              onChanged: (_) => setState(() {}),
              decoration: const InputDecoration(labelText: 'Que faites-vous ?', border: OutlineInputBorder()),
            ),
            if (_combat == null)
              _liste<int>('Qui agit', _qui, [
                for (final (i, h) in _groupe.indexed)
                  if (h['etat'] == 'debout') DropdownMenuItem(value: i, child: Text(h['nom'] as String)),
              ], (v) => _qui = v!),
            _liste<String>('Compétence', _competence, [for (final c in competences) DropdownMenuItem(value: c['id'] as String, child: Text('${c['nom']} (${c['chance']} %)'))],
                (v) => _competence = v!),
            _liste<String?>('Difficulté', _epreuve, [for (final e in _epreuves.entries) DropdownMenuItem(value: e.key, child: Text(e.value))], (v) => _epreuve = v),
            _liste<String?>('En cas de réussite', _effet, [
              const DropdownMenuItem(value: null, child: Text('Rien de chiffré')),
              for (final e in _effets) DropdownMenuItem(value: e['type'] as String, child: Text(e['description'] as String, overflow: TextOverflow.ellipsis)),
            ], (v) => _effet = v),
            if (_effet != null && !_sansCible.contains(_effet))
              Padding(
                padding: const EdgeInsets.only(top: 12),
                child: TextField(controller: _cible, decoration: const InputDecoration(labelText: 'Cible : nom d\'une personne, d\'un lieu ou d\'un objet', border: OutlineInputBorder())),
              ),
            const SizedBox(height: 12),
            Text('Un effet puissant relève la difficulté.', style: Theme.of(context).textTheme.bodySmall),
          ]),
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: const Text('Annuler')),
        FilledButton(
          onPressed: _intention.text.trim().isEmpty
              ? null
              : () => Navigator.pop<Json>(context, {
                    'type': 'libre',
                    'intention': _intention.text,
                    'plan': {
                      'personnage': _qui,
                      'competence': _competence,
                      'epreuve': _epreuve,
                      'duree': 10,
                      'reussite': [
                        if (_effet != null) {'type': _effet, 'cible': _cible.text, 'force': 'moyenne'},
                      ],
                    },
                  }),
          child: const Text('Agir'),
        ),
      ],
    );
  }
}
