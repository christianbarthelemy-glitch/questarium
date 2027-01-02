// Tous les réglages derrière la roue dentée, comme dans Graphiarium.
import 'dart:io';
import 'dart:math';
import '../jeu.dart';
import '../widgets/choix_monde.dart';

import 'package:material_ui/material_ui.dart';

import '../ia/consignes.dart' show NiveauConsigne;
import 'consignes_ia.dart';

import '../dictee_whisper.dart';
import '../reglages.dart';
import '../src/rust/api/projet.dart';
import '../synchro.dart';
import 'choix_dossier.dart';
import 'donnees_appli.dart';
import 'liste_centree.dart';
import 'modeles.dart';
import 'musique.dart';
import 'reglages_ia.dart';
import 'regles_jeu.dart';
import 'reglages_images.dart';
import 'types_relations.dart';
import 'univers_partie.dart';

const _pages = <int?>[null, 0xFFFFFFFF, 0xFFFFFDF7, 0xFFFAF3E3, 0xFFF1F4F0, 0xFFF4F1EA, 0xFF2A2A2A, 0xFF1F1B16];

enum OngletReglages { aventure, regles, apparence, dictee, univers, assistant, images, musique, sauvegarde, modeles, relations }

class EcranReglages extends StatelessWidget {
  const EcranReglages({super.key, this.projet, this.onglet = OngletReglages.apparence});

  /// Partie ouverte (pour ses modèles de fiches propres), ou null depuis l'accueil.
  final ProjetInfo? projet;
  final OngletReglages onglet;

  static Future<void> ouvrir(BuildContext context, {ProjetInfo? projet, OngletReglages onglet = OngletReglages.apparence}) =>
      Navigator.of(context).push(MaterialPageRoute(builder: (_) => EcranReglages(projet: projet, onglet: onglet)));

  @override
  Widget build(BuildContext context) => DefaultTabController(
        // Sans partie ouverte, le premier onglet n'existe pas.
        length: OngletReglages.values.length - (projet == null ? 1 : 0),
        initialIndex: projet == null ? max(0, onglet.index - 1) : onglet.index,
        child: Scaffold(
          appBar: AppBar(
            title: const Text('Réglages'),
            bottom: TabBar(
              isScrollable: true,
              tabAlignment: TabAlignment.start,
              tabs: [
                if (projet != null) const Tab(icon: Icon(Icons.explore_outlined), text: 'Cette aventure'),
                const Tab(key: Key('onglet-regles'), icon: Icon(Icons.rule), text: 'Règles du jeu'),
                const Tab(icon: Icon(Icons.palette_outlined), text: 'Apparence'),
                const Tab(icon: Icon(Icons.mic_none), text: 'Dictée'),
                const Tab(icon: Icon(Icons.public), text: 'Univers'),
                const Tab(icon: Icon(Icons.auto_awesome_outlined), text: 'Assistance IA'),
                const Tab(icon: Icon(Icons.brush_outlined), text: 'Images'),
                const Tab(icon: Icon(Icons.music_note_outlined), text: 'Musique'),
                const Tab(icon: Icon(Icons.save_outlined), text: 'Sauvegarde'),
                const Tab(icon: Icon(Icons.badge_outlined), text: 'Modèles de fiches'),
                const Tab(icon: Icon(Icons.hub_outlined), text: 'Types de relations'),
              ],
            ),
          ),
          body: SafeArea(
            child: ListenableBuilder(
              listenable: Reglages.instance,
              // Pas de « const » ici : un widget const n'est jamais reconstruit,
              // et les interrupteurs ne suivraient pas les réglages modifiés.
              builder: (context, _) => TabBarView(children: [
                if (projet != null) _Aventure(projet!),
                // ignore: prefer_const_constructors
                OngletRegles(ouverte: projet != null),
                // ignore: prefer_const_constructors
                _Apparence(),
                // ignore: prefer_const_constructors
                _page([_SectionDictee()]),
                // ignore: prefer_const_constructors
                _Univers(),
                const ReglagesIa(),
                const ReglagesImages(),
                const EcranMusique(),
                // ignore: prefer_const_constructors
                _Sauvegarde(),
                EditeurModeles(projet: projet),
                EditeurTypesRelations(projet: projet),
              ]),
            ),
          ),
        ),
      );
}

Widget _section(BuildContext context, String titre, List<Widget> contenu, {String? aide}) {
  final theme = Theme.of(context);
  return Padding(
    padding: const EdgeInsets.only(bottom: 24),
    child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(titre, style: theme.textTheme.titleMedium),
      if (aide != null) Padding(padding: const EdgeInsets.only(top: 2), child: Text(aide, style: theme.textTheme.bodySmall)),
      const SizedBox(height: 10),
      ...contenu,
    ]),
  );
}

