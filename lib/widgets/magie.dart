// La magie à l'écran : lancer un sort, le sac des objets magiques, l'enchanteur, les sorts à apprendre.
import 'dart:convert';

import 'package:material_ui/material_ui.dart';

import '../ia/assistant.dart';
import '../ia/consignes.dart';
import '../jeu.dart';

Json gesteMagie(String geste, [Json suite = const {}]) => {
      'type': 'magie',
      'faire': {'geste': geste, ...suite}
    };

Json? _magie() => Jeu.instance.vue?['magie'] as Json?;
List<Json> _debout() => [for (final h in listeDe(Jeu.instance.vue?['groupe'])) if (h['etat'] == 'debout') h];

/// Une fenêtre qui tient sur un iPad comme sur un téléphone, et qui suit la partie.
class _Fenetre extends StatelessWidget {
  const _Fenetre({required this.titre, required this.enfants, this.sous, this.actions = const []});
  final String titre;
  final String? sous;
  final List<Widget> enfants, actions;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    return Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 580, maxHeight: 760),
        child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 20, 24, 8),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(titre, style: t.textTheme.headlineSmall),
              if (sous != null) Text(sous!, style: t.textTheme.bodyMedium?.copyWith(color: t.colorScheme.onSurfaceVariant)),
            ]),
          ),
          // Une matière sous les lignes, pour que l'appui s'y voie.
          Flexible(child: Material(type: MaterialType.transparency, child: ListView(shrinkWrap: true, padding: const EdgeInsets.symmetric(horizontal: 12), children: enfants))),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 12),
            child: Row(mainAxisAlignment: MainAxisAlignment.end, children: [
              ...actions,
              TextButton(key: const Key('fermer-magie'), onPressed: () => Navigator.pop(context), child: const Text('Fermer')),
            ]),
          ),
        ]),
      ),
    );
  }
}

Widget _titre(BuildContext context, String texte) =>
    Padding(padding: const EdgeInsets.fromLTRB(12, 14, 12, 4), child: Text(texte, style: Theme.of(context).textTheme.titleMedium));

String _majuscule(String s) => s.isEmpty ? s : s[0].toUpperCase() + s.substring(1);

// ---------------------------------------------------------------- les boutons du jeu

/// Ce que la magie permet maintenant, parmi les choix proposés.
class BoutonsMagie extends StatelessWidget {
  const BoutonsMagie({super.key, required this.magie, required this.agir, this.combat = false});
  final Json magie;
  final void Function(Json action)? agir;

  /// En combat, seulement de quoi agir.
  final bool combat;

  static List<Json> _lanceurs(Json m) => [for (final x in listeDe(m['magiciens'])) if (x['peut_agir'] == true && listeDe(x['sorts']).isNotEmpty) x];
  static List<Json> _objets(Json m) => [for (final o in [...listeDe(m['portes']), ...listeDe(m['sac'])]) if (listeDe(o['usages_possibles']).isNotEmpty) o];
  static List<Json> _eleves(Json m) => [for (final x in listeDe(m['magiciens'])) if ((x['a_apprendre'] as int) > 0 && listeDe(x['possibles']).isNotEmpty) x];

