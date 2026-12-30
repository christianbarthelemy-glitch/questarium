import 'package:material_ui/material_ui.dart';

import '../jeu.dart';

const _issues = <String, String>{
  'exceptionnelle': 'réussite exceptionnelle',
  'reussite': 'réussite',
  'echec': 'échec',
  'echec_critique': 'échec critique',
};

/// Le récit, du plus ancien au plus récent ; reste calé en bas.
class PanneauRecit extends StatelessWidget {
  const PanneauRecit({super.key, required this.journal});
  final List<Json> journal;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), s = t.colorScheme;
    return SelectionArea(
      child: ListView.builder(
        reverse: true,
        padding: const EdgeInsets.fromLTRB(20, 16, 20, 16),
        itemCount: journal.length,
        itemBuilder: (context, i) {
          final e = journal[journal.length - 1 - i];
          final genre = e['genre'], tirage = e['tirage'] as Json?;
          final style = switch (genre) {
            'info' => t.textTheme.bodyMedium?.copyWith(color: s.primary, fontWeight: FontWeight.w600),
            'action' => t.textTheme.bodyLarge?.copyWith(fontStyle: FontStyle.italic),
            'combat' => t.textTheme.bodyMedium,
            _ => t.textTheme.bodyLarge?.copyWith(height: 1.45),
          };
          final texte = e['texte'] as String;
          if (genre == 'combat' && RegExp(r'^Tour \d+$').hasMatch(texte)) {
            return Padding(padding: const EdgeInsets.only(top: 12, bottom: 2), child: Text(texte, style: t.textTheme.labelLarge?.copyWith(color: s.onSurfaceVariant)));
          }
          return Padding(
            padding: EdgeInsets.symmetric(vertical: genre == 'recit' ? 6 : 3),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(texte, style: style),
              if (tirage != null)
                Text(
                  '${tirage['quoi']}, ${tirage['qui']} : dé ${tirage['de']} pour ${tirage['chance']} %, ${_issues[tirage['issue']]}',
                  style: t.textTheme.bodySmall?.copyWith(
                    color: switch (tirage['issue']) { 'exceptionnelle' => s.tertiary, 'echec_critique' => s.error, _ => s.onSurfaceVariant },
                  ),
                ),
            ]),
          );
        },
      ),
    );
  }
}
