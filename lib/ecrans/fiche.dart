// Une fiche de la partie (personnage, lieu, quête…), comme dans Questarium.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../date_souple.dart';
import '../fiches.dart';
import '../ia/image_lue.dart';
import '../jeu.dart';
import '../modele.dart';
import '../modifications.dart';
import '../src/rust/api/idees.dart' show listerRelations, RelationInfo;
import '../src/rust/api/projet.dart';
import '../stockage.dart';
import '../synchro.dart';
import '../types_relations.dart';
import 'fiche_ia.dart';
import 'liste_centree.dart';

/// Formulaire d'une fiche, généré à partir de son modèle (`modeles/<type>.schema.json`).
class FormulaireFiche extends StatefulWidget {
  const FormulaireFiche({
    super.key,
    required this.projet,
    required this.chemin,
    required this.onModifie,
    this.onOuvrirFiche,
    this.onSupprimer,
  });
  final ProjetInfo projet;
  final String chemin;
  final VoidCallback onModifie;
  final void Function(String chemin)? onOuvrirFiche;

  /// Retire la fiche de la partie (mise de côté dans le dossier de l'application).
  final Future<void> Function(String chemin)? onSupprimer;

  @override
  State<FormulaireFiche> createState() => _FormulaireFicheState();
}

class _FormulaireFicheState extends State<FormulaireFiche> {
  Map<String, dynamic> _meta = {};
  final _notes = TextEditingController();
  final Map<String, TextEditingController> _champsTexte = {};
  bool _charge = false;
  bool _modifie = false;
  String? _erreur;
  Timer? _minuterie;

  /// Onglet affiché, quand le modèle en définit.
  int _onglet = 0;
  List<RelationInfo> _toutesRelations = [];
  List<TypeRelation> _types = typesRelationsParDefaut();

  TypeFicheInfo? get _type =>
      widget.projet.typesFiches.where((t) => widget.chemin.startsWith('fiches/${t.id}/')).firstOrNull;
  late final Modele? _modele = _type == null ? null : Modele.depuisJson(_type!.modeleJson);

  @override
  void initState() {
    super.initState();
    _charger();
  }

  Future<void> _charger() async {
    try {
      final d = await lireDocument(racine: widget.projet.racine, chemin: widget.chemin);
      _meta = (jsonDecode(d.metaJson) as Map).cast<String, dynamic>();
      _notes.text = d.corps;
      setState(() => _charge = true);
      final r = await listerRelations(dossier: widget.projet.racine, modelesAppli: await dossierModelesAppli());
      final types = await typesRelations(widget.projet.racine);
      if (mounted) {
        setState(() {
          _toutesRelations = r;
          _types = types;
        });
      }
    } catch (e) {
      setState(() => _erreur = '$e');
    }
  }

  String get _nom => '${_meta['nom'] ?? ''}'.trim().isEmpty
      ? widget.projet.typesFiches.expand((t) => t.fiches).where((f) => f.chemin == widget.chemin).firstOrNull?.nom ?? ''
      : '${_meta['nom']}'.trim();