Widget _page(List<Widget> enfants) => ListeCentree(largeurMax: 720, padding: const EdgeInsets.all(20), children: enfants);

class _Nuancier extends StatelessWidget {
  const _Nuancier({required this.couleurs, required this.valeur, required this.onChoix});
  final List<int?> couleurs;
  final int? valeur;
  final ValueChanged<int?> onChoix;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Wrap(spacing: 10, runSpacing: 10, children: [
      for (final c in couleurs)
        Tooltip(
          message: c == null ? 'Couleur du thème' : '#${c.toRadixString(16).substring(2).toUpperCase()}',
          child: InkWell(
            borderRadius: BorderRadius.circular(24),
            onTap: () => onChoix(c),
            child: Container(
              width: 44,
              height: 44,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: c == null ? theme.colorScheme.surfaceContainerHighest : Color(c),
                border: Border.all(
                  color: valeur == c ? theme.colorScheme.primary : theme.colorScheme.outlineVariant,
                  width: valeur == c ? 3 : 1,
                ),
              ),
              child: c == null ? const Icon(Icons.auto_awesome, size: 18) : null,
            ),
          ),
        ),
    ]);
  }
}

/// Ce qui est propre à l'aventure ouverte. Les autres onglets règlent toutes les parties.
class _Aventure extends StatefulWidget {
  const _Aventure(this.projet);
  final ProjetInfo projet;

  @override
  State<_Aventure> createState() => _AventureState();
}

class _AventureState extends State<_Aventure> {
  /// Changer la difficulté ou la mort définitive en pleine partie : dès l'action suivante.
  Widget _difficulte(Reglages r) {
    final vue = Jeu.instance.vue;
    if (vue == null) return const SizedBox.shrink();
    final cosy = vue['tonalite'] == 'cosy', mort = !cosy && (r.aventure?.mortDefinitive ?? vue['mort_definitive'] == true);
    return _section(context, 'Difficulté', aide: "Vaut dès que vous revenez au jeu, même en plein combat.", [
      ChoixDifficulte(regles: reglesDeLAventure(), changer: changerReglesDeLAventure),
      TextButton.icon(onPressed: () => DefaultTabController.of(context).animateTo(OngletReglages.regles.index), icon: const Icon(Icons.rule, size: 18), label: const Text('Toutes les règles du jeu')),
      SwitchListTile(
        key: const Key('mort-definitive'),
        contentPadding: EdgeInsets.zero,
        title: const Text('Mort définitive'),
        subtitle: Text(cosy
            ? 'Jamais dans une aventure cosy : un héros tombé se relève toujours.'
            : 'Un héros tombé à 0 point de vie peut mourir, même si le combat est gagné. Le risque monte avec la difficulté. Sans elle, il se relève toujours, avec une blessure.'),
        value: mort,
        onChanged: cosy ? null : (v) => setState(() {
              r.modifier((r) => r.aventure?.mortDefinitive = v);
            }),
      ),
    ]);
  }

  late final _monde = TextEditingController(text: Reglages.instance.aventure?.monde ?? '');

