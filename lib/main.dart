import 'dart:async';
import 'dart:io';
import 'dart:ui' show AppExitResponse;

import 'package:flutter/services.dart' show MethodChannel;
import 'package:material_ui/material_ui.dart';

import 'ecrans/accueil.dart';
import 'fichiers_en_place.dart';
import 'ia/assistant.dart';
import 'jeu.dart';
import 'modifications.dart';
import 'musique.dart';
import 'polices.dart';
import 'reglages.dart';
import 'src/rust/frb_generated.dart';
import 'synchro.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  await Reglages.instance.charger();
  await FichiersEnPlace.retrouver(Reglages.instance.signets);
  await Synchro.instance.charger();
  unawaited(PolicesInstallees.instance.charger());
  Reglages.instance.addListener(Jeu.instance.verifierIa);
  await Jeu.instance.verifierIa();
  runApp(const Questarium());
}

class Questarium extends StatefulWidget {
  const Questarium({super.key});
  @override
  State<Questarium> createState() => _QuestariumState();
}

class _QuestariumState extends State<Questarium> {
  late final AppLifecycleListener _cycle;

  @override
  void initState() {
    super.initState();
    _cycle = AppLifecycleListener(onHide: _cachee, onShow: _montree, onExitRequested: () async {
      await _envoyer();
      return AppExitResponse.exit;
    });
  }

  @override
  void dispose() {
    _cycle.dispose();
    super.dispose();
  }

  void _montree() {
    Musique.instance.cacher(false);
    AssistantIa.instance.cacher(false);
  }

  /// Les tablettes ferment une application cachée quand elles veulent : on envoie tout de suite.
  Future<void> _cachee() async {
    if (!Platform.isAndroid && !Platform.isIOS) return;
    Musique.instance.cacher(true);
    AssistantIa.instance.cacher(true);
    // iOS fige l'application quelques secondes après : on demande un délai (environ 30 s).
    const canal = MethodChannel('graphiarium/systeme');
    if (Platform.isIOS) await canal.invokeMethod<void>('debutTache').catchError((_) {});
    try {
      await _envoyer();
    } finally {
      if (Platform.isIOS) unawaited(canal.invokeMethod<void>('finTache').catchError((_) {}));
    }
  }

  Future<void> _envoyer() async {
    await Modifications.instance.toutEnregistrer();
    if (Jeu.instance.occupe || !await Modifications.instance.verifierAEnvoyer()) return;
    try {
      final r = await Synchro.instance.lancer();
      // Des fichiers reçus : la partie ouverte est relue.
      if (r != null && (r.recus > 0 || r.supprimes > 0)) await Jeu.instance.rouvrir();
    } catch (_) {
      // L'erreur s'affiche sur l'accueil ; la prochaine synchronisation reprendra.
    }
  }

  static ThemeData _theme(Brightness b) =>
      ThemeData(colorScheme: ColorScheme.fromSeed(seedColor: const Color(0xFF3F6B5C), brightness: b), useMaterial3: true);

  @override
  Widget build(BuildContext context) {
    final r = Reglages.instance;
    return ListenableBuilder(
      listenable: r,
      builder: (context, _) => MaterialApp(
        title: 'Questarium',
        debugShowCheckedModeBanner: false,
        theme: _theme(Brightness.light),
        darkTheme: _theme(Brightness.dark),
        themeMode: r.theme,
        builder: (context, enfant) => MediaQuery(
          data: MediaQuery.of(context).copyWith(textScaler: TextScaler.linear(MediaQuery.textScalerOf(context).scale(14) / 14 * r.tailleInterface)),
          child: enfant!,
        ),
        locale: const Locale('fr'),
        supportedLocales: const [Locale('fr')],
        localizationsDelegates: GlobalMaterialLocalizations.delegates,
        home: const EcranAccueil(),
      ),
    );
  }
}
