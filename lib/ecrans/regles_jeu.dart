// « Règles du jeu » : toutes les valeurs internes, en mots simples ou en entier, avec un aperçu
// immédiat des terrains et des donjons qu'elles donnent.
import 'dart:async';
import 'dart:convert';
import 'dart:math';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../regles.dart';
import '../reglages.dart';
import '../src/rust/api/jeu.dart' as noyau;
import '../widgets/cartes.dart';
import '../widgets/planete.dart' show CurseurRegle;
import 'liste_centree.dart';
import 'saisie.dart';
import 'tableaux_magie.dart';

int numeroAuHasard() => Random.secure().nextInt(999999999) + 1;

/// Les cinq difficultés du jeu, puis celles que le joueur a enregistrées.
class ChoixDifficulte extends StatelessWidget {
  const ChoixDifficulte({super.key, required this.regles, required this.changer});
  final ReglesJeu regles;
  final ValueChanged<ReglesJeu> changer;

  Future<void> _prendre(BuildContext context, ReglesJeu n) async {
    final connue = regles.vides || Reglages.instance.difficultesPerso.any((d) => jsonEncode(ReglesJeu.depuisJson(d).versJson()) == jsonEncode(regles.versJson()));
    if (!connue) {
      final ok = await showDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          title: const Text('Remplacer vos changements ?'),
          content: const Text('Les règles que vous avez changées ne sont pas enregistrées sous un nom. Elles seront remplacées par celles de cette difficulté.'),
          actions: [
            TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
            FilledButton(onPressed: () => Navigator.pop(c, true), child: const Text('Remplacer')),
          ],
        ),
      );
      if (ok != true) return;
    }
    changer(n);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Reglages.instance,
        builder: (context, _) {
          final perso = Reglages.instance.difficultesPerso.map(ReglesJeu.depuisJson).toList();
          final nom = regles.nom;
          return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Wrap(spacing: 8, runSpacing: 4, children: [
              for (final e in difficultes.entries)
                ChoiceChip(
                  key: Key('difficulte-${e.key}'),
                  label: Text(e.value.$1),
                  selected: nom.isEmpty && regles.difficulte == e.key,
                  onSelected: (_) => _prendre(context, ReglesJeu(difficulte: e.key)),
                ),
              for (final p in perso)
                ChoiceChip(
                  key: Key('difficulte-perso-${p.nom}'),
                  avatar: const Icon(Icons.person_outline, size: 18),
                  label: Text(p.nom),
                  selected: nom == p.nom,
                  onSelected: (_) => _prendre(context, p.copie()),
                ),
            ]),
            const SizedBox(height: 6),
            Text(nom.isNotEmpty
                ? 'Votre difficulté, partie de « ${difficultes[regles.difficulte]!.$1} ».'
                : '${difficultes[regles.difficulte]!.$2}${regles.vides ? '' : ' Vous avez changé certaines règles.'}'),
          ]);
        },
      );
}

enum _Page { essentiel, tout, tableaux, magie }

class EditeurRegles extends StatefulWidget {
  const EditeurRegles({super.key, required this.regles, required this.changer, required this.nouvelle, this.numero, this.choisirNumero, this.typeMonde = 'continents', this.entete});
  final ReglesJeu regles;
  final ValueChanged<ReglesJeu> changer;

  /// Pour une aventure à venir : tout peut encore changer. Sinon, la planète existe déjà.
  final bool nouvelle;
  final int? numero;
  final ValueChanged<int>? choisirNumero;
  final String typeMonde;
  final Widget? entete;
  @override
  State<EditeurRegles> createState() => _EditeurReglesState();
}

class _EditeurReglesState extends State<EditeurRegles> {
  _Page _page = _Page.essentiel;
  final _cherche = TextEditingController();
  late int _numero = widget.numero ?? numeroAuHasard();
  bool _apercu = true;

  @override
  void dispose() {
    _cherche.dispose();
    super.dispose();
  }

