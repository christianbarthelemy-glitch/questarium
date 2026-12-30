import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../widgets/cartes.dart';
import '../widgets/choix.dart';
import '../widgets/groupe.dart';
import '../widgets/recit.dart';

class EcranPartie extends StatelessWidget {
  const EcranPartie({super.key});

  Future<void> _agir(BuildContext context, Json action) async {
    final erreur = await Jeu.instance.agir(action);
    if (context.mounted) montrerErreur(context, erreur);
  }

  Future<void> _tenter(BuildContext context, Json vue) async {
    final a = await showDialog<Json>(context: context, builder: (_) => DialogueTenter(groupe: listeDe(vue['groupe'])));
    if (a != null && context.mounted) await _agir(context, a);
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
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Jeu.instance,
        builder: (context, _) {
          final vue = Jeu.instance.vue!;
          final recit = _Centre(
            vue: vue,
            occupe: Jeu.instance.occupe,
            agir: (a) => _agir(context, a),
            tenter: () => _tenter(context, vue),
            revenir: () => _revenir(context),
          );
          final groupe = PanneauGroupe(vue: vue);
          final lieu = _PanneauLieu(vue: vue);
          final barre = AppBar(
            title: Text(vue['titre'] as String),
            actions: [
              Center(child: Text('Jour ${vue['jour']}, ${vue['heure']}, ${vue['meteo']}')),
              const SizedBox(width: 12),
              IconButton(tooltip: 'Revenir à une sauvegarde', onPressed: () => _revenir(context), icon: const Icon(Icons.history)),
            ],
          );
          return LayoutBuilder(builder: (context, c) {
            if (c.maxWidth >= 1050) {
              return Scaffold(
                appBar: barre,
                body: Row(children: [
                  SizedBox(width: 280, child: groupe),
                  const VerticalDivider(width: 1),
                  Expanded(child: recit),
                  const VerticalDivider(width: 1),
                  SizedBox(width: c.maxWidth >= 1350 ? 440 : 340, child: lieu),
                ]),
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

class _Centre extends StatelessWidget {
  const _Centre({required this.vue, required this.occupe, required this.agir, required this.tenter, required this.revenir});
  final Json vue;
  final bool occupe;
  final void Function(Json) agir;
  final VoidCallback tenter, revenir;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), combat = vue['combat'] as Json?;
    return Column(children: [
      if (combat != null) _Combat(combat),
      Expanded(flex: 5, child: PanneauRecit(journal: listeDe(vue['journal']))),
      const Divider(height: 1),
      Expanded(
        flex: 4,
        child: vue['perdue'] == true
            ? Center(
                child: Column(mainAxisSize: MainAxisSize.min, children: [
                  Text('L\'aventure est terminée.', style: t.textTheme.titleMedium),
                  const SizedBox(height: 12),
                  FilledButton(onPressed: revenir, child: const Text('Revenir à une sauvegarde')),
                ]),
              )
            : PanneauChoix(choix: listeDe(vue['choix']), agir: agir, occupe: occupe, tenter: vue['peut_tenter'] == true ? tenter : null),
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
