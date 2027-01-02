// Réglages de l'IA, repris de Graphiarium : service en ligne, modèle local (conseillé,
// Hugging Face ou fichier), mémoire de lecture.
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../fichiers_en_place.dart';
import '../ia/assistant.dart';
import '../ia/en_ligne.dart';
import '../ia/modeles.dart';
import '../ia/pannes.dart';
import '../ia/telechargement_ia.dart';
import '../reglages.dart';
import '../src/rust/api/ia.dart';
import 'consignes_ia.dart';
import 'liste_centree.dart';

class ReglagesIa extends StatefulWidget {
  const ReglagesIa({super.key});

  @override
  State<ReglagesIa> createState() => _ReglagesIaState();
}

class _ReglagesIaState extends State<ReglagesIa> {
  InfosMateriel? _materiel;
  List<String> _architectures = const [];
  List<FichierModele> _installes = const [];
  Map<String, dynamic>? _panne;

  @override
  void initState() {
    super.initState();
    TelechargementsIa.instance.addListener(_actualiser);
    Reglages.instance.addListener(_redessiner);
    _charger();
  }

  @override
  void dispose() {
    TelechargementsIa.instance.removeListener(_actualiser);
    Reglages.instance.removeListener(_redessiner);
    super.dispose();
  }

  void _actualiser() => _chargerInstalles();

  void _redessiner() {
    if (mounted) setState(() {});
  }

  Future<void> _charger() async {
    _materiel = await infosMateriel();
    _architectures = await architecturesPrisesEnCharge();
    _panne = (await PannesIa.lire()).lastOrNull;
    await _chargerInstalles();
  }

  Future<void> _chargerInstalles() async {
    final l = await TelechargementsIa.instance.installes();
    if (mounted) setState(() => _installes = l);
  }

  static String _quand(String date) {
    final d = DateTime.parse(date);
    String deux(int n) => n.toString().padLeft(2, '0');
    return 'le ${deux(d.day)}/${deux(d.month)} à ${d.hour} h ${deux(d.minute)}';
  }

  Verdict? _verdict(FichierModele m) =>
      _materiel == null ? null : evaluer(m, Reglages.instance.iaContexte, _materiel!, _architectures);

  Future<void> _importer() async {
    final presents = await FichiersEnPlace.modelesPresents();
    if (!mounted) return;
    var f = presents.isEmpty ? const EnPlace('') : await _proposer(presents);
    if (f != null && f.chemin.isEmpty) f = await FichiersEnPlace.fichier('Modèle GGUF', ['gguf']);
    if (f == null || !mounted) return;
    final taille = await File(f.actuel).length();
    final erreur = await verifierFichier(f.actuel);
    if (!mounted) return;
    if (erreur != null) {
      await showDialog<void>(
        context: context,
        builder: (c) => AlertDialog(
          title: const Text('Modèle inutilisable'),
          content: SizedBox(width: 460, child: Text(erreur)),
          actions: [FilledButton(onPressed: () => Navigator.pop(c), child: const Text('OK'))],
        ),
      );
      return;
    }
    await TelechargementsIa.instance.importer(
        await completerDepuisFichier(FichierModele(depot: FichierModele.local_, fichier: f.chemin, signet: f.signet, taille: taille), await dossierModelesIa()));
  }