  Future<void> _nommer() async {
    final nom = await demanderTexte(context, titre: 'Enregistrer cette difficulté', libelle: 'Son nom', valeur: widget.regles.nom);
    if (nom == null || nom.trim().isEmpty || !mounted) return;
    if (difficultes.values.any((d) => d.$1.toLowerCase() == nom.trim().toLowerCase())) return montrerErreur(context, 'Ce nom est celui d\'une difficulté du jeu. Choisissez-en un autre.');
    final r = widget.regles.avec('nom', nom.trim());
    await Reglages.instance.modifier((x) => x.difficultesPerso = [
          for (final d in x.difficultesPerso)
            if (ReglesJeu.depuisJson(d).nom != r.nom) d,
          r.versJson(),
        ]);
    widget.changer(r);
  }

  void _regler(Regle r, int? v) => widget.changer(widget.regles.avecValeur(r, v));

  String? _note(Regle r) => switch (r.portee) {
        'regions' => widget.nouvelle ? null : 'Vaut pour les régions et les donjons que vous découvrirez ensuite.',
        'debut' => widget.nouvelle ? null : "Se choisit au début d'une aventure : votre planète existe déjà.",
        _ => null,
      };

  Widget _curseur(Regle r) {
    final c = CurseurRegle(regle: r, valeur: widget.regles.valeur(r), origine: r.origine(widget.regles.difficulte), changer: (v) => _regler(r, v), note: _note(r));
    return r.portee == 'debut' && !widget.nouvelle ? IgnorePointer(child: Opacity(opacity: 0.5, child: c)) : c;
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), regles = widget.regles;
    final perso = Reglages.instance.difficultesPerso.map(ReglesJeu.depuisJson).where((d) => d.nom == regles.nom).firstOrNull;
    final ecart = regles.valeurs.length;
    final liste = <Widget>[
      ?widget.entete,
      Text('Difficulté de départ', style: t.textTheme.titleMedium),
      const SizedBox(height: 8),
      ChoixDifficulte(regles: regles, changer: widget.changer),
      const SizedBox(height: 8),
      Wrap(spacing: 8, runSpacing: 4, crossAxisAlignment: WrapCrossAlignment.center, children: [
        FilledButton.tonalIcon(key: const Key('enregistrer-difficulte'), onPressed: regles.vides ? null : _nommer, icon: const Icon(Icons.bookmark_add_outlined, size: 18), label: const Text('Enregistrer sous un nom')),
        if (!regles.vides)
          TextButton.icon(
            key: const Key('origine'),
            onPressed: () => widget.changer(ReglesJeu(difficulte: regles.difficulte)),
            icon: const Icon(Icons.undo, size: 18),
            label: Text("Tout remettre à l'origine${ecart > 0 ? ' ($ecart)' : ''}"),
          ),
        if (perso != null)
          TextButton.icon(
            onPressed: () => Reglages.instance.modifier((x) => x.difficultesPerso = [for (final d in x.difficultesPerso) if (ReglesJeu.depuisJson(d).nom != perso.nom) d]),
            icon: const Icon(Icons.delete_outline, size: 18),
            label: Text('Oublier « ${perso.nom} »'),
          ),
      ]),
      const SizedBox(height: 16),
      SegmentedButton<_Page>(
        showSelectedIcon: false,
        segments: const [
          ButtonSegment(value: _Page.essentiel, label: Text('Essentiel')),
          ButtonSegment(value: _Page.tout, label: Text('Tout')),
          ButtonSegment(value: _Page.tableaux, label: Text('Armes et adversaires')),
          ButtonSegment(value: _Page.magie, label: Text('Magie')),
        ],
        selected: {_page},
        onSelectionChanged: (s) => setState(() => _page = s.first),
      ),
      const SizedBox(height: 16),
      ...switch (_page) {
        _Page.essentiel => [for (final r in Regle.toutes.where((r) => r.essentiel)) _curseur(r)],
        _Page.tout => _tout(context),
        _Page.tableaux => [TableauxRegles(regles: regles, changer: widget.changer)],
        _Page.magie => [TableauxMagie(regles: regles, changer: widget.changer)],
      },
    ];
    return LayoutBuilder(builder: (context, c) {
      final large = c.maxWidth >= 860;
      final apercu = ApercuRegles(
        regles: regles,
        numero: _numero,
        typeMonde: widget.typeMonde,
        large: large,
        choisir: (n) {
          setState(() => _numero = n);
          widget.choisirNumero?.call(n);
        },
      );
      if (large) {
        return Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Expanded(child: ListeCentree(largeurMax: 720, padding: const EdgeInsets.all(20), children: liste)),
          SizedBox(width: min(430, c.maxWidth * 0.42), child: SingleChildScrollView(padding: const EdgeInsets.fromLTRB(0, 20, 20, 20), child: apercu)),
        ]);
      }
      return Column(children: [
        // Sur un écran étroit, l'aperçu reste au-dessus des curseurs, et se replie.
        InkWell(
          key: const Key('replier-apercu'),
          onTap: () => setState(() => _apercu = !_apercu),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 8),
            child: Row(children: [Expanded(child: Text('Aperçu', style: t.textTheme.titleSmall)), Icon(_apercu ? Icons.expand_less : Icons.expand_more)]),
          ),
        ),
        if (_apercu && c.maxHeight > 420) Padding(padding: const EdgeInsets.symmetric(horizontal: 20), child: apercu),
        const Divider(height: 1),
        Expanded(child: ListeCentree(largeurMax: 720, padding: const EdgeInsets.all(20), children: liste)),
      ]);
    });
  }

  static String _simple(String s) => s.toLowerCase().replaceAll(RegExp('[éèêë]'), 'e').replaceAll(RegExp('[àâ]'), 'a').replaceAll(RegExp('[îï]'), 'i').replaceAll('ô', 'o').replaceAll(RegExp('[ùû]'), 'u').replaceAll('ç', 'c');

  List<Widget> _tout(BuildContext context) {
    final t = Theme.of(context), q = _simple(_cherche.text.trim());
    final trouvees = q.isEmpty ? Regle.toutes : Regle.toutes.where((r) => _simple('${r.nom} ${r.aide} ${r.famille}').contains(q)).toList();
    return [
      TextField(
        key: const Key('chercher-regle'),
        controller: _cherche,
        onChanged: (_) => setState(() {}),
        decoration: InputDecoration(
          prefixIcon: const Icon(Icons.search),
          hintText: 'Chercher une règle : potion, forêt, faim…',
          border: const OutlineInputBorder(),
          isDense: true,
          suffixIcon: q.isEmpty ? null : IconButton(tooltip: 'Effacer', onPressed: () => setState(_cherche.clear), icon: const Icon(Icons.close)),
        ),
      ),
      const SizedBox(height: 12),
      if (trouvees.isEmpty) const Padding(padding: EdgeInsets.all(16), child: Text('Aucune règle ne correspond.')),
      if (q.isNotEmpty)
        for (final r in trouvees) ...[Text(r.famille, style: t.textTheme.labelMedium?.copyWith(color: t.colorScheme.primary)), _curseur(r)]
      else
        for (final f in Regle.familles)
          ExpansionTile(
            key: PageStorageKey('famille-$f'),
            tilePadding: EdgeInsets.zero,
            childrenPadding: const EdgeInsets.only(bottom: 8),
            shape: const Border(),
            title: Text(f),
            subtitle: () {
              final n = Regle.toutes.where((r) => r.famille == f && widget.regles.valeurs.containsKey(r.cle)).length;
              return n == 0 ? null : Text(n == 1 ? '1 règle changée' : '$n règles changées');
            }(),
            children: [for (final r in Regle.toutes.where((r) => r.famille == f)) _curseur(r)],
          ),
    ];
  }
}