  static bool utiles(Json? m, {bool combat = false}) =>
      m != null && (_lanceurs(m).isNotEmpty || _objets(m).isNotEmpty || !combat && (_eleves(m).isNotEmpty || m['enchanteur'] == true || m['a_garder'] != null));

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), lanceurs = _lanceurs(magie), objets = _objets(magie), libre = agir != null;
    final forme = OutlinedButton.styleFrom(padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10), shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)));
    Widget bouton(String cle, IconData icone, String texte, String sous, VoidCallback? faire) => OutlinedButton(
          key: Key(cle),
          style: forme,
          onPressed: libre ? faire : null,
          child: Row(mainAxisSize: MainAxisSize.min, children: [
            Icon(icone, size: 18),
            const SizedBox(width: 8),
            Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [Text(texte), if (sous.isNotEmpty) Text(sous, style: t.textTheme.bodySmall)]),
          ]),
        );
    return Wrap(spacing: 8, runSpacing: 8, children: [
      if (lanceurs.isNotEmpty)
        bouton('lancer-sort', Icons.auto_awesome, 'Lancer un sort', [for (final x in lanceurs) '${x['nom']}, énergie ${x['energie']}/${x['energie_max']}'].join(' ; '), () async {
          final a = await showDialog<Json>(context: context, builder: (_) => ChoisirSort(magiciens: lanceurs));
          if (a != null) agir!(a);
        }),
      if (objets.isNotEmpty)
        bouton('objet-magique', Icons.science_outlined, 'Se servir d\'un objet magique', '', () async {
          final a = await showDialog<Json>(context: context, builder: (_) => ChoisirObjet(objets: objets));
          if (a != null) agir!(a);
        }),
      if (!combat) ...[
        for (final x in _eleves(magie))
          bouton('apprendre-${x['numero']}', Icons.school_outlined, '${x['nom']} peut apprendre ${x['a_apprendre'] == 1 ? 'un sort' : '${x['a_apprendre']} sorts'}', '', () => ouvrirApprentissage(context, x['numero'] as int)),
        if (magie['a_garder'] case final Json s)
          bouton('garder-sort', Icons.bookmark_add_outlined, 'Garder le sort « ${s['nom']} »', '${s['de']} pourra le relancer', () => _garder(context, s)),
        if (magie['enchanteur'] == true) bouton('enchanteur', Icons.storefront_outlined, 'Aller chez l\'enchanteur', 'Objets, leçons, recharges', () => showDialog<void>(context: context, builder: (_) => const EcranEnchanteur())),
      ],
    ]);
  }

  Future<void> _garder(BuildContext context, Json s) async {
    final nom = TextEditingController(text: '${s['nom']}');
    final ok = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: const Text('Garder ce sort'),
        content: SizedBox(
          width: 420,
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text('${s['effet']}. ${s['cout']} points d\'énergie. ${s['de']} le retrouvera dans la liste de ses sorts.'),
            const SizedBox(height: 16),
            TextField(key: const Key('nom-sort'), controller: nom, maxLength: 40, textCapitalization: TextCapitalization.sentences, decoration: const InputDecoration(labelText: 'Son nom', counterText: '', border: OutlineInputBorder())),
          ]),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
          FilledButton(key: const Key('valider-sort'), onPressed: () => Navigator.pop(c, true), child: const Text('Garder')),
        ],
      ),
    );
    if (ok == true) agir!(gesteMagie('garder', {'nom': nom.text.trim()}));
  }
}

/// Une cible à toucher, avec les chances de réussir.
Widget _cible(BuildContext context, int i, Json c, VoidCallback choisir) => ListTile(
      key: Key('cible-$i'),
      title: Text('${c['nom']}'.isEmpty ? 'Lancer' : '${c['nom']}'),
      trailing: c['chance'] == null ? null : Text('${c['chance']} %'),
      onTap: choisir,
    );

/// D'abord les sorts que l'on connaît et pour lesquels on a l'énergie ; puis, s'il le faut, la cible.
class ChoisirSort extends StatefulWidget {
  const ChoisirSort({super.key, required this.magiciens});
  final List<Json> magiciens;
  @override
  State<ChoisirSort> createState() => _ChoisirSortState();
}

class _ChoisirSortState extends State<ChoisirSort> {
  late Json _qui = widget.magiciens.first;
  Json? _sort;

