// Nouvelle partie : thème, tonalité, difficulté, puis le groupe.
import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../jeu.dart';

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

class _Heros {
  _Heros(this.archetype, String nom, this.genre) : nom = TextEditingController(text: nom) {
    reprendre(archetype);
  }
  Json archetype;
  final TextEditingController nom;
  final description = TextEditingController();
  String genre;
  late Map<String, int> caracs;
  late Map<String, int> competences;

  void reprendre(Json a) {
    archetype = a;
    caracs = (a['caracs'] as Map).cast<String, int>().map(MapEntry.new);
    competences = (a['competences'] as Map).cast<String, int>().map(MapEntry.new);
  }

  int get resteCaracs => _totalCaracs - caracs.values.fold(0, (a, b) => a + b);
  int get resteCompetences => _totalCompetences - competences.values.fold(0, (a, b) => a + b);

  /// Le personnage proposé par l'IA, déjà ramené dans les règles.
  void lire(Json f, List<Json> archetypes) {
    reprendre(archetypes.firstWhere((a) => a['id'] == f['archetype']));
    nom.text = f['nom'] as String;
    description.text = f['description'] as String;
    genre = f['genre'] as String;
    caracs = (f['caracs'] as Map).cast<String, int>().map(MapEntry.new);
    competences = (f['competences'] as Map).cast<String, int>().map(MapEntry.new);
  }

  void fermer() {
    nom.dispose();
    description.dispose();
  }

  Json versJson() => {
        'nom': nom.text,
        'genre': genre,
        'description': description.text,
        'archetype': archetype['id'],
        'caracs': caracs,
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
  String _difficulte = 'normal';
  bool _mort = true;
  final _groupe = <_Heros>[];
  bool _envoi = false;
  bool _cherche = false;
  List<String> _debuts = const [];

  List<Json> get _archetypes => listeDe(_theme['archetypes']);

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
        'difficulte': _difficulte,
        'mort_definitive': _mort && _tonalite != 'cosy',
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
    final idee = TextEditingController();
    var garder = _groupe[i].description.text.trim().isNotEmpty;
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
                title: const Text("Garder le nom, le genre, l'archétype et la description"),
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
    final texte = idee.text;
    if (ok != true || !mounted) return;
    final h = _groupe[i], o = _options();
    if (!garder) (o['groupe'] as List)[i] = {'nom': '', 'archetype': ''};
    setState(() => _invente = i);
    try {
      final f = await Jeu.personnage(o, i, texte);
      if (mounted) setState(() => h.lire(f, _archetypes));
    } catch (e) {
      if (mounted) montrerErreur(context, '$e');
    } finally {
      if (mounted) setState(() => _invente = null);
    }
  }

  Future<void> _commencer() async {
    setState(() => _envoi = true);
    final erreur = await Jeu.instance.creer(_options());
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
                titre('Tonalité'),
                Wrap(spacing: 8, runSpacing: 8, children: [
                  for (final e in tonalites.entries)
                    ChoiceChip(label: Text(e.value), selected: _tonalite == e.key, onSelected: (_) => setState(() => _tonalite = e.key)),
                ]),
                titre('Difficulté'),
                Wrap(spacing: 8, runSpacing: 8, children: [
                  for (final e in difficultes.entries)
                    ChoiceChip(label: Text(e.value.$1), selected: _difficulte == e.key, onSelected: (_) => setState(() => _difficulte = e.key)),
                ]),
                const SizedBox(height: 8),
                Text(difficultes[_difficulte]!.$2),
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
                    competences: (_theme['competences'] as Map).cast<String, String>(),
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
  const _CarteHeros({super.key, required this.heros, required this.archetypes, required this.competences, required this.changer, required this.accorder, this.inventer, this.enCours = false, this.occupe = false, this.retirer});
  final String Function(String nom) accorder;
  final VoidCallback? inventer;
  final bool enCours, occupe;
  final _Heros heros;
  final List<Json> archetypes;
  final Map<String, String> competences;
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

  @override
  Widget build(BuildContext context) {
    final h = heros;
    return Card(
      margin: const EdgeInsets.only(bottom: 12),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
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
          TextField(
            controller: h.description,
            minLines: 2,
            maxLines: 6,
            textCapitalization: TextCapitalization.sentences,
            decoration: const InputDecoration(labelText: 'Apparence, passé, caractère (facultatif)', border: OutlineInputBorder(), alignLabelWithHint: true),
          ),
          ExpansionTile(
            tilePadding: EdgeInsets.zero,
            shape: const Border(),
            title: const Text('Ajuster les caractéristiques et les compétences'),
            expandedCrossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('Caractéristiques : ${h.resteCaracs} à répartir (de 2 à 9)'),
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
