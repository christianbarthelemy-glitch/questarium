// Les sorts et les objets magiques, à modifier ou à inventer, dans « Règles du jeu ».
import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../magie.dart';
import '../regles.dart';
import '../widgets/magie.dart' show iconeObjet;

class TableauxMagie extends StatelessWidget {
  const TableauxMagie({super.key, required this.regles, required this.changer, this.theme});
  final ReglesJeu regles;
  final ValueChanged<ReglesJeu> changer;
  final Json? theme;

  static final Json _integre = Jeu.themes().first;

  void _poser(String table, String id, Json? ligne) {
    final l = [for (final x in listeDe(regles.regles[table])) if (x['id'] != id) x, ?ligne];
    changer(regles.avec(table, l.isEmpty ? null : l));
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), theme = this.theme ?? _integre, mots = MotsMagie(theme);
    final sorts = sortsDuTheme(theme, regles.regles);

    /// Chaque ligne, et 0 : d'origine, 1 : changée, 2 : ajoutée.
    List<(Json, int)> lignes(String table, String rang) {
      final miennes = {for (final x in listeDe(regles.regles[table])) x['id']: x}, origine = listeDe(theme[table]);
      final l = [
        for (final o in origine) miennes[o['id']] == null ? (o, 0) : (miennes[o['id']]!, 1),
        for (final m in miennes.values) if (!origine.any((o) => o['id'] == m['id'])) (m, 2),
      ];
      // Trier sans mêler ce qui a le même rang.
      return [for (var n = 1; n <= 5; n++) ...l.where((x) => (x.$1[rang] as int).clamp(1, 5) == n)];
    }

    Future<void> ouvrir(String table, Json ligne) async {
      final n = await showDialog<Json>(context: context, builder: (_) => EditeurMagie(ligne: ligne, objet: table == 'objets_magiques', mots: mots, sorts: sorts, theme: theme));
      if (n != null) _poser(table, ligne['id'] as String, n);
    }

    Widget liste(String table, String titre, String rang, String ajouter, Json neuf, String Function(Json) dire) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Padding(padding: const EdgeInsets.only(top: 20, bottom: 4), child: Text(titre, style: t.textTheme.titleMedium)),
          for (final (ligne, etat) in lignes(table, rang))
            ListTile(
              key: Key('$table-${ligne['id']}'),
              contentPadding: EdgeInsets.zero,
              dense: true,
              leading: table == 'sorts' ? null : Icon(iconeObjet('${ligne['genre']}'), size: 20),
              title: Text('${ligne['nom']}', style: TextStyle(fontWeight: etat == 0 ? null : FontWeight.bold)),
              subtitle: Text(dire(ligne)),
              trailing: etat == 0
                  ? const Icon(Icons.edit_outlined, size: 18)
                  : IconButton(tooltip: etat == 1 ? "Remettre à l'origine" : 'Retirer', onPressed: () => _poser(table, ligne['id'] as String, null), icon: Icon(etat == 1 ? Icons.undo : Icons.delete_outline, size: 18)),
              onTap: () => ouvrir(table, ligne),
            ),
          TextButton.icon(
            key: Key('ajouter-$table'),
            onPressed: () => ouvrir(table, {...neuf, 'id': 'perso-${DateTime.now().millisecondsSinceEpoch}', 'nom': '', 'description': ''}),
            icon: const Icon(Icons.add, size: 18),
            label: Text(ajouter),
          ),
        ]);

    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text('Un sort et un objet se composent des mêmes effets, trois au plus. Un magicien apprend les sorts jusqu\'à son niveau de magie ; un objet se trouve d\'autant plus loin que son rang est élevé.', style: t.textTheme.bodySmall),
      liste('sorts', 'Sorts', 'niveau', 'Ajouter un sort', {'niveau': 1, 'effets': <Json>[]}, (s) => 'Niveau ${s['niveau']}, ${mots.cout(s)} énergie. ${mots.effets(s)}'),
      liste('objets_magiques', 'Objets magiques', 'rang', 'Ajouter un objet magique', {'genre': 'bijou', 'rang': 1, 'prix': 60, 'effets': <Json>[], 'usages_max': 0, 'reserve_max': 0, 'recharge': 'jamais'}, (o) => decrireObjet(o, mots, sorts)),
    ]);
  }
}