  /// Retire la fiche de la partie.
  Future<void> _supprimer() async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: Text('Supprimer « $_nom » ?'),
        content: const SizedBox(
          width: 460,
          child: Text("La fiche quitte la partie, mais ce qu'elle décrit reste dans le jeu. Une copie est rangée dans le dossier "
              "de l'application (elements-supprimes), au cas où."),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
          FilledButton(onPressed: () => Navigator.pop(c, true), child: const Text('Supprimer')),
        ],
      ),
    );
    if (ok != true) return;
    try {
      await _enregistrer();
      await widget.onSupprimer!(widget.chemin);
    } catch (e) {
      if (mounted) setState(() => _erreur = '$e');
    }
  }

  TextEditingController _controleurTexte(String cle) => _champsTexte.putIfAbsent(
        cle,
        () => TextEditingController(text: _meta[cle] == null ? '' : '${_meta[cle]}'),
      );

  void _changer(String cle, Object? valeur) {
    setState(() {
      if (valeur == null || valeur == '') {
        _meta.remove(cle);
      } else {
        _meta[cle] = valeur;
      }
    });
    _planifier();
  }

  void _planifier() {
    _modifie = true;
    Modifications.instance.modifie(this, _enregistrer);
    _minuterie?.cancel();
    _minuterie = Timer(const Duration(seconds: 1), _enregistrer);
  }

  Future<void> _enregistrer() async {
    _minuterie?.cancel();
    if (!_modifie) return;
    _modifie = false;
    try {
      await ecrireDocument(
        racine: widget.projet.racine,
        chemin: widget.chemin,
        metaJson: jsonEncode(_meta),
        corps: _notes.text,
      );
      Modifications.instance.enregistre(this);
      widget.onModifie();
    } catch (e) {
      if (mounted) setState(() => _erreur = '$e');
    }
  }

  @override
  void dispose() {
    if (_modifie) {
      suivreEnregistrement(_enregistrer());
    } else {
      Modifications.instance.oublier(this);
    }
    _minuterie?.cancel();
    _notes.dispose();
    for (final c in _champsTexte.values) {
      c.dispose();
    }
    super.dispose();
  }

  Future<void> _choisirImage(String cle) async {
    final f = await openFile(acceptedTypeGroups: const [
      XTypeGroup(label: 'Images', extensions: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'heic', 'heif'], uniformTypeIdentifiers: ['public.image']),
    ]);
    if (f == null) return;
    try {
      // Une photo HEIC de l'iPad ne s'ouvrirait ni sous Linux ni dans Graphiarium.
      final connu = RegExp(r'\.(png|jpe?g|gif|webp)$', caseSensitive: false).hasMatch(f.path);
      final source = connu ? File(f.path) : await imageEnPng(f.path, cote: 2048);
      _changer(cle, await importerMedia(racine: widget.projet.racine, source: source.path));
      if (!connu) await source.parent.delete(recursive: true);
    } catch (e) {
      if (mounted) montrerErreur(context, "Cette image n'a pas pu être lue : $e");
    }
  }

  String get _univers => (Jeu.instance.vue?['theme'] as String? ?? 'fantastique').toLowerCase();

  /// Écrit des valeurs venues d'ailleurs que du clavier : les champs affichés suivent.
  void _remplir(Map<String, dynamic> valeurs) {
    for (final e in valeurs.entries) {
      _champsTexte[e.key]?.text = '${e.value ?? ''}';
      _changer(e.key, e.value);
    }
  }

  Future<void> _generer() async {
    final r = await showDialog<Map<String, dynamic>>(
      context: context,
      barrierDismissible: false,
      builder: (_) => DialogueGenererFiche(projet: widget.projet, univers: _univers, modele: _modele!, meta: {..._meta, 'nom': _nom}, notes: _notes.text),
    );
    if (r != null && mounted) _remplir(r);
  }

  /// Le champ qui décrit ce qu'on voit.
  Champ? get _champDescription {
    final l = [for (final c in _modele?.champs ?? const <Champ>[]) if (c.sorte == SorteChamp.texte || c.estTexteLong) c];
    bool parle(Champ c) => RegExp('descri|physique|apparence|aspect|visage', caseSensitive: false).hasMatch('${c.cle} ${c.titre}');
    return l.where(parle).firstOrNull ?? l.where((c) => c.estTexteLong).firstOrNull;
  }

  Future<void> _decrire(String src) async {
    final champ = _champDescription;
    final avant = (champ == null ? _notes.text : '${_meta[champ.cle] ?? ''}').trimRight();
    final r = await showDialog<({String texte, bool remplacer})>(
      context: context,
      barrierDismissible: false,
      builder: (_) => DialogueDecrireImage(
          image: '${widget.projet.racine}/$src', univers: _univers, sujet: _nom, champ: champ?.titre ?? 'Notes libres', dejaRempli: avant.isNotEmpty),
    );
    if (r == null || !mounted) return;
    final texte = r.remplacer || avant.isEmpty ? r.texte : '$avant\n\n${r.texte}';
    if (champ != null) return _remplir({champ.cle: texte});
    _notes.text = texte;
    _planifier();
  }

  /// Dessine d'après ce que la fiche contient à cet instant.
  Future<void> _dessiner(String cle) async {
    // Ce qui ne se voit pas égarerait le dessinateur.
    const invisibles = {'nom', 'role', 'etat', 'voix', 'but', 'souvenirs', 'histoire', 'usage'};
    final description = [
      for (final c in _modele!.champs)
        if (!invisibles.contains(c.cle) && (c.sorte == SorteChamp.texte || c.estTexteLong || c.estChoix) && '${_meta[c.cle] ?? ''}'.trim().isNotEmpty)
          '${c.titre} : ${_meta[c.cle]}',
    ].join('\n');
    try {
      final i = await Jeu.instance.dessinerFiche(type: _type!.id, sorte: _modele.titreSingulier, nom: _nom, description: description);
      final d = await Directory.systemTemp.createTemp('questarium-fiche');
      try {
        final f = await File('${d.path}/${_nom.replaceAll(RegExp(r'[/\\:]'), '-')}.${i.extension}').writeAsBytes(i.octets);
        final chemin = await importerMedia(racine: widget.projet.racine, source: f.path);
        if (mounted) _changer(cle, chemin);
      } finally {
        await d.delete(recursive: true);
      }
    } catch (e) {
      if (mounted) montrerErreur(context, '$e');
    }
  }

  Widget _champ(Champ champ) {
    final valeur = _meta[champ.cle];
    if (champ.estImage) {
      final src = valeur is String && valeur.isNotEmpty ? valeur : null;
      return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(champ.titre, style: Theme.of(context).textTheme.labelLarge),
        if (champ.description.isNotEmpty) Text(champ.description, style: Theme.of(context).textTheme.bodySmall),
        const SizedBox(height: 8),
        Wrap(spacing: 12, runSpacing: 8, crossAxisAlignment: WrapCrossAlignment.end, children: [
          if (src != null)
            FutureBuilder(
              future: imageDuProjet(widget.projet.racine, src),
              builder: (context, s) => s.hasData
                  ? ClipRRect(
                      borderRadius: BorderRadius.circular(8),
                      child: Image.memory(s.data!, height: 200, fit: BoxFit.cover),
                    )
                  : const SizedBox(width: 120, height: 120),
            ),
          OutlinedButton(onPressed: () => _choisirImage(champ.cle), child: Text(src == null ? 'Choisir une image…' : 'Changer…')),
          ListenableBuilder(
            listenable: Jeu.instance,
            builder: (context, _) {
              final jeu = Jeu.instance;
              return Wrap(spacing: 12, runSpacing: 8, children: [
                if (jeu.imagesPretes)
                  FilledButton.tonalIcon(
                    onPressed: jeu.dessin == null ? () => _dessiner(champ.cle) : null,
                    icon: jeu.dessin == null ? const Icon(Icons.brush_outlined, size: 18) : const SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2)),
                    label: Text(jeu.dessin != null ? 'Dessin en cours…' : src == null ? 'Dessiner' : 'Redessiner'),
                  ),
                if (src != null && jeu.iaPrete)
                  FilledButton.tonalIcon(onPressed: () => _decrire(src), icon: const Icon(Icons.image_search, size: 18), label: const Text("Décrire avec l'IA")),
              ]);
            },
          ),
          if (src != null) TextButton(onPressed: () => _changer(champ.cle, null), child: const Text('Retirer')),
        ]),
      ]);
    }
    final aide = champ.description.isEmpty ? null : champ.description;
    if (champ.estCase) {
      return CheckboxListTile(
        contentPadding: EdgeInsets.zero,
        controlAffinity: ListTileControlAffinity.leading,
        title: Text(champ.titre),
        subtitle: aide == null ? null : Text(aide),
        value: valeur == true,
        onChanged: (v) => _changer(champ.cle, v == true ? true : null),
      );
    }
    if (champ.estDate) {
      final date = valeur is String ? DateTime.tryParse(valeur) : null;
      return InputDecorator(
        decoration: InputDecoration(labelText: champ.titre, helperText: aide, border: const OutlineInputBorder()),
        child: Row(children: [
          Expanded(
            child: Text(date == null
                ? (valeur is String && valeur.isNotEmpty ? valeur : '—')
                : MaterialLocalizations.of(context).formatFullDate(date)),
          ),
          IconButton(
            icon: const Icon(Icons.calendar_month_outlined),
            tooltip: 'Choisir une date',
            onPressed: () async {
              final d = await showDatePicker(
                context: context,
                initialDate: date ?? DateTime.now(),
                firstDate: DateTime(1),
                lastDate: DateTime(9999),
              );
              if (d != null) {
                _changer(champ.cle, '${d.year.toString().padLeft(4, '0')}-${d.month.toString().padLeft(2, '0')}-${d.day.toString().padLeft(2, '0')}');
              }
            },
          ),
          if (valeur != null)
            IconButton(icon: const Icon(Icons.clear), tooltip: 'Effacer', onPressed: () => _changer(champ.cle, null)),
        ]),
      );
    }
    if (champ.estDateSouple) {
      final texte = valeur is String ? valeur : (valeur == null ? '' : '$valeur');
      final ctrl = _controleurTexte(champ.cle);
      final lue = DateSouple.lire(texte);
      final theme = Theme.of(context);
      return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        TextField(
          controller: ctrl,
          decoration: InputDecoration(
            labelText: champ.titre,
            hintText: 'Par exemple : 12 mars 1908, vers 1908, printemps 1912',
            helperText: aide,
            helperMaxLines: 3,
            border: const OutlineInputBorder(),
            suffixIcon: IconButton(
              icon: const Icon(Icons.calendar_month_outlined),
              tooltip: 'Choisir une date',
              onPressed: () async {
                final d = await showDatePicker(
                  context: context,
                  initialDate: lue.pourCalendrier ?? DateTime.now(),
                  firstDate: DateTime(1),
                  lastDate: DateTime(9999),
                );
                if (d == null) return;
                final t = DateSouple.ecrire(d);
                ctrl.text = t;
                _changer(champ.cle, t);
              },
            ),
          ),
          onChanged: (t) => _changer(champ.cle, t.trim().isEmpty ? null : t),
        ),
        if (texte.trim().isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(left: 12, top: 4),
            child: Row(children: [
              Icon(lue.comprise ? Icons.event_available_outlined : Icons.help_outline,
                  size: 14, color: lue.comprise ? theme.colorScheme.primary : theme.colorScheme.outline),
              const SizedBox(width: 4),
              Expanded(
                child: Text(
                  lue.comprise
                      ? 'Compris : ${lue.comprehension} (sert à la chronologie)'
                      : 'Gardé tel quel : sans année, ce texte ne sert pas à la chronologie',
                  style: theme.textTheme.bodySmall?.copyWith(color: lue.comprise ? null : theme.colorScheme.outline),
                ),
              ),
            ]),
          ),
      ]);
    }
    if (champ.estChoix) {
      return DropdownButtonFormField<String>(
        isExpanded: true,
        key: ValueKey('${champ.cle}=$valeur'),
        initialValue: champ.choix.contains(valeur) ? valeur as String : null,
        decoration: InputDecoration(labelText: champ.titre, helperText: aide, border: const OutlineInputBorder()),
        items: [
          const DropdownMenuItem(value: null, child: Text('—')),
          for (final c in champ.choix) DropdownMenuItem(value: c, child: Text(c)),
        ],
        onChanged: (v) => _changer(champ.cle, v),
      );
    }
    if (champ.estLienFiche) {
      final fiches = widget.projet.typesFiches
          .where((t) => champ.typeFicheLiee == null || t.id == champ.typeFicheLiee)
          .expand((t) => t.fiches)
          .toList();
      return DropdownButtonFormField<String>(
        isExpanded: true,
        key: ValueKey('${champ.cle}=$valeur'),
        initialValue: fiches.any((f) => f.chemin == valeur) ? valeur as String : null,
        decoration: InputDecoration(labelText: champ.titre, helperText: aide, border: const OutlineInputBorder()),
        items: [
          const DropdownMenuItem(value: null, child: Text('—')),
          for (final f in fiches) DropdownMenuItem(value: f.chemin, child: Text(f.nom)),
        ],
        onChanged: (v) => _changer(champ.cle, v),
      );
    }
    return TextField(
      controller: _controleurTexte(champ.cle),
      decoration: InputDecoration(labelText: champ.titre, helperText: aide, helperMaxLines: 3, border: const OutlineInputBorder()),
      keyboardType: champ.estNombre ? TextInputType.number : TextInputType.multiline,
      minLines: champ.estTexteLong ? 3 : 1,
      maxLines: champ.estTexteLong ? 8 : 1,
      textCapitalization: TextCapitalization.sentences,
      onChanged: (t) => _changer(champ.cle, champ.estNombre ? num.tryParse(t.replaceAll(',', '.')) : t),
    );
  }

  /// Relations écrites dans cette fiche : `relations: [{fiche, type, note}]`.
  List<Map<String, dynamic>> get _relations => [
        for (final r in (_meta['relations'] as List?) ?? const [])
          if (r is Map) r.cast<String, dynamic>(),
      ];

  void _ecrireRelations(List<Map<String, dynamic>> v) => _changer('relations', v.isEmpty ? null : v);

  Future<void> _editerRelation([int? indice]) async {
    // Relit les natures à chaque ouverture : une relation ou un type créé ailleurs
    // (écran Relations du manuscrit, réglages) doit être proposé tout de suite.
    try {
      final r = await listerRelations(dossier: widget.projet.racine, modelesAppli: await dossierModelesAppli());
      final types = await typesRelations(widget.projet.racine);
      _toutesRelations = r;
      _types = types;
    } catch (_) {}
    if (!mounted) return;
    final liste = _relations;
    final r = await showDialog<Map<String, dynamic>>(
      context: context,
      builder: (_) => DialogueRelation(
        projet: widget.projet,
        depuis: widget.chemin,
        initiale: indice == null ? null : liste[indice],
        natures: {
          for (final t in _types) t.nom,
          for (final r in _toutesRelations) r.nature,
          for (final r in liste) '${r['type'] ?? ''}',
        }.where((n) => n.isNotEmpty).toList(),
      ),
    );
    if (r == null) return;
    indice == null ? liste.add(r) : liste[indice] = r;
    _ecrireRelations(liste);
  }

  Widget _sectionRelations(ThemeData theme) {
    final annuaire = AnnuaireFiches(widget.projet);
    final liste = _relations;
    final entrantes = _toutesRelations.where((r) => r.vers == widget.chemin && r.de != widget.chemin).toList();
    final nomIci = (_meta['nom'] as String?) ?? 'cette fiche';
    Widget lien(String chemin) => InkWell(
          onTap: widget.onOuvrirFiche == null ? null : () => widget.onOuvrirFiche!(chemin),
          child: Text(annuaire.nom(chemin), style: TextStyle(color: theme.colorScheme.primary, fontWeight: FontWeight.w600)),
        );
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Row(children: [
        Expanded(child: Text('Relations', style: theme.textTheme.titleMedium)),
        TextButton.icon(onPressed: () => _editerRelation(), icon: const Icon(Icons.add_link), label: const Text('Ajouter une relation')),
      ]),
      if (liste.isEmpty && entrantes.isEmpty)
        Text('Aucune relation. Exemple : « sœur de » Jean, « habite à » Le port.', style: theme.textTheme.bodySmall),
      for (final (i, r) in liste.indexed)
        ListTile(
          contentPadding: EdgeInsets.zero,
          leading: Icon(AnnuaireFiches.icone(annuaire.fiches['${r['fiche']}']?.typeId ?? '')),
          title: Wrap(spacing: 6, children: [Text('${r['type'] ?? ''}'), lien('${r['fiche']}')]),
          subtitle: '${r['note'] ?? ''}'.isEmpty ? null : Text('${r['note']}'),
          trailing: Row(mainAxisSize: MainAxisSize.min, children: [
            IconButton(tooltip: 'Modifier', icon: const Icon(Icons.edit_outlined), onPressed: () => _editerRelation(i)),
            IconButton(
              tooltip: 'Retirer',
              icon: const Icon(Icons.link_off),
              onPressed: () => _ecrireRelations(liste..removeAt(i)),
            ),
          ]),
        ),
      if (entrantes.isNotEmpty) ...[
        const SizedBox(height: 8),
        Text('Indiquées dans d\'autres fiches', style: theme.textTheme.labelLarge),
        for (final r in entrantes)
          if (inverseDe(r.nature, _types) case final inverse?)
            // Inverse connu : « enfant de Jean » plutôt que « Jean parent de Alice ».
            ListTile(
              contentPadding: EdgeInsets.zero,
              leading: Icon(AnnuaireFiches.icone(annuaire.fiches[r.de]?.typeId ?? '')),
              title: Wrap(spacing: 6, children: [Text(inverse), lien(r.de)]),
              subtitle: Text([if (r.note.isNotEmpty) r.note, 'indiqué dans la fiche de ${annuaire.nom(r.de)}'].join(' · ')),
            )
          else
            ListTile(
              contentPadding: EdgeInsets.zero,
              leading: Icon(AnnuaireFiches.icone(annuaire.fiches[r.de]?.typeId ?? '')),
              title: Wrap(spacing: 6, children: [lien(r.de), Text(r.nature), Text(nomIci)]),
              subtitle: r.note.isEmpty ? null : Text(r.note),
            ),
      ],
    ]);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    if (_erreur != null) return Center(child: Text(_erreur!, style: TextStyle(color: theme.colorScheme.error)));
    if (!_charge) return const Center(child: CircularProgressIndicator());
    final modele = _modele;
    return ListeCentree(largeurMax: 720, padding: const EdgeInsets.all(24),
          children: [
            Row(children: [
              Expanded(child: Text((modele?.titreSingulier ?? 'Fiche').toUpperCase(), style: theme.textTheme.labelMedium)),
              ListenableBuilder(
                listenable: Jeu.instance,
                builder: (context, _) => !Jeu.instance.iaPrete || modele == null
                    ? const SizedBox.shrink()
                    : FilledButton.tonalIcon(onPressed: _generer, icon: const Icon(Icons.auto_awesome, size: 18), label: const Text('Générer / compléter')),
              ),
              if (widget.onSupprimer != null)
                IconButton(tooltip: 'Supprimer la fiche', icon: const Icon(Icons.delete_outline), onPressed: _supprimer),
            ]),
            const SizedBox(height: 12),
            // Les relations sont dans le dernier onglet, même quand le modèle n'en définit pas.
            Builder(builder: (context) {
              final onglets = [if (modele != null && modele.onglets.isNotEmpty) ...modele.onglets else 'Fiche'];
              final relations = onglets.length;
              final courant = _onglet.clamp(0, relations);
              final n = _relations.length +
                  _toutesRelations.where((r) => r.vers == widget.chemin && r.de != widget.chemin).length;
              return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                DefaultTabController(
                  key: ValueKey('onglets-${onglets.length}'),
                  length: relations + 1,
                  initialIndex: courant,
                  child: TabBar(
                    isScrollable: true,
                    tabAlignment: TabAlignment.start,
                    onTap: (i) => setState(() => _onglet = i),
                    tabs: [for (final o in onglets) Tab(text: o), Tab(text: n > 0 ? 'Relations ($n)' : 'Relations')],
                  ),
                ),
                const SizedBox(height: 20),
                if (courant == relations)
                  Card.outlined(
                    margin: EdgeInsets.zero,
                    child: Padding(padding: const EdgeInsets.fromLTRB(16, 8, 8, 8), child: _sectionRelations(theme)),
                  )
                else ...[
                  if (modele != null)
                    for (final champ in modele.onglets.isEmpty ? modele.champs : modele.champsDe(onglets[courant])) ...[
                      _champ(champ),
                      const SizedBox(height: 16),
                    ],
                  TextField(
                      controller: _notes,
                      decoration: const InputDecoration(labelText: 'Notes libres', border: OutlineInputBorder(), alignLabelWithHint: true),
                      minLines: 6,
                      maxLines: null,
                      textCapitalization: TextCapitalization.sentences,
                      onChanged: (_) => _planifier(),
                    ),
                ],
              ]);
            }),
            const SizedBox(height: 16),
            Text(
              'Les champs viennent du modèle de fiche. Pour les changer : roue dentée, onglet « Modèles de fiches ».',
              style: theme.textTheme.bodySmall,
            ),
          ],
        );
  }
}