  @override
  void dispose() {
    _monde.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final r = Reglages.instance;
    Widget vers(IconData icone, String titre, String aide, VoidCallback aller) => ListTile(
          contentPadding: EdgeInsets.zero,
          leading: Icon(icone),
          title: Text(titre),
          subtitle: Text(aide),
          trailing: const Icon(Icons.chevron_right),
          onTap: aller,
        );
    void onglet(OngletReglages o) => DefaultTabController.of(context).animateTo(o.index);
    return _page([
      Padding(
        padding: const EdgeInsets.only(bottom: 20),
        child: Text('« ${widget.projet.titre} » : ces réglages sont rangés dans son dossier et la suivent sur tous vos appareils synchronisés. '
            'Les autres onglets valent pour toutes vos parties.'),
      ),
      _section(context, "L'univers", aide: "Les lois du monde, son histoire, ses coutumes : l'IA en tient compte dans ses récits et ses images.", [
        TextField(
          key: const Key('monde'),
          controller: _monde,
          minLines: 3,
          maxLines: 10,
          maxLength: 4000,
          textCapitalization: TextCapitalization.sentences,
          decoration: const InputDecoration(border: OutlineInputBorder(), hintText: 'Ex. : la magie est interdite depuis vingt ans, et les nains ne sortent plus de leurs montagnes.'),
          onChanged: (v) => r.modifier((r) => r.aventure?.monde = v),
        ),
        vers(Icons.public, 'Fiches de cette aventure', 'Personnages, lieux, quêtes, objets et races : à lire, corriger ou compléter.', () => ouvrirUnivers(context)),
      ]),
      if (Jeu.instance.vue != null)
        ListenableBuilder(listenable: Jeu.instance, builder: (context, _) => _difficulte(r)),
      if (Jeu.instance.vue != null)
        _section(context, 'Le monde', aide: 'Vaut pour les contrées que vous découvrirez ensuite ; celles que vous connaissez ne changent pas.', [
          ChoixMonde(
            valeur: r.aventure?.typeMonde ?? Jeu.instance.vue!['type_monde'] as String,
            choisir: (v) => setState(() {
              r.modifier((r) => r.aventure?.typeMonde = v);
            }),
          ),
          if (Jeu.instance.vue!['numero_monde'] case final String n)
            Padding(padding: const EdgeInsets.only(top: 10), child: SelectableText('Numéro de ce monde : $n. Avec les mêmes règles, il redonne la même planète.')),
        ]),
      _section(context, 'Images, musiques et présentation', [for (final g in groupesAventure.keys) PropreAventure(g, nommer: true)],
          aide: "Activez une ligne pour que l'aventure ait ses propres choix, puis réglez-les dans l'onglet du même nom."),
      _section(context, 'Fiches et relations', aide: 'Choisis « pour cette partie », ils ne changent rien à vos autres aventures.', [
        vers(Icons.badge_outlined, 'Modèles de fiches', 'Les champs des personnages, des lieux, des races…', () => onglet(OngletReglages.modeles)),
        vers(Icons.hub_outlined, 'Types de relations', 'Ami de, rival de, parent de…', () => onglet(OngletReglages.relations)),
      ]),
      _section(context, "L'IA", const [LigneConsignes(niveau: NiveauConsigne.aventure)]),
    ]);
  }
}

class _Apparence extends StatefulWidget {
  const _Apparence();

  @override
  State<_Apparence> createState() => _ApparenceState();
}

