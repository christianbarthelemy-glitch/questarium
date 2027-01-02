// Le menu « Aller à… » : un seul bouton, tous les lieux dedans, et le bon voyage au bout.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:questarium/jeu.dart';
import 'package:questarium/widgets/choix.dart';

Json choix(String libelle, String detail, Json action) => {'categorie': 'voyager', 'libelle': libelle, 'detail': detail, 'chance': null, 'acteurs': <Json>[], 'action': action};

void main() {
  testWidgets('un seul bouton pour quarante lieux', (t) async {
    // Un iPad mini tenu debout.
    t.view.physicalSize = const Size(744, 1133);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final faits = <Json>[];
    final liste = [
      choix('Aller à : Maupas', 'Village, 3 h de marche', {'type': 'voyager', 'route': 2}),
      choix('Suivre une piste (nord)', '5 h de marche', {'type': 'voyager', 'route': 4}),
      for (var i = 0; i < 38; i++) choix('Aller à : Lieu $i', 'Forêt, ${6 + i} h de marche, en passant par : Maupas', {'type': 'itineraire', 'lieu': i}),
      choix("Partir vers l'est", 'Terres inconnues, 2 jours de voyage. Plus dangereux que votre pays de départ : adversaires féroces.', {'type': 'expedition', 'vers': {'i': 1, 'j': 2}}),
    ];
    await t.pumpWidget(MaterialApp(home: Scaffold(body: Column(children: [const Spacer(), SizedBox(height: 300, child: PanneauChoix(choix: liste, agir: faits.add, occupe: false))]))));
    expect(find.textContaining('Maupas'), findsNothing);
    await t.tap(find.byKey(const Key('aller')));
    await t.pumpAndSettle();
    expect(find.text('Maupas'), findsOneWidget);
    expect(find.text('Lieux connus'), findsOneWidget);
    // La dernière ligne s'atteint en faisant glisser le menu.
    await t.scrollUntilVisible(find.text("Partir vers l'est"), 300, scrollable: find.byType(Scrollable).last);
    await t.pumpAndSettle();
    await t.tap(find.text("Partir vers l'est"));
    await t.pumpAndSettle();
    expect(faits.single['type'], 'expedition');
  });
}