  void _lancer(Json sort, Json cible) => Navigator.pop(context, gesteMagie('lancer', {'personnage': _qui['numero'], 'sort': sort['id'], 'vise': cible['vise']}));

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), sort = _sort;
    if (sort != null) {
      return _Fenetre(
        titre: '${sort['nom']}',
        sous: 'Sur qui, ou vers quoi ?',
        actions: [TextButton(onPressed: () => setState(() => _sort = null), child: const Text('Retour'))],
        enfants: [for (final (i, c) in listeDe(sort['cibles']).indexed) _cible(context, i, c, () => _lancer(sort, c))],
      );
    }
    final tous = listeDe(_qui['sorts']), possibles = [for (final s in tous) if (s['raison'] == '') s], autres = [for (final s in tous) if (s['raison'] != '') s];
    Widget ligne(Json s) {
      final cibles = listeDe(s['cibles']), possible = s['raison'] == '';
      return ListTile(
        key: Key('sort-${s['id']}'),
        enabled: possible,
        title: Text('${s['nom']}'),
        subtitle: Text([_majuscule('${s['effet']}'), if (!possible) '${s['raison']}.'].join('\n')),
        trailing: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.end, children: [
          Text('${s['cout']} énergie', style: t.textTheme.labelLarge),
          if (cibles.length == 1 && cibles.first['chance'] != null) Text('${cibles.first['chance']} %', style: t.textTheme.bodySmall),
        ]),
        // Une seule cible possible, et sans nom : rien à demander.
        onTap: !possible ? null : () => cibles.length == 1 && cibles.first['nom'] == '' ? _lancer(s, cibles.first) : setState(() => _sort = s),
      );
    }

    return _Fenetre(
      titre: 'Lancer un sort',
      sous: '${_qui['nom']} : énergie ${_qui['energie']} sur ${_qui['energie_max']}',
      enfants: [
        if (widget.magiciens.length > 1)
          Padding(
            padding: const EdgeInsets.all(8),
            child: Wrap(spacing: 8, children: [for (final x in widget.magiciens) ChoiceChip(label: Text('${x['nom']}'), selected: x['numero'] == _qui['numero'], onSelected: (_) => setState(() => _qui = x))]),
          ),
        if (possibles.isEmpty) const Padding(padding: EdgeInsets.all(12), child: Text('Aucun sort possible en ce moment.')),
        for (final s in possibles) ligne(s),
        if (autres.isNotEmpty)
          ExpansionTile(
            key: const Key('autres-sorts'),
            shape: const Border(),
            initiallyExpanded: possibles.isEmpty,
            title: Text('Pas possibles maintenant (${autres.length})', style: t.textTheme.bodyMedium),
            children: [for (final s in autres) ligne(s)],
          ),
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
          child: Text('Vous pouvez aussi écrire un sort de votre invention dans « Que faites-vous ? » : l\'IA le comprendra.', style: t.textTheme.bodySmall),
        ),
      ],
    );
  }
}

/// Un objet, puis celui qui s'en sert, puis la cible : on ne demande que ce qui laisse un choix.
class ChoisirObjet extends StatefulWidget {
  const ChoisirObjet({super.key, required this.objets});
  final List<Json> objets;
  @override
  State<ChoisirObjet> createState() => _ChoisirObjetState();
}

class _ChoisirObjetState extends State<ChoisirObjet> {
  late Json? _objet = widget.objets.length == 1 ? widget.objets.first : null;
  Json? _qui;

  void _prendre(Json objet, Json qui) {
    final cibles = listeDe(qui['cibles']);
    void faire(Object vise) => Navigator.pop(context, gesteMagie('utiliser', {'personnage': qui['personnage'], 'objet': objet['n'], 'vise': vise}));
    if (cibles.isEmpty) return faire({'type': 'rien'});
    if (cibles.length == 1 && cibles.first['nom'] == '') return faire(cibles.first['vise'] as Object);
    setState(() {
      _objet = objet;
      _qui = qui;
    });
  }

  @override
  Widget build(BuildContext context) {
    final objet = _objet, qui = _qui;
    final retour = [if (widget.objets.length > 1 && objet != null) TextButton(onPressed: () => setState(() => _objet = _qui = null), child: const Text('Retour'))];
    if (objet != null && qui != null) {
      return _Fenetre(titre: '${objet['nom']}', sous: 'Sur qui, ou vers quoi ?', actions: retour, enfants: [
        for (final (i, c) in listeDe(qui['cibles']).indexed)
          _cible(context, i, c, () => Navigator.pop(context, gesteMagie('utiliser', {'personnage': qui['personnage'], 'objet': objet['n'], 'vise': c['vise']}))),
      ]);
    }
    if (objet != null) {
      return _Fenetre(titre: '${objet['nom']}', sous: '${objet['effet']}', actions: retour, enfants: [
        for (final q in listeDe(objet['usages_possibles'])) ListTile(key: Key('par-${q['personnage']}'), title: Text('${q['nom']} s\'en sert'), onTap: () => _prendre(objet, q)),
      ]);
    }
    return _Fenetre(titre: 'Se servir d\'un objet magique', enfants: [
      for (final o in widget.objets)
        ListTile(
          key: Key('objet-${o['n']}'),
          leading: Icon(iconeObjet('${o['genre']}')),
          title: Text('${o['nom']}'),
          subtitle: Text('${o['effet']}'),
          onTap: () {
            final l = listeDe(o['usages_possibles']);
            l.length == 1 ? _prendre(o, l.first) : setState(() => _objet = o);
          },
        ),
    ]);
  }
}

