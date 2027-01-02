import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../musique.dart';
import '../paysage.dart';
import '../reglages.dart';
import '../stockage.dart';
import '../widgets/ambiance.dart';
import '../widgets/apparence.dart';
import '../widgets/blocs.dart';
import '../widgets/cartes.dart';
import '../widgets/choix.dart';
import '../widgets/des.dart';
import '../widgets/groupe.dart';
import '../widgets/recit.dart';
import '../widgets/image_partie.dart';
import '../widgets/micro.dart';
import '../widgets/planete.dart';
import '../widgets/rappel.dart';
import '../widgets/visages.dart';
import 'creation.dart' show accueillirRemplacant;
import 'musique.dart';
import 'reglages.dart';
import 'univers_partie.dart';

/// Les réglages, avec les modèles de fiches de la partie ouverte.
Future<void> ouvrirReglages(BuildContext context, {OngletReglages onglet = OngletReglages.aventure}) async {
  final dossier = Jeu.instance.vue!['dossier'] as String;
  final projet = await ouvrirRoman(dossier);
  if (!context.mounted) return;
  await EcranReglages.ouvrir(context, projet: projet, onglet: onglet);
  // Le texte sur le monde entre dans la partie.
  await Jeu.instance.relireFiches();
  await Jeu.instance.verifierIa();
}

class EcranPartie extends StatefulWidget {
  const EcranPartie({super.key});
  @override
  State<EcranPartie> createState() => _EcranPartieState();
}

class _EcranPartieState extends State<EcranPartie> {
  /// Largeurs des panneaux pendant qu'on les glisse.
  double? _gauche, _droite;
  Future<void> _retenir() => Reglages.instance.modifier((r) {
        r.largeurGroupe = _gauche ?? r.largeurGroupe;
        r.largeurLieu = _droite ?? r.largeurLieu;
      });