class _ApparenceState extends State<_Apparence> {
  @override
  Widget build(BuildContext context) {
    final r = Reglages.instance;
    final theme = Theme.of(context);
    final page = r.couleurPage == null ? theme.colorScheme.surface : Color(r.couleurPage!);
    final encre = page.computeLuminance() > 0.5 ? const Color(0xFF2B2520) : const Color(0xFFEDE6DD);
    return _page([
      _section(context, 'Police du récit', [
        _ChoixPolice(valeur: r.policeTexte, onChanged: (v) => r.modifier((r) => r.policeTexte = v)),
      ]),
      _section(context, 'Taille et interligne du récit', [
        _Curseur('Taille', r.tailleTexte, 12, 32, 20, (v) => r.modifier((r) => r.tailleTexte = v)),
        _Curseur('Interligne', r.interligne, 1, 2.4, 14, (v) => r.modifier((r) => r.interligne = (v * 10).round() / 10), decimales: 1),
      ]),
      _section(context, 'Aperçu à l\'écran', [
        Container(
          padding: const EdgeInsets.all(20),
          decoration: BoxDecoration(
            color: page,
            borderRadius: BorderRadius.circular(12),
            border: Border.all(color: theme.colorScheme.outlineVariant),
          ),
          child: Text(
            "La pluie n'avait pas cessé depuis le col. En bas, une seule fenêtre brillait encore : celle de l'auberge. "
            'Personne ne vint ouvrir quand vous avez frappé.',
            style: TextStyle(fontFamily: r.policeTexte, fontSize: r.tailleTexte, height: r.interligne, color: encre),
          ),
        ),
      ]),
      _section(context, 'Thème', [
        SegmentedButton<ThemeMode>(
          segments: const [
            ButtonSegment(value: ThemeMode.system, label: Text('Système'), icon: Icon(Icons.brightness_auto)),
            ButtonSegment(value: ThemeMode.light, label: Text('Clair'), icon: Icon(Icons.light_mode_outlined)),
            ButtonSegment(value: ThemeMode.dark, label: Text('Sombre'), icon: Icon(Icons.dark_mode_outlined)),
          ],
          selected: {r.theme},
          onSelectionChanged: (s) => r.modifier((r) => r.theme = s.first),
        ),
      ], aide: '« Système » suit le réglage clair/sombre de votre ordinateur ou téléphone.'),
      _section(context, 'Couleur de la page du récit', [
        _Nuancier(couleurs: _pages, valeur: r.couleurPage, onChoix: (c) => r.modifier((r) => r.couleurPage = c)),
      ], aide: "La couleur du texte s'adapte (foncé sur page claire, clair sur page sombre)."),
      _section(context, "Taille de l'interface", [
        Row(children: [
          const Text('A', style: TextStyle(fontSize: 13)),
          Expanded(
            child: Slider(
              value: r.tailleInterface,
              min: 0.85,
              max: 1.4,
              divisions: 11,
              label: '${(r.tailleInterface * 100).round()} %',
              onChanged: (v) => r.modifier((r) => r.tailleInterface = v),
            ),
          ),
          const Text('A', style: TextStyle(fontSize: 22)),
        ]),
      ], aide: 'Menus, boutons et listes.'),
      _section(context, 'Ambiance du jeu', [
        for (final (cle, titre, aide, valeur, changer) in <(String, String, String, bool, void Function(Reglages, bool))>[
          ('decor', 'Décor en tête de scène', "Un paysage peint selon le lieu, l'heure et le temps qu'il fait.", r.decor, (r, v) => r.decor = v),
          ('couleurs', 'Couleurs selon le lieu', 'Parchemin au village, pénombre sous terre et la nuit. Avec le thème « Clair » ou « Sombre », seule la teinte change.', r.couleursDuLieu, (r, v) => r.couleursDuLieu = v),
          ('des', 'Dés animés', 'Les dés roulent à l\'écran avant de montrer le résultat.', r.desAnimes, (r, v) => r.desAnimes = v),
          ('paysage', 'Paysages en trois dimensions (essai)', "Un bouton « Marcher dans le paysage » s'ajoute à la partie, à côté de la carte. Les villes, les habitants et les combats restent dans les écrans habituels.", r.paysageActif, (r, v) => r.paysageActif = v),
          ('son-des', 'Bruit des dés', "Se mêle à la musique sans l'interrompre.", r.sonDes, (r, v) => r.sonDes = v),
        ])
          SwitchListTile(
            key: Key('ambiance-$cle'),
            contentPadding: EdgeInsets.zero,
            title: Text(titre),
            subtitle: Text(aide),
            value: valeur,
            onChanged: (v) => r.modifier((r) => changer(r, v)),
          ),
      ]),
    ]);
  }
}

/// Choix d'une police : celles proposées, ou le nom d'une police installée.
class _ChoixPolice extends StatefulWidget {
  const _ChoixPolice({required this.valeur, required this.onChanged});
  final String valeur;
  final ValueChanged<String> onChanged;

  @override
  State<_ChoixPolice> createState() => _ChoixPoliceState();
}

class _ChoixPoliceState extends State<_ChoixPolice> {
  bool _autreChoisi = false;
  late final _autre = TextEditingController(text: policesProposees.containsKey(widget.valeur) ? '' : widget.valeur);

  @override
  void dispose() {
    _autre.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final connue = policesProposees.containsKey(widget.valeur) && !_autreChoisi;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      DropdownButtonFormField<String>(
        isExpanded: true,
        initialValue: connue ? widget.valeur : '',
        decoration: const InputDecoration(border: OutlineInputBorder()),
        items: [
          for (final e in policesProposees.entries)
            DropdownMenuItem(value: e.key, child: Text(e.value, style: TextStyle(fontFamily: e.key))),
          const DropdownMenuItem(value: '', child: Text('Autre police installée…')),
        ],
        onChanged: (v) {
          if (v == null) return;
          if (v.isEmpty) {
            setState(() => _autreChoisi = true);
            if (_autre.text.trim().isNotEmpty) widget.onChanged(_autre.text.trim());
            return;
          }
          setState(() => _autreChoisi = false);
          widget.onChanged(v);
        },
      ),
      if (!connue) ...[
        const SizedBox(height: 10),
        TextField(
          controller: _autre,
          decoration: const InputDecoration(
            labelText: 'Nom exact de la police (ex. Cantarell)',
            helperText: 'Sous Ubuntu, la commande fc-list : family | sort -u liste les polices installées.',
            border: OutlineInputBorder(),
          ),
          onChanged: (t) {
            if (t.trim().isNotEmpty) widget.onChanged(t.trim());
          },
        ),
      ],
    ]);
  }
}

class _Sauvegarde extends StatefulWidget {
  const _Sauvegarde();

  @override
  State<_Sauvegarde> createState() => _SauvegardeState();
}