IconData iconeObjet(String genre) => switch (genre) {
      'arme' => Icons.colorize,
      'armure' => Icons.shield_outlined,
      'bijou' => Icons.diamond_outlined,
      'fiole' => Icons.science_outlined,
      'parchemin' => Icons.description_outlined,
      'baton' => Icons.auto_fix_high,
      _ => Icons.category_outlined,
    };

// ---------------------------------------------------------------- les fenêtres qui restent ouvertes

/// Joue un geste sans fermer la fenêtre, et montre l'erreur sur place.
mixin _Gestes<T extends StatefulWidget> on State<T> {
  String? erreur;

  Future<void> faire(String geste, [Json suite = const {}]) async {
    final e = await Jeu.instance.agir(gesteMagie(geste, suite));
    if (mounted) setState(() => erreur = e);
  }

  Widget get ligneErreur => erreur == null
      ? const SizedBox.shrink()
      : Padding(padding: const EdgeInsets.all(12), child: Text(erreur!, style: TextStyle(color: Theme.of(context).colorScheme.error)));

  /// Un bouton, ou un menu quand plusieurs personnages peuvent le faire.
  Widget parQui(String cle, String texte, List<(int, String)> qui, void Function(int) choisi) {
    final occupe = Jeu.instance.occupe;
    if (qui.length == 1) return TextButton(key: Key(cle), onPressed: occupe ? null : () => choisi(qui.first.$1), child: Text('$texte (${qui.first.$2})'));
    return PopupMenuButton<int>(
      key: Key(cle),
      enabled: !occupe,
      tooltip: 'Choisir qui le fait',
      onSelected: choisi,
      itemBuilder: (_) => [for (final q in qui) PopupMenuItem(value: q.$1, child: Text(q.$2))],
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          Text(texte, style: Theme.of(context).textTheme.labelLarge?.copyWith(color: Theme.of(context).colorScheme.primary)),
          const Icon(Icons.arrow_drop_down),
        ]),
      ),
    );
  }
}

/// Le sac du groupe et ce que chacun porte.
class EcranSac extends StatefulWidget {
  const EcranSac({super.key});
  @override
  State<EcranSac> createState() => _EcranSacState();
}

class _EcranSacState extends State<EcranSac> with _Gestes {
  List<(int, String)> _gens(Object? l) => [for (final q in listeDe(l)) (q['personnage'] as int, q['chance'] == null ? '${q['nom']}' : '${q['nom']}, ${q['chance']} %')];