  @override
  void initState() {
    super.initState();
    Musique.instance.entrer();
    if (Jeu.instance.aRappeler) {
      Jeu.instance.aRappeler = false;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) rappeler(context);
      });
    }
  }

  @override
  void dispose() {
    Musique.instance.sortir();
    super.dispose();
  }

  Future<void> _agir(BuildContext context, Json action) async {
    final erreur = await Jeu.instance.agir(action);
    if (context.mounted) montrerErreur(context, erreur);
  }

  /// Joue ce que le joueur a écrit ; renvoie vrai si c'est fait.
  Future<bool> _ecrire(BuildContext context, String texte, {bool sansIa = false}) async {
    if (!sansIa && Jeu.instance.iaPrete) {
      final erreur = await Jeu.instance.dire(texte);
      if (context.mounted) montrerErreur(context, erreur);
      return erreur == null;
    }
    final a = await showDialog<Json>(context: context, builder: (_) => DialogueLibre(vue: Jeu.instance.vue!, intention: texte));
    if (a == null) return false;
    final erreur = await Jeu.instance.agir(a);
    if (context.mounted) montrerErreur(context, erreur);
    return erreur == null;
  }

  Future<void> _revenir(BuildContext context) async {
    final List<Json> liste;
    try {
      liste = await Jeu.sauvegardes();
    } catch (e) {
      return context.mounted ? montrerErreur(context, '$e') : null;
    }
    if (!context.mounted) return;
    final n = await showDialog<int>(
      context: context,
      builder: (c) => SimpleDialog(title: const Text('Revenir à une sauvegarde'), children: [
        if (liste.isEmpty) const Padding(padding: EdgeInsets.all(24), child: Text('Aucune sauvegarde pour le moment.')),
        for (final (i, s) in liste.indexed)
          SimpleDialogOption(onPressed: () => Navigator.pop(c, i), child: Text('Jour ${s['jour']}, ${s['lieu']}${i == 0 ? ' (la plus récente)' : ''}')),
      ]),
    );
    if (n == null) return;
    final erreur = await Jeu.instance.restaurer(n);
    if (context.mounted) montrerErreur(context, erreur);
  }

  @override
  Widget build(BuildContext context) => PopScope(
        onPopInvokedWithResult: (_, _) => Jeu.instance.passer(),
        child: _ecran(),
      );

  Widget _ecran() => ListenableBuilder(
        listenable: Listenable.merge([Jeu.instance, Reglages.instance]),
        builder: (_, _) => CouleursDuLieu(vue: Jeu.instance.vue!, child: Builder(builder: _contenu)),
      );

  Widget _contenu(BuildContext context) {
          final vue = Jeu.instance.vue!, histoire = vue['histoire'] as Json;
          final recit = _Centre(
            vue: vue,
            agir: (a) => _agir(context, a),
            ecrire: (t, {sansIa = false}) => _ecrire(context, t, sansIa: sansIa),
            revenir: () => _revenir(context),
          );
          final groupe = PanneauGroupe(vue: vue);
          final lieu = _PanneauLieu(vue: vue);
          final barre = AppBar(
            title: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(vue['titre'] as String, style: Theme.of(context).textTheme.titleMedium),
              Text('Jour ${vue['jour']}, ${vue['heure']}, ${vue['meteo']}${vue['degres'] is num ? ' (${vue['degres']} °C)' : ''}${vue['saison'] is String ? ', ${vue['saison']}' : ''}. Livre ${histoire['livre']}, chapitre ${histoire['chapitre']}', style: Theme.of(context).textTheme.bodySmall, overflow: TextOverflow.ellipsis),
            ]),
            actions: [
              const BoutonDessiner(sujet: {'type': 'scene'}, texte: 'Illustrer cette scène', discret: true),
              const BoutonMusique(),
              IconButton(tooltip: 'Univers : fiches des personnages, lieux et quêtes', onPressed: () => ouvrirUnivers(context), icon: const Icon(Icons.public)),
              IconButton(tooltip: 'Revenir à une sauvegarde', onPressed: () => _revenir(context), icon: const Icon(Icons.history)),
              IconButton(tooltip: 'Réglages', onPressed: () => ouvrirReglages(context), icon: const Icon(Icons.settings_outlined)),
            ],
          );
          return LayoutBuilder(builder: (context, c) {
            if (c.maxWidth >= 1050) {
              final gauche = (_gauche ?? Reglages.instance.largeurGroupe ?? 290).clamp(200, c.maxWidth * 0.36).toDouble();
              final droite = (_droite ?? Reglages.instance.largeurLieu ?? (c.maxWidth >= 1350 ? 440 : 320)).clamp(240, c.maxWidth * 0.42).toDouble();
              return Scaffold(
                appBar: barre,
                body: SafeArea(child: Row(children: [
                  SizedBox(width: gauche, child: groupe),
                  PoigneeLargeur(key: const Key('largeur-groupe'), glisser: (d) => setState(() => _gauche = (gauche + d).clamp(200, c.maxWidth * 0.36)), fini: _retenir),
                  Expanded(child: recit),
                  PoigneeLargeur(key: const Key('largeur-lieu'), glisser: (d) => setState(() => _droite = (droite - d).clamp(240, c.maxWidth * 0.42)), fini: _retenir),
                  SizedBox(width: droite, child: lieu),
                ])),
              );
            }
            return DefaultTabController(
              length: 3,
              child: Scaffold(
                appBar: barre,
                body: TabBarView(children: [recit, groupe, lieu]),
                bottomNavigationBar: const SafeArea(
                  child: TabBar(tabs: [
                    Tab(icon: Icon(Icons.menu_book_outlined), text: 'Récit'),
                    Tab(icon: Icon(Icons.groups_outlined), text: 'Groupe'),
                    Tab(icon: Icon(Icons.map_outlined), text: 'Carte'),
                  ]),
                ),
              ),
            );
          });
  }
}

class _Centre extends StatefulWidget {
  const _Centre({required this.vue, required this.agir, required this.ecrire, required this.revenir});
  final Json vue;
  final void Function(Json) agir;
  final Future<bool> Function(String texte, {bool sansIa}) ecrire;
  final VoidCallback revenir;
  @override
  State<_Centre> createState() => _CentreState();
}

