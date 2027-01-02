// Nouvelle partie : thème, tonalité, difficulté, puis le groupe.
import 'dart:math';
import '../widgets/image_partie.dart' show Portrait;
import '../widgets/visages.dart';
import '../widgets/apparence.dart';
import '../widgets/choix_monde.dart';

import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../magie.dart';
import '../regles.dart';
import '../reglages.dart';
import 'regles_jeu.dart';

const _caracs = <String, String>{
  'force': 'Force',
  'agilite': 'Agilité',
  'constitution': 'Constitution',
  'intelligence': 'Intelligence',
  'volonte': 'Volonté',
  'charisme': 'Charisme',
};
const _totalCaracs = 33;
const _totalCompetences = 8;
const _rangs = ['jamais appris', 'novice', 'apprenti', 'compétent'];

const _genres = <String, String>{'feminin': 'Féminin', 'masculin': 'Masculin', 'non_precise': 'Non précisé'};

const autreRace = '';

class _Heros {
  _Heros(this.archetype, String nom, this.genre) : nom = TextEditingController(text: nom) {
    reprendre(archetype);
  }
  Json archetype;
  final TextEditingController nom;
  final description = TextEditingController();
  String genre;

  /// Identifiant d'une race, ou [autreRace] : son nom et sa description sont alors écrits par le joueur.
  String race = 'humain';
  final raceNom = TextEditingController();
  final raceDescription = TextEditingController();

  /// L'apparence réglée à la main, et celle que l'IA a remplie avec la description.
  Traits traits = {}, traitsIa = {};
  Traits get vus {
    final t = traitsDecrits(description.text, main: traits, ia: traitsIa);
    final porte = const {'robe': 'tissu', 'cuir': 'cuir', 'mailles': 'mailles', 'plates': 'plaques'}[archetype['armure']];
    return {'tenue': ?porte, ...t};
  }
  late Map<String, int> caracs;
  late Map<String, int> competences;

  /// Les sorts choisis par le joueur, par leur identifiant. Ceux qui manquent sont pris par le jeu.
  Set<String> sorts = {};

  void reprendre(Json a) {
    archetype = a;
    caracs = (a['caracs'] as Map).cast<String, int>().map(MapEntry.new);
    competences = (a['competences'] as Map).cast<String, int>().map(MapEntry.new);
  }

  int get resteCaracs => _totalCaracs - caracs.values.fold(0, (a, b) => a + b);
  int get resteCompetences => _totalCompetences - competences.values.fold(0, (a, b) => a + b);

  /// Le personnage proposé par l'IA, déjà ramené dans les règles.
  void lire(Json f, List<Json> archetypes, List<Json> races) {
    reprendre(archetypes.firstWhere((a) => a['id'] == f['archetype']));
    nom.text = f['nom'] as String;
    description.text = f['description'] as String;
    genre = f['genre'] as String;
    traits = traitsDe(f['traits']);
    traitsIa = traitsDe(f['traits_ia']);
    final lue = f['race'] as String? ?? '';
    race = races.any((r) => r['id'] == lue) ? lue : autreRace;
    if (race == autreRace) raceNom.text = lue;
    caracs = (f['caracs'] as Map).cast<String, int>().map(MapEntry.new);
    competences = (f['competences'] as Map).cast<String, int>().map(MapEntry.new);
  }

  void fermer() {
    nom.dispose();
    description.dispose();
    raceNom.dispose();
    raceDescription.dispose();
  }

  Json versJson() => {
        'nom': nom.text,
        'genre': genre,
        'race': race == autreRace ? raceNom.text.trim() : race,
        if (race == autreRace) 'race_description': raceDescription.text,
        'description': description.text,
        'traits': traits,
        'traits_ia': traitsIa,
        'archetype': archetype['id'],
        'caracs': caracs,
        'sorts': sorts.toList(),
        'competences': {for (final e in competences.entries) if (e.value > 0) e.key: e.value},
      };
}

class EcranCreation extends StatefulWidget {
  const EcranCreation({super.key});
  @override
  State<EcranCreation> createState() => _EcranCreationState();
}