  Widget _objet(BuildContext context, Json o) {
    final n = o['n'] as int, t = Theme.of(context), calme = Jeu.instance.vue!['combat'] == null && !Jeu.instance.occupe, connu = o['connu'] == true;
    final porteur = o['porteur'] as int?;
    final savants = _gens(o['savants']), eleves = _gens(o['eleves']), verseurs = _gens(o['verseurs']);
    final porteurs = [for (final h in _debout()) if (h['numero'] != porteur) (h['numero'] as int, '${h['nom']}')];
    return Card(
      key: Key('objet-$n'),
      margin: const EdgeInsets.symmetric(vertical: 4, horizontal: 4),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(12, 10, 8, 4),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
            Icon(iconeObjet('${o['genre']}'), size: 20, color: t.colorScheme.primary),
            const SizedBox(width: 10),
            Expanded(child: Text('${o['nom']}', style: t.textTheme.titleSmall)),
            if (connu) IconButton(key: Key('nommer-$n'), tooltip: 'Changer son nom et son histoire', visualDensity: VisualDensity.compact, onPressed: calme ? () => _nommer(o) : null, icon: const Icon(Icons.edit_outlined, size: 18)),
          ]),
          Text([o['sorte'], if (o['base'] != null) o['base']].join(' : '), style: t.textTheme.bodySmall),
          if ('${o['description']}'.isNotEmpty) Padding(padding: const EdgeInsets.only(top: 4), child: Text('${o['description']}', style: t.textTheme.bodyMedium?.copyWith(fontStyle: FontStyle.italic))),
          Padding(padding: const EdgeInsets.only(top: 4), child: Text('${o['effet']}')),
          Wrap(crossAxisAlignment: WrapCrossAlignment.center, children: [
            if (listeDe(o['usages_possibles']).isNotEmpty)
              TextButton(
                key: Key('utiliser-$n'),
                onPressed: Jeu.instance.occupe
                    ? null
                    : () async {
                        final a = await showDialog<Json>(context: context, builder: (_) => ChoisirObjet(objets: [o]));
                        if (a == null || !context.mounted) return;
                        final messager = ScaffoldMessenger.of(context);
                        Navigator.pop(context); // La suite se lit dans le récit.
                        final e = await Jeu.instance.agir(a);
                        if (e != null) messager.showSnackBar(SnackBar(content: Text(e)));
                      },
                child: Text(connu ? 'S\'en servir' : 'L\'essayer'),
              ),
            if (calme) ...[
              if (o['se_porte'] == true && porteurs.isNotEmpty) parQui('porter-$n', porteur == null ? 'Porter' : 'Donner', porteurs, (q) => faire('equiper', {'personnage': q, 'objet': n})),
              if (porteur != null) TextButton(key: Key('ranger-$n'), onPressed: () => faire('ranger', {'personnage': porteur, 'objet': n}), child: const Text('Ranger dans le sac')),
              if (savants.isNotEmpty) parQui('etudier-$n', 'Étudier, une heure', savants, (q) => faire('etudier', {'personnage': q, 'objet': n})),
              if (eleves.isNotEmpty) parQui('recopier-$n', 'Apprendre ce sort', eleves, (q) => faire('recopier', {'personnage': q, 'objet': n})),
              if (verseurs.isNotEmpty) parQui('verser-$n', 'Y verser son énergie', verseurs, (q) => faire('verser', {'personnage': q, 'objet': n})),
              if (porteur == null)
                TextButton(
                  key: Key('jeter-$n'),
                  onPressed: () async {
                    final ok = await showDialog<bool>(
                      context: context,
                      builder: (c) => AlertDialog(
                        title: const Text('Laisser cet objet ici ?'),
                        content: Text('${o['nom']} sera perdu pour de bon.'),
                        actions: [TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')), FilledButton(onPressed: () => Navigator.pop(c, true), child: const Text('Le laisser'))],
                      ),
                    );
                    if (ok == true) await faire('jeter', {'objet': n});
                  },
                  child: const Text('Laisser'),
                ),
            ],
          ]),
        ]),
      ),
    );
  }

  Future<void> _nommer(Json o) async {
    final a = await showDialog<Json>(context: context, builder: (_) => _NommerObjet(objet: o));
    if (a != null) await faire('nommer', {'objet': o['n'], ...a});
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Jeu.instance,
        builder: (context, _) {
          final m = _magie() ?? const {}, sac = listeDe(m['sac']), portes = listeDe(m['portes']), groupe = listeDe(Jeu.instance.vue!['groupe']);
          return _Fenetre(titre: 'Objets magiques', enfants: [
            ligneErreur,
            if (sac.isEmpty && portes.isEmpty)
              const Padding(
                padding: EdgeInsets.all(12),
                child: Text('Rien encore. Les trésors des donjons, leurs gardiens, les quêtes difficiles et les enchanteurs des villes en procurent. Plus on est loin du pays de départ, plus ils sont puissants.'),
              ),
            for (final (i, h) in groupe.indexed)
              if (portes.any((o) => o['porteur'] == i)) ...[_titre(context, 'Sur ${h['nom']}'), for (final o in portes) if (o['porteur'] == i) _objet(context, o)],
            if (sac.isNotEmpty) ...[_titre(context, 'Dans le sac'), for (final o in sac) _objet(context, o)],
          ]);
        },
      );
}

/// Le nom et l'histoire d'un objet, écrits par le joueur ou inventés par l'IA.
class _NommerObjet extends StatefulWidget {
  const _NommerObjet({required this.objet});
  final Json objet;
  @override
  State<_NommerObjet> createState() => _NommerObjetState();
}

class _NommerObjetState extends State<_NommerObjet> {
  late final _nom = TextEditingController(text: '${widget.objet['nom']}'), _description = TextEditingController(text: '${widget.objet['description']}');
  final _idee = TextEditingController();
  bool _cherche = false;
  String? _erreur;

