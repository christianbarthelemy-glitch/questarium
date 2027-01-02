import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../reglages.dart';
import 'ambiance.dart';

/// « Précédemment… » : où en était l'aventure, montré quand on la reprend.
Future<void> rappeler(BuildContext context) {
  final vue = Jeu.instance.vue!, lignes = (vue['precedemment'] as List? ?? const []).cast<String>();
  return showDialog<void>(
    context: context,
    builder: (_) => CouleursDuLieu(vue: vue, child: Builder(builder: (c) {
      final t = Theme.of(c);
      return Dialog(
        clipBehavior: Clip.antiAlias,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 560),
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            if (Reglages.instance.decor) DecorScene(vue: vue, hauteur: 150),
            Flexible(
              child: ListView(shrinkWrap: true, padding: const EdgeInsets.fromLTRB(24, 18, 24, 8), children: [
                Text('Précédemment…', style: t.textTheme.headlineSmall?.copyWith(fontFamily: 'serif', fontStyle: FontStyle.italic)),
                const SizedBox(height: 10),
                for (final l in lignes) Padding(padding: const EdgeInsets.only(bottom: 8), child: Text(l, style: t.textTheme.bodyLarge?.copyWith(fontFamily: Reglages.instance.policeTexte, height: 1.35))),
              ]),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 4, 24, 16),
              child: Align(alignment: Alignment.centerRight, child: FilledButton(key: const Key('reprendre'), onPressed: () => Navigator.pop(c), child: const Text('Reprendre l\'aventure'))),
            ),
          ]),
        ),
      );
    })),
  );
}