  /// Les modèles d'autres logiciels trouvés sur cet ordinateur. Chemin vide : en choisir un autre.
  Future<EnPlace?> _proposer(List<File> presents) => showDialog<EnPlace>(
        context: context,
        builder: (c) => AlertDialog(
          title: const Text('Modèles déjà sur cet ordinateur'),
          content: SizedBox(
            width: 560,
            child: Column(mainAxisSize: MainAxisSize.min, children: [
              const Text('Le modèle choisi est utilisé là où il est : rien n\'est copié, déplacé ni supprimé.'),
              const SizedBox(height: 8),
              Flexible(
                child: ListView(shrinkWrap: true, children: [
                  for (final f in presents)
                    ListTile(
                      dense: true,
                      title: Text(f.path.split('/').last),
                      subtitle: Text('${enOctets(f.lengthSync())} · ${f.parent.path}'),
                      onTap: () => Navigator.pop(c, EnPlace(f.path)),
                    ),
                ]),
              ),
            ]),
          ),
          actions: [
            TextButton(onPressed: () => Navigator.pop(c), child: const Text('Annuler')),
            FilledButton.tonal(onPressed: () => Navigator.pop(c, const EnPlace('')), child: const Text('Choisir un autre fichier…')),
          ],
        ),
      );

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final r = Reglages.instance;
    final choisi = AssistantIa.instance.choisi;
    final dl = TelechargementsIa.instance;
    final autresInstalles = _installes.where((m) => !modelesConseilles.any((c) => c.cle == m.cle)).toList();
    return ListeCentree(largeurMax: 760, padding: const EdgeInsets.all(20), children: [
          Text(
            "L'IA comprend ce que vous écrivez, raconte l'aventure et fait parler les personnages. "
            "Les dés, les blessures et les récompenses restent décidés par le programme.",
            style: theme.textTheme.bodyMedium,
          ),
          const SizedBox(height: 12),
          SegmentedButton<String>(
            segments: const [
              ButtonSegment(value: 'en_ligne', icon: Icon(Icons.cloud_outlined), label: Text('En ligne')),
              ButtonSegment(value: 'local', icon: Icon(Icons.memory), label: Text('Sur cet appareil')),
              ButtonSegment(value: 'aucune', icon: Icon(Icons.block), label: Text('Aucune')),
            ],
            selected: {r.iaSource},
            onSelectionChanged: (v) => r.modifier((r) => r.iaSource = v.first),
          ),
          const LigneConsignes(),
          if (!r.iaCoupee)
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: const Text('Raconter chaque scène'),
              subtitle: const Text("Sinon, l'IA sert seulement à comprendre ce que vous écrivez : plus rapide et moins cher."),
              value: r.iaRecits,
              onChanged: (v) => r.modifier((r) => r.iaRecits = v),
            ),
          if (r.iaEnLigne) const ReglagesEnLigne(),
          if (r.iaSource == 'local') ...[
            if (_materiel != null) ...[
              const SizedBox(height: 12),
              Row(children: [
                Icon(Icons.memory, size: 18, color: theme.colorScheme.primary),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    'Cet appareil : ${enGo(_materiel!.ramTotale.toInt())} de mémoire '
                    '(${enGo(_materiel!.ramDisponible.toInt())} libres en ce moment), ${_materiel!.coeurs} cœurs.',
                    style: theme.textTheme.bodySmall,
                  ),
                ),
              ]),
            ],
            if (_panne case final p?) ...[
              const SizedBox(height: 8),
              SelectableText(
                "Dernière panne de l'IA, ${_quand(p['date'] as String)}${p['reparee'] == true ? ', réparée par un second essai' : ''} : ${p['message']}",
                style: theme.textTheme.bodySmall,
              ),
            ],
            const SuiviTelechargementsIa(),
            const SizedBox(height: 20),
            Text('Modèles conseillés', style: theme.textTheme.titleSmall),
            const SizedBox(height: 8),
            for (final m in modelesConseilles)
              _CarteModele(
                modele: m,
                verdict: _verdict(m),
                installe: _installes.any((i) => i.cle == m.cle),
                actif: choisi?.cle == m.cle,
                telechargement: dl.de(m),
              ),
            if (autresInstalles.isNotEmpty) ...[
              const SizedBox(height: 12),
              Text('Autres modèles installés', style: theme.textTheme.titleSmall),
              const SizedBox(height: 8),
              for (final m in autresInstalles)
                _CarteModele(modele: m, verdict: _verdict(m), installe: true, actif: choisi?.cle == m.cle, telechargement: dl.de(m)),
            ],
            for (final m in {for (final t in dl.enCours.values) t.modele.cle: t.modele, for (final m in dl.aReprendre) m.cle: m}.values)
              if (!modelesConseilles.any((c) => c.cle == m.cle) && !_installes.any((i) => i.cle == m.cle))
                _CarteModele(modele: m, verdict: _verdict(m), installe: false, actif: false, telechargement: dl.de(m)),
            const SizedBox(height: 8),
            Wrap(spacing: 8, runSpacing: 8, children: [
              OutlinedButton.icon(
                icon: const Icon(Icons.search),
                label: const Text('Chercher sur Hugging Face'),
                onPressed: _materiel == null
                    ? null
                    : () => showDialog(context: context, builder: (_) => _RechercheHf(materiel: _materiel!, architectures: _architectures)),
              ),
              OutlinedButton.icon(
                icon: const Icon(Icons.file_open_outlined),
                label: const Text('Utiliser un modèle déjà sur cet appareil'),
                onPressed: _importer,
              ),
            ]),
            const SizedBox(height: 4),
            Text(
              Platform.isIOS
                  ? "Un fichier .gguf visible dans l'app Fichiers. Il reste à sa place, et Questarium ne le supprimera jamais. Les modèles rangés à l'intérieur "
                      "d'une autre application, comme Graphiarium, ne sont pas accessibles : l'iPad l'interdit."
                  : 'Un fichier .gguf de Graphiarium, de LM Studio ou d\'ailleurs. Il reste à sa place, et Questarium ne le supprimera jamais.',
              style: theme.textTheme.bodySmall,
            ),
            const SizedBox(height: 24),
            _EspaceDisque(cle: _installes.length + dl.enCours.length),
            const SizedBox(height: 24),
            Text('Mémoire de lecture', style: theme.textTheme.titleSmall),
            Text(
              "Ce que l'IA relit de la partie avant de répondre. Plus elle est grande, plus il faut de mémoire et de patience.",
              style: theme.textTheme.bodySmall,
            ),
            const SizedBox(height: 8),
            DropdownButtonFormField<int>(
              initialValue: contextesIa.containsKey(r.iaContexte) ? r.iaContexte : contextesIa.keys.first,
              decoration: const InputDecoration(border: OutlineInputBorder()),
              items: [for (final e in contextesIa.entries) DropdownMenuItem(value: e.key, child: Text(e.value))],
              onChanged: (v) {
                if (v != null) r.modifier((r) => r.iaContexte = v);
              },
            ),
            if (Platform.isLinux)
              SwitchListTile(
                key: const Key('puce'),
                contentPadding: EdgeInsets.zero,
                title: const Text('Utiliser la puce graphique'),
                subtitle: Text(switch (AssistantIa.instance.puce) {
                  _ when !r.iaPuce => "L'IA travaille sur le processeur seul, avec un texte plus court à relire. Questarium coupe ce réglage de lui-même si la puce graphique le fait fermer.",
                  null => "L'IA lit la situation plus vite. S'il n'y a pas de puce utilisable, le processeur s'en charge.",
                  '' => "Aucune puce graphique utilisable, ou pas assez de mémoire pour ce modèle : l'IA travaille sur le processeur.",
                  final p => 'En service : $p.',
                }),
                value: r.iaPuce,
                onChanged: (v) => r.modifier((r) {
                  r.iaPuce = v;
                  r.iaPuceEchecs = 0;
                }),
              ),
            if (choisi != null && _verdict(choisi) != null) ...[
              const SizedBox(height: 6),
              _LigneVerdict(_verdict(choisi)!),
            ],
          ],
        
    ]);
  }
}

