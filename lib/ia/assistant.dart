// L'IA du jeu, reprise de Graphiarium : un modèle local, ou un service en ligne si
// le joueur l'a choisi. Les consignes sont écrites par le noyau (noyau/src/ia.rs).
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import '../reglages.dart';
import '../src/rust/api/ia.dart';
import 'dessin_local.dart';
import 'en_ligne.dart';
import 'modeles.dart';
import 'pannes.dart';

class IaException implements Exception {
  const IaException(this.message);
  final String message;
  @override
  String toString() => message;
}

class AssistantIa {
  AssistantIa._();
  static final AssistantIa instance = AssistantIa._();

  /// Remplace l'IA dans les essais.
  Stream<String> Function(List<MessageIa> messages)? doublure;

  /// Remplace le moteur local dans les essais : charge le modèle, puis génère.
  ({Future<void> Function() charger, Stream<FragmentIa> Function() generer})? moteurEssai;

  /// L'application n'est plus à l'écran : iOS interdit alors la puce graphique à l'IA locale.
  /// Terminé quand elle revient.
  Completer<void>? _cachee;
  int _pauses = 0, _arrets = 0;

  /// Arrête le calcul local quand l'application se cache ; il est refait à son retour.
  void cacher(bool oui) {
    if (oui && _cachee == null) {
      _cachee = Completer();
      _pauses++;
      if (!Reglages.instance.iaEnLigne) annulerIa();
    } else if (!oui) {
      _cachee?.complete();
      _cachee = null;
    }
  }

  String? _cheminCharge;
  int _contexteCharge = 0;
  bool _voit = false;

  FichierModele? get choisi {
    final j = Reglages.instance.iaModele;
    return j == null ? null : FichierModele.depuisJson(j);
  }

  /// Place pour la situation, en caractères (environ trois par jeton, réponse déduite).
  /// Sans puce graphique, lire prend presque tout le temps : la consigne est raccourcie, sauf si
  /// le joueur a demandé une plus longue mémoire de lecture.
  int get taille {
    final r = Reglages.instance;
    if (r.iaEnLigne) return r.iaContexteEnLigne * 3;
    final t = r.iaContexte * 3 ~/ 2;
    return puce == '' && r.iaContexte == contextesIa.keys.first ? min(t, tailleSansPuce) : t;
  }

  static const tailleSansPuce = 7500;

  /// Puce graphique du modèle chargé, vide si c'est le processeur, null tant qu'on ne sait pas.
  String? puce;
  bool? _puceVoulue;

  /// Service configuré, ou modèle présent sur l'appareil.
  Future<bool> pret() async {
    if (doublure != null) return true;
    final r = Reglages.instance;
    if (r.iaCoupee) return false;
    if (r.iaEnLigne) return IaEnLigne.instance.pret();
    final m = choisi;
    return m != null && await File(m.chemin(await dossierModelesIa())).exists();
  }

  /// L'IA choisie peut-elle regarder une image ?
  Future<bool> voit() async {
    if (doublure != null) return true;
    if (!await pret()) return false;
    if (Reglages.instance.iaEnLigne) return true;
    final p = _projection(choisi!, await dossierModelesIa());
    return p != null && await projectionUtilisable(p);
  }

  static String? _projection(FichierModele m, String racine) => (avecProjection(m) ?? m).cheminProjection(racine);