// ---------------------------------------------------------------- l'aperçu

class ApercuRegles extends StatefulWidget {
  const ApercuRegles({super.key, required this.regles, required this.numero, required this.typeMonde, required this.choisir, this.large = true, this.donjon = true});
  final ReglesJeu regles;
  final int numero;
  final String typeMonde;
  final ValueChanged<int> choisir;

  /// La place permet de tout mettre l'un sous l'autre.
  final bool large;

  /// Montrer aussi un donjon.
  final bool donjon;
  @override
  State<ApercuRegles> createState() => _ApercuReglesState();
}

class _ApercuReglesState extends State<ApercuRegles> {
  ui.Image? _planete;
  FondCarte? _fond;
  Json? _details, _donjon;
  bool _montrerDonjon = false, _calcule = false, _encore = false;
  String? _erreur;
  Timer? _attente;
  late final _numero = TextEditingController(text: '${widget.numero}');

  @override
  void initState() {
    super.initState();
    unawaited(_calculer());
  }

  @override
  void didUpdateWidget(ApercuRegles o) {
    super.didUpdateWidget(o);
    if (o.numero != widget.numero && _numero.text != '${widget.numero}') _numero.text = '${widget.numero}';
    if (o.numero != widget.numero || o.typeMonde != widget.typeMonde || jsonEncode(o.regles.versJson()) != jsonEncode(widget.regles.versJson())) {
      _attente?.cancel();
      _attente = Timer(const Duration(milliseconds: 220), _calculer);
    }
  }

