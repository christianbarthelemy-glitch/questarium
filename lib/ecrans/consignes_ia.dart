// Réglages → Assistance IA → Consignes de l'IA, d'après Graphiarium : voir et modifier ce qui
// est envoyé à l'IA pour chaque tâche, pour toutes les aventures ou pour celle qui est ouverte,
// revenir aux consignes du jeu, les exporter et les importer.
import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../ia/consignes.dart';
import '../stockage.dart';
import 'liste_centree.dart';

bool get _mobile => Platform.isAndroid || Platform.isIOS;
String get _nomAventure => (ConsignesIa.instance.aventure ?? '').split(RegExp(r'[\\/]')).last;

/// La ligne qui mène à cet écran.
class LigneConsignes extends StatelessWidget {
  const LigneConsignes({super.key, this.niveau = NiveauConsigne.toutes});
  final NiveauConsigne niveau;
  @override
  Widget build(BuildContext context) => ListTile(
        key: const Key('consignes'),
        contentPadding: EdgeInsets.zero,
        leading: const Icon(Icons.edit_note),
        title: const Text("Consignes de l'IA"),
        subtitle: const Text("Lire et réécrire ce qui est demandé à l'IA pour raconter, comprendre vos actions, inventer un personnage…"),
        trailing: const Icon(Icons.chevron_right),
        onTap: () => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => EcranConsignesIa(niveau: niveau))),
      );
}

class EcranConsignesIa extends StatefulWidget {
  const EcranConsignesIa({super.key, this.niveau = NiveauConsigne.toutes});
  final NiveauConsigne niveau;

  @override
  State<EcranConsignesIa> createState() => _EcranConsignesIaState();
}

class _EcranConsignesIaState extends State<EcranConsignesIa> {
  final _consignes = ConsignesIa.instance;
  late NiveauConsigne _niveau = widget.niveau;

  @override
  void initState() {
    super.initState();
    _consignes.relire();
  }