class _SauvegardeState extends State<_Sauvegarde> {
  @override
  Widget build(BuildContext context) {
    final r = Reglages.instance;
    final mobile = Platform.isAndroid || Platform.isIOS;
    return _page([
      _section(
        context,
        'Dossier des parties',
        [const ChoixDossierRomans()],
        aide: mobile
            ? "Où sont rangées vos parties sur cet appareil."
            : "Là où l'accueil cherche vos parties et crée les nouveaux. Choisissez par exemple un dossier synchronisé "
                '(Nextcloud, Google Drive…). Les parties déjà créées ne sont pas déplacées.',
      ),
      const SectionNextcloud(),
      _section(context, 'Moments de synchronisation', [
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: const Text('Synchroniser aussi en revenant à l\'accueil'),
          subtitle: Text(r.synchroAuto
              ? 'La synchronisation se fait au lancement, en revenant à la liste des parties (et après les actions '
                  'sur une partie), en quittant, et avec le bouton Synchroniser.'
              : 'La synchronisation se fait seulement au lancement, en quittant (après la question « Enregistrer '
                  'avant de quitter ? ») et avec le bouton Synchroniser.'),
          value: r.synchroAuto,
          onChanged: (v) => r.modifier((r) => r.synchroAuto = v),
        ),
      ]),
      _section(context, 'Sauvegarde automatique', [
        const Text('La partie est enregistrée après chaque action, sans que vous ayez à y penser. Une copie est gardée à chaque étape '
            "importante : dans le jeu, l'horloge en haut de l'écran permet d'y revenir."),
      ]),
      _section(context, 'Dans Graphiarium', [
        const Text('Chaque partie est un roman de Graphiarium : un chapitre par jour, une scène par lieu, et une fiche par personnage, '
            'lieu et quête. Pour la retrouver, copiez son dossier dans celui des romans de Graphiarium.'),
        if (Platform.isIOS)
          const Padding(
            padding: EdgeInsets.only(top: 6),
            child: Text("Sur l'iPad : app Fichiers, Sur mon iPad, Questarium. Touchez longuement le dossier de la partie, « Copier », "
                'puis ouvrez Sur mon iPad, Graphiarium, Romans, et « Coller ».'),
          )
        else
          const Padding(
            padding: EdgeInsets.only(top: 6),
            child: Text("Sur ordinateur, l'accueil de Graphiarium propose aussi « Ouvrir un dossier… »."),
          ),
      ]),
      _section(context, "Données de l'application",
          aide: "Ce que l'application range hors de vos parties. À supprimer par exemple avant de la désinstaller.",
          [const DonneesAppli()]),
    ]);
  }
}

/// Compte Nextcloud ou WebDAV pour la synchronisation.
class SectionNextcloud extends StatefulWidget {
  const SectionNextcloud({super.key});

  @override
  State<SectionNextcloud> createState() => _SectionNextcloudState();
}

class _SectionNextcloudState extends State<SectionNextcloud> {
  final s = Synchro.instance;
  late final _adresse = TextEditingController(text: s.compte.adresse);
  late final _utilisateur = TextEditingController(text: s.compte.utilisateur);
  late final _motDePasse = TextEditingController(text: s.compte.motDePasse);
  late final _dossier = TextEditingController(text: s.compte.dossier);
  late bool _active = s.active;
  late String _genre = s.compte.genre;
  bool _voir = false;
  bool _test = false;
  String? _resultat;
  bool _ok = false;

  @override
  void dispose() {
    for (final c in [_adresse, _utilisateur, _motDePasse, _dossier]) {
      c.dispose();
    }
    super.dispose();
  }

  CompteNextcloud get _compte => CompteNextcloud(
        genre: _genre,
        adresse: _adresse.text.trim(),
        utilisateur: _utilisateur.text.trim(),
        motDePasse: _motDePasse.text,
        dossier: _dossier.text.trim().isEmpty ? 'Questarium' : _dossier.text.trim(),
      );

  Future<void> _enregistrer() async {
    s.compte = _compte;
    s.active = _active;
    await s.enregistrer();
  }