class _EcranCreationState extends State<EcranCreation> {
  final _themes = Jeu.themes();
  late final Json _theme = _themes.first;
  final _titre = TextEditingController(text: 'Ma première aventure');
  final _debut = TextEditingController();
  String _tonalite = 'serieuse';
  ReglesJeu _regles = ReglesJeu.depuisJson(Reglages.instance.reglesDefaut).copie();
  int _numero = numeroAuHasard();
  bool _mort = true;
  String _monde = 'continents';
  final _groupe = <_Heros>[];
  bool _envoi = false;
  bool _cherche = false;
  List<String> _debuts = const [];

  List<Json> get _archetypes => listeDe(_theme['archetypes']);
  List<Json> get _races => listeDe(_theme['races']);

  @override
  void initState() {
    super.initState();
    for (final i in const [0, 2, 3]) {
      _ajouter(_archetypes[i]);
    }
  }

  @override
  void dispose() {
    _titre.dispose();
    _debut.dispose();
    for (final h in _groupe) {
      h.fermer();
    }
    super.dispose();
  }

  void _ajouter([Json? a]) {
    final pris = _groupe.map((h) => h.nom.text).toSet();
    final libres = (_theme['prenoms'] as List).cast<String>().where((p) => !pris.contains(p)).toList();
    final nom = libres[Random().nextInt(libres.length)];
    final feminin = (_theme['prenoms_feminins'] as List).contains(nom);
    _groupe.add(_Heros(a ?? _archetypes[_groupe.length % _archetypes.length], nom, feminin ? 'feminin' : 'masculin'));
  }

  Json _options() => {
        'titre': _titre.text,
        'theme': _theme['id'],
        'tonalite': _tonalite,
        'difficulte': _regles.difficulte,
        'regles': _regles.regles,
        'mort_definitive': _mort && _tonalite != 'cosy',
        'type_monde': _monde,
        'debut': _debut.text,
        'groupe': [for (final h in _groupe) h.versJson()],
      };

  Future<void> _proposer() async {
    setState(() => _cherche = true);
    try {
      // Un début déjà choisi dans la liste n'est pas une idée à suivre.
      final l = await Jeu.debuts(_options(), _debuts.contains(_debut.text) ? '' : _debut.text);
      if (mounted) setState(() => _debuts = l);
    } catch (e) {
      if (mounted) montrerErreur(context, '$e');
    } finally {
      if (mounted) setState(() => _cherche = false);
    }
  }

  int? _invente;

  /// L'IA crée le personnage [i], ou complète ce que le joueur a commencé.
  Future<void> _inventer(int i) async {
    final h = _groupe[i], o = _options();
    final demande = await _demanderIdee(context, h);
    if (demande == null || !mounted) return;
    if (!demande.garder) (o['groupe'] as List)[i] = {'nom': '', 'archetype': ''};
    setState(() => _invente = i);
    try {
      final f = await Jeu.personnage(o, i, demande.idee);
      if (mounted) setState(() => h.lire(f, _archetypes, _races));
    } catch (e) {
      if (mounted) montrerErreur(context, '$e');
    } finally {
      if (mounted) setState(() => _invente = null);
    }
  }