/// Fenêtre d'une relation. Sans [depuis], on choisit aussi la fiche de départ ;
/// elle est alors renvoyée sous la clé `de`.
class DialogueRelation extends StatefulWidget {
  const DialogueRelation({super.key, required this.projet, this.depuis, required this.natures, this.initiale});
  final ProjetInfo projet;
  final String? depuis;
  final List<String> natures;
  final Map<String, dynamic>? initiale;

  @override
  State<DialogueRelation> createState() => DialogueRelationState();
}

class DialogueRelationState extends State<DialogueRelation> {
  late String? _fiche = widget.initiale?['fiche'] as String?;
  late String? _de = widget.depuis ?? widget.initiale?['de'] as String?;
  late final _nature = TextEditingController(text: '${widget.initiale?['type'] ?? ''}');
  late final _note = TextEditingController(text: '${widget.initiale?['note'] ?? ''}');

  void _valider() {
    if (_de == null || _fiche == null || _fiche == _de || _nature.text.trim().isEmpty) return;
    Navigator.of(context).pop(<String, dynamic>{
      if (widget.depuis == null) 'de': _de,
      'fiche': _fiche,
      'type': _nature.text.trim(),
      if (_note.text.trim().isNotEmpty) 'note': _note.text.trim(),
    });
  }