  Future<void> _tester() async {
    setState(() {
      _test = true;
      _resultat = null;
    });
    try {
      final n = await s.tester(_compte);
      _ok = true;
      _resultat = n == 0
          ? 'Connexion réussie. Le dossier « ${_compte.dossier} » est prêt (vide pour l\'instant).'
          : 'Connexion réussie. Le dossier « ${_compte.dossier} » contient déjà $n fichier${n > 1 ? 's' : ''}.';
      await _enregistrer();
    } catch (e) {
      _ok = false;
      _resultat = '$e';
    }
    if (mounted) setState(() => _test = false);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    InputDecoration deco(String l, {String? aide}) =>
        InputDecoration(labelText: l, helperText: aide, helperMaxLines: 3, border: const OutlineInputBorder());
    final nc = _genre != 'webdav';
    return _section(
      context,
      'Synchronisation avec un cloud',
      [
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: const Text('Synchroniser mes parties avec un cloud'),
          subtitle: const Text("À l'ouverture du logiciel, en quittant une partie, en fermant le logiciel, et avec le bouton « Synchroniser »."),
          value: _active,
          onChanged: (v) {
            setState(() => _active = v);
            _enregistrer();
          },
        ),
        if (_active) ...[
          FutureBuilder(
            future: s.appareil(),
            builder: (context, a) {
              if (!a.hasData) return const SizedBox.shrink();
              final d = s.derniereModification;
              final quand = d == null
                  ? ''
                  : ', le ${d.day.toString().padLeft(2, '0')}/${d.month.toString().padLeft(2, '0')}/${d.year} à '
                      '${d.hour.toString().padLeft(2, '0')}h${d.minute.toString().padLeft(2, '0')}';
              return Text(
                'Cet appareil : ${a.data!.nom} (n° ${a.data!.id.substring(0, 8)}).'
                '${s.dernierAppareil == null ? '' : ' Dernière modification du cloud : ${s.dernierAppareil}$quand.'}',
                style: theme.textTheme.bodySmall,
              );
            },
          ),
          const SizedBox(height: 8),
          SegmentedButton<String>(
            segments: const [
              ButtonSegment(value: 'nextcloud', label: Text('Nextcloud')),
              ButtonSegment(value: 'webdav', label: Text('Autre cloud WebDAV')),
            ],
            selected: {_genre},
            onSelectionChanged: (v) {
              setState(() {
                _genre = v.first;
                _resultat = null;
              });
              _enregistrer();
            },
          ),
          if (!nc)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Text(
                'Tout service qui propose le WebDAV : pCloud (https://webdav.pcloud.com, ou https://ewebdav.pcloud.com '
                'pour un compte européen), Koofr (https://app.koofr.net/dav/Koofr), kDrive d\'Infomaniak, ownCloud, '
                'Synology… L\'adresse WebDAV figure dans l\'aide du service. Google Drive, OneDrive et Dropbox '
                'ne proposent pas le WebDAV.',
                style: theme.textTheme.bodySmall,
              ),
            ),
          const SizedBox(height: 12),
          TextField(
            controller: _adresse,
            keyboardType: TextInputType.url,
            decoration: nc
                ? deco('Adresse du serveur', aide: 'Celle que vous tapez dans le navigateur, ex. https://cloud.exemple.fr')
                : deco('Adresse WebDAV', aide: 'Donnée par le service, ex. https://webdav.pcloud.com'),
            onChanged: (_) => _enregistrer(),
          ),
          const SizedBox(height: 12),
          TextField(
            controller: _utilisateur,
            decoration: deco(nc ? 'Identifiant Nextcloud' : 'Identifiant (souvent votre adresse e-mail)'),
            onChanged: (_) => _enregistrer(),
          ),
          const SizedBox(height: 12),
          TextField(
            controller: _motDePasse,
            obscureText: !_voir,
            decoration: deco(
              nc ? "Mot de passe d'application" : 'Mot de passe (ou mot de passe d\'application)',
              aide: nc
                  ? 'Dans Nextcloud : votre avatar → Paramètres personnels → Sécurité → « Créer un nouveau mot de passe '
                      "d'application ». Il est rangé sur cet appareil, lisible par vous seul."
                  : 'Certains services demandent un mot de passe propre au WebDAV (Koofr : Préférences → Mots de passe). '
                      'Il est rangé sur cet appareil, lisible par vous seul.',
            ).copyWith(
              suffixIcon: IconButton(
                icon: Icon(_voir ? Icons.visibility_off : Icons.visibility),
                tooltip: _voir ? 'Masquer' : 'Afficher',
                onPressed: () => setState(() => _voir = !_voir),
              ),
            ),
            onChanged: (_) => _enregistrer(),
          ),
          const SizedBox(height: 12),
          TextField(
            controller: _dossier,
            decoration: deco(nc ? 'Dossier sur Nextcloud' : 'Dossier sur le cloud', aide: 'Créé automatiquement s\'il n\'existe pas.'),
            onChanged: (_) => _enregistrer(),
          ),
          const SizedBox(height: 12),
          Row(children: [
            FilledButton.tonalIcon(
              onPressed: _test ? null : _tester,
              icon: _test
                  ? const SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2))
                  : const Icon(Icons.wifi_tethering),
              label: const Text('Tester la connexion'),
            ),
          ]),
          if (_resultat != null)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Text(_resultat!, style: TextStyle(color: _ok ? theme.colorScheme.primary : theme.colorScheme.error)),
            ),
        ],
      ],
      aide: "Tout le dossier des parties (et vos modèles de fiches) est copié sur votre cloud (Nextcloud ou tout service "
          "WebDAV). Au lancement, le logiciel attend la fin de la synchronisation. Un fichier modifié sur deux "
          "appareils n'est jamais écrasé : les deux versions sont gardées.",
    );
  }
}