  Future<void> _commencer() async {
    setState(() => _envoi = true);
    final erreur = await Jeu.instance.creer(_options(), _numero);
    if (!mounted) return;
    setState(() => _envoi = false);
    if (erreur != null) return montrerErreur(context, erreur);
    Navigator.of(context).pop(true);
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    Widget titre(String s) => Padding(padding: const EdgeInsets.only(top: 28, bottom: 10), child: Text(s, style: t.textTheme.titleLarge));
    final cosy = _tonalite == 'cosy';
    return Scaffold(
      appBar: AppBar(title: const Text('Nouvelle partie')),
      bottomNavigationBar: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Center(
            heightFactor: 1,
            child: FilledButton(
              key: const Key('commencer'),
              onPressed: _envoi ? null : _commencer,
              child: const Text('Commencer l\'aventure'),
            ),
          ),
        ),
      ),
      body: SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 16),
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 860),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                TextField(controller: _titre, decoration: const InputDecoration(labelText: 'Titre de la partie', border: OutlineInputBorder())),
                titre('Thème'),
                Text('${_theme['nom']} : ${_theme['description']}'),
                titre('Monde'),
                ChoixMonde(valeur: _monde, choisir: (v) => setState(() => _monde = v)),
                const SizedBox(height: 14),
                LayoutBuilder(
                  builder: (context, c) => SizedBox(
                    width: min(c.maxWidth, 700),
                    child: ApercuRegles(regles: _regles, numero: _numero, typeMonde: _monde, choisir: (n) => setState(() => _numero = n), large: false, donjon: false),
                  ),
                ),
                titre('Tonalité'),
                Wrap(spacing: 8, runSpacing: 8, children: [
                  for (final e in tonalites.entries)
                    ChoiceChip(label: Text(e.value), selected: _tonalite == e.key, onSelected: (_) => setState(() => _tonalite = e.key)),
                ]),
                titre('Difficulté'),
                ChoixDifficulte(regles: _regles, changer: (r) => setState(() => _regles = r)),
                const SizedBox(height: 8),
                OutlinedButton.icon(
                  key: const Key('regles-creation'),
                  onPressed: () async {
                    final choisi = await Navigator.of(context).push(MaterialPageRoute<(ReglesJeu, int)>(builder: (_) => PageRegles(regles: _regles, numero: _numero, typeMonde: _monde)));
                    if (choisi != null && mounted) {
                      setState(() {
                        _regles = choisi.$1;
                        _numero = choisi.$2;
                      });
                    }
                  },
                  icon: const Icon(Icons.rule),
                  label: const Text('Changer les règles du jeu'),
                ),
                const SizedBox(height: 8),
                SwitchListTile(
                  contentPadding: EdgeInsets.zero,
                  title: const Text('Mort définitive'),
                  subtitle: Text(cosy
                      ? 'En tonalité cosy, personne ne meurt.'
                      : _mort
                          ? 'Un personnage tombé peut ne jamais se relever.'
                          : 'Un personnage tombé se relève toujours, affaibli.'),
                  value: _mort && !cosy,
                  onChanged: cosy ? null : (v) => setState(() => _mort = v),
                ),
                titre('Début de l\'histoire (facultatif)'),
                TextField(
                  controller: _debut,
                  minLines: 2,
                  maxLines: 6,
                  decoration: const InputDecoration(hintText: 'Qui êtes-vous, et pourquoi êtes-vous sur la route ?', border: OutlineInputBorder()),
                ),
                if (Jeu.instance.iaPrete) ...[
                  const SizedBox(height: 8),
                  Row(children: [
                    TextButton.icon(
                      onPressed: _cherche ? null : _proposer,
                      icon: const Icon(Icons.auto_stories_outlined),
                      label: Text(_debuts.isEmpty ? "Demander trois débuts à l'IA" : "Trois autres débuts"),
                    ),
                    if (_cherche) const SizedBox(width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2)),
                  ]),
                  for (final d in _debuts)
                    Card(
                      clipBehavior: Clip.antiAlias,
                      color: _debut.text == d ? t.colorScheme.primaryContainer : null,
                      child: InkWell(onTap: () => setState(() => _debut.text = d), child: Padding(padding: const EdgeInsets.all(14), child: Text(d))),
                    ),
                ],
                titre('Votre groupe'),
                for (final (i, h) in _groupe.indexed)
                  _CarteHeros(
                    key: ObjectKey(h),
                    heros: h,
                    archetypes: _archetypes,
                    races: _races,
                    competences: (_theme['competences'] as Map).cast<String, String>(),
                    theme: _theme,
                    regles: _regles.regles,
                    changer: () => setState(() {}),
                    accorder: (n) => h.genre == 'feminin' ? (_theme['feminins'] as Map)[n] as String? ?? n : n,
                    inventer: Jeu.instance.iaPrete ? () => _inventer(i) : null,
                    enCours: _invente == i,
                    occupe: _invente != null || _cherche,
                    retirer: _groupe.length == 1 || _invente != null ? null : () => setState(() => _groupe.removeAt(i)),
                  ),
                if (_groupe.length < 4)
                  TextButton.icon(onPressed: () => setState(_ajouter), icon: const Icon(Icons.person_add_alt), label: const Text('Ajouter un personnage')),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _CarteHeros extends StatelessWidget {
  const _CarteHeros({super.key, required this.heros, required this.archetypes, required this.races, required this.competences, required this.theme, required this.regles, required this.changer, required this.accorder, this.inventer, this.enCours = false, this.occupe = false, this.retirer});
  final String Function(String nom) accorder;
  final VoidCallback? inventer;
  final bool enCours, occupe;
  final _Heros heros;
  final List<Json> archetypes, races;
  final Map<String, String> competences;

  /// Le thème et les règles de cette aventure : les sorts que l'on peut apprendre.
  final Json theme, regles;
  final VoidCallback changer;
  final VoidCallback? retirer;

  Widget _reglette(String nom, int valeur, String affiche, {required bool moins, required bool plus, required void Function(int) sur}) => SizedBox(
        width: 250,
        child: Row(children: [
          Expanded(child: Text(nom, overflow: TextOverflow.ellipsis)),
          IconButton(tooltip: 'Moins', visualDensity: VisualDensity.compact, icon: const Icon(Icons.remove, size: 18), onPressed: moins ? () => sur(valeur - 1) : null),
          SizedBox(width: 22, child: Text(affiche, textAlign: TextAlign.center)),
          IconButton(tooltip: 'Plus', visualDensity: VisualDensity.compact, icon: const Icon(Icons.add, size: 18), onPressed: plus ? () => sur(valeur + 1) : null),
        ]),
      );

  /// Un magicien choisit deux sorts par niveau de magie.
  Widget _choixSorts(BuildContext context) {
    final h = heros, t = Theme.of(context), niveau = h.competences['pouvoir'] ?? 0, droit = 2 * niveau;
    final mots = MotsMagie(theme), possibles = [for (final s in sortsDuTheme(theme, regles)) if ((s['niveau'] as int) <= niveau) s];
    h.sorts.removeWhere((id) => !possibles.any((s) => s['id'] == id));
    while (h.sorts.length > droit) {
      h.sorts.remove(h.sorts.last);
    }
    final reste = droit - h.sorts.length;
    return ExpansionTile(
      key: const Key('sorts-depart'),
      tilePadding: EdgeInsets.zero,
      childrenPadding: const EdgeInsets.only(bottom: 8),
      shape: const Border(),
      title: const Text('Choisir ses premiers sorts'),
      subtitle: Text(reste == droit ? '$droit sorts, pris par le jeu si vous ne choisissez pas' : reste > 0 ? 'Encore $reste, sinon le jeu les choisit' : [for (final s in possibles) if (h.sorts.contains(s['id'])) s['nom']].join(', '), style: t.textTheme.bodySmall),
      children: [
        for (final s in possibles)
          CheckboxListTile(
            key: Key('depart-${s['id']}'),
            contentPadding: EdgeInsets.zero,
            dense: true,
            controlAffinity: ListTileControlAffinity.leading,
            title: Text('${s['nom']}, niveau ${s['niveau']}, ${mots.cout(s)} énergie'),
            subtitle: Text(mots.effets(s)),
            value: h.sorts.contains(s['id']),
            onChanged: !h.sorts.contains(s['id']) && reste == 0
                ? null
                : (v) {
                    v! ? h.sorts.add(s['id'] as String) : h.sorts.remove(s['id']);
                    changer();
                  },
          ),
      ],
    );
  }

  Widget _choixRace(BuildContext context) {
    final h = heros, t = Theme.of(context);
    final r = races.where((r) => r['id'] == h.race).firstOrNull;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Row(children: [
        const Text('Race'),
        const SizedBox(width: 16),
        Flexible(
          child: DropdownButton<String>(
            key: const Key('race'),
            isExpanded: true,
            value: r == null ? autreRace : h.race,
            items: [
              for (final r in races) DropdownMenuItem(value: r['id'] as String, child: Text((h.genre == 'feminin' && r['feminin'] != '' ? r['feminin'] : r['nom']) as String)),
              const DropdownMenuItem(value: autreRace, child: Text('Autre, à décrire…')),
            ],
            onChanged: (id) {
              h.race = id!;
              changer();
            },
          ),
        ),
      ]),
      if (r != null)
        Padding(
          padding: const EdgeInsets.only(top: 6),
          child: Text([r['description'], r['particularites'], if (r['effets'] != '') '${r['effets']}.'].join(' '), style: t.textTheme.bodySmall),
        )
      else ...[
        const SizedBox(height: 8),
        TextField(controller: h.raceNom, maxLength: 40, decoration: const InputDecoration(labelText: 'Nom de cette race', counterText: '', border: OutlineInputBorder())),
        const SizedBox(height: 8),
        TextField(
          controller: h.raceDescription,
          minLines: 2,
          maxLines: 5,
          textCapitalization: TextCapitalization.sentences,
          decoration: const InputDecoration(
            labelText: 'À quoi ressemble ce peuple, comment il vit',
            helperText: 'Sa fiche, dans l\'univers de la partie, permettra de lui donner des particularités dans les règles.',
            helperMaxLines: 2,
            border: OutlineInputBorder(),
          ),
        ),
      ],
    ]);
  }

  @override
  Widget build(BuildContext context) {
    final h = heros;
    return Card(
      margin: const EdgeInsets.only(bottom: 12),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
            // Son visage, qui change avec ce qu'on choisit.
            ListenableBuilder(
              listenable: Listenable.merge([h.nom, h.description]),
              builder: (_, _) => Portrait(rayon: 34, visage: Visage(nom: h.nom.text, espece: h.race, genre: h.genre, role: Visage.simplifier(accorder(h.archetype['nom'] as String)), traits: h.vus)),
            ),
            const SizedBox(width: 16),
            Expanded(child: TextField(controller: h.nom, maxLength: 40, decoration: const InputDecoration(labelText: 'Nom', counterText: ''))),
            const SizedBox(width: 16),
            DropdownButton<String>(
              value: h.archetype['id'] as String,
              items: [for (final a in archetypes) DropdownMenuItem(value: a['id'] as String, child: Text(accorder(a['nom'] as String)))],
              onChanged: (id) {
                h.reprendre(archetypes.firstWhere((a) => a['id'] == id));
                changer();
              },
            ),
            IconButton(tooltip: 'Retirer du groupe', onPressed: retirer, icon: const Icon(Icons.close)),
          ]),
          const SizedBox(height: 8),
          Text(h.archetype['description'] as String),
          const SizedBox(height: 12),
          Wrap(spacing: 12, runSpacing: 8, crossAxisAlignment: WrapCrossAlignment.center, children: [
            SegmentedButton<String>(
              showSelectedIcon: false,
              segments: [for (final g in _genres.entries) ButtonSegment(value: g.key, label: Text(g.value))],
              selected: {h.genre},
              onSelectionChanged: (v) {
                h.genre = v.first;
                changer();
              },
            ),
            if (inventer != null)
              FilledButton.tonalIcon(
                onPressed: occupe ? null : inventer,
                icon: enCours ? const SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2)) : const Icon(Icons.auto_awesome, size: 18),
                label: Text(enCours ? "L'IA réfléchit…" : "Créer ou compléter avec l'IA"),
              ),
          ]),
          const SizedBox(height: 12),
          _choixRace(context),
          const SizedBox(height: 12),
          TextField(
            controller: h.description,
            minLines: 2,
            maxLines: 6,
            textCapitalization: TextCapitalization.sentences,
            decoration: const InputDecoration(labelText: 'Apparence, passé, caractère (facultatif)', border: OutlineInputBorder(), alignLabelWithHint: true),
          ),
          ExpansionTile(
            key: const Key('apparence'),
            tilePadding: EdgeInsets.zero,
            childrenPadding: const EdgeInsets.only(top: 8),
            shape: const Border(),
            expandedAlignment: Alignment.topLeft,
            title: const Text("Régler l'apparence du portrait"),
            expandedCrossAxisAlignment: CrossAxisAlignment.start,
            children: [
              ListenableBuilder(
                listenable: h.description,
                builder: (_, _) => EditeurApparence(
                  main: h.traits,
                  vus: h.vus,
                  changer: (t) {
                    h.traits = t;
                    changer();
                  },
                ),
              ),
            ],
          ),
          if ((h.competences['pouvoir'] ?? 0) > 0) _choixSorts(context),
          ExpansionTile(
            tilePadding: EdgeInsets.zero,
            shape: const Border(),
            title: const Text('Ajuster les caractéristiques et les compétences'),
            expandedCrossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('Caractéristiques : ${h.resteCaracs} à répartir (de 2 à 9), avant ce que change la race'),
              Wrap(spacing: 24, children: [
                for (final e in _caracs.entries)
                  _reglette(e.value, h.caracs[e.key]!, '${h.caracs[e.key]}', moins: h.caracs[e.key]! > 2, plus: h.caracs[e.key]! < 9 && h.resteCaracs > 0, sur: (v) {
                    h.caracs[e.key] = v;
                    changer();
                  }),
              ]),
              const SizedBox(height: 12),
              Text('Compétences : ${h.resteCompetences} niveaux à répartir (3 au plus dans la même)'),
              Wrap(spacing: 24, children: [
                for (final e in competences.entries)
                  Tooltip(
                    message: _rangs[h.competences[e.key] ?? 0],
                    child: _reglette(e.value, h.competences[e.key] ?? 0, '${h.competences[e.key] ?? 0}',
                        moins: (h.competences[e.key] ?? 0) > 0, plus: (h.competences[e.key] ?? 0) < 3 && h.resteCompetences > 0, sur: (v) {
                      h.competences[e.key] = v;
                      changer();
                    }),
                  ),
              ]),
            ],
          ),
        ]),
      ),
    );
  }
}

