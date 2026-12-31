// La musique pendant la partie : choisit la source selon la situation, enchaîne les
// morceaux en fondu, et reprend un morceau là où un combat l'avait interrompu.
import 'dart:async';
import 'dart:math';

import 'package:audioplayers/audioplayers.dart';
import 'package:flutter/foundation.dart';

import 'jeu.dart';
import 'musique_sources.dart';
import 'reglages.dart';

/// Ce qui joue un morceau. Remplacé par un faux dans les essais.
abstract class Lecteur {
  Future<void> jouer(Morceau m, {required double volume, required Duration depuis, required bool boucle});
  Future<void> volume(double v);
  Future<void> pause();
  Future<void> reprendre();
  Future<void> fermer();
  Future<Duration?> duree();
  Duration get position;
  Stream<Duration> get avancement;
  Stream<void> get fin;
}

Lecteur nouveauLecteurAppareil() => _LecteurAppareil();

class _LecteurAppareil implements Lecteur {
  final _p = AudioPlayer();
  late final StreamSubscription<Duration> _suivi = _p.onPositionChanged.listen((d) => position = d);

  @override
  Duration position = Duration.zero;
  @override
  Stream<Duration> get avancement => _p.onPositionChanged;
  @override
  Stream<void> get fin => _p.onPlayerComplete;

  @override
  Future<void> jouer(Morceau m, {required double volume, required Duration depuis, required bool boucle}) async {
    _suivi;
    await _p.setAudioContext(AudioContext(
      iOS: AudioContextIOS(category: AVAudioSessionCategory.playback, options: const {AVAudioSessionOptions.mixWithOthers}),
      android: const AudioContextAndroid(contentType: AndroidContentType.music, usageType: AndroidUsageType.game, audioFocus: AndroidAudioFocus.none),
    ));
    await _p.setReleaseMode(boucle ? ReleaseMode.loop : ReleaseMode.stop);
    await _p.play(m.enLigne ? UrlSource(m.chemin) : DeviceFileSource(m.chemin), volume: volume, position: depuis > Duration.zero ? depuis : null);
  }

  @override
  Future<void> volume(double v) => _p.setVolume(v);
  @override
  Future<void> pause() => _p.pause();
  @override
  Future<void> reprendre() => _p.resume();
  @override
  Future<Duration?> duree() => _p.getDuration();
  @override
  Future<void> fermer() async {
    await _suivi.cancel();
    await _p.dispose();
  }
}

/// Un morceau qui joue, avec l'avancement de son fondu (0 : muet, 1 : plein).
class _Voie {
  _Voie(this.lecteur, this.source);
  final Lecteur lecteur;
  final SourceMusique source;
  final List<StreamSubscription<void>> ecoutes = [];
  double fondu = 1;
  Timer? minuterie;

  Future<void> fermer() async {
    minuterie?.cancel();
    for (final e in ecoutes) {
      await e.cancel();
    }
    await lecteur.fermer();
  }
}

class _Liste {
  _Liste(this.morceaux);
  final List<Morceau> morceaux;
  int rang = 0;
  Duration position = Duration.zero;
}

class Musique extends ChangeNotifier {
  Musique._();
  static final Musique instance = Musique._();
  static Lecteur Function() nouveauLecteur = nouveauLecteurAppareil;

  bool _dansLeJeu = false, _cachee = false, _dictee = false;
  bool enPause = false;

  /// Ambiance imposée par le joueur, ou null : le jeu choisit.
  String? imposee;
  Morceau? morceau;
  String? erreur;
  _Voie? _voie;
  final Map<String, _Liste> _listes = {};
  String _reglages = '';
  int _tour = 0;

  /// Situation actuelle d'après l'écran de jeu.
  static String ambianceDe(Map<String, dynamic> vue, {bool repos = false}) {
    final groupe = listeDe(vue['groupe']);
    if (vue['perdue'] == true || groupe.any((h) => h['etat'] == 'hors_de_combat')) return 'dramatique';
    if (vue['combat'] != null) return 'combat';
    if (vue['donjon'] != null) return 'donjon';
    if (repos) return 'repos';
    final ici = listeDe((vue['carte'] as Map)['lieux']).where((l) => l['ici'] == true).firstOrNull;
    return const {'ville', 'village'}.contains(ici?['genre']) ? 'ville' : 'voyage';
  }