class _CentreState extends State<_Centre> with AutomaticKeepAliveClientMixin, WidgetsBindingObserver {
  final _texte = TextEditingController();
  bool _choix = true;

  /// Le texte écrit reste là quand on regarde la carte ou le groupe.
  @override
  bool get wantKeepAlive => true;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  /// Sans cela, les choix cachés pendant qu'on écrit ne revenaient pas quand le clavier se
  /// refermait : en plein combat, plus rien ne permettait d'attaquer ou de fuir.
  @override
  void didChangeMetrics() {
    if (mounted) setState(() {});
  }

  /// Un vrai clavier à l'écran. Avec un clavier Bluetooth, l'iPad n'affiche qu'une fine barre.
  bool _clavier(BuildContext context) {
    final v = View.of(context);
    return v.viewInsets.bottom / v.devicePixelRatio > 140;
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _texte.dispose();
    super.dispose();
  }

  Future<void> _envoyer({bool sansIa = false}) async {
    final texte = _texte.text.trim();
    if (Jeu.instance.occupe || (texte.isEmpty && !sansIa)) return;
    FocusManager.instance.primaryFocus?.unfocus();
    if (await widget.ecrire(texte, sansIa: sansIa) && mounted) _texte.clear();
  }

  @override
  Widget build(BuildContext context) {
    super.build(context);
    final vue = widget.vue, jeu = Jeu.instance;
    final t = Theme.of(context), combat = vue['combat'] as Json?;
    final perdue = vue['perdue'] == true;
    // Quand le clavier de l'iPad est ouvert, la place va au récit et au texte.
    final clavier = _clavier(context);
    final choix = listeDe(vue['choix']);
    return LayoutBuilder(builder: (context, place) => Column(children: [
      // Le décor laisse toujours au récit et aux choix de quoi tenir.
      if (combat != null && !clavier)
        _Combat(vue: vue, combat: combat, hauteur: Reglages.instance.decor ? (place.maxHeight * 0.24).clamp(172, 230) : null)
      else if (Reglages.instance.decor && !clavier && place.maxHeight > 480)
        DecorScene(vue: vue, hauteur: (place.maxHeight * 0.2).clamp(96, 230)),
      Expanded(
        flex: 5,
        child: Stack(fit: StackFit.expand, children: [
         Theme(
          data: themePage(context),
          child: ColoredBox(
            color: Reglages.instance.couleurPage == null ? Colors.transparent : Color(Reglages.instance.couleurPage!),
            child: PanneauRecit(journal: listeDe(vue['journal']), chapitres: listeDe((vue['histoire'] as Json)['chapitres']), cache: jeu.reprise, pied: _Pied(vue: vue)),
          ),
         ),
         Positioned(left: 8, right: 8, top: 8, child: Center(child: LancerDes(journal: listeDe(vue['journal']), heros: {for (final h in listeDe(vue['groupe'])) h['nom'] as String}))),
        ]),
      ),
      const Divider(height: 1),
      if (perdue)
        Padding(
          padding: const EdgeInsets.all(24),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            Text('L\'aventure est terminée.', style: t.textTheme.titleMedium),
            const SizedBox(height: 12),
            Wrap(spacing: 12, runSpacing: 8, alignment: WrapAlignment.center, children: [
              FilledButton(onPressed: jeu.occupe ? null : widget.revenir, child: const Text('Revenir à une sauvegarde')),
              FilledButton.tonal(onPressed: jeu.occupe ? null : () => accueillirRemplacant(context), child: const Text('Continuer avec un nouveau personnage')),
            ]),
          ]),
        )
      else ...[
        Padding(
          padding: const EdgeInsets.fromLTRB(12, 10, 4, 4),
          child: Row(crossAxisAlignment: CrossAxisAlignment.end, children: [
            Expanded(
              child: TextField(
                key: const Key('texte'),
                controller: _texte,
                minLines: 1,
                maxLines: 5,
                textCapitalization: TextCapitalization.sentences,
                decoration: InputDecoration(
                  hintText: combat != null ? 'Que fait ${combat['actif']} ? Écrivez ce que vous voulez.' : 'Que faites-vous ? Écrivez ce que vous voulez.',
                  border: const OutlineInputBorder(),
                  isDense: true,
                  suffixIcon: IconButton(key: const Key('envoyer'), tooltip: 'Faire', onPressed: jeu.occupe ? null : _envoyer, icon: const Icon(Icons.send)),
                ),
              ),
            ),
            BoutonMicro(controleur: _texte),
            if (jeu.iaPrete)
              IconButton(tooltip: 'Régler cette action moi-même, sans l\'IA', onPressed: jeu.occupe ? null : () => _envoyer(sansIa: true), icon: const Icon(Icons.tune)),
            IconButton(
              tooltip: _choix ? 'Cacher les choix proposés' : 'Montrer les choix proposés',
              onPressed: () => setState(() => _choix = !_choix),
              icon: Icon(_choix ? Icons.keyboard_arrow_down : Icons.keyboard_arrow_up),
            ),
          ]),
        ),
        if (_choix && !clavier)
          Expanded(
            flex: 3,
            child: PanneauChoix(
              choix: choix,
              magie: vue['magie'] as Json?,
              agir: widget.agir,
              occupe: jeu.occupe,
              remplacer: vue['accueil'] == true ? (vue['a_remplacer'] as String?) : null,
              accueillir: () => accueillirRemplacant(context),
            ),
          )
        else if (combat != null)
          // En combat, attaquer et fuir restent toujours à portée de main.
          ChoixCombat(choix: choix, magie: vue['magie'] as Json?, agir: widget.agir, occupe: jeu.occupe),
      ],
    ]));
  }
}