/// Une arme, une armure ou un bijou agit tant qu'on le porte.
bool _toujours(Object? genre) => const {'arme', 'armure', 'bijou'}.contains(genre);

String decrireObjet(Json o, MotsMagie mots, List<Json> sorts) {
  final sort = sorts.where((s) => s['id'] == o['sort']).firstOrNull;
  final usages = o['usages_max'] as int? ?? 0, reserve = o['reserve_max'] as int? ?? 0;
  return [
    '${mots.genres[o['genre']] ?? 'Curiosité'}, rang ${o['rang']}',
    if (listeDe(o['effets']).isNotEmpty) mots.effets(o, porte: _toujours(o['genre'])),
    if (sort != null) 'lance « ${sort['nom']} »',
    if (usages > 0) '$usages utilisation${usages > 1 ? 's' : ''}',
    if (reserve > 0) '$reserve points d\'énergie',
    if (usages > 0 || reserve > 0) mots.recharges[o['recharge']] ?? mots.recharges['jamais']!,
    'prix ${o['prix']}',
  ].join(', ');
}

/// Un sort ou un objet magique, effet par effet. Le noyau remet dans les règles ce qui en sortirait.
class EditeurMagie extends StatefulWidget {
  const EditeurMagie({super.key, required this.ligne, required this.objet, required this.mots, required this.sorts, required this.theme});
  final Json ligne, theme;
  final bool objet;
  final MotsMagie mots;
  final List<Json> sorts;
  @override
  State<EditeurMagie> createState() => _EditeurMagieState();
}

class _EditeurMagieState extends State<EditeurMagie> {
  late final Json _n = {...widget.ligne};
  late final _nom = TextEditingController(text: '${widget.ligne['nom']}'), _description = TextEditingController(text: '${widget.ligne['description'] ?? ''}');
  late final List<Json> _effets = [for (final e in listeDe(widget.ligne['effets'])) {...e}];
  static const _effetsMax = 3, _durees = [30, 60, 180, 720, 1440];

  @override
  void dispose() {
    _nom.dispose();
    _description.dispose();
    super.dispose();
  }

  Widget _menu<T>(String cle, String nom, T valeur, Map<T, String> choix, ValueChanged<T> poser) => Padding(
        padding: const EdgeInsets.only(top: 12),
        child: DropdownButtonFormField<T>(
          // Le champ garde sa valeur de départ : une autre clé quand elle change ailleurs.
          key: ValueKey('$cle-$valeur'),
          initialValue: choix.containsKey(valeur) ? valeur : choix.keys.first,
          isExpanded: true,
          decoration: InputDecoration(labelText: nom, border: const OutlineInputBorder(), isDense: true),
          items: [for (final c in choix.entries) DropdownMenuItem(value: c.key, child: Text(c.value, overflow: TextOverflow.ellipsis))],
          onChanged: (v) => setState(() => poser(v as T)),
        ),
      );