  void _message(String t) {
    if (mounted) ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(t)));
  }

  Future<void> _toutRetablir() async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: const Text('Rétablir toutes les consignes ?'),
        content: Text(_niveau == NiveauConsigne.toutes
            ? 'Toutes les consignes reviennent à celles de Questarium, sauf celles modifiées pour une aventure en particulier.'
            : 'Les consignes de cette aventure reviennent à celles de toutes vos aventures.'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
          FilledButton(onPressed: () => Navigator.pop(c, true), child: const Text('Rétablir')),
        ],
      ),
    );
    if (ok == true) await _consignes.toutRetablir(_niveau);
  }

  Future<void> _exporter() async {
    final nom = 'consignes-questarium-${DateTime.now().toIso8601String().substring(0, 10)}.json';
    try {
      String chemin;
      if (_mobile) {
        final d = Directory('${(await dossierRomans()).path}/${ConsignesIa.nomDossier}');
        await d.create(recursive: true);
        chemin = '${d.path}/$nom';
      } else {
        final ou = await getSaveLocation(suggestedName: nom, acceptedTypeGroups: const [XTypeGroup(label: 'Consignes (JSON)', extensions: ['json'])]);
        if (ou == null) return;
        chemin = ou.path.toLowerCase().endsWith('.json') ? ou.path : '${ou.path}.json';
      }
      await File(chemin).writeAsString(_consignes.exporter(_niveau), flush: true);
      _message('Consignes exportées dans ${cheminLisible(chemin)}');
    } catch (e) {
      _message("L'export a échoué : $e");
    }
  }

  Future<void> _importer() async {
    try {
      final f = await openFile(acceptedTypeGroups: const [
        XTypeGroup(label: 'Consignes (JSON)', extensions: ['json'], mimeTypes: ['application/json'], uniformTypeIdentifiers: ['public.json']),
      ]);
      if (f == null) return;
      final n = await _consignes.importer(await f.readAsString(), _niveau);
      _message(switch (n) { 0 => 'Ces consignes sont déjà les vôtres.', 1 => '1 consigne importée.', _ => '$n consignes importées.' });
    } catch (e) {
      _message('Import impossible : ${e is FormatException ? e.message : e}');
    }
  }

  Widget _ligne(ActionConsigne a) {
    final theme = Theme.of(context);
    final ici = _consignes.modifiee(a.id, _niveau);
    final ailleurs = !ici && _niveau == NiveauConsigne.aventure && _consignes.modifiee(a.id, NiveauConsigne.toutes);
    return ListTile(
      key: Key('consigne-${a.id}'),
      contentPadding: const EdgeInsets.symmetric(horizontal: 8),
      leading: Icon(ici ? Icons.edit : Icons.chat_outlined, color: ici ? theme.colorScheme.primary : null),
      title: Text(a.nom),
      subtitle: Text([a.description, if (ici) 'Modifiée par vous.', if (ailleurs) 'Modifiée pour toutes vos aventures.'].join(' ')),
      trailing: ici
          ? IconButton(
              icon: const Icon(Icons.settings_backup_restore),
              tooltip: 'Rétablir',
              onPressed: () => _consignes.modifier(a.id, _niveau, null),
            )
          : const Icon(Icons.chevron_right),
      onTap: () => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => EditeurConsigne(action: a, niveau: _niveau))),
    );
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: _consignes,
        builder: (context, _) {
          final theme = Theme.of(context);
          final ouverte = _consignes.aventure != null;
          if (!ouverte) _niveau = NiveauConsigne.toutes;
          return Scaffold(
            appBar: AppBar(
              title: const Text("Consignes de l'IA"),
              actions: [
                PopupMenuButton<VoidCallback>(
                  onSelected: (f) => f(),
                  itemBuilder: (_) => [
                    PopupMenuItem(value: _exporter, child: const ListTile(leading: Icon(Icons.upload_file), title: Text('Exporter ces consignes'))),
                    PopupMenuItem(value: _importer, child: const ListTile(leading: Icon(Icons.download), title: Text('Importer des consignes'))),
                    const PopupMenuDivider(),
                    PopupMenuItem(value: _toutRetablir, child: const ListTile(leading: Icon(Icons.settings_backup_restore), title: Text('Tout rétablir'))),
                  ],
                ),
              ],
            ),
            body: ListeCentree(largeurMax: 760, padding: const EdgeInsets.all(16), children: [
              Text(
                "Pour chaque tâche, Questarium envoie à l'IA un rôle et une demande. Vous pouvez les lire et les réécrire. "
                'Les mots entre accolades, comme {situation}, sont remplacés au moment de l\'envoi. '
                '« Rétablir » redonne toujours la consigne de Questarium.',
                style: theme.textTheme.bodyMedium,
              ),
              if (ouverte) ...[
                const SizedBox(height: 12),
                SegmentedButton<NiveauConsigne>(
                  segments: const [
                    ButtonSegment(value: NiveauConsigne.toutes, label: Text('Toutes mes aventures')),
                    ButtonSegment(value: NiveauConsigne.aventure, label: Text('Cette aventure')),
                  ],
                  selected: {_niveau},
                  onSelectionChanged: (v) => setState(() => _niveau = v.first),
                ),
              ],
              const SizedBox(height: 4),
              Text(
                _niveau == NiveauConsigne.toutes
                    ? 'Ces consignes servent dans toutes vos aventures, sur tous vos appareils synchronisés.'
                    : 'Ces consignes ne servent que dans « $_nomAventure », et passent avant celles de toutes vos aventures.',
                style: theme.textTheme.bodySmall,
              ),
              const SizedBox(height: 12),
              for (final a in _consignes.actions) _ligne(a),
            ]),
          );
        },
      );
}

/// Modifier la consigne d'une tâche.
class EditeurConsigne extends StatefulWidget {
  const EditeurConsigne({super.key, required this.action, required this.niveau});
  final ActionConsigne action;
  final NiveauConsigne niveau;

  @override
  State<EditeurConsigne> createState() => _EditeurConsigneState();
}

class _EditeurConsigneState extends State<EditeurConsigne> {
  final _consignes = ConsignesIa.instance;
  late final Consigne _depart = _consignes.effective(widget.action.id, widget.niveau);
  late final _systeme = TextEditingController(text: _depart.systeme);
  late final _demande = TextEditingController(text: _depart.demande);
  late TextEditingController _dernier = _demande;
  bool _apercu = false;