class _LigneVerdict extends StatelessWidget {
  const _LigneVerdict(this.verdict);
  final Verdict verdict;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final (icone, couleur) = switch (verdict.compatibilite) {
      Compatibilite.bonne => (Icons.check_circle_outline, Colors.green.shade700),
      Compatibilite.juste => (Icons.warning_amber_outlined, Colors.orange.shade800),
      Compatibilite.insuffisante || Compatibilite.nonPriseEnCharge => (Icons.block, theme.colorScheme.error),
      Compatibilite.inconnue => (Icons.help_outline, theme.colorScheme.outline),
    };
    return Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Icon(icone, size: 16, color: couleur),
      const SizedBox(width: 6),
      Expanded(child: Text(verdict.explication, style: theme.textTheme.bodySmall?.copyWith(color: couleur))),
    ]);
  }
}

class _CarteModele extends StatelessWidget {
  const _CarteModele({required this.modele, required this.verdict, required this.installe, required this.actif, this.telechargement});
  final FichierModele modele;
  final Verdict? verdict;
  final bool installe;
  final bool actif;
  final TelechargementIa? telechargement;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final dl = TelechargementsIa.instance;
    final t = telechargement;
    final enCours = t != null && !t.fini;
    return Card(
      elevation: 0,
      color: actif ? theme.colorScheme.primaryContainer.withValues(alpha: 0.5) : theme.colorScheme.surfaceContainerLow,
      margin: const EdgeInsets.only(bottom: 8),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
            Expanded(
              child: Text(modele.titre, style: theme.textTheme.titleSmall?.copyWith(fontWeight: actif ? FontWeight.bold : null)),
            ),
            const SizedBox(width: 8),
            Text(enGo(modele.taille), style: theme.textTheme.bodySmall),
          ]),
          if (modele.description.isNotEmpty) Text(modele.description, style: theme.textTheme.bodySmall),
          if (modele.local) Text('${FichiersEnPlace.cheminDe(modele.fichier, modele.signet)}\nUtilisé à sa place, sans copie.', style: theme.textTheme.bodySmall),
          if (!modele.local && modele.nom == null) Text(modele.depot, style: theme.textTheme.bodySmall),
          if (modele.licence.isNotEmpty) Text('Licence : ${modele.licence}', style: theme.textTheme.bodySmall),
          if (verdict != null) ...[const SizedBox(height: 4), _LigneVerdict(verdict!)],
          if (enCours) ...[
            const SizedBox(height: 8),
            LinearProgressIndicator(value: t.fraction, minHeight: 6, borderRadius: BorderRadius.circular(3)),
            const SizedBox(height: 4),
            Text(t.recus > 0 ? t.resume : 'Connexion à Hugging Face…', style: theme.textTheme.bodySmall),
          ],
          if (t?.erreur != null)
            Text('Arrêté : ${t!.erreur}. « Reprendre » continue là où le téléchargement s\'est arrêté.',
                style: theme.textTheme.bodySmall?.copyWith(color: theme.colorScheme.error)),
          const SizedBox(height: 6),
          Wrap(spacing: 8, children: [
            if (installe && !actif)
              FilledButton.tonal(
                onPressed: () async {
                  await effacerTraceIa(); // « Utiliser » autorise un nouvel essai après une fermeture
                  await Reglages.instance.modifier((r) => r.iaModele = modele.versJson());
                },
                child: const Text('Utiliser'),
              ),
            if (installe && actif) const Chip(avatar: Icon(Icons.check, size: 16), label: Text('Modèle utilisé')),
            if (!installe && !enCours)
              FilledButton.tonalIcon(
                icon: const Icon(Icons.download),
                label: Text(t?.erreur != null || dl.aReprendre.any((m) => m.cle == modele.cle) ? 'Reprendre' : 'Télécharger'),
                onPressed: dl.actif || verdict?.compatibilite == Compatibilite.nonPriseEnCharge ? null : () => dl.installer(modele),
              ),
            if (enCours) TextButton(onPressed: dl.annuler, child: const Text('Interrompre')),
            if (installe && !enCours) _LectureImages(modele: modele),
            if (installe)
              TextButton(
                onPressed: () async {
                  final ok = await showDialog<bool>(
                    context: context,
                    builder: (c) => AlertDialog(
                      title: Text(modele.local ? 'Retirer ce modèle ?' : 'Supprimer ce modèle ?'),
                      content: Text(modele.local
                          ? "Il est retiré de la liste ; le fichier reste où il est."
                          : 'Les fichiers téléchargés (${enGo(modele.taille)}) sont supprimés de cet appareil.'),
                      actions: [
                        TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
                        FilledButton(onPressed: () => Navigator.pop(c, true), child: const Text('Supprimer')),
                      ],
                    ),
                  );
                  if (ok == true) {
                    if (actif) AssistantIa.instance.liberer();
                    await dl.supprimer(modele);
                  }
                },
                child: Text(modele.local ? 'Retirer' : 'Supprimer'),
              ),
          ]),
        ]),
      ),
    );
  }
}