  /// [voir] : charge aussi de quoi lire une image, ce qui prend plus de mémoire.
  Future<void> _preparerLocal({bool voir = false}) async {
    final m = choisi;
    if (m == null) throw const IaException("Aucun modèle choisi : ouvrez les réglages de l'IA pour en installer un.");
    final chemin = m.chemin(await dossierModelesIa());
    if (!await File(chemin).exists()) throw const IaException("Le modèle choisi n'est pas téléchargé : ouvrez les réglages de l'IA.");
    final contexte = Reglages.instance.iaContexte;
    if (_cheminCharge == chemin && _contexteCharge == contexte && _voit == voir && _puceVoulue == Reglages.instance.iaPuce) return;
    final projection = voir ? _projection(m, await dossierModelesIa()) : null;
    if (voir && (projection == null || !await projectionUtilisable(projection))) {
      throw const IaException("Ce modèle ne sait pas encore lire les images : dans les réglages de l'IA, ajoutez-lui la lecture des images.");
    }
    // Le moteur (llama.cpp) arrête tout le programme sur certaines erreurs : une trace est
    // laissée avant de charger ou de générer. Si elle est encore là au lancement suivant,
    // le modèle a fait fermer Questarium, et on ne recommence pas sans le dire.
    var trace = await _traceIa();
    if (trace != null && trace.puce) {
      await _puceEnCause();
      trace = null;
    }
    if (trace != null && trace.chemin == chemin) {
      throw IaException("La dernière fois, Questarium s'est fermé pendant que ce modèle ${trace.etape} "
          "(mémoire insuffisante, famille trop récente ou fichier incomplet). Choisissez un autre modèle dans les réglages de l'IA ; "
          '« Utiliser » sur ce modèle permet de réessayer.');
    }
    final erreur = await verifierFichier(chemin);
    if (erreur != null) throw IaException(erreur);
    try {
      _cheminCharge = null;
      puce = null;
      final voulue = Reglages.instance.iaPuce;
      await _poserTraceIa(chemin, 'se chargeait', puce: Platform.isLinux && voulue);
      puce = (await chargerModeleIa(modele: chemin, projection: projection, contexte: contexte, puce: voulue)).puce;
      _puceVoulue = voulue;
      await effacerTraceIa();
      _cheminCharge = chemin;
      _contexteCharge = contexte;
      _voit = voir;
    } catch (e) {
      await effacerTraceIa();
      throw IaException('$e');
    }
  }

  /// Questarium s'est fermé pendant que la puce graphique travaillait. Le joueur a pu fermer la
  /// fenêtre lui-même : on ne s'en passe qu'à la deuxième fois d'affilée.
  Future<void> _puceEnCause() async {
    await effacerTraceIa();
    Reglages.instance.modifier((r) {
      r.iaPuceEchecs++;
      if (r.iaPuceEchecs >= 2) {
        r.iaPuce = false;
        r.iaPuceEchecs = 0;
      }
    });
  }

  Future<void> _file = Future.value();

  /// Une seule IA travaille à la fois : un modèle de texte et un modèle d'images ne
  /// tiennent pas ensemble dans la mémoire d'un iPad. Rend de quoi laisser la place.
  Future<void Function()> prendreSonTour() async {
    final avant = _file, fini = Completer<void>();
    _file = fini.future;
    await avant;
    return () => fini.isCompleted ? null : fini.complete();
  }

  /// Libère la mémoire occupée par le modèle local.
  void liberer() {
    if (_cheminCharge == null) return;
    _cheminCharge = null;
    dechargerModeleIa();
  }

  /// Envoie une conversation ; le texte arrive par morceaux. [recommencer] est appelé quand
  /// la réponse repart de zéro : ce qui a déjà été reçu est à oublier.
  Stream<String> generer(List<MessageIa> messages, {String? image, int maxJetons = 700, double temperature = 0.8, void Function()? recommencer}) async* {
    final finir = await prendreSonTour();
    try {
      yield* _generer(messages, image, maxJetons, temperature, recommencer);
    } finally {
      finir();
    }
  }