/// Sous le récit : ce que fait l'IA, son texte au fil de l'eau, et ce qu'on peut lui redemander.
class _Pied extends StatelessWidget {
  const _Pied({required this.vue});
  final Json vue;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), jeu = Jeu.instance;
    final journal = listeDe(vue['journal']);
    // Les décisions des personnages et les images suivent le récit : on remonte jusqu'à lui.
    final dernier = journal.reversed.where((e) => e['genre'] != 'info' && e['genre'] != 'image').firstOrNull;
    if (jeu.travailIa != null) {
      return Padding(
        padding: const EdgeInsets.only(top: 6),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          if (jeu.brouillon.isNotEmpty) Text(jeu.brouillon, style: styleRecit(context)),
          Row(children: [
            const SizedBox(width: 16, height: 16, child: CircularProgressIndicator(strokeWidth: 2)),
            const SizedBox(width: 10),
            Expanded(child: Text(jeu.travailIa == 'comprendre' ? "L'IA lit votre action…" : "L'IA raconte…", style: t.textTheme.bodySmall)),
            TextButton(onPressed: jeu.passer, child: Text(jeu.travailIa == 'comprendre' ? 'Annuler' : 'Passer')),
          ]),
        ]),
      );
    }
    if (jeu.occupe) return const SizedBox.shrink();
    final erreur = jeu.erreurIa, dessin = jeu.dessin, erreurImage = jeu.erreurImage;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      if (erreur != null) ...[
        Text(erreur, style: t.textTheme.bodySmall?.copyWith(color: t.colorScheme.error)),
        TextButton.icon(onPressed: jeu.raconter, icon: const Icon(Icons.refresh, size: 18), label: const Text('Redemander le récit')),
      ] else if (!jeu.iaPrete)
        TextButton.icon(
          onPressed: () => ouvrirReglages(context, onglet: OngletReglages.assistant),
          icon: const Icon(Icons.auto_stories_outlined, size: 18),
          label: const Text("Configurer l'IA pour qu'elle raconte l'aventure"),
        )
      else if (dernier?['genre'] == 'conte')
        TextButton.icon(
          onPressed: () => jeu.raconter(reprise: dernier!['depuis'] as int),
          icon: const Icon(Icons.refresh, size: 18),
          label: const Text('Raconter autrement'),
        ),
      if (dessin != null)
        Row(children: [
          const SizedBox(width: 14, height: 14, child: CircularProgressIndicator(strokeWidth: 2)),
          const SizedBox(width: 10),
          Expanded(child: Text("L'IA dessine… Vous pouvez continuer à jouer.", style: t.textTheme.bodySmall)),
        ])
      else if (erreurImage != null)
        Text('Image : $erreurImage', style: t.textTheme.bodySmall?.copyWith(color: t.colorScheme.error)),
    ]);
  }
}