/// L'idée du joueur pour l'IA, ou null s'il renonce.
Future<({String idee, bool garder})?> _demanderIdee(BuildContext context, _Heros h) async {
  final idee = TextEditingController();
  var garder = h.description.text.trim().isNotEmpty;
  final ok = await showDialog<bool>(
    context: context,
    builder: (c) => StatefulBuilder(
      builder: (c, maj) => AlertDialog(
        title: const Text("Créer avec l'IA"),
        content: SizedBox(
          width: 480,
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            TextField(
              controller: idee,
              minLines: 2,
              maxLines: 5,
              textCapitalization: TextCapitalization.sentences,
              decoration: const InputDecoration(border: OutlineInputBorder(), labelText: 'Votre idée (facultatif)', hintText: 'Ex. : une ancienne contrebandière qui a peur des chevaux'),
            ),
            CheckboxListTile(
              contentPadding: EdgeInsets.zero,
              controlAffinity: ListTileControlAffinity.leading,
              value: garder,
              onChanged: (v) => maj(() => garder = v ?? false),
              title: const Text("Garder le nom, le genre, la race, l'archétype et la description"),
              subtitle: const Text("L'IA complète seulement le reste."),
            ),
          ]),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
          FilledButton(onPressed: () => Navigator.pop(c, true), child: const Text('Créer')),
        ],
      ),
    ),
  );
  return ok == true ? (idee: idee.text, garder: garder) : null;
}