  @override
  void dispose() {
    _attente?.cancel();
    _numero.dispose();
    _planete?.dispose();
    super.dispose();
  }

  Future<void> _calculer() async {
    if (_calcule) {
      _encore = true;
      return;
    }
    _calcule = true;
    do {
      _encore = false;
      final regles = jsonEncode(widget.regles.regles), graine = BigInt.from(widget.numero), d = widget.regles.difficulte;
      try {
        final m = await noyau.apercuMonde(theme: 'medieval-fantastique', graine: graine, typeMonde: widget.typeMonde, difficulte: d, regles: regles);
        final donjon = jsonDecode(await noyau.apercuDonjon(graine: graine, difficulte: d, regles: regles)) as Json;
        final planete = await imageDePoints(m.planete.pixels, m.planete.cote), fond = await FondCarte.terrain(m.region);
        if (!mounted) return planete.dispose();
        setState(() {
          _planete?.dispose();
          _planete = planete;
          _fond = fond;
          _details = jsonDecode(m.details) as Json;
          _donjon = donjon;
          _erreur = null;
        });
      } catch (e) {
        if (!mounted) return;
        setState(() => _erreur = '$e');
      }
    } while (_encore && mounted);
    _calcule = false;
  }

  void _lire(String s) {
    final n = int.tryParse(s.replaceAll(RegExp(r'\D'), ''));
    if (n != null && n != widget.numero) widget.choisir(n);
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), d = _details, j = _donjon;
    final numero = Row(children: [
      Expanded(
        child: TextField(
          key: const Key('numero-monde'),
          controller: _numero,
          keyboardType: TextInputType.number,
          maxLength: 15,
          decoration: const InputDecoration(labelText: 'Numéro de monde', counterText: '', isDense: true, border: OutlineInputBorder()),
          onChanged: _lire,
        ),
      ),
      IconButton(
        key: const Key('autre-monde'),
        tooltip: 'Un autre monde, au hasard',
        onPressed: () {
          final n = numeroAuHasard();
          _numero.text = '$n';
          widget.choisir(n);
        },
        icon: const Icon(Icons.casino_outlined),
      ),
    ]);
    final choix = !widget.donjon
        ? null
        : SegmentedButton<bool>(
            showSelectedIcon: false,
            segments: const [ButtonSegment(value: false, label: Text('Monde')), ButtonSegment(value: true, label: Text('Donjon'))],
            selected: {_montrerDonjon},
            onSelectionChanged: (s) => setState(() => _montrerDonjon = s.first),
          );
    final monde = d == null || _planete == null || _fond == null
        ? null
        : (
            Semantics(
              label: 'Aperçu de la planète',
              child: ClipRRect(borderRadius: BorderRadius.circular(8), child: AspectRatio(aspectRatio: 2, child: CustomPaint(painter: _PeintrePlan(_planete!, (d['x'] as num) + (d['etendue'] as num) / 2, (d['y'] as num) + (d['etendue'] as num) / 2, (d['largeur'] as num).toDouble())))),
            ),
            CarteExemple(carte: d, fond: _fond!),
          );
    String pluriel(Object? n, String un, String des) => '$n ${n == 1 ? un : des}';
    final texte = _erreur != null
        ? 'Aperçu impossible : $_erreur'
        : _montrerDonjon
            ? (j == null ? '' : '${j['forme'] == 'grotte' ? 'Une grotte' : 'Une forteresse'} de ${j['total']} salles : ${pluriel(j['rencontres'], 'rencontre', 'rencontres')}, ${pluriel(j['pieges'], 'piège', 'pièges')}, ${pluriel(j['tresors'], 'trésor', 'trésors')}.')
            : (d == null ? '' : '${d['nom']}, région de départ : ${pluriel(d['villes'], 'ville', 'villes')}, ${pluriel(d['villages'], 'village', 'villages')}, ${pluriel(d['donjons'], 'donjon', 'donjons')}, ${pluriel(d['sauvages'], 'lieu sauvage', 'lieux sauvages')}. La planète compte ${d['regions']} régions.');
    const attente = Center(child: CircularProgressIndicator());
    if (!widget.large) {
      return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        SizedBox(
          height: 168,
          child: _montrerDonjon
              ? (j == null ? attente : Center(child: PlanDonjon(donjon: j)))
              : monde == null
                  ? attente
                  : Row(mainAxisAlignment: MainAxisAlignment.center, children: [Flexible(child: monde.$1), const SizedBox(width: 10), monde.$2]),
        ),
        const SizedBox(height: 6),
        Text(texte, style: t.textTheme.bodySmall, maxLines: 2, overflow: TextOverflow.ellipsis),
        const SizedBox(height: 8),
        Row(children: [?choix, if (choix != null) const SizedBox(width: 12), Expanded(child: numero)]),
        const SizedBox(height: 10),
      ]);
    }
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      numero,
      const SizedBox(height: 4),
      Text('Le même numéro avec les mêmes réglages redonne le même monde.', style: t.textTheme.bodySmall),
      const SizedBox(height: 12),
      ?choix,
      const SizedBox(height: 12),
      if (_montrerDonjon) ...[
        if (j == null) attente else PlanDonjon(donjon: j),
      ] else if (monde == null)
        const SizedBox(height: 200, child: attente)
      else ...[
        monde.$1,
        const SizedBox(height: 10),
        monde.$2,
      ],
      const SizedBox(height: 8),
      Text(texte, style: t.textTheme.bodySmall),
    ]);
  }
}

