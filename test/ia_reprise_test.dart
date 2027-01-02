// L'IA locale après une panne de calcul, ou quand l'application est quittée pendant un récit.
import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:questarium/ia/assistant.dart';
import 'package:questarium/ia/modeles.dart';
import 'package:questarium/ia/pannes.dart';
import 'package:questarium/reglages.dart';
import 'package:questarium/src/rust/api/ia.dart';
import 'package:questarium/src/rust/frb_generated.dart';

class _Api implements RustLibApi {
  @override
  Future<void> crateApiIaAnnulerIa() async {}
  @override
  dynamic noSuchMethod(Invocation i) => throw UnimplementedError('${i.memberName}');
}

FragmentIa f(String t, {bool fini = false, String? erreur}) => FragmentIa(texte: t, fini: fini, erreur: erreur, jetonsConsigne: 0);

void main() {
  final ia = AssistantIa.instance;
  const panne = 'calcul impossible : la puce graphique a manqué de mémoire (Decode Error -3: unknown)';
  late Directory dossier;
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() {
    RustLib.initMock(api: _Api());
    Reglages.instance.iaSource = 'local';
  });
  setUp(() async {
    dossier = await Directory.systemTemp.createTemp('questarium');
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(const MethodChannel('plugins.flutter.io/path_provider'), (_) async => dossier.path);
  });
  tearDown(() {
    ia.moteurEssai = null;
    ia.cacher(false);
    dossier.deleteSync(recursive: true);
  });

  /// Chaque essai suit la liste ; renvoie le nombre d'essais faits.
  int Function() essais(List<Stream<FragmentIa> Function()> suite) {
    var n = 0;
    ia.moteurEssai = (charger: () async {}, generer: () => suite[n++]());
    return () => n;
  }

  test('une panne passagère est réparée, et sa raison gardée', () async {
    final n = essais([() => Stream.fromIterable([f('Vous ar'), f('', fini: true, erreur: panne)]), () => Stream.fromIterable([f('Vous arrivez.'), f('', fini: true)])]);
    expect(await ia.completer(const []), 'Vous arrivez.');
    expect(n(), 2);
    await Future<void>.delayed(const Duration(milliseconds: 50));
    final l = await PannesIa.lire();
    expect((l.single['message'], l.single['reparee']), (panne, true));
  });

  test('une panne qui dure est dite après un seul nouvel essai', () async {
    Stream<FragmentIa> rate() => Stream.value(f('', fini: true, erreur: panne));
    final n = essais([rate, rate, rate]);
    await expectLater(ia.completer(const []), throwsA(isA<IaException>().having((e) => e.message, 'message', panne)));
    expect(n(), 2);
  });

  test('une autre erreur ne recommence pas', () async {
    final n = essais([() => Stream.value(f('', fini: true, erreur: 'la situation est trop longue'))]);
    await expectLater(ia.completer(const []), throwsA(isA<IaException>()));
    expect(n(), 1);
  });

  test('application cachée pendant un récit : il est refait au retour', () async {
    final premier = StreamController<FragmentIa>();
    final n = essais([() => premier.stream, () => Stream.fromIterable([f('Entier.'), f('', fini: true)])]);
    final recit = ia.completer(const []);
    premier.add(f('À moit'));
    await Future<void>.delayed(const Duration(milliseconds: 50));
    ia.cacher(true);
    premier.add(f('', fini: true, erreur: panne));
    await Future<void>.delayed(const Duration(milliseconds: 50));
    expect(n(), 1, reason: 'rien ne se calcule tant que le jeu est caché');
    ia.cacher(false);
    expect(await recit, 'Entier.');
    expect(await PannesIa.lire(), isEmpty);
  });

  test('« Passer » pendant le chargement du modèle arrête tout', () async {
    final charge = Completer<void>();
    var generations = 0;
    ia.moteurEssai = (charger: () => charge.future, generer: () {
      generations++;
      return Stream.value(f('', fini: true));
    });
    final recit = ia.completer(const []);
    await Future<void>.delayed(const Duration(milliseconds: 20));
    ia.arreter();
    charge.complete();
    expect(await recit, '');
    expect(generations, 0);
  });

  test('iPad de 12 Go : le Standard convient, le Grand est trop lourd', () {
    final m = InfosMateriel(ramTotale: BigInt.from(12000000000), ramDisponible: BigInt.zero, coeurs: 6);
    Compatibilite avis(int i, bool tablette) => evaluer(modelesConseilles[i], 6144, m, const ['gemma4'], tablette: tablette).compatibilite;
    expect([for (var i = 0; i < 3; i++) avis(i, true)], [Compatibilite.bonne, Compatibilite.bonne, Compatibilite.insuffisante]);
    expect(avis(2, false), Compatibilite.juste);
  });
}