/// Un nouveau personnage prend la place d'un mort, ou reprend l'histoire quand tout le groupe est tombé.
Future<void> accueillirRemplacant(BuildContext context) =>
    Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => const EcranRemplacant()));

class EcranRemplacant extends StatefulWidget {
  const EcranRemplacant({super.key});
  @override
  State<EcranRemplacant> createState() => _EcranRemplacantState();
}

class _EcranRemplacantState extends State<EcranRemplacant> {
  final Json _vue = Jeu.instance.vue!;
  late final Json _theme = Jeu.themes().firstWhere((t) => t['id'] == _vue['theme_id']);
  late final _archetypes = listeDe(_theme['archetypes']);
  late final _races = listeDe(_vue['races']);
  late final _Heros _heros;
  bool _invente = false, _envoi = false;

  @override
  void initState() {
    super.initState();
    final pris = {for (final h in [...listeDe(_vue['groupe']), ...listeDe(_vue['habitants'])]) h['nom']};
    final noms = (_theme['prenoms'] as List).cast<String>().where((n) => !pris.contains(n)).toList();
    final nom = noms.isEmpty ? '' : noms[Random().nextInt(noms.length)];
    _heros = _Heros(_archetypes[Random().nextInt(_archetypes.length)], nom, (_theme['prenoms_feminins'] as List).contains(nom) ? 'feminin' : 'masculin');
  }

