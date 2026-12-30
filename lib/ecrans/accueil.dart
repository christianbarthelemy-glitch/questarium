// Premier écran, repris de Graphiarium : les parties, leur gestion et les réglages.
import 'dart:async';
import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';
import 'package:package_info_plus/package_info_plus.dart';
import 'package:url_launcher/url_launcher.dart';

import '../jeu.dart';
import '../reglages.dart';
import '../romans.dart';
import '../src/rust/api/projet.dart' show mediasInutilises;
import '../stockage.dart';
import '../synchro.dart';
import 'creation.dart';
import 'liste_centree.dart';
import 'partie.dart';
import 'reglages.dart';
import 'reglages_ia.dart' show SuiviTelechargementsIa;
import 'synchro_demarrage.dart';

class EcranAccueil extends StatefulWidget {
  const EcranAccueil({super.key});

  @override
  State<EcranAccueil> createState() => _EcranAccueilState();
}

class _EcranAccueilState extends State<EcranAccueil> {
  List<Json> _parties = [];
  List<RomanSupprime> _corbeille = [];
  String _dossier = '';
  bool _charge = false;

  @override
  void initState() {
    super.initState();
    _rafraichir().then((_) => _synchroniser());
  }

  /// Synchronise avec le cloud (si configuré) puis relit la liste des parties. Au lancement
  /// du logiciel, on attend la fin de la synchronisation avant de laisser travailler.
  /// [demandee] : bouton Synchroniser. Sinon, après le lancement, seulement si la
  /// synchronisation automatique est activée dans les réglages.
  Future<void> _synchroniser({bool complete = false, bool demandee = false}) async {
    if (!Synchro.instance.configuree || !mounted) return;
    if (!Synchro.instance.demarrageFait) {
      await synchroniserAuDemarrage(context);
      if (mounted) await _rafraichir();
      return;
    }
    if (!demandee && !Reglages.instance.synchroAuto) return;
    if (await synchroniserAvecMessage(context, complete: complete)) await _rafraichir();
  }

  Future<void> _rafraichir() async {
    final d = await dossierRomans();
    final parties = await Jeu.parties();
    final corbeille = await listerCorbeille();
    if (!mounted) return;
    setState(() {
      _dossier = d.path;
      _parties = parties;
      _corbeille = corbeille;
      _charge = true;
    });
  }