  @override
  void dispose() {
    for (final c in [_nom, _description, _idee]) {
      c.dispose();
    }
    super.dispose();
  }

  Future<void> _inventer() async {
    setState(() {
      _cherche = true;
      _erreur = null;
    });
    try {
      await ConsignesIa.instance.relire();
      final vue = Jeu.instance.vue!, theme = Jeu.themes().firstWhere((t) => t['id'] == vue['theme_id']);
      final r = await AssistantIa.instance.completer(
        ConsignesIa.messages('nommer_objet', {
          'univers': '${theme['nom']}. ${theme['description']}',
          'sorte': '${widget.objet['sorte']}',
          'effet': '${widget.objet['effet']}',
          'nom': '${widget.objet['nom']}',
          'groupe': [for (final h in _debout()) '${h['nom']}'].join(', '),
          'idee': _idee.text.trim(),
        }),
        maxJetons: 250,
      );
      final j = jsonDecode(r.substring(r.indexOf('{'), r.lastIndexOf('}') + 1)) as Json;
      if ('${j['nom'] ?? ''}'.trim().isEmpty) throw const FormatException();
      if (mounted) {
        _nom.text = '${j['nom']}'.trim();
        _description.text = '${j['description'] ?? ''}'.trim();
      }
    } on IaException catch (e) {
      _erreur = e.message;
    } catch (_) {
      _erreur = "L'IA n'a rien proposé d'utilisable. Réessayez.";
    } finally {
      if (mounted) setState(() => _cherche = false);
    }
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
        title: const Text('Nommer cet objet'),
        content: SizedBox(
          width: 460,
          child: SingleChildScrollView(
            child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text('${widget.objet['effet']}', style: Theme.of(context).textTheme.bodySmall),
              const SizedBox(height: 12),
              TextField(key: const Key('nom-objet'), controller: _nom, maxLength: 60, textCapitalization: TextCapitalization.sentences, onChanged: (_) => setState(() {}), decoration: const InputDecoration(labelText: 'Nom', counterText: '', border: OutlineInputBorder())),
              const SizedBox(height: 12),
              TextField(controller: _description, maxLength: 240, minLines: 2, maxLines: 5, textCapitalization: TextCapitalization.sentences, decoration: const InputDecoration(labelText: 'Ce que l\'on raconte de lui', border: OutlineInputBorder())),
              if (Jeu.instance.iaPrete) ...[
                const SizedBox(height: 8),
                TextField(controller: _idee, textCapitalization: TextCapitalization.sentences, decoration: const InputDecoration(labelText: 'Une idée pour l\'IA (facultatif)', border: OutlineInputBorder())),
                const SizedBox(height: 8),
                FilledButton.tonalIcon(
                  onPressed: _cherche ? null : _inventer,
                  icon: _cherche ? const SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2)) : const Icon(Icons.auto_awesome, size: 18),
                  label: Text(_cherche ? "L'IA réfléchit…" : "Inventer avec l'IA"),
                ),
              ],
              if (_erreur != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(_erreur!, style: TextStyle(color: Theme.of(context).colorScheme.error))),
            ]),
          ),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: const Text('Annuler')),
          FilledButton(key: const Key('valider-nom'), onPressed: _cherche || _nom.text.trim().isEmpty ? null : () => Navigator.pop<Json>(context, {'nom': _nom.text, 'description': _description.text}), child: const Text('Enregistrer')),
        ],
      );
}

/// L'enchanteur d'une ville : ce qu'il vend, ce qu'on lui confie, ce qu'il enseigne.
class EcranEnchanteur extends StatefulWidget {
  const EcranEnchanteur({super.key});
  @override
  State<EcranEnchanteur> createState() => _EcranEnchanteurState();
}