  String get ambiance => imposee ?? (Jeu.instance.vue == null ? 'voyage' : ambianceDe(Jeu.instance.vue!, repos: Jeu.instance.repos));

  /// Musiques propres à la partie ouverte, sinon celles des réglages généraux.
  static ReglagesMusique get choix {
    final r = Reglages.instance;
    return r.musiqueParties[partieOuverte] ?? r.musique;
  }

  static String get partieOuverte => (Jeu.instance.vue?['dossier'] as String? ?? '').split(RegExp(r'[/\\]')).last;

  SourceMusique get source {
    final c = choix, a = c.ambiances[ambiance];
    return a == null || a.vide ? c.principale : a;
  }

  /// Au début et à la fin de l'écran de jeu.
  void entrer() {
    if (_dansLeJeu) return;
    _dansLeJeu = true;
    enPause = false;
    imposee = null;
    Jeu.instance.addListener(_suivre);
    Reglages.instance.addListener(_suivre);
    _suivre();
  }

  void sortir() {
    if (!_dansLeJeu) return;
    _dansLeJeu = false;
    Jeu.instance.removeListener(_suivre);
    Reglages.instance.removeListener(_suivre);
    _tour++;
    _retenir();
    unawaited(_partir(_voie));
    _voie = null;
    morceau = null;
    erreur = null;
    _cleEnCours = '';
  }

  /// Vrai pendant une partie.
  bool get enJeu => _dansLeJeu;

  /// Relit la source après une erreur, ou si le contenu du dossier a changé.
  void relancer() {
    _listes.remove(_cleEnCours);
    _cleEnCours = '';
    enPause = false;
    _suivre();
  }

  /// L'application passe derrière une autre, ou revient.
  void cacher(bool oui) {
    if (_cachee == oui) return;
    _cachee = oui;
    _marcher();
  }

  /// La musique s'efface pendant qu'on dicte.
  void dictee(bool oui) {
    if (_dictee == oui) return;
    _dictee = oui;
    _regler(_voie);
    // Le micro de l'iPad peut avoir coupé le son.
    if (!oui) _marcher();
  }

  void basculer() {
    enPause = !enPause;
    _marcher();
    notifyListeners();
  }

  void imposer(String? a) {
    imposee = a;
    enPause = false;
    _marcher();
    notifyListeners();
  }

  bool get _joue => !enPause && !_cachee;

  void _marcher() {
    // La situation a pu changer pendant la pause.
    if (_joue) _suivre();
    final v = _voie;
    if (v == null) return;
    unawaited((_joue ? v.lecteur.reprendre() : v.lecteur.pause()).catchError((_) {}));
  }

  void _retenir() {
    final v = _voie;
    if (v != null) _listes[v.source.cle]?.position = v.lecteur.position;
  }

  /// Un état a changé : la bonne musique joue-t-elle ?
  void _suivre() {
    if (!_dansLeJeu) return;
    final r = Reglages.instance;
    final signature = '${r.musiqueHasard}/${r.musiqueActive}';
    if (signature != _reglages) {
      _reglages = signature;
      _listes.clear();
    }
    final voulue = source;
    if (!r.musiqueActive || voulue.vide) {
      if (_voie != null || morceau != null || erreur != null) {
        _tour++;
        _retenir();
        unawaited(_partir(_voie));
        _voie = null;
        morceau = null;
        erreur = null;
        _cleEnCours = '';
        notifyListeners();
      }
      return;
    }
    if (voulue.cle == _cleEnCours) return _regler(_voie);
    if (!_joue) return;
    _retenir();
    unawaited(_lancer(voulue));
  }

  String _cleEnCours = '';

  bool get plusieurs => (_listes[_cleEnCours]?.morceaux.length ?? 0) > 1;

  Future<void> suivant() async {
    final l = _listes[_cleEnCours];
    if (l == null || l.morceaux.length < 2) return;
    _avancer(l);
    enPause = false;
    await _lancer(source);
  }