/// Choix du moteur de dictée et installation des modèles Whisper (hors ligne).
class _SectionDictee extends StatefulWidget {
  const _SectionDictee();

  @override
  State<_SectionDictee> createState() => _SectionDicteeState();
}

class _SectionDicteeState extends State<_SectionDictee> {
  final Map<String, bool> _installes = {};

  /// Modèle en cours de téléchargement et avancement (0 à 1).
  String? _enCours;
  double _avancement = 0;
  String? _erreur;

  static bool get _mobile => Platform.isAndroid || Platform.isIOS;

  @override
  void initState() {
    super.initState();
    _verifier();
  }

  Future<void> _verifier() async {
    for (final m in modelesWhisper) {
      _installes[m.id] = await modeleInstalle(m);
    }
    if (mounted) setState(() {});
  }

  Future<void> _installer(ModeleWhisper m) async {
    setState(() {
      _enCours = m.id;
      _avancement = 0;
      _erreur = null;
    });
    try {
      await for (final a in installerModele(m)) {
        if (mounted) setState(() => _avancement = a);
      }
      await Reglages.instance.modifier((r) => r.modeleWhisper = m.id);
    } catch (e) {
      final texte = e.toString();
      _erreur = texte.contains('annulé') ? null : 'Échec du téléchargement : ${texte.replaceFirst('Exception: ', '')}';
    }
    _enCours = null;
    await _verifier();
  }

  Future<void> _supprimer(ModeleWhisper m) async {
    await supprimerModeleWhisper(m);
    await _verifier();
  }

  @override
  Widget build(BuildContext context) {
    final r = Reglages.instance;
    final theme = Theme.of(context);
    final whisper = r.moteurDictee == 'whisper' || !_mobile;
    return _section(
      context,
      'Dictée',
      aide: 'Touchez le micro, à côté du texte, pour dicter ce que vous faites. Dites « virgule », « point », « à la ligne »… pour la ponctuation.',
      [
        if (_mobile) ...[
          RadioGroup<String>(
            groupValue: r.moteurDictee,
            onChanged: (v) => r.modifier((r) => r.moteurDictee = v ?? 'systeme'),
            child: Column(children: [
              RadioListTile(
                contentPadding: EdgeInsets.zero,
                value: 'systeme',
                title: const Text('Reconnaissance du système'),
                subtitle: Text('Celle ${Platform.isIOS ? 'd\'Apple' : 'd\'Android (Google)'}. Rapide, affiche le texte pendant que vous parlez. '
                    'Hors ligne seulement si le pack français est installé sur l\'appareil.'),
              ),
              const RadioListTile(
                contentPadding: EdgeInsets.zero,
                value: 'whisper',
                title: Text('Hors ligne (Whisper)'),
                subtitle: Text('Tout se passe sur l\'appareil, sans Internet. Le texte apparaît phrase par phrase, '
                    'à chaque pause. Nécessite de télécharger un modèle une fois.'),
              ),
            ]),
          ),
          const SizedBox(height: 8),
        ] else
          Padding(
            padding: const EdgeInsets.only(bottom: 8),
            child: Text('Sur ordinateur, la dictée fonctionne hors ligne avec Whisper. Téléchargez un modèle une fois :',
                style: theme.textTheme.bodyMedium),
          ),
        if (whisper)
          for (final m in modelesWhisper)
            Card.outlined(
              child: Padding(
                padding: const EdgeInsets.all(12),
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Row(children: [
                    Expanded(child: Text(m.titre, style: theme.textTheme.titleSmall)),
                    if (_installes[m.id] == true)
                      Chip(
                        avatar: Icon(r.modeleWhisper == m.id ? Icons.check_circle : Icons.download_done, size: 18),
                        label: Text(r.modeleWhisper == m.id ? 'Utilisé' : 'Installé'),
                      ),
                  ]),
                  const SizedBox(height: 4),
                  Text('${m.description} Téléchargement : ${m.aTelecharger}, place occupée : ${m.installe}.',
                      style: theme.textTheme.bodySmall),
                  const SizedBox(height: 8),
                  if (_enCours == m.id) ...[
                    LinearProgressIndicator(value: _avancement > 0 ? _avancement : null),
                    const SizedBox(height: 6),
                    Row(children: [
                      Text(_avancement >= 0.99 ? 'Installation…' : '${(_avancement * 100).floor()} %'),
                      const Spacer(),
                      TextButton(onPressed: annulerInstallation, child: const Text('Annuler')),
                    ]),
                  ] else
                    Wrap(spacing: 8, runSpacing: 8, children: [
                      if (_installes[m.id] != true)
                        FilledButton.tonalIcon(
                          onPressed: _enCours == null ? () => _installer(m) : null,
                          icon: const Icon(Icons.download),
                          label: const Text('Télécharger'),
                        )
                      else ...[
                        if (r.modeleWhisper != m.id)
                          FilledButton.tonal(
                            onPressed: () => r.modifier((r) => r.modeleWhisper = m.id),
                            child: const Text('Utiliser ce modèle'),
                          ),
                        OutlinedButton.icon(
                          onPressed: _enCours == null ? () => _supprimer(m) : null,
                          icon: const Icon(Icons.delete_outline),
                          label: const Text('Supprimer'),
                        ),
                      ],
                    ]),
                ]),
              ),
            ),
        if (_erreur != null)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Text(_erreur!, style: TextStyle(color: theme.colorScheme.error)),
          ),
      ],
    );
  }
}

