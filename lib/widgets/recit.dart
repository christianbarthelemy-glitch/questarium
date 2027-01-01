import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../reglages.dart';
import 'image_partie.dart';

const _issues = <String, String>{
  'exceptionnelle': 'réussite exceptionnelle',
  'reussite': 'réussite',
  'echec': 'échec',
  'echec_critique': 'échec critique',
};

/// Ce que l'IA a raconté remplace les phrases du programme ; les dés et le détail des
/// combats restent visibles, en petit.
List<Json> fusionner(List<Json> journal) {
  final contes = <int, Json>{};
  for (final e in journal) {
    if (e['genre'] == 'conte') contes[e['depuis'] as int] = e; // le dernier remplace les précédents
  }
  return [
    for (final e in journal)
      if (e['genre'] == 'conte')
        if (identical(contes[e['depuis']], e)) e else ...const <Json>[]
      else if (e['genre'] == 'recit' &&
          contes.values.any((c) => (e['n'] as int) >= (c['depuis'] as int) && (e['n'] as int) < (c['n'] as int)))
        if (e['tirage'] != null) {...e, 'texte': ''} else ...const <Json>[]
      else
        e,
  ];
}

/// Le menu « Copier ». Quand un bout de la sélection a défilé hors de l'écran, Flutter ne sait
/// plus où le poser et son erreur couvrait tout l'écran, sans issue : il va alors au milieu.
Widget menuSelection(BuildContext context, SelectableRegionState region) {
  try {
    return AdaptiveTextSelectionToolbar.selectableRegion(selectableRegionState: region);
  } catch (_) {
    final boite = context.findAncestorStateOfType<NavigatorState>()?.context.findRenderObject() ?? region.context.findRenderObject();
    if (boite is! RenderBox || !boite.hasSize) return const SizedBox.shrink();
    return AdaptiveTextSelectionToolbar.buttonItems(
      anchors: TextSelectionToolbarAnchors(primaryAnchor: boite.localToGlobal(boite.size.center(Offset.zero))),
      buttonItems: region.contextMenuButtonItems,
    );
  }
}

/// Le récit, du plus ancien au plus récent ; reste calé en bas.
class PanneauRecit extends StatelessWidget {
  const PanneauRecit({super.key, required this.journal, this.chapitres = const [], this.pied, this.cache});
  final List<Json> journal;

  /// Les chapitres de l'aventure, pour annoncer celui qui commence.
  final List<Json> chapitres;

  /// Récit en train d'être raconté autrement : le premier fait qu'il raconte.
  final int? cache;

  /// Affiché après la dernière entrée : récit en cours, actions sur le récit.
  final Widget? pied;

  @override
  Widget build(BuildContext context) {
    final entrees = [for (final e in fusionner(journal)) if (cache == null || e['genre'] != 'conte' || e['depuis'] != cache) e];
    return SelectionArea(
      contextMenuBuilder: menuSelection,
      child: ListView.builder(
        reverse: true,
        padding: const EdgeInsets.fromLTRB(20, 16, 20, 16),
        itemCount: entrees.length + 1,
        itemBuilder: (context, i) {
          if (i == 0) return pied ?? const SizedBox.shrink();
          final e = entrees[entrees.length - i], avant = i < entrees.length ? entrees[entrees.length - i - 1] : null;
          final entree = _entree(context, e);
          final n = e['chapitre'] as int? ?? 0;
          if (n >= chapitres.length || (avant == null ? e['n'] != 1 : avant['chapitre'] == n)) return entree;
          return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [_TitreChapitre(chapitres[n], nouveauLivre: chapitres[n]['numero'] == 1), entree]);
        },
      ),
    );
  }

  Widget _entree(BuildContext context, Json e) {
          final t = Theme.of(context), s = t.colorScheme;
          final genre = e['genre'], tirage = e['tirage'] as Json?;
          final style = switch (genre) {
            'info' => t.textTheme.bodyMedium?.copyWith(color: s.primary, fontWeight: FontWeight.w600),
            'action' => t.textTheme.bodyLarge?.copyWith(fontStyle: FontStyle.italic),
            'combat' => t.textTheme.bodySmall,
            'geste' => t.textTheme.bodySmall?.copyWith(color: s.onSurfaceVariant),
            _ => styleRecit(context),
          };
          final texte = e['texte'] as String;
          if (genre == 'image') {
            final chemin = e['image'] as String;
            return Padding(
              padding: const EdgeInsets.symmetric(vertical: 10),
              child: Column(children: [
                GestureDetector(
                  onTap: () => montrerImage(context, chemin, texte),
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(maxHeight: 420),
                    child: ClipRRect(
                      borderRadius: BorderRadius.circular(8),
                      child: Image.file(fichierImage(chemin), errorBuilder: (_, _, _) => const SizedBox.shrink()),
                    ),
                  ),
                ),
                const SizedBox(height: 4),
                Text(texte, style: t.textTheme.bodySmall),
              ]),
            );
          }
          if (genre == 'combat' && RegExp(r'^Tour \d+$').hasMatch(texte)) {
            return Padding(padding: const EdgeInsets.only(top: 12, bottom: 2), child: Text(texte, style: t.textTheme.labelLarge?.copyWith(color: s.onSurfaceVariant)));
          }
          return Padding(
            padding: EdgeInsets.symmetric(vertical: switch (genre) { 'recit' || 'conte' => 6, 'combat' => 2, _ => 3 }),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              if (texte.isNotEmpty) Text(texte, style: style),
              if (tirage != null)
                Text(
                  '${tirage['quoi']}, ${tirage['qui']} : dé ${tirage['de']} pour ${tirage['chance']} %, ${_issues[tirage['issue']]}',
                  style: t.textTheme.bodySmall?.copyWith(
                    color: switch (tirage['issue']) { 'exceptionnelle' => s.tertiary, 'echec_critique' => s.error, _ => s.onSurfaceVariant },
                  ),
                ),
            ]),
          );
  }
}

/// « Livre 2 : Île Verte », puis « Chapitre 1 ». Le nom de la quête n'est donné qu'à la fin.
class _TitreChapitre extends StatelessWidget {
  const _TitreChapitre(this.chapitre, {required this.nouveauLivre});
  final Json chapitre;
  final bool nouveauLivre;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), titre = chapitre['titre'] as String, numero = 'Chapitre ${chapitre['numero']}';
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 18),
      child: Column(children: [
        if (nouveauLivre) Text('Livre ${chapitre['livre']} : ${chapitre['titre_livre']}', style: t.textTheme.titleLarge, textAlign: TextAlign.center),
        Text(titre == numero ? numero : '$numero : $titre', style: t.textTheme.titleMedium, textAlign: TextAlign.center),
      ]),
    );
  }
}

/// La police et la taille choisies dans les réglages, lisibles sur la page choisie.
TextStyle? styleRecit(BuildContext context) {
  final r = Reglages.instance;
  return Theme.of(context).textTheme.bodyLarge?.copyWith(fontFamily: r.policeTexte, fontSize: r.tailleTexte, height: r.interligne);
}

/// Pour la page du récit, un thème clair ou sombre selon la couleur choisie.
ThemeData themePage(BuildContext context) {
  final t = Theme.of(context), c = Reglages.instance.couleurPage;
  if (c == null) return t;
  final clarte = Color(c).computeLuminance() > 0.5 ? Brightness.light : Brightness.dark;
  final s = clarte == t.brightness ? t.colorScheme : ColorScheme.fromSeed(seedColor: t.colorScheme.primary, brightness: clarte);
  return ThemeData(colorScheme: s, useMaterial3: true);
}