  void _avancer(_Liste l) {
    l.position = Duration.zero;
    l.rang = (l.rang + 1) % l.morceaux.length;
    if (l.rang == 0 && Reglages.instance.musiqueHasard && l.morceaux.length > 2) {
      // Un nouvel ordre, sans rejouer tout de suite le dernier morceau.
      final dernier = l.morceaux.last;
      l.morceaux.shuffle(Random());
      if (l.morceaux.first == dernier) l.morceaux.add(l.morceaux.removeAt(0));
    }
  }

  Future<void> _lancer(SourceMusique s) async {
    final tour = ++_tour;
    _cleEnCours = s.cle;
    String? rate;
    try {
      final trouves = [...await morceauxDeSource(s)];
      if (tour != _tour) return;
      if (Reglages.instance.musiqueHasard) trouves.shuffle(Random());
      final l = _listes[s.cle] ??= _Liste(trouves);
      for (var essai = 0; essai < l.morceaux.length && essai < 5; essai++) {
        if (tour != _tour) return;
        final m = l.morceaux[l.rang];
        final v = _Voie(nouveauLecteur(), s);
        try {
          final pret = await enReserve(m);
          if (tour != _tour) return await v.fermer();
          final secondes = Reglages.instance.musiqueFondu;
          v.fondu = secondes == 0 ? 1 : 0;
          final seul = l.morceaux.length == 1;
          await v.lecteur.jouer(pret, volume: _volume(v), depuis: l.position, boucle: seul);
          if (tour != _tour) return await v.fermer();
          final ancienne = _voie;
          _voie = v;
          morceau = m;
          erreur = null;
          if (!_joue) await v.lecteur.pause();
          if (!seul) _enchainer(v, l, tour);
          unawaited(_partir(ancienne));
          _fondre(v, 1);
          _regler(v);
          notifyListeners();
          return;
        } catch (e) {
          await v.fermer().catchError((_) {});
          rate = e is MusiqueException ? e.message : '« ${m.nom} » ne peut pas être lu sur cet appareil.';
          _avancer(l);
        }
      }
    } catch (e) {
      rate = '$e';
    }
    if (tour != _tour) return;
    unawaited(_partir(_voie));
    _voie = null;
    morceau = null;
    erreur = rate;
    notifyListeners();
  }

  /// Passe au morceau suivant, un peu avant la fin s'il y a un fondu.
  void _enchainer(_Voie v, _Liste l, int tour) {
    var parti = false;
    void passer() {
      if (parti || tour != _tour || _voie != v) return;
      parti = true;
      _avancer(l);
      unawaited(_lancer(v.source));
    }

    v.ecoutes.add(v.lecteur.fin.listen((_) => passer()));
    Duration? duree;
    v.ecoutes.add(v.lecteur.avancement.listen((p) async {
      final f = Duration(seconds: Reglages.instance.musiqueFondu);
      if (f == Duration.zero) return;
      duree ??= await v.lecteur.duree();
      final d = duree;
      if (d != null && d > f * 2 && d - p <= f) passer();
    }));
  }

  double _volume(_Voie v) => (Reglages.instance.musiqueVolume * _source(v).volume * v.fondu * (_dictee ? 0.15 : 1)).clamp(0, 1);

  /// Le volume d'une source peut changer pendant qu'elle joue.
  SourceMusique _source(_Voie v) => v == _voie && source.cle == v.source.cle ? source : v.source;

  void _regler(_Voie? v) {
    if (v != null) unawaited(v.lecteur.volume(_volume(v)).catchError((_) {}));
  }

  /// Monte ou descend en douceur, puis appelle [apres].
  void _fondre(_Voie v, double vers, [void Function()? apres]) {
    v.minuterie?.cancel();
    final secondes = Reglages.instance.musiqueFondu;
    if (secondes == 0) {
      v.fondu = vers;
      return apres?.call();
    }
    final pas = 0.1 / secondes;
    v.minuterie = Timer.periodic(const Duration(milliseconds: 100), (t) {
      v.fondu = vers > v.fondu ? min(vers, v.fondu + pas) : max(vers, v.fondu - pas);
      _regler(v);
      if (v.fondu == vers) {
        t.cancel();
        apres?.call();
      }
    });
  }

  Future<void> _partir(_Voie? v) async {
    if (v == null) return;
    for (final e in v.ecoutes) {
      await e.cancel();
    }
    v.ecoutes.clear();
    _fondre(v, 0, () => unawaited(v.fermer().catchError((_) {})));
  }
}