/// Réglages → Univers : ce qu'affichent les cartes de la vue Univers.
class _Univers extends StatelessWidget {
  const _Univers();

  @override
  Widget build(BuildContext context) {
    final r = Reglages.instance;
    Widget bascule(String titre, bool valeur, void Function(Reglages r, bool v) changer, {String? aide}) => SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: Text(titre),
          subtitle: aide == null ? null : Text(aide),
          value: valeur,
          onChanged: (v) => r.modifier((r) => changer(r, v)),
        );
    return _page([
      const PropreAventure('cartes'),
      _section(context, 'Cartes des fiches', aide: 'Vue « Univers » : le globe, en haut de l\'écran de jeu.', [
        bascule('Afficher le nom', r.carteNom, (r, v) => r.carteNom = v),
        bascule('Afficher le type (personnage, lieu…)', r.carteType, (r, v) => r.carteType = v),
        bascule("Afficher l'image", r.carteImage, (r, v) => r.carteImage = v,
            aide: 'Le premier champ « image » de la fiche (portrait, photo du lieu…).'),
        bascule('Afficher le rôle', r.carteRole, (r, v) => r.carteRole = v, aide: 'Le champ « Rôle » de la fiche, s\'il existe.'),
        bascule('Afficher le nombre de relations', r.carteRelations, (r, v) => r.carteRelations = v),
        bascule('Afficher le nombre de scènes', r.carteScenes, (r, v) => r.carteScenes = v,
              aide: 'Scènes du roman où la fiche apparaît.'),
      ]),
      _section(context, 'Taille des cartes : ${r.tailleCartes.round()}', [
        Slider(
          value: r.tailleCartes,
          min: 140,
          max: 320,
          divisions: 9,
          label: '${r.tailleCartes.round()}',
          onChanged: (v) => r.modifier((r) => r.tailleCartes = v),
        ),
      ]),
    ]);
  }
}

/// Curseur avec son libellé et sa valeur.
class _Curseur extends StatelessWidget {
  const _Curseur(this.libelle, this.valeur, this.min, this.max, this.divisions, this.onChanged, {this.decimales = 0});
  final String libelle;
  final double valeur;
  final double min;
  final double max;
  final int divisions;
  final ValueChanged<double> onChanged;
  final int decimales;

  @override
  Widget build(BuildContext context) {
    final texte = valeur.toStringAsFixed(decimales).replaceAll('.', ',');
    return Row(children: [
      SizedBox(width: 210, child: Text('$libelle : $texte')),
      Expanded(
        child: Slider(
          value: valeur.clamp(min, max),
          min: min,
          max: max,
          divisions: divisions,
          label: texte,
          onChanged: onChanged,
        ),
      ),
    ]);
  }
}