  @override
  Widget build(BuildContext context) {
    final annuaire = AnnuaireFiches(widget.projet);
    final toutes = annuaire.fiches.entries.toList()
      ..sort((a, b) => a.value.nom.toLowerCase().compareTo(b.value.nom.toLowerCase()));
    final fiches = toutes.where((e) => e.key != _de).toList();
    DropdownMenuItem<String> entree(MapEntry<String, ({String nom, String type, String typeId})> e) => DropdownMenuItem(
          value: e.key,
          child: Row(children: [
            Icon(AnnuaireFiches.icone(e.value.typeId), size: 18),
            const SizedBox(width: 8),
            Text(e.value.nom),
            const SizedBox(width: 6),
            Text('(${e.value.type})', style: Theme.of(context).textTheme.bodySmall),
          ]),
        );
    return AlertDialog(
      title: Text(widget.initiale == null ? 'Nouvelle relation' : 'Relation'),
      content: SizedBox(
        width: 480,
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          if (widget.depuis == null) ...[
            DropdownButtonFormField<String>(
              initialValue: _de,
              isExpanded: true,
              decoration: const InputDecoration(labelText: 'Qui (ou quoi)'),
              items: [for (final e in toutes) entree(e)],
              onChanged: (v) => setState(() => _de = v),
            ),
            const SizedBox(height: 12),
          ],
          Autocomplete<String>(
            initialValue: _nature.value,
            optionsBuilder: (v) {
              final q = simplifierTexte(v.text.trim());
              return widget.natures.where((n) => simplifierTexte(n).contains(q));
            },
            onSelected: (v) => _nature.text = v,
            fieldViewBuilder: (context, c, focus, _) => TextField(
              controller: c,
              focusNode: focus,
              autofocus: true,
              onChanged: (v) => _nature.text = v,
              decoration: const InputDecoration(labelText: 'Nature du lien', helperText: 'Par exemple : sœur de, habite à, rival de'),
            ),
          ),
          const SizedBox(height: 12),
          DropdownButtonFormField<String>(
            initialValue: fiches.any((e) => e.key == _fiche) ? _fiche : null,
            isExpanded: true,
            decoration: const InputDecoration(labelText: 'Avec'),
            items: [for (final e in fiches) entree(e)],
            onChanged: (v) => setState(() => _fiche = v),
          ),
          const SizedBox(height: 12),
          TextField(controller: _note, decoration: const InputDecoration(labelText: 'Précision (facultatif)')),
        ]),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text('Annuler')),
        FilledButton(onPressed: _valider, child: const Text('Valider')),
      ],
    );
  }
}

/// Minuscules sans accents, pour chercher « soeur » et trouver « sœur ».
String simplifierTexte(String s) {
  const de = 'àâäáãéèêëíìîïóòôöõúùûüçÿñ';
  const vers = 'aaaaaeeeeiiiiooooouuuucyn';
  final b = StringBuffer();
  for (final c in s.toLowerCase().split('')) {
    final i = de.indexOf(c);
    b.write(c == 'œ' ? 'oe' : c == 'æ' ? 'ae' : i >= 0 ? vers[i] : c);
  }
  return b.toString();
}