class _PeintrePlan extends CustomPainter {
  _PeintrePlan(this.image, this.x, this.y, this.tour);
  final ui.Image image;
  final double x, y, tour;
  @override
  void paint(Canvas c, Size s) {
    c.drawImageRect(image, Rect.fromLTWH(0, 0, image.width.toDouble(), image.height.toDouble()), Offset.zero & s, Paint()..filterQuality = FilterQuality.medium);
    final o = Offset(x, y) * (s.width / tour);
    for (final (q, l) in [(const Color(0xFFFFF6E2), 4.0), (const Color(0xFFB3261E), 2.0)]) {
      c.drawCircle(o, max(6, s.width * 0.02), Paint()
        ..color = q
        ..style = PaintingStyle.stroke
        ..strokeWidth = l);
    }
  }

  @override
  bool shouldRepaint(_PeintrePlan o) => o.image != image || o.x != x || o.y != y;
}

// ---------------------------------------------------------------- les tableaux

class _Colonne {
  const _Colonne(this.cle, this.nom, this.min, this.max, {this.aide = ''});
  final String cle, nom, aide;
  final int min, max;
}

const _tables = <String, (String, String, List<_Colonne>)>{
  'armes': ('Armes', 'une arme', [_Colonne('de', 'Dé de dégâts', 4, 12, aide: 'Nombre de faces'), _Colonne('prix', 'Prix', 0, 100000)]),
  'armures': ('Armures', 'une armure', [_Colonne('protection', 'Protection', 0, 5, aide: 'Dégâts arrêtés à chaque coup'), _Colonne('prix', 'Prix', 0, 100000)]),
  'adversaires': (
    'Adversaires',
    'un adversaire',
    [
      _Colonne('pv', 'Points de vie', 3, 60),
      _Colonne('attaque', 'Attaque', 20, 90, aide: 'Chance de toucher, en %, avant la défense'),
      _Colonne('defense', 'Défense', 0, 25, aide: 'Ôtée à la chance de le toucher, en %'),
      _Colonne('de', 'Dé de dégâts', 3, 12, aide: 'Nombre de faces'),
      _Colonne('bonus', 'Dégâts en plus', 0, 5),
      _Colonne('armure', 'Armure', 0, 4, aide: 'Dégâts arrêtés à chaque coup'),
      _Colonne('initiative', 'Rapidité', 1, 10),
    ]
  ),
};

