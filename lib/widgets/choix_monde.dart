import 'package:material_ui/material_ui.dart';

const mondes = <String, (String, String)>{
  'continents': ('Grands continents', "De vastes terres. Pour changer de contrée, il faut traverser un désert, un grand lac ou de hautes montagnes."),
  'iles': ("Archipel", "Une mer semée d'îles. Chaque contrée est une île, et l'on passe de l'une à l'autre par ses ports."),
};

/// Le monde où se passe l'aventure.
class ChoixMonde extends StatelessWidget {
  const ChoixMonde({super.key, required this.valeur, required this.choisir});
  final String valeur;
  final ValueChanged<String> choisir;

  @override
  Widget build(BuildContext context) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Wrap(spacing: 8, runSpacing: 8, children: [
          for (final e in mondes.entries)
            ChoiceChip(key: Key('monde-${e.key}'), label: Text(e.value.$1), selected: valeur == e.key, onSelected: (_) => choisir(e.key)),
        ]),
        const SizedBox(height: 8),
        Text(mondes[valeur]?.$2 ?? ''),
      ]);
}