  @override
  void dispose() {
    _heros.fermer();
    super.dispose();
  }

  Future<void> _inventer() async {
    final demande = await _demanderIdee(context, _heros);
    if (demande == null || !mounted) return;
    setState(() => _invente = true);
    final compagnons = [for (final h in listeDe(_vue['groupe'])) {'nom': h['nom'], 'archetype': ''}];
    final o = {
      'titre': _vue['titre'],
      'theme': _vue['theme_id'],
      'tonalite': _vue['tonalite'],
      'difficulte': _vue['difficulte'],
      'mort_definitive': _vue['mort_definitive'],
      'groupe': [demande.garder ? _heros.versJson() : {'nom': '', 'archetype': ''}, ...compagnons],
    };
    try {
      final f = await Jeu.personnage(o, 0, demande.idee);
      if (mounted) setState(() => _heros.lire(f, _archetypes, _races));
    } catch (e) {
      if (mounted) montrerErreur(context, '$e');
    } finally {
      if (mounted) setState(() => _invente = false);
    }
  }

  Future<void> _entrer() async {
    setState(() => _envoi = true);
    // L'écran se ferme dès que le personnage est là ; l'IA raconte ensuite son arrivée.
    final avant = listeDe(Jeu.instance.vue!['groupe']).length;
    void suivre() {
      if (mounted && listeDe(Jeu.instance.vue!['groupe']).length > avant && ModalRoute.of(context)?.isCurrent == true) Navigator.of(context).pop();
    }

    Jeu.instance.addListener(suivre);
    final erreur = await Jeu.instance.agir({'type': 'rejoindre', 'fiche': _heros.versJson()});
    Jeu.instance.removeListener(suivre);
    if (!mounted) return;
    setState(() => _envoi = false);
    if (erreur != null) return montrerErreur(context, erreur);
    suivre();
  }

