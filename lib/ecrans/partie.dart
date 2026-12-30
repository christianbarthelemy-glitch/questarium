import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../widgets/cartes.dart';
import '../widgets/choix.dart';
import '../widgets/groupe.dart';
import '../widgets/recit.dart';
import 'reglages_ia.dart';

class EcranPartie extends StatelessWidget {
  const EcranPartie({super.key});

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
        listenable: Jeu.instance,
        builder: (context, _) {
          final vue = Jeu.instance.vue!;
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
              Text('Jour ${vue['jour']}, ${vue['heure']}, ${vue['meteo']}', style: Theme.of(context).textTheme.bodySmall),
            ]),
            actions: [
              IconButton(tooltip: "Réglages de l'IA", onPressed: () => ouvrirReglagesIa(context), icon: const Icon(Icons.auto_stories_outlined)),
              IconButton(tooltip: 'Revenir à une sauvegarde', onPressed: () => _revenir(context), icon: const Icon(Icons.history)),
            ],
          );
          return LayoutBuilder(builder: (context, c) {
            if (c.maxWidth >= 1050) {
              return Scaffold(
                appBar: barre,
                body: SafeArea(child: Row(children: [
                  SizedBox(width: 280, child: groupe),
                  const VerticalDivider(width: 1),
                  Expanded(child: recit),
                  const VerticalDivider(width: 1),
                  SizedBox(width: c.maxWidth >= 1350 ? 440 : 320, child: lieu),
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
        },
      );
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

class _CentreState extends State<_Centre> with AutomaticKeepAliveClientMixin {
  final _texte = TextEditingController();
  bool _choix = true;

  /// Le texte écrit reste là quand on regarde la carte ou le groupe.
  @override
  bool get wantKeepAlive => true;

  @override
  void dispose() {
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
    final clavier = View.of(context).viewInsets.bottom > 0;
    return Column(children: [
      if (combat != null && !clavier) _Combat(combat),
      Expanded(flex: 5, child: PanneauRecit(journal: listeDe(vue['journal']), pied: _Pied(vue: vue))),
      const Divider(height: 1),
      if (perdue)
        Padding(
          padding: const EdgeInsets.all(24),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            Text('L\'aventure est terminée.', style: t.textTheme.titleMedium),
            const SizedBox(height: 12),
            FilledButton(onPressed: jeu.occupe ? null : widget.revenir, child: const Text('Revenir à une sauvegarde')),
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
            if (jeu.iaPrete)
              IconButton(tooltip: 'Régler cette action moi-même, sans l\'IA', onPressed: jeu.occupe ? null : () => _envoyer(sansIa: true), icon: const Icon(Icons.tune)),
            IconButton(
              tooltip: _choix ? 'Cacher les choix proposés' : 'Montrer les choix proposés',
              onPressed: () => setState(() => _choix = !_choix),
              icon: Icon(_choix ? Icons.keyboard_arrow_down : Icons.keyboard_arrow_up),
            ),
          ]),
        ),
        if (_choix && !clavier) Expanded(flex: 3, child: PanneauChoix(choix: listeDe(vue['choix']), agir: widget.agir, occupe: jeu.occupe)),
      ],
    ]);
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
    final dernier = journal.isEmpty ? null : journal.last;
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
    final erreur = jeu.erreurIa;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      if (erreur != null) ...[
        Text(erreur, style: t.textTheme.bodySmall?.copyWith(color: t.colorScheme.error)),
        TextButton.icon(onPressed: jeu.raconter, icon: const Icon(Icons.refresh, size: 18), label: const Text('Redemander le récit')),
      ] else if (!jeu.iaPrete)
        TextButton.icon(
          onPressed: () => ouvrirReglagesIa(context),
          icon: const Icon(Icons.auto_stories_outlined, size: 18),
          label: const Text("Configurer l'IA pour qu'elle raconte l'aventure"),
        )
      else if (dernier?['genre'] == 'conte')
        TextButton.icon(
          onPressed: () => jeu.raconter(reprise: dernier!['depuis'] as int),
          icon: const Icon(Icons.refresh, size: 18),
          label: const Text('Raconter autrement'),
        ),
    ]);
  }
}

class _Combat extends StatelessWidget {
  const _Combat(this.combat);
  final Json combat;
  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), s = t.colorScheme;
    return Container(
      width: double.infinity,
      color: s.surfaceContainerHigh,
      padding: const EdgeInsets.fromLTRB(16, 10, 16, 12),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text('Combat, tour ${combat['tour']}. À ${combat['actif']} de jouer.', style: t.textTheme.titleSmall),
        const SizedBox(height: 6),
        Wrap(spacing: 16, children: [
          for (final c in listeDe(combat['combattants']))
            if (c['heros'] != true && c['present'] == true)
              SizedBox(width: 210, child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(c['nom'] as String, overflow: TextOverflow.ellipsis),
                Barre(nom: 'Vie', valeur: c['pv'] as int, max: c['pv_max'] as int, couleur: s.error),
              ])),
        ]),
      ]),
    );
  }
}

class _PanneauLieu extends StatelessWidget {
  const _PanneauLieu({required this.vue});
  final Json vue;
  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), lieu = vue['lieu'] as Json, d = vue['donjon'] as Json?;
    final habitants = listeDe(vue['habitants']);
    return ListView(padding: const EdgeInsets.all(16), children: [
      Text(lieu['nom'] as String, style: t.textTheme.titleLarge),
      Text('${lieu['sorte']}, ${lieu['contree']}', style: t.textTheme.bodySmall),
      const SizedBox(height: 12),
      if (d != null) ...[
        PlanDonjon(donjon: d),
        const SizedBox(height: 8),
        Text('Salle ${d['salle']}. ${listeDe(d['salles']).length} salles visitées sur ${d['total']}.${d['cle'] == true ? ' Vous avez la clé.' : ''}'),
        const SizedBox(height: 24),
      ],
      CarteContree(carte: vue['carte'] as Json),
      const SizedBox(height: 8),
      Text('Carré : ville ou village. Rond : lieu sauvage. Triangle : donjon. Losange : passage vers une autre contrée. Vide : pas encore visité.', style: t.textTheme.bodySmall),
      if (d == null && habitants.isNotEmpty) ...[
        const SizedBox(height: 16),
        Text('Sur place', style: t.textTheme.titleMedium),
        for (final h in habitants) Padding(padding: const EdgeInsets.only(top: 4), child: Text('${h['nom']}, ${h['metier']}, ${h['temperament']}, ${h['attitude']}')),
      ],
    ]);
  }
}