  Stream<String> _generer(List<MessageIa> messages, String? image, int maxJetons, double temperature, void Function()? recommencer) async* {
    if (doublure != null) {
      yield* doublure!(messages);
      return;
    }
    if (Reglages.instance.iaEnLigne) {
      liberer();
      if (!await IaEnLigne.instance.pret()) {
        throw const IaException("L'IA en ligne n'est pas configurée (clé d'accès ou modèle manquant) : ouvrez les réglages de l'IA.");
      }
      yield* IaEnLigne.instance.generer(messages, image: image, maxJetons: maxJetons, temperature: temperature);
      return;
    }
    final arrets = _arrets;
    IaException? panne;
    while (true) {
      await _cachee?.future;
      if (_arrets != arrets) return;
      final pauses = _pauses;
      var commence = false;
      IaException? erreur;
      if (moteurEssai == null) {
        await DessinLocal.instance.liberer();
        await _preparerLocal(voir: image != null);
      } else {
        await moteurEssai!.charger();
      }
      // Arrêté ou caché pendant le chargement du modèle.
      if (_arrets != arrets) return;
      if (_pauses != pauses) continue;
      final surPuce = Platform.isLinux && (puce ?? '') != '';
      if (_cheminCharge != null) await _poserTraceIa(_cheminCharge!, 'rédigeait une réponse', puce: surPuce);
      try {
        await for (final f in moteurEssai?.generer() ?? genererIa(messages: messages, image: image, maxJetons: maxJetons, temperature: temperature)) {
          if (f.erreur != null) {
            erreur = IaException(f.erreur!);
            break;
          }
          if (f.fini) break;
          if (f.texte.isNotEmpty) {
            commence = true;
            yield f.texte;
          }
        }
      } finally {
        await effacerTraceIa();
      }
      if (_arrets != arrets) return;
      if (_pauses == pauses) {
        if (erreur == null) {
          if (panne != null) unawaited(PannesIa.noter(panne.message, reparee: true));
          if (surPuce && Reglages.instance.iaPuceEchecs > 0) Reglages.instance.modifier((r) => r.iaPuceEchecs = 0);
          return;
        }
        // Un calcul raté peut n'être que passager : le modèle est rechargé, et la demande refaite une fois.
        if (!erreur.message.startsWith('calcul impossible') || panne != null || (commence && recommencer == null)) {
          unawaited(PannesIa.noter(erreur.message, reparee: false));
          throw erreur;
        }
        panne = erreur;
        liberer();
      } else if (commence && recommencer == null) {
        throw const IaException("L'IA s'est arrêtée parce que l'application a été quittée. Recommencez.");
      }
      if (commence) recommencer!();
    }
  }

  Future<String> completer(List<MessageIa> messages, {String? image, int maxJetons = 700, double temperature = 0.8}) async {
    final texte = StringBuffer();
    await for (final t in generer(messages, image: image, maxJetons: maxJetons, temperature: temperature, recommencer: texte.clear)) {
      texte.write(t);
    }
    return texte.toString();
  }

  void arreter() {
    _arrets++;
    Reglages.instance.iaEnLigne ? IaEnLigne.instance.arreter() : annulerIa();
  }
}

List<MessageIa> lireMessages(Object? json) =>
    [for (final m in (json as List).cast<Map<String, dynamic>>()) MessageIa(role: m['role'] as String, contenu: m['contenu'] as String)];

Future<File> _fichierTrace() async => File('${await dossierApplication()}/ia-en-cours.json');

Future<void> _poserTraceIa(String chemin, String etape, {bool puce = false}) async {
  try {
    await (await _fichierTrace()).writeAsString(jsonEncode({'chemin': chemin, 'etape': etape, 'pid': pid, 'puce': puce}), flush: true);
  } catch (_) {}
}

Future<void> effacerTraceIa() async {
  try {
    final f = await _fichierTrace();
    if (await f.exists()) await f.delete();
  } catch (_) {}
}

Future<({String chemin, String etape, bool puce})?> _traceIa() async {
  try {
    final f = await _fichierTrace();
    if (!await f.exists()) return null;
    final j = jsonDecode(await f.readAsString()) as Map;
    if (j['pid'] == pid) return null;
    return (chemin: '${j['chemin']}', etape: '${j['etape'] ?? 'travaillait'}', puce: j['puce'] == true);
  } catch (_) {
    return null;
  }
}