  Future<void> _jouer() async {
    // Le début, ou ce qui restait à raconter à la dernière fermeture.
    unawaited(Jeu.instance.raconter());
    await Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => const EcranPartie()));
    await Jeu.instance.fermer();
    if (!mounted) return;
    await _rafraichir();
    await _synchroniser(); // envoie ce qui vient d'être joué
  }

  Future<void> _ouvrir(String dossier) async {
    final erreur = await Jeu.instance.ouvrir(dossier);
    if (!mounted) return;
    erreur == null ? await _jouer() : montrerErreur(context, erreur);
  }

  Future<void> _nouveau() async {
    final creee = await Navigator.of(context).push(MaterialPageRoute<bool>(builder: (_) => const EcranCreation()));
    if (creee == true && mounted) await _jouer();
  }

  Future<void> _ouvrirAutre() async {
    final dossier = await getDirectoryPath(confirmButtonText: 'Ouvrir');
    if (dossier == null) return;
    if (!await Directory('$dossier${Platform.pathSeparator}partie').exists()) {
      _erreur("ce dossier n'est pas une partie de Questarium.");
      return;
    }
    await retenirRoman(dossier);
    await _ouvrir(dossier);
  }

  bool get _ordinateur => !Platform.isAndroid && !Platform.isIOS;

  Future<void> _action(String action, Json p) async {
    final racine = p['dossier'] as String, titre = p['titre'] as String;
    try {
      switch (action) {
        case 'ouvrir':
          await _ouvrir(racine);
        case 'renommer':
          final r = await showDialog<(String, bool)>(
            context: context,
            builder: (_) => _DialogueRenommer(titre: titre),
          );
          if (r == null) return;
          await renommerRoman(racine, r.$1, dossierAussi: r.$2);
          _info('Partie renommée : « ${r.$1} ».');
        case 'dupliquer':
          final c = await dupliquerRoman(racine, titre);
          _info('Copie créée : ${nomDe(c)}.');
        case 'deplacer':
          final parent = await getDirectoryPath(
            confirmButtonText: 'Déplacer ici',
            initialDirectory: File(racine).parent.path,
          );
          if (parent == null) return;
          final c = await deplacerRoman(racine, parent);
          _info('Partie déplacée dans $parent.');
          if (!c.startsWith(_dossier) && Synchro.instance.configuree) {
            _info('Partie déplacée hors du dossier des parties : elle ne sera plus synchronisée avec le cloud.');
          }
        case 'dossier':
          await launchUrl(Uri.directory(racine));
        case 'images':
          await _imagesInutilisees(p);
        case 'retirer':
          await oublierRoman(racine);
        case 'corbeille':
          final ok = await showDialog<bool>(
            context: context,
            builder: (c) => AlertDialog(
              title: Text('Mettre « $titre » à la corbeille ?'),
              content: SizedBox(
                width: 460,
                child: Text(
                  [
                    "La partie quitte la liste et son dossier est rangé dans la corbeille de l'application, "
                        "d'où vous pourrez le restaurer (en bas de cet écran).",
                    if (Synchro.instance.configuree) 'À la prochaine synchronisation, elle sera aussi supprimée du cloud (la copie de la corbeille reste sur cet appareil).',
                  ].join('\n\n'),
                ),
              ),
              actions: [
                TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
                FilledButton(onPressed: () => Navigator.pop(c, true), child: const Text('Mettre à la corbeille')),
              ],
            ),
          );
          if (ok != true) return;
          await supprimerRoman(racine);
          _info('« $titre » est dans la corbeille.');
      }
    } catch (e) {
      _erreur(e);
    }
    await _rafraichir();
    if (action != 'ouvrir' && action != 'dossier' && action != 'retirer') await _synchroniser();
  }

  /// Propose de retirer les images que ni les scènes ni les fiches n'utilisent.
  Future<void> _imagesInutilisees(Json p) async {
    final racine = p['dossier'] as String, titre = p['titre'] as String;
    final inutiles = await mediasInutilises(racine: racine);
    if (!mounted) return;
    if (inutiles.isEmpty) {
      _info('Aucune image inutilisée dans « $titre ».');
      return;
    }
    var taille = 0;
    for (final c in inutiles) {
      try {
        taille += await File('$racine${Platform.pathSeparator}$c').length();
      } catch (_) {}
    }
    if (!mounted) return;
    final ok = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: Text(
          '${inutiles.length} image${inutiles.length > 1 ? 's' : ''} inutilisée${inutiles.length > 1 ? 's' : ''}',
        ),
        content: SizedBox(
          width: 460,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'Aucune scène ni aucune fiche de « $titre » ne les utilise '
                '(${(taille / 1048576).toStringAsFixed(1).replaceAll('.', ',')} Mo) :',
              ),
              const SizedBox(height: 8),
              ConstrainedBox(
                constraints: const BoxConstraints(maxHeight: 240),
                child: SingleChildScrollView(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      for (final i in inutiles)
                        Padding(
                          padding: const EdgeInsets.symmetric(vertical: 4),
                          child: Row(
                            children: [
                              ClipRRect(
                                borderRadius: BorderRadius.circular(4),
                                child: Image.file(
                                  File('$racine${Platform.pathSeparator}$i'),
                                  width: 48,
                                  height: 48,
                                  fit: BoxFit.cover,
                                  errorBuilder: (_, _, _) =>
                                      const SizedBox(width: 48, height: 48, child: Icon(Icons.image)),
                                ),
                              ),
                              const SizedBox(width: 12),
                              Expanded(child: Text(nomDe(i))),
                            ],
                          ),
                        ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 8),
              const Text(
                "Elles seront rangées dans le dossier de l'application (images-retirees), "
                'hors de la partie : vous pourrez encore les récupérer.',
              ),
            ],
          ),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
          FilledButton(onPressed: () => Navigator.pop(c, true), child: const Text('Retirer')),
        ],
      ),
    );
    if (ok != true) return;
    await retirerMedias(racine, inutiles);
    _info('${inutiles.length} image${inutiles.length > 1 ? 's' : ''} retirée${inutiles.length > 1 ? 's' : ''}.');
  }

  Future<void> _restaurer(RomanSupprime r) async {
    try {
      final c = await restaurerRoman(r);
      _info('« ${r.titre} » est de retour (${nomDe(c)}).');
    } catch (e) {
      _erreur(e);
    }
    await _rafraichir();
    await _synchroniser();
  }

  Future<void> _effacer(RomanSupprime? r) async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: Text(r == null ? 'Vider la corbeille ?' : 'Supprimer définitivement « ${r.titre} » ?'),
        content: const Text('Cette suppression est définitive : les fichiers seront effacés de cet appareil.'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Annuler')),
          FilledButton(
            style: FilledButton.styleFrom(backgroundColor: Theme.of(c).colorScheme.error),
            onPressed: () => Navigator.pop(c, true),
            child: const Text('Supprimer définitivement'),
          ),
        ],
      ),
    );
    if (ok != true) return;
    try {
      for (final x in r == null ? _corbeille : [r]) {
        await effacerDefinitivement(x);
      }
    } catch (e) {
      _erreur(e);
    }
    await _rafraichir();
  }

  void _info(String t) {
    if (mounted) ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(t)));
  }

  void _erreur(Object e) {
    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('Erreur : $e')));
  }

  Future<void> _aide() async {
    String version = '';
    try {
      version = (await PackageInfo.fromPlatform()).version;
    } catch (_) {}
    if (!mounted) return;
    await showDialog<void>(
      context: context,
      builder: (c) => AlertDialog(
        title: Text('Questarium $version'),
        content: const SizedBox(
          width: 480,
          child: SingleChildScrollView(
            child: Text(
              "Écrivez ce que fait votre groupe, avec vos mots : l'IA le comprend, le programme lance les dés, puis l'IA raconte et "
              "fait parler les personnages. Les choix proposés sous le texte marchent aussi sans IA.\n\n"
              "Dans une partie, le globe ouvre l'univers : les fiches des personnages, des lieux et des quêtes, que vous pouvez corriger. "
              "Le pinceau demande une image. L'horloge revient à une sauvegarde.\n\n"
              "La roue dentée contient les réglages : apparence, dictée, univers, assistance IA, images, sauvegarde, modèles de fiches "
              "et types de relations.\n\n"
              "Chaque partie est aussi un roman de Graphiarium. L'onglet « Sauvegarde » explique comment l'y retrouver.",
            ),
          ),
        ),
        actions: [
          TextButton(
              onPressed: () => launchUrl(Uri.parse('https://github.com/christianbarthelemy-glitch/questarium')), child: const Text('Site du projet')),
          FilledButton(onPressed: () => Navigator.pop(c), child: const Text('Fermer')),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final texte = Theme.of(context).textTheme;
    return Scaffold(
      floatingActionButton: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          FloatingActionButton.small(
            heroTag: 'reglages',
            tooltip: 'Réglages',
            onPressed: () async {
              await EcranReglages.ouvrir(context);
              await Jeu.instance.verifierIa();
              await _rafraichir();
              await _synchroniser();
            },
            child: const Icon(Icons.settings_outlined),
          ),
          const SizedBox(width: 8),
          FloatingActionButton.small(
            heroTag: 'aide',
            tooltip: 'Aide et version',
            onPressed: _aide,
            child: const Icon(Icons.help_outline),
          ),
        ],
      ),
      floatingActionButtonLocation: FloatingActionButtonLocation.startFloat,
      body: SafeArea(
        child: ListeCentree(largeurMax: 560, padding: const EdgeInsets.all(24),
              children: [
                const SizedBox(height: 32),
                Row(
                  children: [
                    ClipRRect(
                      borderRadius: BorderRadius.circular(14),
                      child: Image.asset('assets/icone.png', width: 64, height: 64),
                    ),
                    const SizedBox(width: 16),
                    Expanded(
                      child: Text('Questarium', style: texte.displaySmall?.copyWith(fontFamily: 'serif')),
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                Text('Un monde à parcourir, un groupe à mener. Vos parties sont rangées dans ${cheminLisible(_dossier)}', style: texte.bodyMedium),
                ListenableBuilder(
                  listenable: Synchro.instance,
                  builder: (context, _) {
                    final s = Synchro.instance;
                    if (!s.configuree) return const SizedBox.shrink();
                    return Padding(
                      padding: const EdgeInsets.only(top: 8),
                      child: Row(
                        children: [
                          Icon(
                            switch (s.etat) {
                              EtatSynchro.erreur => Icons.cloud_off_outlined,
                              EtatSynchro.enCours => Icons.cloud_sync_outlined,
                              _ => Icons.cloud_done_outlined,
                            },
                            size: 18,
                            color: s.etat == EtatSynchro.erreur ? Theme.of(context).colorScheme.error : null,
                          ),
                          const SizedBox(width: 8),
                          Expanded(
                            child: s.etat == EtatSynchro.enCours
                                ? const _AvancementSynchro()
                                : Text(
                                    '${s.compte.nextcloud ? 'Nextcloud' : 'Cloud'} : ${s.resume}',
                                    style: texte.bodySmall,
                                    maxLines: 2,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                          ),
                          TextButton.icon(
                            onPressed: s.etat == EtatSynchro.enCours ? null : () => _synchroniser(complete: true, demandee: true),
                            icon: const Icon(Icons.sync, size: 18),
                            label: const Text('Synchroniser'),
                          ),
                        ],
                      ),
                    );
                  },
                ),
                const SuiviTelechargementsIa(),
                const SizedBox(height: 24),
                Wrap(
                  spacing: 12,
                  runSpacing: 12,
                  children: [
                    FilledButton.icon(
                      onPressed: _nouveau,
                      icon: const Icon(Icons.add),
                      label: const Text('Nouvelle partie'),
                    ),
                    if (!Platform.isAndroid && !Platform.isIOS)
                      OutlinedButton.icon(
                        onPressed: _ouvrirAutre,
                        icon: const Icon(Icons.folder_open),
                        label: const Text('Ouvrir un dossier…'),
                      ),
                    ListenableBuilder(
                      listenable: Jeu.instance,
                      builder: (context, _) => Jeu.instance.iaPrete
                          ? const SizedBox.shrink()
                          : OutlinedButton.icon(
                              onPressed: () => EcranReglages.ouvrir(context, onglet: OngletReglages.assistant).then((_) => Jeu.instance.verifierIa()),
                              icon: const Icon(Icons.auto_awesome_outlined),
                              label: const Text("Configurer l'IA"),
                            ),
                    ),
                  ],
                ),
                const SizedBox(height: 32),
                Text('Mes parties', style: texte.titleMedium),
                const SizedBox(height: 8),
                if (_charge && _parties.isEmpty)
                  const Padding(
                    padding: EdgeInsets.symmetric(vertical: 16),
                    child: Text("Aucune partie pour l'instant. Touchez « Nouvelle partie » pour commencer."),
                  ),
                for (final p in _parties)
                  Card(
                    child: ListTile(
                      leading: _Vignette(p),
                      title: Text(p['titre'] as String),
                      subtitle: Text(p['erreur'] as String? ?? '${p['detail']}${p['perdue'] == true ? ' (terminée)' : ''}', maxLines: 2, overflow: TextOverflow.ellipsis),
                      onTap: p['erreur'] == null ? () => _ouvrir(p['dossier'] as String) : null,
                      trailing: PopupMenuButton<String>(
                        tooltip: 'Gérer cette partie',
                        onSelected: (a) => _action(a, p),
                        itemBuilder: (_) => [
                          const PopupMenuItem(
                            value: 'ouvrir',
                            child: ListTile(leading: Icon(Icons.menu_book_outlined), title: Text('Reprendre')),
                          ),
                          const PopupMenuItem(
                            value: 'renommer',
                            child: ListTile(leading: Icon(Icons.edit_outlined), title: Text('Renommer…')),
                          ),
                          const PopupMenuItem(
                            value: 'dupliquer',
                            child: ListTile(leading: Icon(Icons.copy_outlined), title: Text('Dupliquer')),
                          ),
                          if (_ordinateur) ...[
                            const PopupMenuItem(
                              value: 'deplacer',
                              child: ListTile(leading: Icon(Icons.drive_file_move_outlined), title: Text('Déplacer…')),
                            ),
                            const PopupMenuItem(
                              value: 'dossier',
                              child: ListTile(
                                leading: Icon(Icons.folder_open_outlined),
                                title: Text('Ouvrir le dossier'),
                              ),
                            ),
                          ],
                          const PopupMenuItem(
                            value: 'images',
                            child: ListTile(
                              leading: Icon(Icons.hide_image_outlined),
                              title: Text('Retirer les images inutilisées…'),
                            ),
                          ),
                          if (Reglages.instance.romansAilleurs.contains(p['dossier']))
                            const PopupMenuItem(
                              value: 'retirer',
                              child: ListTile(leading: Icon(Icons.playlist_remove), title: Text('Retirer de la liste')),
                            ),
                          const PopupMenuDivider(),
                          const PopupMenuItem(
                            value: 'corbeille',
                            child: ListTile(leading: Icon(Icons.delete_outline), title: Text('Mettre à la corbeille')),
                          ),
                        ],
                      ),
                    ),
                  ),
                if (_corbeille.isNotEmpty) ...[
                  const SizedBox(height: 24),
                  Card.outlined(
                    child: ExpansionTile(
                      leading: const Icon(Icons.delete_outline),
                      title: Text('Corbeille (${_corbeille.length})'),
                      subtitle: const Text('Parties supprimées, récupérables sur cet appareil'),
                      shape: const Border(),
                      children: [
                        for (final r in _corbeille)
                          ListTile(
                            title: Text(r.titre),
                            subtitle: Text(
                              'Supprimé le ${Synchro.horodatage(r.date)} · ${r.origine}',
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                            ),
                            trailing: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                TextButton(onPressed: () => _restaurer(r), child: const Text('Restaurer')),
                                IconButton(
                                  tooltip: 'Supprimer définitivement',
                                  icon: const Icon(Icons.delete_forever_outlined),
                                  onPressed: () => _effacer(r),
                                ),
                              ],
                            ),
                          ),
                        Align(
                          alignment: Alignment.centerRight,
                          child: Padding(
                            padding: const EdgeInsets.all(8),
                            child: TextButton(onPressed: () => _effacer(null), child: const Text('Vider la corbeille')),
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ],
            ),
      ),
    );
  }
}

/// Nouveau titre d'une partie, et choix de renommer aussi son dossier.
class _DialogueRenommer extends StatefulWidget {
  const _DialogueRenommer({required this.titre});
  final String titre;

  @override
  State<_DialogueRenommer> createState() => _DialogueRenommerState();
}

class _DialogueRenommerState extends State<_DialogueRenommer> {
  late final _titre = TextEditingController(text: widget.titre);
  bool _dossier = true;

  @override
  void dispose() {
    _titre.dispose();
    super.dispose();
  }

  void _valider() {
    final t = _titre.text.trim();
    if (t.isNotEmpty) Navigator.of(context).pop((t, _dossier));
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: const Text('Renommer la partie'),
    content: SizedBox(
      width: 420,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          TextField(
            controller: _titre,
            autofocus: true,
            decoration: const InputDecoration(labelText: 'Titre'),
            textCapitalization: TextCapitalization.sentences,
            onSubmitted: (_) => _valider(),
          ),
          CheckboxListTile(
            contentPadding: EdgeInsets.zero,
            controlAffinity: ListTileControlAffinity.leading,
            value: _dossier,
            onChanged: (v) => setState(() => _dossier = v ?? true),
            title: const Text('Renommer aussi le dossier'),
            subtitle: const Text('Le dossier de la partie prend le nouveau titre.'),
          ),
        ],
      ),
    ),
    actions: [
      TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text('Annuler')),
      FilledButton(onPressed: _valider, child: const Text('Renommer')),
    ],
  );
}

/// Avancement de la synchronisation en cours, sous le titre de l'accueil.
class _AvancementSynchro extends StatefulWidget {
  const _AvancementSynchro();

  @override
  State<_AvancementSynchro> createState() => _AvancementSynchroState();
}

class _AvancementSynchroState extends State<_AvancementSynchro> {
  (int, int) _avancement = (0, 0);
  late final Timer _minuterie = Timer.periodic(const Duration(milliseconds: 200), (_) {
    if (mounted) setState(() => _avancement = Synchro.instance.avancement);
  });

  @override
  void initState() {
    super.initState();
    _minuterie;
  }

  @override
  void dispose() {
    _minuterie.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final (faits, total) = _avancement;
    return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(
        total == 0
            ? 'Synchronisation : lecture de la liste…'
            : 'Synchronisation : fichier $faits sur $total',
        style: Theme.of(context).textTheme.bodySmall,
      ),
      const SizedBox(height: 4),
      LinearProgressIndicator(value: total == 0 ? null : faits / total),
    ]);
  }
}

/// La dernière image du lieu où l'on s'est arrêté.
class _Vignette extends StatelessWidget {
  const _Vignette(this.p);
  final Json p;
  @override
  Widget build(BuildContext context) {
    final icone = Icon(p['erreur'] != null
        ? Icons.error_outline
        : p['perdue'] == true
            ? Icons.nights_stay_outlined
            : Icons.menu_book_outlined);
    final image = p['image'] as String? ?? '';
    if (image.isEmpty) return icone;
    return ClipRRect(
      borderRadius: BorderRadius.circular(6),
      child: Image.file(File('${p['dossier']}/$image'), width: 64, height: 48, cacheWidth: 192, fit: BoxFit.cover, errorBuilder: (_, _, _) => icone),
    );
  }
}