/// Un modèle installé avant la 0.4 n'a pas le fichier qui lui permet de regarder une image.
class _LectureImages extends StatefulWidget {
  const _LectureImages({required this.modele});
  final FichierModele modele;
  @override
  State<_LectureImages> createState() => _LectureImagesState();
}

class _LectureImagesState extends State<_LectureImages> {
  bool? _present;
  FichierModele? _complet;

  @override
  void initState() {
    super.initState();
    _verifier();
  }

  Future<void> _verifier() async {
    final c = avecProjection(widget.modele);
    final p = c?.cheminProjection(await dossierModelesIa());
    final present = p != null && await File(p).exists();
    if (mounted) {
      setState(() {
        _complet = c;
        _present = present;
      });
    }
  }

  @override
  Widget build(BuildContext context) => switch (_present) {
        true => const Chip(avatar: Icon(Icons.image_search, size: 16), label: Text('Lit les images')),
        false when _complet?.urlProjection != null => TextButton.icon(
            icon: const Icon(Icons.image_search, size: 18),
            label: Text('Ajouter la lecture des images (${enOctets(_complet!.tailleProjection)})'),
            onPressed: TelechargementsIa.instance.actif ? null : () => TelechargementsIa.instance.installer(_complet!),
          ),
        _ => const SizedBox.shrink(),
      };
}

/// Recherche de modèles GGUF sur Hugging Face.
class _RechercheHf extends StatefulWidget {
  const _RechercheHf({required this.materiel, required this.architectures});
  final InfosMateriel materiel;
  final List<String> architectures;