  Widget _nombre(String cle, String nom, int valeur, int min, int max, ValueChanged<int> poser, {int pas = 1, String aide = ''}) => Padding(
        padding: const EdgeInsets.only(top: 8),
        child: Row(children: [
          Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [Text(nom), if (aide.isNotEmpty) Text(aide, style: Theme.of(context).textTheme.bodySmall)])),
          IconButton(key: Key('$cle-moins'), tooltip: 'Moins', visualDensity: VisualDensity.compact, onPressed: valeur <= min ? null : () => setState(() => poser((valeur - pas).clamp(min, max))), icon: const Icon(Icons.remove, size: 18)),
          SizedBox(width: 48, child: Text('$valeur', textAlign: TextAlign.center)),
          IconButton(key: Key('$cle-plus'), tooltip: 'Plus', visualDensity: VisualDensity.compact, onPressed: valeur >= max ? null : () => setState(() => poser((valeur + pas).clamp(min, max))), icon: const Icon(Icons.add, size: 18)),
        ]),
      );

  /// Après un changement de famille : une force et une cible que les règles acceptent.
  void _ajuster(Json e) {
    final f = widget.mots.familles[e['type']]!, cibles = (f['cibles'] as List).cast<String>();
    if (f['sur'] == true) {
      e['sur'] ??= 'force';
    } else {
      e
        ..remove('sur')
        ..remove('minutes');
    }
    if (!cibles.contains(e['cible'])) e['cible'] = cibles.first;
    e['force'] = (e['force'] as int? ?? 1).clamp(1, widget.mots.forceMax(e));
  }

  Widget _effet(int i) {
    final e = _effets[i], f = widget.mots.familles[e['type']]!, t = Theme.of(context), cibles = (f['cibles'] as List).cast<String>(), max = widget.mots.forceMax(e);
    final porte = widget.objet && _toujours(_n['genre']) && f['sur'] == true;
    final minutes = e['minutes'] as int? ?? 0;
    return Card(
      margin: const EdgeInsets.only(top: 10),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(12, 0, 4, 12),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
            Expanded(
              child: _menu<String>('type-$i', 'Effet ${i + 1}', e['type'] as String, {for (final f in widget.mots.familles.values) f['type'] as String: f['nom'] as String}, (v) {
                e['type'] = v;
                _ajuster(e);
              }),
            ),
            IconButton(tooltip: 'Retirer cet effet', onPressed: () => setState(() => _effets.removeAt(i)), icon: const Icon(Icons.close, size: 18)),
          ]),
          Padding(padding: const EdgeInsets.only(top: 4), child: Text('${f['aide']}', style: t.textTheme.bodySmall)),
          Padding(
            padding: const EdgeInsets.only(right: 8),
            child: Column(children: [
              if (f['sur'] == true)
                _menu<String>('sur-$i', 'Ce qui s\'améliore', e['sur'] as String? ?? 'defense', {for (final s in widget.mots.sur.values) s['id'] as String: s['nom'] as String}, (v) {
                  e['sur'] = v;
                  _ajuster(e);
                }),
              if (max > 1) _nombre('force-$i', 'Force', (e['force'] as int).clamp(1, max), 1, max, (v) => e['force'] = v, aide: 'de 1 à $max'),
              if (f['sur'] == true && !porte)
                _menu<int>('minutes-$i', 'Durée', minutes == 0 ? 60 : minutes, {for (final d in {..._durees, if (minutes > 0) minutes}) d: MotsMagie.duree(d)}, (v) => e['minutes'] = v),
              if (cibles.length > 1 && !porte) _menu<String>('cible-$i', 'Sur qui', e['cible'] as String, {for (final c in cibles) c: widget.mots.cibles[c]!}, (v) => e['cible'] = v),
            ]),
          ),
        ]),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), objet = widget.objet, genre = _n['genre'];
    final bases = genre == 'arme' ? listeDe(widget.theme['armes']) : genre == 'armure' ? listeDe(widget.theme['armures']) : const <Json>[];
    final usages = _n['usages_max'] as int? ?? 0, reserve = _n['reserve_max'] as int? ?? 0, aSort = '${_n['sort'] ?? ''}'.isNotEmpty;
    return AlertDialog(
      title: Text('${widget.ligne['nom']}'.isEmpty ? (objet ? 'Ajouter un objet magique' : 'Ajouter un sort') : '${widget.ligne['nom']}'),
      content: SizedBox(
        width: 480,
        child: SingleChildScrollView(
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
            const SizedBox(height: 6),
            TextField(key: const Key('magie-nom'), controller: _nom, maxLength: objet ? 60 : 40, onChanged: (_) => setState(() {}), textCapitalization: TextCapitalization.sentences, decoration: const InputDecoration(labelText: 'Nom', counterText: '', border: OutlineInputBorder())),
            const SizedBox(height: 10),
            TextField(controller: _description, maxLength: 240, minLines: 1, maxLines: 4, textCapitalization: TextCapitalization.sentences, decoration: const InputDecoration(labelText: 'Ce que l\'on voit (facultatif)', counterText: '', border: OutlineInputBorder())),
            if (!objet) _nombre('niveau', 'Niveau', _n['niveau'] as int, 1, 5, (v) => _n['niveau'] = v, aide: 'Coûte ${widget.mots.cout(_n)} points d\'énergie'),
            if (objet) ...[
              _menu<String>('genre', 'Sorte', '$genre', widget.mots.genres, (v) {
                _n['genre'] = v;
                final l = v == 'arme' ? listeDe(widget.theme['armes']) : v == 'armure' ? listeDe(widget.theme['armures']) : const <Json>[];
                l.isEmpty ? _n.remove('base') : _n['base'] = l.first['id'];
              }),
              if (bases.isNotEmpty) _menu<String>('base', genre == 'arme' ? 'Quelle arme' : 'Quelle armure', '${_n['base']}', {for (final b in bases) b['id'] as String: b['nom'] as String}, (v) => _n['base'] = v),
              _nombre('rang', 'Rang', _n['rang'] as int, 1, 5, (v) => _n['rang'] = v, aide: '1 : près du pays de départ, 5 : au bout du monde'),
              _nombre('prix', 'Prix', _n['prix'] as int, 0, 100000, (v) => _n['prix'] = v, pas: 10),
              _menu<String>('sort', 'Sort qu\'il lance', '${_n['sort'] ?? ''}', {'': 'Aucun', for (final s in widget.sorts) s['id'] as String: s['nom'] as String}, (v) => v.isEmpty ? _n.remove('sort') : _n['sort'] = v),
              _nombre('usages', 'Utilisations', usages, 0, 20, (v) => _n['usages_max'] = v, aide: '0 : sans limite'),
              _nombre('reserve', 'Réserve d\'énergie', reserve, 0, 60, (v) => _n['reserve_max'] = v, aide: '0 : il n\'en a pas besoin'),
              if (usages > 0 || reserve > 0) _menu<String>('recharge', 'Recharge', '${_n['recharge'] ?? 'jamais'}', widget.mots.recharges.map((k, v) => MapEntry(k, v[0].toUpperCase() + v.substring(1))), (v) => _n['recharge'] = v),
            ],
            const SizedBox(height: 8),
            if (objet && genre == 'arme') Text('Une amélioration vaut tant qu\'on porte l\'arme ; les autres effets, à chaque coup qui porte.', style: t.textTheme.bodySmall),
            for (var i = 0; i < _effets.length; i++) _effet(i),
            if (_effets.length < _effetsMax)
              TextButton.icon(
                key: const Key('ajouter-effet'),
                onPressed: () => setState(() {
                  final e = <String, dynamic>{'type': objet ? 'ameliorer' : 'soigner', 'force': 1, 'cible': 'soi'};
                  _ajuster(e);
                  _effets.add(e);
                }),
                icon: const Icon(Icons.add, size: 18),
                label: const Text('Ajouter un effet'),
              ),
          ]),
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: const Text('Annuler')),
        FilledButton(
          key: const Key('valider-magie'),
          onPressed: _nom.text.trim().isEmpty || (_effets.isEmpty && !aSort) ? null : () => Navigator.pop<Json>(context, {..._n, 'nom': _nom.text.trim(), 'description': _description.text.trim(), 'effets': _effets}),
          child: const Text('Enregistrer'),
        ),
      ],
    );
  }
}