  Consigne get _actuelle => Consigne(systeme: _systeme.text, demande: _demande.text);

  /// Les consignes ajoutées à la fin d'une autre n'ont pas de rôle à elles.
  bool get _sansRole => widget.action.defaut.systeme.isEmpty;

  @override
  void initState() {
    super.initState();
    for (final c in [_systeme, _demande]) {
      c.addListener(() => setState(() {}));
    }
  }

  @override
  void dispose() {
    _systeme.dispose();
    _demande.dispose();
    super.dispose();
  }

  void _inserer(String balise) {
    final c = _dernier, sel = c.selection;
    final debut = sel.isValid ? sel.start : c.text.length, fin = sel.isValid ? sel.end : c.text.length;
    c.value = TextEditingValue(text: c.text.replaceRange(debut, fin, balise), selection: TextSelection.collapsed(offset: debut + balise.length));
  }

  Future<void> _enregistrer() async {
    try {
      await _consignes.modifier(widget.action.id, widget.niveau, _actuelle);
      if (mounted) Navigator.of(context).pop();
    } catch (e) {
      if (mounted) ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text("L'enregistrement a échoué : $e")));
    }
  }

  void _retablir() {
    final r = _consignes.reference(widget.action.id, widget.niveau);
    _systeme.text = r.systeme;
    _demande.text = r.demande;
  }

  /// Quitter sans perdre ce qui vient d'être écrit.
  Future<void> _quitter() async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: const Text('Abandonner vos modifications ?'),
        content: const Text("Cette consigne n'est pas enregistrée."),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, true), child: const Text('Abandonner')),
          FilledButton(onPressed: () => Navigator.pop(c, false), child: const Text('Continuer à écrire')),
        ],
      ),
    );
    if (ok == true && mounted) Navigator.of(context).pop();
  }

  Future<void> _comparer() => showDialog<void>(
        context: context,
        builder: (c) {
          final theme = Theme.of(c), ref = widget.action.defaut;
          Widget bloc(String titre, String avant, String apres) => Padding(
                padding: const EdgeInsets.only(top: 12),
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text(titre, style: theme.textTheme.titleSmall),
                  const SizedBox(height: 4),
                  Text.rich(TextSpan(style: theme.textTheme.bodySmall, children: [
                    for (final (t, g) in differences(avant, apres))
                      TextSpan(
                        text: t,
                        style: switch (g) {
                          -1 => TextStyle(color: theme.colorScheme.error, decoration: TextDecoration.lineThrough),
                          1 => TextStyle(color: theme.colorScheme.primary, fontWeight: FontWeight.w700, decoration: TextDecoration.underline),
                          _ => null,
                        },
                      ),
                  ])),
                ]),
              );
          return AlertDialog(
            title: const Text('Comparer à la consigne de Questarium'),
            content: SizedBox(
              width: 720,
              child: SingleChildScrollView(
                child: ref == _actuelle
                    ? const Text('Aucune différence.')
                    : Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
                        const Text('Barré : retiré. Souligné : ajouté.'),
                        if (ref.systeme != _systeme.text) bloc("Rôle donné à l'IA", ref.systeme, _systeme.text),
                        if (ref.demande != _demande.text) bloc('Demande', ref.demande, _demande.text),
                      ]),
              ),
            ),
            actions: [TextButton(onPressed: () => Navigator.pop(c), child: const Text('Fermer'))],
          );
        },
      );

  Widget _champ(String cle, String titre, TextEditingController c) => Padding(
        padding: const EdgeInsets.only(top: 16),
        child: Focus(
          onFocusChange: (f) {
            if (f) _dernier = c;
          },
          child: TextField(
            key: Key(cle),
            controller: c,
            minLines: 4,
            maxLines: null,
            style: const TextStyle(fontSize: 14, height: 1.4),
            decoration: InputDecoration(labelText: titre, alignLabelWithHint: true, border: const OutlineInputBorder()),
          ),
        ),
      );

  Widget _alerte(IconData icone, Color couleur, String texte) => Padding(
        padding: const EdgeInsets.only(top: 8),
        child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Icon(icone, size: 18, color: couleur),
          const SizedBox(width: 6),
          Expanded(child: Text(texte, style: TextStyle(color: couleur))),
        ]),
      );

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context), a = widget.action;
    final presentes = variablesDe(_actuelle);
    String balises(Iterable<String> v) => v.map((v) => '{$v}').join(', ');
    final manquantes = a.obligatoires.where((v) => !presentes.contains(v)), inconnues = presentes.where((v) => !a.variables.containsKey(v));
    return PopScope(
      canPop: _actuelle == _depart,
      onPopInvokedWithResult: (parti, _) {
        if (!parti) _quitter();
      },
      child: Scaffold(
        appBar: AppBar(
          title: Text(a.nom),
          actions: [
            IconButton(icon: const Icon(Icons.compare_arrows), tooltip: 'Comparer à la consigne de Questarium', onPressed: _comparer),
            IconButton(icon: const Icon(Icons.settings_backup_restore), tooltip: 'Rétablir', onPressed: _retablir),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 8),
              child: FilledButton(onPressed: manquantes.isEmpty ? _enregistrer : null, child: const Text('Enregistrer')),
            ),
          ],
        ),
        body: ListeCentree(largeurMax: 860, padding: const EdgeInsets.all(16), children: [
          Text(a.description, style: theme.textTheme.bodyMedium),
          Text(
            widget.niveau == NiveauConsigne.toutes ? 'Enregistrée pour toutes vos aventures.' : 'Enregistrée pour « $_nomAventure » seulement.',
            style: theme.textTheme.bodySmall,
          ),
          if (a.avertissement.isNotEmpty) _alerte(Icons.info_outline, theme.colorScheme.primary, a.avertissement),
          if (manquantes.isNotEmpty) _alerte(Icons.error_outline, theme.colorScheme.error, "Il manque ${balises(manquantes)} : l'IA ne recevrait pas ce qu'il lui faut."),
          if (inconnues.isNotEmpty) _alerte(Icons.warning_amber, theme.colorScheme.error, 'Questarium ne connaît pas ${balises(inconnues)} : ce texte partira tel quel.'),
          ExpansionTile(
            tilePadding: EdgeInsets.zero,
            shape: const Border(),
            title: const Text('Variables'),
            subtitle: const Text('Touchez un nom pour l\'insérer à la position du curseur.'),
            childrenPadding: const EdgeInsets.only(bottom: 8),
            children: [
              for (final v in a.variables.entries)
                ListTile(dense: true, contentPadding: EdgeInsets.zero, title: Text('{${v.key}}'), subtitle: Text(v.value), onTap: () => _inserer('{${v.key}}')),
              ListTile(
                dense: true,
                contentPadding: EdgeInsets.zero,
                title: const Text('[[ … ]]'),
                subtitle: const Text('Partie facultative : disparaît si une variable qu\'elle contient est vide. [[ A || B ]] donne A si ses variables ont une valeur, sinon B.'),
                onTap: () => _inserer('[[  ]]'),
              ),
            ],
          ),
          if (!_sansRole) _champ('role', "Rôle donné à l'IA", _systeme),
          _champ('demande', _sansRole ? 'Consigne' : 'Demande', _demande),
          const SizedBox(height: 16),
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: const Text("Voir ce que l'IA recevra"),
            subtitle: Text("Rempli avec ${_consignes.aventure == null ? 'des exemples' : 'la situation de votre aventure, ou des exemples'}. Rien n'est envoyé."),
            value: _apercu,
            onChanged: (v) => setState(() => _apercu = v),
          ),
          if (_apercu)
            for (final m in ConsignesIa.apercu(a.id, _actuelle))
              Container(
                margin: const EdgeInsets.only(top: 8),
                padding: const EdgeInsets.all(12),
                color: theme.colorScheme.surfaceContainerHigh,
                child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                  if (!_sansRole) Text(m.role == 'system' ? 'Rôle' : 'Demande', style: theme.textTheme.titleSmall),
                  Text(m.contenu.trim(), style: theme.textTheme.bodySmall),
                ]),
              ),
        ]),
      ),
    );
  }
}