  @override
  State<_RechercheHf> createState() => _RechercheHfState();
}

class _RechercheHfState extends State<_RechercheHf> {
  final _champ = TextEditingController(text: 'gemma 4');
  List<DepotHf>? _depots;
  String? _depot;
  List<FichierModele>? _fichiers;
  String? _erreur;
  bool _attente = false;

  @override
  void initState() {
    super.initState();
    _chercher();
  }

  @override
  void dispose() {
    _champ.dispose();
    super.dispose();
  }

  Future<void> _chercher() async {
    setState(() {
      _attente = true;
      _erreur = null;
      _depot = null;
      _fichiers = null;
    });
    try {
      final d = await chercherSurHuggingFace(_champ.text);
      if (mounted) setState(() => _depots = d);
    } catch (e) {
      if (mounted) setState(() => _erreur = 'Recherche impossible : $e');
    } finally {
      if (mounted) setState(() => _attente = false);
    }
  }

  Future<void> _ouvrir(String depot) async {
    setState(() {
      _attente = true;
      _erreur = null;
      _depot = depot;
      _fichiers = null;
    });
    try {
      final f = await fichiersDuDepot(depot);
      if (mounted) setState(() => _fichiers = f);
    } catch (e) {
      if (mounted) setState(() => _erreur = 'Lecture du dépôt impossible : $e');
    } finally {
      if (mounted) setState(() => _attente = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final contexte = Reglages.instance.iaContexte;
    return AlertDialog(
      title: Row(children: [
        if (_depot != null)
          IconButton(icon: const Icon(Icons.arrow_back), onPressed: () => setState(() => _depot = null)),
        Expanded(child: Text(_depot ?? 'Modèles sur Hugging Face')),
      ]),
      content: SizedBox(
        width: 640,
        height: 520,
        child: Column(children: [
          if (_depot == null)
            TextField(
              controller: _champ,
              decoration: InputDecoration(
                hintText: 'Nom du modèle (gemma, mistral, qwen…)',
                border: const OutlineInputBorder(),
                suffixIcon: IconButton(icon: const Icon(Icons.search), onPressed: _chercher),
              ),
              onSubmitted: (_) => _chercher(),
            ),
          if (_depot != null)
            Text(
              'Chaque fichier est une version plus ou moins compressée du même modèle : '
              'Q4 est le bon compromis, Q8 est plus fidèle mais deux fois plus lourd.',
              style: theme.textTheme.bodySmall,
            ),
          const SizedBox(height: 8),
          if (_attente) const LinearProgressIndicator(),
          if (_erreur != null) Text(_erreur!, style: TextStyle(color: theme.colorScheme.error)),
          Expanded(
            child: _depot == null
                ? ListView(children: [
                    for (final d in _depots ?? const <DepotHf>[])
                      ListTile(
                        dense: true,
                        title: Text(d.id),
                        subtitle: Text('${d.telechargements} téléchargements · ${d.jaime} ♥'),
                        trailing: const Icon(Icons.chevron_right),
                        onTap: () => _ouvrir(d.id),
                      ),
                  ])
                : ListView(children: [
                    if (_fichiers != null && _fichiers!.isEmpty) const ListTile(title: Text('Aucun fichier GGUF utilisable dans ce dépôt.')),
                    for (final f in _fichiers ?? const <FichierModele>[])
                      Builder(builder: (context) {
                        final v = evaluer(f, contexte, widget.materiel, widget.architectures);
                        return ListTile(
                          title: Text(f.fichier.split('/').last),
                          subtitle: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                            Text([
                              enGo(f.taille),
                              if (f.architecture.isNotEmpty) f.architecture,
                              if (f.licence.isNotEmpty) 'licence ${f.licence}',
                            ].join(' · ')),
                            _LigneVerdict(v),
                          ]),
                          trailing: FilledButton.tonal(
                            onPressed: v.compatibilite == Compatibilite.nonPriseEnCharge || v.compatibilite == Compatibilite.insuffisante
                                ? null
                                : () {
                                    TelechargementsIa.instance.installer(f);
                                    final messager = ScaffoldMessenger.of(context);
                                    Navigator.of(context).pop();
                                    messager.showSnackBar(SnackBar(
                                      content: Text('Téléchargement de ${f.fichier.split('/').last} lancé : '
                                          "suivez-le en haut des réglages de l'IA."),
                                    ));
                                  },
                            child: const Text('Télécharger'),
                          ),
                        );
                      }),
                  ]),
          ),
        ]),
      ),
      actions: [TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text('Fermer'))],
    );
  }
}

