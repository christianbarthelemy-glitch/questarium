// L'apparence d'un personnage, réglable trait par trait. Ce qui n'est pas réglé suit la description.
import 'dart:convert';

import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../src/rust/api/jeu.dart' as noyau;
import 'image_partie.dart';
import 'visages.dart';

typedef Traits = Map<String, String>;

Traits traitsDe(dynamic v) => ((v as Map?) ?? const {}).cast<String, String>();

/// Les traits que montre le portrait : la main du joueur, puis la description, puis l'IA.
Traits traitsDecrits(String description, {Traits main = const {}, Traits ia = const {}}) =>
    traitsDe(jsonDecode(noyau.traitsDe(description: description, main: jsonEncode(main), ia: jsonEncode(ia))));

class EditeurApparence extends StatelessWidget {
  const EditeurApparence({super.key, required this.main, required this.vus, required this.changer});

  /// Ce que le joueur a réglé, et ce que l'on voit en tout.
  final Traits main, vus;
  final ValueChanged<Traits> changer;

  static final _possibles = jsonDecode(noyau.traitsPossibles()) as List;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Wrap(spacing: 12, runSpacing: 10, children: [
        for (final p in _possibles.cast<List>())
          () {
            final cle = p[0] as String, valeurs = {for (final v in (p[2] as List).cast<List>()) v[0] as String: v[1] as String};
            final lu = main[cle] == null ? valeurs[vus[cle]] : null;
            return SizedBox(
              width: 168,
              child: InputDecorator(
                decoration: InputDecoration(labelText: p[1] as String, border: const OutlineInputBorder(), isDense: true, contentPadding: const EdgeInsets.fromLTRB(10, 6, 4, 6)),
                child: DropdownButtonHideUnderline(
                  child: DropdownButton<String>(
                    key: Key('trait-$cle'),
                    isExpanded: true,
                    isDense: true,
                    value: valeurs.containsKey(main[cle]) ? main[cle] : '',
                    items: [
                      DropdownMenuItem(value: '', child: Text(lu == null ? 'Au choix du jeu' : 'Décrit : ${lu.toLowerCase()}', overflow: TextOverflow.ellipsis, style: TextStyle(color: t.colorScheme.onSurfaceVariant))),
                      for (final v in valeurs.entries) DropdownMenuItem(value: v.key, child: Text(v.value, overflow: TextOverflow.ellipsis)),
                    ],
                    onChanged: (v) => changer({...main}..remove(cle)..addAll({if (v != '') cle: v!})),
                  ),
                ),
              ),
            );
          }(),
      ]),
      const SizedBox(height: 6),
      Text('Ce que vous réglez ici passe avant la description.', style: t.textTheme.bodySmall),
    ]);
  }
}

/// Le portrait en grand, avec ses réglages, pour un héros (« heros:0 ») ou un habitant (« habitant:3 »).
Future<void> ouvrirApparence(BuildContext context, String cible) => showDialog<void>(
      context: context,
      builder: (context) => ListenableBuilder(
        listenable: Jeu.instance,
        builder: (context, _) {
          final [sorte, n] = cible.split(':');
          final vue = Jeu.instance.vue!;
          final h = listeDe(sorte == 'heros' ? vue['groupe'] : vue['habitants']).where((h) => '${h['numero']}' == n).firstOrNull;
          if (h == null) return const SizedBox.shrink();
          return AlertDialog(
            title: Text('Apparence de ${h['nom']}'),
            content: SizedBox(
              width: 560,
              child: SingleChildScrollView(
                child: Column(mainAxisSize: MainAxisSize.min, children: [
                  Portrait(visage: Visage.de(h), rayon: 76),
                  const SizedBox(height: 16),
                  if ('${h['apparence'] ?? h['description'] ?? ''}'.isNotEmpty)
                    Padding(padding: const EdgeInsets.only(bottom: 14), child: Text('${h['apparence'] ?? h['description']}')),
                  EditeurApparence(
                    main: traitsDe(h['traits_main']),
                    vus: traitsDe(h['traits']),
                    changer: (t) async {
                      final e = await Jeu.instance.reglerApparence(cible, t);
                      if (context.mounted) montrerErreur(context, e);
                    },
                  ),
                  if ('${h['portrait'] ?? ''}'.isNotEmpty)
                    const Padding(padding: EdgeInsets.only(top: 8), child: Text("Ce personnage a une image de l'IA : ces réglages serviront si vous la faites refaire.")),
                ]),
              ),
            ),
            actions: [FilledButton(onPressed: () => Navigator.pop(context), child: const Text('Fermer'))],
          );
        },
      ),
    );