class _EcranEnchanteurState extends State<EcranEnchanteur> with _Gestes {
  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Jeu.instance,
        builder: (context, _) {
          final vue = Jeu.instance.vue!, m = _magie() ?? const {}, or = vue['or'] as int, monnaie = vue['monnaie'], occupe = Jeu.instance.occupe;
          final etal = listeDe(m['etal']), objets = [...listeDe(m['portes']), ...listeDe(m['sac'])], eleves = [for (final x in listeDe(m['magiciens'])) if (listeDe(x['lecons']).isNotEmpty) x];
          Widget payer(String cle, String texte, int prix, VoidCallback faire, {bool fort = false}) {
            final action = occupe || prix > or ? null : faire, contenu = Text('$texte, $prix $monnaie');
            return fort ? FilledButton.tonal(key: Key(cle), onPressed: action, child: contenu) : TextButton(key: Key(cle), onPressed: action, child: contenu);
          }

          return _Fenetre(titre: 'L\'enchanteur', sous: 'Vous avez $or $monnaie.', enfants: [
            ligneErreur,
            _titre(context, 'À vendre cette semaine'),
            if (etal.isEmpty) const Padding(padding: EdgeInsets.all(12), child: Text('Son étal est vide.')),
            for (final o in etal)
              ListTile(
                leading: Icon(iconeObjet('${o['genre']}')),
                title: Text('${o['nom']}'),
                subtitle: Text([o['effet'], if ('${o['description']}'.isNotEmpty) o['description']].join('\n')),
                trailing: payer('acheter-${o['numero']}', 'Acheter', o['prix'] as int, () => faire('acheter', {'numero': o['numero']}), fort: true),
              ),
            if (objets.isNotEmpty) _titre(context, 'Vos objets'),
            for (final o in objets)
              ListTile(
                leading: Icon(iconeObjet('${o['genre']}')),
                title: Text('${o['nom']}'),
                subtitle: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text('${o['effet']}'),
                  Wrap(children: [
                    if (o['expertise'] != null) payer('expertiser-${o['n']}', 'Savoir ce qu\'il fait', o['expertise'] as int, () => faire('expertiser', {'objet': o['n']})),
                    if (o['recharge_prix'] != null) payer('recharger-${o['n']}', 'Recharger', o['recharge_prix'] as int, () => faire('recharger', {'objet': o['n']})),
                    if (o['vente'] != null) TextButton(key: Key('vendre-${o['n']}'), onPressed: occupe ? null : () => faire('vendre', {'objet': o['n']}), child: Text('Vendre ${o['vente']} $monnaie')),
                  ]),
                ]),
              ),
            for (final x in eleves) ...[
              _titre(context, 'Leçons pour ${x['nom']}'),
              for (final s in listeDe(x['lecons']))
                ListTile(
                  title: Text('${s['nom']}, niveau ${s['niveau']}'),
                  subtitle: Text('${s['effet']}'),
                  trailing: payer('lecon-${x['numero']}-${s['id']}', 'Apprendre', s['prix'] as int, () => faire('lecon', {'personnage': x['numero'], 'sort': s['id']}), fort: true),
                ),
            ],
          ]);
        },
      );
}

/// Choisir les sorts auxquels le niveau d'un magicien donne droit.
Future<void> ouvrirApprentissage(BuildContext context, int numero) => showDialog<void>(context: context, builder: (_) => EcranApprentissage(numero: numero));

class EcranApprentissage extends StatefulWidget {
  const EcranApprentissage({super.key, required this.numero});
  final int numero;
  @override
  State<EcranApprentissage> createState() => _EcranApprentissageState();
}

class _EcranApprentissageState extends State<EcranApprentissage> with _Gestes {
  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Jeu.instance,
        builder: (context, _) {
          final x = listeDe(_magie()?['magiciens']).where((x) => x['numero'] == widget.numero).firstOrNull, n = x?['a_apprendre'] as int? ?? 0;
          return _Fenetre(
            titre: 'Apprendre un sort',
            sous: x == null ? null : n == 0 ? '${x['nom']} a choisi tous ses sorts.' : '${x['nom']} peut encore en choisir $n.',
            enfants: [
              ligneErreur,
              for (final s in listeDe(x?['possibles']))
                ListTile(
                  key: Key('choisir-${s['id']}'),
                  title: Text('${s['nom']}, niveau ${s['niveau']}'),
                  subtitle: Text('${s['effet']}\n${s['description']}'),
                  trailing: Text('${s['cout']} énergie'),
                  onTap: Jeu.instance.occupe ? null : () => faire('apprendre', {'personnage': widget.numero, 'sort': s['id']}),
                ),
            ],
          );
        },
      );
}