/// Bandeau des téléchargements de modèles en cours, visible partout où on le place.
class SuiviTelechargementsIa extends StatelessWidget {
  const SuiviTelechargementsIa({super.key, this.marge = const EdgeInsets.only(top: 16)});
  final EdgeInsets marge;

  @override
  Widget build(BuildContext context) {
    final dl = TelechargementsIa.instance;
    return ListenableBuilder(
      listenable: dl,
      builder: (context, _) {
        final liste = dl.enCours.values.where((t) => !t.fini).toList();
        if (liste.isEmpty) return const SizedBox.shrink();
        final theme = Theme.of(context);
        return Padding(
          padding: marge,
          child: Card(
            elevation: 0,
            color: theme.colorScheme.secondaryContainer,
            margin: EdgeInsets.zero,
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                for (final t in liste) ...[
                  Row(children: [
                    Icon(Icons.downloading, size: 18, color: theme.colorScheme.onSecondaryContainer),
                    const SizedBox(width: 8),
                    Expanded(child: Text('Téléchargement : ${t.modele.titre}', style: theme.textTheme.titleSmall)),
                    TextButton(onPressed: dl.annuler, child: const Text('Interrompre')),
                  ]),
                  LinearProgressIndicator(value: t.fraction, minHeight: 6, borderRadius: BorderRadius.circular(3)),
                  const SizedBox(height: 4),
                  Text(t.recus > 0 ? t.resume : 'Connexion à Hugging Face…', style: theme.textTheme.bodySmall),
                ],
                const SizedBox(height: 4),
                Text(
                  "Vous pouvez jouer pendant ce temps, sans fermer Questarium. Si le téléchargement s'arrête, "
                  'il reprendra où il en était.',
                  style: theme.textTheme.bodySmall,
                ),
              ]),
            ),
          ),
        );
      },
    );
  }
}

/// Fichiers présents dans le dossier des modèles : taille et suppression.
class _EspaceDisque extends StatefulWidget {
  const _EspaceDisque({required this.cle});

  /// Change quand un modèle est installé ou supprimé : la liste est relue.
  final int cle;

  @override
  State<_EspaceDisque> createState() => _EspaceDisqueState();
}

class _EspaceDisqueState extends State<_EspaceDisque> {
  List<FichierSurDisque> _fichiers = const [];
  String _dossier = '';

  @override
  void initState() {
    super.initState();
    _lire();
  }

  @override
  void didUpdateWidget(_EspaceDisque ancien) {
    super.didUpdateWidget(ancien);
    if (ancien.cle != widget.cle) _lire();
  }

  Future<void> _lire() async {
    final d = await dossierModelesIa();
    final f = await TelechargementsIa.instance.fichiersSurDisque();
    if (mounted) {
      setState(() {
        _dossier = d;
        _fichiers = f;
      });
    }
  }

  Future<void> _supprimer(FichierSurDisque f) async {
    final dl = TelechargementsIa.instance;
    if (dl.enCours.values.any((t) => !t.fini && t.modele.dossier(_dossier) == File(f.chemin).parent.path)) {
      ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Interrompez d\'abord le téléchargement en cours de ce modèle.')));
      return;
    }
    final ok = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: const Text('Supprimer ce fichier ?'),
        content: Text([
          '${f.nom} (${enOctets(f.taille)}) sera supprimé de cet appareil.',
          if (f.modele != null) 'Le modèle « ${f.modele!.titre} » sera retiré de la liste ; vous pourrez le télécharger de nouveau.',
        ].join('\n\n')),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
          FilledButton(onPressed: () => Navigator.pop(c, true), child: const Text('Supprimer')),
        ],
      ),
    );
    if (ok != true) return;
    if (f.modele != null && AssistantIa.instance.choisi?.cle == f.modele!.cle) AssistantIa.instance.liberer();
    await dl.supprimerFichier(f);
    await _lire();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final total = _fichiers.fold<int>(0, (s, f) => s + f.taille);
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Row(children: [
        Expanded(child: Text('Modèles sur le disque', style: theme.textTheme.titleSmall)),
        if (!Platform.isAndroid && !Platform.isIOS && _dossier.isNotEmpty)
          TextButton.icon(
            icon: const Icon(Icons.folder_open_outlined, size: 18),
            label: const Text('Ouvrir le dossier'),
            onPressed: () => launchUrl(Uri.directory(_dossier)),
          ),
      ]),
      Text(
        _fichiers.isEmpty
            ? 'Aucun fichier de modèle sur cet appareil.'
            : '${enOctets(total)} occupés dans $_dossier. Les téléchargements interrompus y restent pour pouvoir reprendre.',
        style: theme.textTheme.bodySmall,
      ),
      for (final f in _fichiers)
        ListTile(
          dense: true,
          contentPadding: EdgeInsets.zero,
          leading: Icon(f.partiel ? Icons.hourglass_bottom : Icons.memory_outlined),
          title: Text(f.nom),
          subtitle: Text([
            enOctets(f.taille),
            if (f.dossier.isNotEmpty) f.dossier,
            if (f.partiel) 'téléchargement interrompu',
            if (!f.partiel && f.modele == null) 'pas dans la liste des modèles',
          ].join(' · ')),
          trailing: IconButton(
            tooltip: 'Supprimer du disque',
            icon: const Icon(Icons.delete_outline),
            onPressed: () => _supprimer(f),
          ),
        ),
    ]);
  }
}