const _milieux = <String, String>{'route': 'Routes', 'foret': 'Forêts', 'montagne': 'Montagnes', 'marais': 'Marais', 'desert': 'Déserts', 'savane': 'Savanes', 'landes': 'Landes', 'neige': 'Neiges', 'jungle': 'Jungles', 'cote': 'Côtes', 'grotte': 'Grottes', 'forteresse': 'Forteresses'};

/// Les armes, les armures, les prix et les adversaires, à modifier ligne par ligne.
class TableauxRegles extends StatelessWidget {
  const TableauxRegles({super.key, required this.regles, required this.changer});
  final ReglesJeu regles;
  final ValueChanged<ReglesJeu> changer;

  static final Json _theme = Jeu.themes().first;

  void _poser(String table, String id, Json? ligne) {
    final l = [for (final x in listeDe(regles.regles[table])) if (x['id'] != id) x, ?ligne];
    changer(regles.avec(table, l.isEmpty ? null : l));
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), prix = (regles.regles['prix_remede'] ?? _theme['prix_remede']) as int;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      _Nombre(colonne: const _Colonne('prix_remede', 'Prix d\'une potion', 1, 1000), valeur: prix, changer: (v) => changer(regles.avec('prix_remede', v == _theme['prix_remede'] ? null : v))),
      for (final e in _tables.entries) ...[
        Padding(padding: const EdgeInsets.only(top: 20, bottom: 4), child: Text(e.value.$1, style: t.textTheme.titleMedium)),
        for (final (ligne, etat) in _lignes(e.key))
          ListTile(
            key: Key('${e.key}-${ligne['id']}'),
            contentPadding: EdgeInsets.zero,
            dense: true,
            title: Text('${ligne['nom']}', style: TextStyle(fontWeight: etat == 0 ? null : FontWeight.bold)),
            subtitle: Text([for (final c in e.value.$3) '${c.nom.toLowerCase()} ${ligne[c.cle]}'].join(', ')),
            trailing: etat == 0
                ? const Icon(Icons.edit_outlined, size: 18)
                : IconButton(tooltip: etat == 1 ? "Remettre à l'origine" : 'Retirer', onPressed: () => _poser(e.key, ligne['id'] as String, null), icon: Icon(etat == 1 ? Icons.undo : Icons.delete_outline, size: 18)),
            onTap: () => _modifier(context, e.key, ligne),
          ),
        TextButton.icon(
          key: Key('ajouter-${e.key}'),
          onPressed: () => _modifier(context, e.key, {
            'id': 'perso-${DateTime.now().millisecondsSinceEpoch}',
            'nom': '',
            for (final c in e.value.$3) c.cle: switch (c.cle) { 'pv' => 15, 'attaque' => 50, 'prix' => 20, 'de' => 6, 'initiative' => 5, _ => max(1, c.min) },
            if (e.key == 'armes') 'distance': false,
            if (e.key == 'adversaires') ...{'parle': true, 'chef': false, 'milieux': ['route', 'foret']},
          }),
          icon: const Icon(Icons.add, size: 18),
          label: Text('Ajouter ${e.value.$2}'),
        ),
      ],
    ]);
  }

  /// Chaque ligne, et 0 : d'origine, 1 : changée, 2 : ajoutée.
  List<(Json, int)> _lignes(String table) {
    final miennes = {for (final x in listeDe(regles.regles[table])) x['id']: x}, origine = listeDe(_theme[table]);
    return [
      for (final o in origine) miennes[o['id']] == null ? (o, 0) : (miennes[o['id']]!, 1),
      for (final m in miennes.values) if (!origine.any((o) => o['id'] == m['id'])) (m, 2),
    ];
  }

  Future<void> _modifier(BuildContext context, String table, Json ligne) async {
    final (_, sorte, colonnes) = _tables[table]!;
    final n = {...ligne}, nom = TextEditingController(text: '${ligne['nom']}'), mienne = '${ligne['id']}'.startsWith('perso-');
    final lieux = {...((ligne['milieux'] as List?) ?? const []).cast<String>()};
    final ok = await showDialog<bool>(
      context: context,
      builder: (c) => StatefulBuilder(
        builder: (c, maj) => AlertDialog(
          title: Text('${ligne['nom']}'.isEmpty ? 'Ajouter $sorte' : '${ligne['nom']}'),
          content: SizedBox(
            width: 460,
            child: SingleChildScrollView(
              child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
                TextField(key: const Key('ligne-nom'), controller: nom, maxLength: 40, onChanged: (_) => maj(() {}), textCapitalization: TextCapitalization.sentences, decoration: const InputDecoration(labelText: 'Nom', counterText: '', border: OutlineInputBorder())),
                const SizedBox(height: 10),
                for (final col in colonnes) _Nombre(colonne: col, valeur: (n[col.cle] as num).toInt(), changer: (v) => maj(() => n[col.cle] = v)),
                if (table == 'armes')
                  SwitchListTile(contentPadding: EdgeInsets.zero, title: const Text('Se lance ou se tire de loin'), value: n['distance'] == true, onChanged: (v) => maj(() => n['distance'] = v)),
                if (table == 'adversaires')
                  SwitchListTile(contentPadding: EdgeInsets.zero, title: const Text('On peut lui parler'), value: n['parle'] == true, onChanged: (v) => maj(() => n['parle'] = v)),
                if (table == 'adversaires' && mienne) ...[
                  const Padding(padding: EdgeInsets.only(top: 6, bottom: 6), child: Text('Où on le rencontre')),
                  Wrap(spacing: 6, children: [
                    for (final m in _milieux.entries) FilterChip(label: Text(m.value), selected: lieux.contains(m.key), onSelected: (v) => maj(() => v ? lieux.add(m.key) : lieux.remove(m.key))),
                  ]),
                ],
              ]),
            ),
          ),
          actions: [
            TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
            FilledButton(key: const Key('valider-ligne'), onPressed: nom.text.trim().isEmpty || (table == 'adversaires' && lieux.isEmpty) ? null : () => Navigator.pop(c, true), child: const Text('Enregistrer')),
          ],
        ),
      ),
    );
    if (ok != true) return;
    _poser(table, ligne['id'] as String, {...n, 'nom': nom.text.trim(), if (table == 'adversaires') 'milieux': lieux.toList()});
  }
}

