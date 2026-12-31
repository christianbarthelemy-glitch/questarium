// L'IA du jeu, reprise de Graphiarium : un modèle local, ou un service en ligne si
// le joueur l'a choisi. Les consignes sont écrites par le noyau (noyau/src/ia.rs).
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import '../reglages.dart';
import '../src/rust/api/ia.dart';
import 'dessin_local.dart';
import 'en_ligne.dart';
import 'modeles.dart';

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

  String? _cheminCharge;
  int _contexteCharge = 0;
  bool _voit = false;

  FichierModele? get choisi {
    final j = Reglages.instance.iaModele;
    return j == null ? null : FichierModele.depuisJson(j);
  }

  /// Place pour la situation, en caractères (environ trois par jeton, réponse déduite).
  int get taille => Reglages.instance.iaEnLigne ? Reglages.instance.iaContexteEnLigne * 3 : Reglages.instance.iaContexte * 3 ~/ 2;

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
    if (_cheminCharge == chemin && _contexteCharge == contexte && _voit == voir) return;
    final projection = voir ? _projection(m, await dossierModelesIa()) : null;
    if (voir && (projection == null || !await projectionUtilisable(projection))) {
      throw const IaException("Ce modèle ne sait pas encore lire les images : dans les réglages de l'IA, ajoutez-lui la lecture des images.");
    }
    // Le moteur (llama.cpp) arrête tout le programme sur certaines erreurs : une trace est
    // laissée avant de charger ou de générer. Si elle est encore là au lancement suivant,
    // le modèle a fait fermer Questarium, et on ne recommence pas sans le dire.
    final trace = await _traceIa();
    if (trace != null && trace.chemin == chemin) {
      throw IaException("La dernière fois, Questarium s'est fermé pendant que ce modèle ${trace.etape} "
          "(mémoire insuffisante, famille trop récente ou fichier incomplet). Choisissez un autre modèle dans les réglages de l'IA ; "
          '« Utiliser » sur ce modèle permet de réessayer.');
    }
    final erreur = await verifierFichier(chemin);
    if (erreur != null) throw IaException(erreur);
    try {
      _cheminCharge = null;
      await _poserTraceIa(chemin, 'se chargeait');
      await chargerModeleIa(modele: chemin, projection: projection, contexte: contexte);
      await effacerTraceIa();
      _cheminCharge = chemin;
      _contexteCharge = contexte;
      _voit = voir;
    } catch (e) {
      await effacerTraceIa();
      throw IaException('$e');
    }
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

  /// Envoie une conversation ; le texte arrive par morceaux.
  Stream<String> generer(List<MessageIa> messages, {String? image, int maxJetons = 700, double temperature = 0.8}) async* {
    final finir = await prendreSonTour();
    try {
      yield* _generer(messages, image, maxJetons, temperature);
    } finally {
      finir();
    }
  }

  Stream<String> _generer(List<MessageIa> messages, String? image, int maxJetons, double temperature) async* {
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
    await DessinLocal.instance.liberer();
    await _preparerLocal(voir: image != null);
    await _poserTraceIa(_cheminCharge!, 'rédigeait une réponse');
    try {
      await for (final f in genererIa(messages: messages, image: image, maxJetons: maxJetons, temperature: temperature)) {
        if (f.erreur != null) throw IaException(f.erreur!);
        if (f.fini) break;
        if (f.texte.isNotEmpty) yield f.texte;
      }
    } finally {
      await effacerTraceIa();
    }
  }

  Future<String> completer(List<MessageIa> messages, {String? image, int maxJetons = 700, double temperature = 0.8}) =>
      generer(messages, image: image, maxJetons: maxJetons, temperature: temperature).join();

  void arreter() => Reglages.instance.iaEnLigne ? IaEnLigne.instance.arreter() : annulerIa();
}

List<MessageIa> lireMessages(Object? json) =>
    [for (final m in (json as List).cast<Map<String, dynamic>>()) MessageIa(role: m['role'] as String, contenu: m['contenu'] as String)];

Future<File> _fichierTrace() async => File('${await dossierApplication()}/ia-en-cours.json');

Future<void> _poserTraceIa(String chemin, String etape) async {
  try {
    await (await _fichierTrace()).writeAsString(jsonEncode({'chemin': chemin, 'etape': etape, 'pid': pid}), flush: true);
  } catch (_) {}
}

Future<void> effacerTraceIa() async {
  try {
    final f = await _fichierTrace();
    if (await f.exists()) await f.delete();
  } catch (_) {}
}

Future<({String chemin, String etape})?> _traceIa() async {
  try {
    final f = await _fichierTrace();
    if (!await f.exists()) return null;
    final j = jsonDecode(await f.readAsString()) as Map;
    if (j['pid'] == pid) return null;
    return (chemin: '${j['chemin']}', etape: '${j['etape'] ?? 'travaillait'}');
  } catch (_) {
    return null;
  }
}