/// Réglages du service d'IA en ligne : fournisseur, clé d'accès, modèle.
class ReglagesEnLigne extends StatefulWidget {
  const ReglagesEnLigne({super.key});

  @override
  State<ReglagesEnLigne> createState() => _ReglagesEnLigneState();
}

class _ReglagesEnLigneState extends State<ReglagesEnLigne> {
  final _cle = TextEditingController();
  final _url = TextEditingController();
  final _modele = TextEditingController();
  bool _voirCle = false;
  bool _attente = false;
  String? _resultat;
  bool _succes = false;
  List<String>? _modeles;

  IaEnLigne get _ia => IaEnLigne.instance;

  @override
  void initState() {
    super.initState();
    _remplir();
  }

  @override
  void dispose() {
    _cle.dispose();
    _url.dispose();
    _modele.dispose();
    super.dispose();
  }

  Future<void> _remplir() async {
    final k = await _ia.cle();
    if (!mounted) return;
    setState(() {
      _cle.text = k;
      _url.text = _ia.url;
      _modele.text = _ia.modele;
      _modeles = null;
      _resultat = null;
    });
  }

  Future<void> _changerFournisseur(String id) async {
    await Reglages.instance.modifier((r) => r.iaFournisseur = id);
    await _remplir();
  }

  Future<void> _enregistrerModele(String m) =>
      Reglages.instance.modifier((r) => r.iaModelesEnLigne = {...r.iaModelesEnLigne, _ia.fournisseur.id: m.trim()});

  Future<void> _lister() async {
    setState(() {
      _attente = true;
      _resultat = null;
    });
    try {
      final l = await _ia.listerModeles();
      if (mounted) setState(() => _modeles = l);
      if (l.isEmpty && mounted) setState(() => _resultat = 'Le service ne propose aucun modèle.');
    } catch (e) {
      if (mounted) {
        setState(() {
          _resultat = '$e';
          _succes = false;
        });
      }
    } finally {
      if (mounted) setState(() => _attente = false);
    }
  }