/// Un nombre, avec ses boutons et ses limites.
class _Nombre extends StatefulWidget {
  const _Nombre({required this.colonne, required this.valeur, required this.changer});
  final _Colonne colonne;
  final int valeur;
  final ValueChanged<int> changer;
  @override
  State<_Nombre> createState() => _NombreState();
}

class _NombreState extends State<_Nombre> {
  late final _texte = TextEditingController(text: '${widget.valeur}');

  @override
  void didUpdateWidget(_Nombre o) {
    super.didUpdateWidget(o);
    if (int.tryParse(_texte.text) != widget.valeur && o.valeur != widget.valeur) _texte.text = '${widget.valeur}';
  }

  @override
  void dispose() {
    _texte.dispose();
    super.dispose();
  }

  void _poser(int v) {
    final n = v.clamp(widget.colonne.min, widget.colonne.max);
    _texte.text = '$n';
    widget.changer(n);
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.colonne, t = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Row(children: [
        Expanded(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(c.nom),
            Text([if (c.aide.isNotEmpty) c.aide, 'de ${c.min} à ${c.max}'].join(', '), style: t.textTheme.bodySmall),
          ]),
        ),
        IconButton(tooltip: 'Moins', visualDensity: VisualDensity.compact, onPressed: widget.valeur <= c.min ? null : () => _poser(widget.valeur - 1), icon: const Icon(Icons.remove, size: 18)),
        SizedBox(
          width: 76,
          child: TextField(
            key: Key('nombre-${c.cle}'),
            controller: _texte,
            keyboardType: TextInputType.number,
            textAlign: TextAlign.center,
            decoration: const InputDecoration(isDense: true, border: OutlineInputBorder()),
            onChanged: (s) {
              // Une valeur hors limites attend d'être finie ; elle est ramenée dans les limites ensuite.
              final v = int.tryParse(s);
              if (v != null && v >= c.min && v <= c.max) widget.changer(v);
            },
            onTapOutside: (_) {
              FocusManager.instance.primaryFocus?.unfocus();
              _poser(int.tryParse(_texte.text) ?? widget.valeur);
            },
            onSubmitted: (s) => _poser(int.tryParse(s) ?? widget.valeur),
          ),
        ),
        IconButton(tooltip: 'Plus', visualDensity: VisualDensity.compact, onPressed: widget.valeur >= c.max ? null : () => _poser(widget.valeur + 1), icon: const Icon(Icons.add, size: 18)),
      ]),
    );
  }
}