/// Le combat, posé sur le décor : chacun a son visage et sa vie, les deux camps face à face.
class _Combat extends StatelessWidget {
  const _Combat({required this.vue, required this.combat, this.hauteur});
  final Json vue, combat;

  /// null : sans décor.
  final double? hauteur;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), s = t.colorScheme, decor = hauteur != null;
    final encre = decor ? const Color(0xFFFFF6E2) : s.onSurface;
    final ombre = decor ? const [Shadow(color: Color(0xE6000000), blurRadius: 5)] : null;
    final tous = listeDe(combat['combattants']).where((c) => c['present'] == true), groupe = listeDe(vue['groupe']);
    Widget combattant(Json c) {
      final heros = c['heros'] == true, pv = c['pv'] as int, max = c['pv_max'] as int;
      final fiche = heros ? groupe.where((h) => h['nom'] == c['nom']).firstOrNull : null;
      final bord = c['actif'] == true ? const Color(0xFFF2C14E) : heros ? const Color(0xFF7FB2D9) : const Color(0xFFD0543F);
      final r = decor ? 29.0 : 24.0;
      return SizedBox(
        width: 88,
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          fiche != null ? Portrait.de(fiche, rayon: r, bord: bord) : Portrait(visage: Visage.adversaire(c['nom'] as String, c['sorte'] as String? ?? ''), rayon: r, bord: bord),
          const SizedBox(height: 2),
          // Deux lignes : le numéro d'un adversaire doit se lire.
          Text(c['nom'] as String, maxLines: 2, textAlign: TextAlign.center, overflow: TextOverflow.ellipsis, style: t.textTheme.labelMedium?.copyWith(color: encre, height: 1.1, shadows: ombre)),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 8),
            child: LinearProgressIndicator(
              value: max == 0 ? 0 : pv / max,
              minHeight: 6,
              borderRadius: BorderRadius.circular(3),
              color: pv * 3 <= max ? const Color(0xFFE0523E) : heros ? const Color(0xFF6FBF73) : const Color(0xFFE39A3B),
              backgroundColor: const Color(0x66000000),
            ),
          ),
          Text('$pv/$max', style: t.textTheme.labelSmall?.copyWith(color: encre, shadows: ombre)),
        ]),
      );
    }

    final ligne = Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
      Text('Combat, tour ${combat['tour']}. À ${combat['actif']} de jouer.', style: t.textTheme.titleSmall?.copyWith(color: encre, shadows: ombre)),
      const SizedBox(height: 6),
      LayoutBuilder(
        builder: (context, c) => SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          child: ConstrainedBox(
            constraints: BoxConstraints(minWidth: c.maxWidth),
            child: Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(crossAxisAlignment: CrossAxisAlignment.start, children: [for (final c in tous.where((c) => c['heros'] == true)) combattant(c)]),
              const SizedBox(width: 24),
              Row(crossAxisAlignment: CrossAxisAlignment.start, children: [for (final c in tous.where((c) => c['heros'] != true)) combattant(c)]),
            ]),
          ),
        ),
      ),
    ]);
    if (decor) return DecorScene(vue: vue, hauteur: hauteur!, sous: ligne);
    return Container(width: double.infinity, color: s.surfaceContainerHigh, padding: const EdgeInsets.fromLTRB(16, 10, 16, 12), child: ligne);
  }
}