  Future<void> _tester() async {
    setState(() {
      _attente = true;
      _resultat = null;
    });
    try {
      final sb = StringBuffer();
      await for (final t in _ia.generer(
        const [MessageIa(role: 'user', contenu: 'Réponds seulement « Bonjour, je suis prêt. » en français.')],
        maxJetons: 200,
        temperature: 0,
      )) {
        sb.write(t);
      }
      if (mounted) {
        setState(() {
          _succes = true;
          _resultat = 'Réponse du modèle : ${sb.toString().trim()}';
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _succes = false;
          _resultat = '$e';
        });
      }
    } finally {
      if (mounted) setState(() => _attente = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final r = Reglages.instance;
    final f = _ia.fournisseur;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      const SizedBox(height: 12),
      Card(
        elevation: 0,
        color: theme.colorScheme.tertiaryContainer.withValues(alpha: 0.6),
        margin: EdgeInsets.zero,
        child: Padding(
          padding: const EdgeInsets.all(12),
          child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            const Icon(Icons.privacy_tip_outlined, size: 20),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                "Ce que vous écrivez et la scène en cours sont envoyés à ${f.nom}. "
                "Le service se paie à l'usage : la clé d'accès se crée sur son site, elle est distincte d'un abonnement.",
                style: theme.textTheme.bodySmall,
              ),
            ),
          ]),
        ),
      ),
      const SizedBox(height: 16),
      DropdownButtonFormField<String>(
        key: ValueKey('f${f.id}'),
        initialValue: f.id,
        decoration: const InputDecoration(labelText: 'Service', border: OutlineInputBorder()),
        items: [for (final x in fournisseursIa) DropdownMenuItem(value: x.id, child: Text(x.nom))],
        onChanged: (v) {
          if (v != null) _changerFournisseur(v);
        },
      ),
      const SizedBox(height: 4),
      Text(f.description, style: theme.textTheme.bodySmall),
      if (f.personnalise || f.id == 'ollama') ...[
        const SizedBox(height: 12),
        TextField(
          controller: _url,
          decoration: const InputDecoration(
            labelText: 'Adresse du service',
            hintText: 'http://192.168.1.20:11434/v1',
            border: OutlineInputBorder(),
          ),
          onChanged: (v) => r.modifier((r) => r.iaUrlEnLigne = {...r.iaUrlEnLigne, f.id: v.trim()}),
        ),
      ],
      const SizedBox(height: 12),
      TextField(
        controller: _cle,
        obscureText: !_voirCle,
        autocorrect: false,
        enableSuggestions: false,
        decoration: InputDecoration(
          labelText: f.cleNecessaire ? "Clé d'accès (API)" : "Clé d'accès (facultative)",
          border: const OutlineInputBorder(),
          helperText: "Rangée sur cet appareil seulement, jamais avec les parties.",
          suffixIcon: IconButton(
            tooltip: _voirCle ? 'Masquer' : 'Afficher',
            icon: Icon(_voirCle ? Icons.visibility_off_outlined : Icons.visibility_outlined),
            onPressed: () => setState(() => _voirCle = !_voirCle),
          ),
        ),
        onChanged: (v) => _ia.enregistrerCle(f.id, v),
      ),
      if (f.pageCles != null)
        Align(
          alignment: Alignment.centerLeft,
          child: TextButton.icon(
            icon: const Icon(Icons.open_in_new, size: 16),
            label: const Text('Créer une clé sur le site du service'),
            onPressed: () => launchUrl(Uri.parse(f.pageCles!)),
          ),
        ),
      const SizedBox(height: 8),
      Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Expanded(
          child: _modeles == null || _modeles!.isEmpty
              ? TextField(
                  controller: _modele,
                  autocorrect: false,
                  decoration: const InputDecoration(labelText: 'Modèle', border: OutlineInputBorder()),
                  onChanged: _enregistrerModele,
                )
              : DropdownButtonFormField<String>(
                  initialValue: _modeles!.contains(_modele.text) ? _modele.text : null,
                  isExpanded: true,
                  decoration: const InputDecoration(labelText: 'Modèle', border: OutlineInputBorder()),
                  items: [for (final m in _modeles!) DropdownMenuItem(value: m, child: Text(m, overflow: TextOverflow.ellipsis))],
                  onChanged: (m) {
                    if (m == null) return;
                    _modele.text = m;
                    _enregistrerModele(m);
                    setState(() {});
                  },
                ),
        ),
        const SizedBox(width: 8),
        Padding(
          padding: const EdgeInsets.only(top: 6),
          child: OutlinedButton(onPressed: _attente ? null : _lister, child: const Text('Choisir dans la liste')),
        ),
      ]),
      const SizedBox(height: 12),
      DropdownButtonFormField<int>(
        initialValue: contextesEnLigne.containsKey(r.iaContexteEnLigne) ? r.iaContexteEnLigne : 8000,
        decoration: const InputDecoration(labelText: 'Mémoire de lecture', border: OutlineInputBorder()),
        items: [for (final e in contextesEnLigne.entries) DropdownMenuItem(value: e.key, child: Text(e.value))],
        onChanged: (v) {
          if (v != null) r.modifier((r) => r.iaContexteEnLigne = v);
        },
      ),
      const SizedBox(height: 4),
      Text("Ce que l'IA relit de la partie à chaque demande.", style: theme.textTheme.bodySmall),
      const SizedBox(height: 12),
      Wrap(spacing: 12, crossAxisAlignment: WrapCrossAlignment.center, children: [
        FilledButton.tonalIcon(
          icon: const Icon(Icons.play_arrow),
          label: const Text('Tester'),
          onPressed: _attente ? null : _tester,
        ),
        if (_attente) const SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2)),
      ]),
      if (_resultat != null) ...[
        const SizedBox(height: 8),
        Text(_resultat!,
            style: theme.textTheme.bodySmall?.copyWith(color: _succes ? Colors.green.shade700 : theme.colorScheme.error)),
      ],
    ]);
  }
}