  @override
  Widget build(BuildContext context) {
    final mort = _vue['a_remplacer'] as String?;
    return Scaffold(
      appBar: AppBar(title: const Text('Nouveau personnage')),
      bottomNavigationBar: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Center(
            heightFactor: 1,
            child: FilledButton(key: const Key('rejoindre'), onPressed: _envoi || _invente ? null : _entrer, child: const Text('Rejoindre l\'aventure')),
          ),
        ),
      ),
      body: SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 16),
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 860),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(_vue['perdue'] == true
                  ? "Tout le groupe est tombé. Quelqu'un d'autre reprend son histoire au village le plus proche, avec la moitié de l'argent et toutes les quêtes en cours."
                  : mort == null
                      ? 'Quelqu\'un se joint au groupe.'
                      : 'Qui prend la place de $mort ? Vous pouvez aussi recruter un habitant parmi les choix proposés.'),
              const SizedBox(height: 16),
              _CarteHeros(
                heros: _heros,
                archetypes: _archetypes,
                races: _races,
                competences: (_theme['competences'] as Map).cast<String, String>(),
                theme: _theme,
                regles: _vue['regles'] as Json? ?? const {},
                changer: () => setState(() {}),
                accorder: (n) => _heros.genre == 'feminin' ? (_theme['feminins'] as Map)[n] as String? ?? n : n,
                inventer: Jeu.instance.iaPrete ? _inventer : null,
                enCours: _invente,
                occupe: _invente || _envoi,
              ),
            ]),
          ),
        ),
      ),
    );
  }
}