class _PanneauLieu extends StatelessWidget {
  const _PanneauLieu({required this.vue});
  final Json vue;
  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), lieu = vue['lieu'] as Json, d = vue['donjon'] as Json?;
    final habitants = listeDe(vue['habitants']);
    final image = lieu['image'] as String;
    final numero = lieu['numero'] as int;
    return ListView(padding: const EdgeInsets.all(16), children: [
      if (vue['marche'] case final Json m) ...[
        Text('En pleine nature', key: const Key('en-nature'), style: t.textTheme.titleLarge),
        Text('${m['ou']}, ${lieu['contree']}', style: t.textTheme.bodySmall),
      ] else ...[
        Text(lieu['nom'] as String, style: t.textTheme.titleLarge),
        Text('${lieu['sorte']}, ${lieu['contree']}', style: t.textTheme.bodySmall),
      ],
      // Plus on est loin du pays de départ, plus les adversaires sont forts.
      if (vue['eloignement'] case final Json e) Text(e['texte'] as String, key: const Key('eloignement'), style: t.textTheme.bodySmall),
      const SizedBox(height: 12),
      BoutonPaysage(vue: vue),
      if (d != null) ...[
        PlanDonjon(donjon: d),
        const SizedBox(height: 8),
        Text('Salle ${d['salle']}. ${listeDe(d['salles']).length} salles visitées sur ${d['total']}.${d['cle'] == true ? ' Vous avez la clé.' : ''}'),
        const SizedBox(height: 24),
      ] else if (image.isNotEmpty) ...[
        GestureDetector(
          onTap: () => montrerImage(context, image, lieu['nom'] as String),
          child: ClipRRect(borderRadius: BorderRadius.circular(8), child: Image.file(fichierImage(image), errorBuilder: (_, _, _) => const SizedBox.shrink())),
        ),
        const SizedBox(height: 12),
      ],
      CarteContree(carte: vue['carte'] as Json),
      if (vue['planete'] == true)
        Align(
          alignment: Alignment.centerLeft,
          child: TextButton.icon(
            key: const Key('voir-planete'),
            onPressed: () => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => const EcranMonde(globe: true))),
            icon: const Icon(Icons.public, size: 18),
            label: const Text('Voir la planète'),
          ),
        ),
      Align(
        alignment: Alignment.centerLeft,
        child: BoutonDessiner(sujet: {'type': 'lieu', 'numero': numero}, texte: image.isEmpty ? 'Dessiner ce lieu' : 'Redessiner ce lieu'),
      ),
      if (habitants.isNotEmpty) ...[
        const SizedBox(height: 8),
        Text(d == null ? 'Sur place' : 'Avec vous', style: t.textTheme.titleMedium),
        for (final h in habitants)
          ListTile(
            contentPadding: EdgeInsets.zero,
            leading: Tooltip(
              message: 'Régler son apparence',
              child: InkWell(key: Key('visage-${h['numero']}'), customBorder: const CircleBorder(), onTap: () => ouvrirApparence(context, 'habitant:${h['numero']}'), child: Portrait.de(h)),
            ),
            title: Text(h['nom'] as String),
            subtitle: Text([h['metier'], if (h['race'] != '') h['race'], h['temperament'], h['attitude'], if (h['suit'] == true) 'vous accompagne'].join(', ') +
                [
                  if (h['camp'] != null) '\nFaction : ${h['camp']}',
                  if ('${h['but'] ?? ''}'.isNotEmpty) '\n${h['but_fait'] == true ? 'Grâce à vous, c\'est fait' : 'Voudrait'} : ${h['but']}',
                ].join()),
            trailing: BoutonDessiner(sujet: {'type': 'habitant', 'numero': h['numero']}, texte: 'Dessiner son portrait', discret: true),
            onTap: () => ouvrirFiche(context, 'habitant:${h['numero']}'),
          ),
      ],
      if (d == null && listeDe(vue['occupes']).isNotEmpty) ...[
        const SizedBox(height: 8),
        Text('Pas là pour le moment', style: t.textTheme.titleMedium),
        for (final h in listeDe(vue['occupes']))
          ListTile(contentPadding: EdgeInsets.zero, leading: Opacity(opacity: 0.6, child: Portrait.de(h)), title: Text(h['nom'] as String), subtitle: Text('${h['metier']}, ${h['texte']}')),
      ],
    ]);
  }
}
