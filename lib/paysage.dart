// Le paysage en trois dimensions (option). Un programme à part, Godot, le dessine : ici on l'ouvre,
// on écoute où va le groupe, et la partie continue dans les écrans habituels dès qu'on y revient.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'ia/assistant.dart';
import 'jeu.dart';
import 'reglages.dart';
import 'src/rust/api/jeu.dart' as noyau;

class Paysage extends ChangeNotifier {
  Paysage._();
  static final instance = Paysage._();
  static const _canal = MethodChannel('questarium/paysage');

  /// Le paysage est à l'écran, ou en train d'y venir.
  bool ouvert = false;

  /// Dernières mesures reçues : images par seconde, mémoire.
  Json? mesures;

  StreamSubscription<String>? _ecoute;
  Process? _programme;
  bool? _present;

  /// Dossier du programme 3D sous Linux, à côté de l'application.
  static Directory get _dossier => Directory(Platform.environment['QUESTARIUM_PAYSAGE'] ?? '${File(Platform.resolvedExecutable).parent.path}/paysage');

  /// Cette version de l'application contient-elle le programme 3D ?
  Future<bool> present() async => _present ??= await _chercher();
  Future<bool> _chercher() async {
    try {
      if (Platform.isLinux) return File('${_dossier.path}/paysage-moteur').existsSync() && File('${_dossier.path}/pays.zip').existsSync();
      if (Platform.isIOS) return await _canal.invokeMethod<bool>('present') ?? false;
    } catch (_) {}
    return false;
  }

  /// Ouvre le paysage ; renvoie le message d'erreur, ou null.
  /// [essai] : « promenade » (mètres) fait marcher le héros tout seul, pour les tests.
  Future<String?> ouvrir({Json essai = const {}}) async {
    if (ouvert) return null;
    if (!await present()) return "Le paysage en trois dimensions n'est pas dans cette version de l'application.";
    final marchable = Jeu.instance.vue?['marchable'];
    if (marchable != true) return marchable is String ? marchable : 'On ne peut pas marcher dans le paysage ici.';
    ouvert = true;
    notifyListeners();
    try {
      // Sur iPad, la mémoire se partage : le modèle d'IA la rend pendant la marche, et revient au récit suivant.
      if (Platform.isIOS) AssistantIa.instance.liberer();
      // Sur iPad, Godot ne se lance qu'une fois : la prise reste ouverte, on lui dit de reprendre.
      if (Platform.isIOS && _ecoute != null) {
        await noyau.rafraichirPaysage(retour: true);
        await _canal.invokeMethod<void>('montrer', '');
        return null;
      }
      final pret = Completer<Json>();
      _ecoute = noyau.ouvrirPaysage(options: jsonEncode({...Reglages.instance.paysage, ...essai})).listen((m) {
        final e = jsonDecode(m) as Json;
        e['t'] == 'pret' ? pret.complete(e) : unawaited(_recevoir(e));
      }, onError: (Object e) {
        if (!pret.isCompleted) pret.completeError(e);
      });
      final p = await pret.future.timeout(const Duration(seconds: 10));
      final arguments = ['--port=${p['port']}', '--cle=${p['cle']}'];
      if (Platform.isIOS) {
        await _canal.invokeMethod<void>('montrer', arguments.join('\n'));
      } else {
        await _lancer(arguments);
      }
      return null;
    } catch (e) {
      await _finir();
      return "Le paysage ne s'ouvre pas : ${e is PlatformException ? e.message : e}";
    }
  }

  Future<void> _lancer(List<String> arguments) async {
    final d = _dossier.path;
    final p = _programme = await Process.start('$d/paysage-moteur', ['--main-pack', '$d/pays.zip', ...?_enPlus, '--', ...arguments]);
    final dernieres = <String>[];
    void noter(String l) {
      dernieres.add(l);
      if (dernieres.length > 12) dernieres.removeAt(0);
    }

    p.stdout.transform(const Utf8Decoder(allowMalformed: true)).transform(const LineSplitter()).listen(noter);
    p.stderr.transform(const Utf8Decoder(allowMalformed: true)).transform(const LineSplitter()).listen(noter);
    unawaited(p.exitCode.then((code) async {
      if (_programme != p) return;
      _programme = null;
      if (code != 0 && ouvert) erreur = "Le paysage s'est arrêté (code $code). ${dernieres.where((l) => l.contains('ERROR')).lastOrNull ?? ''}".trim();
      await _finir();
    }));
  }

  static List<String>? get _enPlus => Platform.environment['QUESTARIUM_PAYSAGE_ARGUMENTS']?.split(' ');

  /// Le paysage s'est fermé tout seul : l'écran de la partie le dit une fois.
  String? erreur;

  Future<void> _recevoir(Json e) async {
    if (e['vue'] case final Json v) Jeu.instance.recevoir(v);
    switch (e['t']) {
      case 'entrer' || 'fermer':
        await fermer(raconter: true);
      case 'reglage':
        await Reglages.instance.modifier((r) => r.paysage = {...r.paysage, e['cle'] as String: e['valeur']});
      case 'mesures':
        mesures = e['mesures'] as Json?;
      case 'parti':
        if (Platform.isIOS) return;
        await _finir();
    }
  }

  /// Revient aux écrans de la partie ; l'IA raconte alors ce qui s'est passé en chemin.
  Future<void> fermer({bool raconter = false}) async {
    if (!ouvert) return;
    if (Platform.isIOS) {
      await _canal.invokeMethod<void>('cacher');
      ouvert = false;
      notifyListeners();
    } else {
      await _finir();
    }
    if (raconter) await Jeu.instance.raconter();
  }

  Future<void> _finir() async {
    // Sous Linux, le programme 3D s'arrête de lui-même quand la prise se ferme.
    if (!Platform.isIOS || !ouvert || _ecoute == null) {
      await noyau.fermerPaysage();
      final e = _ecoute;
      _ecoute = null;
      unawaited(e?.cancel());
    }
    ouvert = false;
    notifyListeners();
  }
}

/// Ce que l'écran de la partie montre quand l'option est activée.
class BoutonPaysage extends StatelessWidget {
  const BoutonPaysage({super.key, required this.vue});
  final Json vue;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Listenable.merge([Paysage.instance, Reglages.instance, Jeu.instance]),
        builder: (context, _) {
          if (!Reglages.instance.paysageActif) return const SizedBox.shrink();
          final marchable = vue['marchable'], ouvert = Paysage.instance.ouvert, t = Theme.of(context);
          if (Paysage.instance.erreur case final String e) {
            WidgetsBinding.instance.addPostFrameCallback((_) {
              if (!context.mounted || Paysage.instance.erreur == null) return;
              Paysage.instance.erreur = null;
              ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e)));
            });
          }
          return Padding(
            padding: const EdgeInsets.only(bottom: 12),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              FilledButton.icon(
                key: const Key('marcher'),
                onPressed: marchable != true || ouvert || Jeu.instance.occupe
                    ? null
                    : () async {
                        final e = await Paysage.instance.ouvrir();
                        if (e != null && context.mounted) ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e)));
                      },
                icon: const Icon(Icons.landscape_outlined),
                label: Text(ouvert ? 'Le paysage est ouvert' : 'Marcher dans le paysage'),
              ),
              if (marchable is String) Padding(padding: const EdgeInsets.only(top: 4), child: Text(marchable, style: t.textTheme.bodySmall)),
            ]),
          );
        },
      );
}