// ---------------------------------------------------------------- l'onglet des réglages

/// Deux portées : les nouvelles aventures, et celle qui est ouverte.
class OngletRegles extends StatefulWidget {
  const OngletRegles({super.key, required this.ouverte});
  final bool ouverte;
  @override
  State<OngletRegles> createState() => _OngletReglesState();
}

class _OngletReglesState extends State<OngletRegles> {
  late bool _ici = widget.ouverte && Jeu.instance.vue != null;

  @override
  Widget build(BuildContext context) {
    final r = Reglages.instance, vue = Jeu.instance.vue;
    final possible = widget.ouverte && vue != null, ici = _ici && possible;
    final entete = Padding(
      padding: const EdgeInsets.only(bottom: 20),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        if (possible)
          SegmentedButton<bool>(
            key: const Key('portee-regles'),
            showSelectedIcon: false,
            segments: const [ButtonSegment(value: true, label: Text('Cette aventure')), ButtonSegment(value: false, label: Text('Nouvelles aventures'))],
            selected: {ici},
            onSelectionChanged: (s) => setState(() => _ici = s.first),
          ),
        const SizedBox(height: 8),
        Text(ici
            ? "Ces règles sont enregistrées avec l'aventure. Elles valent dès que vous revenez au jeu."
            : 'Chaque nouvelle aventure part de ces règles. Vous pourrez encore les changer en la créant, puis en jouant.'),
      ]),
    );
    if (!ici) {
      return EditeurRegles(
        key: const ValueKey('nouvelles'),
        entete: entete,
        nouvelle: true,
        regles: ReglesJeu.depuisJson(r.reglesDefaut),
        changer: (n) => r.modifier((r) => r.reglesDefaut = n.vides && n.difficulte == 'normal' ? null : n.versJson()),
      );
    }
    return EditeurRegles(
      key: const ValueKey('ici'),
      entete: entete,
      nouvelle: false,
      numero: int.tryParse('${vue['numero_monde'] ?? ''}'),
      typeMonde: r.aventure?.typeMonde ?? vue['type_monde'] as String,
      regles: reglesDeLAventure(),
      changer: changerReglesDeLAventure,
    );
  }
}

/// Les règles de l'aventure ouverte : ce qu'on vient de choisir, ou celles de la partie.
ReglesJeu reglesDeLAventure() {
  final a = Reglages.instance.aventure, vue = Jeu.instance.vue!;
  return ReglesJeu(difficulte: a?.difficulte ?? vue['difficulte'] as String, regles: (a?.regles ?? vue['regles'] as Json? ?? const {}).cast<String, dynamic>());
}

void changerReglesDeLAventure(ReglesJeu n) => Reglages.instance.modifier((r) {
      r.aventure?.difficulte = n.difficulte;
      r.aventure?.regles = n.regles;
    });

/// La même chose, en plein écran, pour une aventure qu'on est en train de créer.
class PageRegles extends StatefulWidget {
  const PageRegles({super.key, required this.regles, required this.numero, required this.typeMonde});
  final ReglesJeu regles;
  final int numero;
  final String typeMonde;
  @override
  State<PageRegles> createState() => _PageReglesState();
}

class _PageReglesState extends State<PageRegles> {
  late ReglesJeu _regles = widget.regles;
  late int _numero = widget.numero;
  @override
  Widget build(BuildContext context) => PopScope(
        canPop: false,
        onPopInvokedWithResult: (fait, _) {
          if (!fait) Navigator.of(context).pop((_regles, _numero));
        },
        child: Scaffold(
          appBar: AppBar(title: const Text('Règles de cette aventure')),
          body: SafeArea(
            child: EditeurRegles(
              nouvelle: true,
              regles: _regles,
              numero: _numero,
              typeMonde: widget.typeMonde,
              changer: (r) => setState(() => _regles = r),
              choisirNumero: (n) => _numero = n,
            ),
          ),
        ),
      );
}
