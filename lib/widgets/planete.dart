// La planète, du globe au village : on tourne, on approche, et la carte se précise sans couture.
// De loin, un globe ; de près, des carrés de carte calculés à la demande et gardés un moment.
import 'dart:async';
import 'dart:convert';
import 'dart:math';
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../ecrans/saisie.dart';
import '../jeu.dart';
import '../regles.dart';
import '../reglages.dart';
import '../src/rust/api/jeu.dart' as noyau;
import 'cartes.dart';
import 'dessins.dart';

double _n(Object? v) => (v as num).toDouble();

/// Où l'on regarde : un point de la planète, et combien de points d'écran vaut une de ses unités.
class _Vue extends ChangeNotifier {
  _Vue(Json atlas)
      : tour = _n(atlas['largeur']),
        haut = _n(atlas['hauteur']),
        x = _n(atlas['x']),
        y = _n(atlas['y']);
  final double tour, haut;
  double x, y, s = 1;
  Size ecran = Size.zero;

  double get rayon => s * tour / (2 * pi);
  double get _demi => ecran.isEmpty ? 400 : ecran.longestSide / 2;
  double get sMin => ecran.isEmpty ? 0.1 : ecran.shortestSide * 0.42 / (tour / (2 * pi));
  static const sMax = 26.0;

  /// 0 : le globe ; 1 : la carte à plat.
  double get aPlat => ((rayon / _demi - 1.05) / 0.5).clamp(0.0, 1.0);

  void poser(double nx, double ny, double ns) {
    s = ns.clamp(sMin, sMax);
    x = nx % tour;
    y = ny.clamp(0.0, haut);
    notifyListeners();
  }

  /// L'écart le plus court, par l'est ou par l'ouest.
  double ecart(double px) => (px - x + tour / 2) % tour - tour / 2;

  /// La place d'un point à l'écran, ou null s'il est derrière le globe.
  Offset? place(double px, double py) {
    final c = ecran.center(Offset.zero);
    final plat = c + Offset(ecart(px), py - y) * s;
    final t = aPlat;
    if (t >= 1) return plat;
    final lon = ecart(px) / tour * 2 * pi, lat = pi * (0.5 - py / haut), lat0 = pi * (0.5 - y / haut);
    if (sin(lat0) * sin(lat) + cos(lat0) * cos(lat) * cos(lon) < 0.08) return null;
    final rond = c + Offset(cos(lat) * sin(lon), -(cos(lat0) * sin(lat) - sin(lat0) * cos(lat) * cos(lon))) * rayon;
    return Offset.lerp(rond, plat, t);
  }

  /// Le point de la planète sous le doigt.
  Offset? dessous(Offset o) {
    final d = o - ecran.center(Offset.zero);
    if (aPlat > 0.5) {
      final py = y + d.dy / s;
      return py < 0 || py > haut ? null : Offset((x + d.dx / s) % tour, py);
    }
    final a = d.dx / rayon, b = -d.dy / rayon, q = a * a + b * b;
    if (q >= 1) return null;
    final c = sqrt(1 - q), lat0 = pi * (0.5 - y / haut);
    final lat = asin((c * sin(lat0) + b * cos(lat0)).clamp(-1.0, 1.0)), lon = atan2(a, c * cos(lat0) - b * sin(lat0));
    return Offset((x + lon / (2 * pi) * tour) % tour, haut * (0.5 - lat / pi));
  }
}

/// Les carrés de carte et l'image du globe, demandés au noyau dans l'ordre où l'on en a besoin.
class _Images extends ChangeNotifier {
  final _carres = <(int, int, int), ui.Image>{};
  final _enCours = <(int, int, int)>{};
  List<(int, int, int)> _voulus = const [];
  ui.Image? globe;

  /// Ce que montre l'image du globe : où, et son rayon pour un côté de 1.
  (double, double, double) vueDuGlobe = (0, 0, 1);
  bool _globeEnCours = false, _globeBrume = true;
  (double, double, double, int)? _globeVoulu;
  bool brume = true, _fini = false;
  double tour = 1;
  int _epoque = 0;

  ui.Image? carre((int, int, int) c) {
    final i = _carres.remove(c);
    if (i != null) _carres[c] = i;
    return i;
  }

  /// Ce que l'on a vu a changé : tout est à refaire. Les anciennes images servent en attendant.
  void vider() {
    _epoque++;
    for (final i in _carres.values) {
      i.dispose();
    }
    _carres.clear();
    _enCours.clear();
    notifyListeners();
  }

  void vouloir(List<(int, int, int)> l) {
    _voulus = l;
    _suivant();
  }

  void _suivant() {
    for (final c in _voulus) {
      if (_enCours.length >= 4) return;
      if (_carres.containsKey(c) || _enCours.contains(c)) continue;
      _enCours.add(c);
      unawaited(_charger(c, _epoque));
    }
  }

  Future<void> _charger((int, int, int) c, int epoque) async {
    final (k, i, j) = c;
    final cote = tour / (1 << k);
    ui.Image? image;
    try {
      final t = await noyau.tuile(x: i * cote, y: j * cote, cote: cote, taille: 256, brume: brume);
      image = await imageDePoints(t.pixels, t.cote);
    } catch (_) {}
    if (_fini || epoque != _epoque) return image?.dispose();
    _enCours.remove(c);
    if (image == null) return;
    _carres[c] = image;
    while (_carres.length > 190) {
      _carres.remove(_carres.keys.first)!.dispose();
    }
    notifyListeners();
    _suivant();
  }

  /// La dernière demande seule compte : en tournant, on saute les images en retard.
  Future<void> tourner(double x, double y, double rayon, int taille) async {
    _globeVoulu = (x, y, rayon, taille);
    if (_globeEnCours) return;
    _globeEnCours = true;
    while (_globeVoulu != null && !_fini) {
      final (x, y, r, n) = _globeVoulu!;
      _globeVoulu = null;
      try {
        // L'image d'avant ne convient plus : une petite d'abord, tout de suite, puis la belle.
        final avant = vueDuGlobe.$3 / r;
        final petite = n > 360 && (globe == null || _globeBrume != brume || avant > 1.3 || avant < 0.6);
        for (final n in [if (petite) 360, n]) {
          final b = brume;
          final t = await noyau.globe(x: x, y: y, rayon: r * n, taille: n, brume: b);
          final i = await imageDePoints(t.pixels, t.cote);
          if (_fini) return i.dispose();
          globe?.dispose();
          globe = i;
          _globeBrume = b;
          vueDuGlobe = (x, y, r);
          notifyListeners();
          if (_globeVoulu != null) break;
        }
      } catch (_) {}
    }
    _globeEnCours = false;
  }

  @override
  void dispose() {
    _fini = true;
    for (final i in _carres.values) {
      i.dispose();
    }
    globe?.dispose();
    super.dispose();
  }
}

class EcranMonde extends StatefulWidget {
  const EcranMonde({super.key, this.contree, this.globe = false});

  /// La région à montrer d'abord ; sinon, là où est le groupe.
  final int? contree;
  final bool globe;
  @override
  State<EcranMonde> createState() => _EcranMondeState();
}

class _EcranMondeState extends State<EcranMonde> with SingleTickerProviderStateMixin {
  Json? _atlas;
  _Vue? _vue;
  final _images = _Images();
  late final _vol = AnimationController(vsync: this, duration: const Duration(milliseconds: 1100))..addListener(_voler);
  (double, double, double) _de = (0, 0, 1), _vers = (0, 0, 1);
  final _fonds = <int, FondCarte>{};
  Timer? _repos;
  bool _brume = true, _bouge = false;
  Object? _vuePartie;

  /// Le point touché, et ce qu'on en sait.
  Offset? _point;
  Json? _lieu, _repere;
  String? _texte;

  @override
  void initState() {
    super.initState();
    Jeu.instance.addListener(_changement);
    unawaited(_relire());
  }

  @override
  void dispose() {
    Jeu.instance.removeListener(_changement);
    _repos?.cancel();
    _vol.dispose();
    _images.dispose();
    _vue?.dispose();
    super.dispose();
  }

  void _changement() {
    if (!identical(_vuePartie, Jeu.instance.vue)) unawaited(_relire());
  }

  Future<void> _relire() async {
    _vuePartie = Jeu.instance.vue;
    final a = jsonDecode(await noyau.atlas()) as Json?;
    if (!mounted || a == null) return;
    final neuf = _vue == null, change = _atlas?['version'] != a['version'] || _atlas?['nord'] != a['nord'];
    setState(() {
      _atlas = a;
      _vue ??= _Vue(a);
      _images.tour = _vue!.tour;
    });
    if (!neuf && change) _images.vider();
    _charger();
    for (final c in listeDe(Jeu.instance.vue!['cartes'])) {
      if (c['region'] == true) unawaited(FondCarte.de(c).then((f) => mounted ? setState(() => _fonds[c['numero'] as int] = f) : null).catchError((_) => null));
    }
  }

  /// Première mise en place, une fois la taille de l'écran connue.
  void _installer(Size s) {
    final v = _vue!, neuf = v.ecran.isEmpty;
    if (v.ecran == s) return;
    v.ecran = s;
    if (neuf) {
      final c = _cible(widget.contree);
      v.x = c.$1;
      v.y = c.$2;
      v.s = (widget.globe ? v.sMin : c.$3).clamp(v.sMin, _Vue.sMax);
    } else {
      v.s = v.s.clamp(v.sMin, _Vue.sMax);
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _charger();
    });
  }

  /// De quoi voir une région entière, centrée sur le groupe s'il y est.
  (double, double, double) _cible(int? contree) {
    final a = _atlas!, v = _vue!;
    final c = listeDe(a['contrees']).where((c) => c['numero'] == contree).firstOrNull;
    final ici = listeDe(a['lieux']).where((l) => l['ici'] == true).firstOrNull;
    final e = _n((c ?? listeDe(a['contrees']).where((c) => c['numero'] == ici?['contree']).firstOrNull)?['etendue'] ?? 160);
    final s = v.ecran.shortestSide / min(e, 190) * 0.96;
    return c == null || c['numero'] == ici?['contree'] ? (_n(a['x']), _n(a['y']), s) : (_n(c['x']), _n(c['y']), v.ecran.shortestSide / e * 0.96);
  }

  void _aller((double, double, double) but) {
    final v = _vue!;
    if (_point != null && but.$3 < 0.8) setState(() => _point = null);
    _de = (v.x, v.y, v.s);
    _vers = (v.x + v.ecart(but.$1), but.$2, but.$3.clamp(v.sMin, _Vue.sMax));
    _vol.forward(from: 0);
  }

  void _voler() {
    final t = Curves.easeInOutCubic.transform(_vol.value);
    final (x, y, s) = _de;
    final (x2, y2, s2) = _vers;
    // L'échelle suit une courbe régulière à l'œil, et l'on avance surtout quand on est haut.
    final ns = s * pow(s2 / s, t).toDouble(), f = (s - s2).abs() < 1e-9 ? t : (1 / ns - 1 / s) / (1 / s2 - 1 / s);
    _vue!.poser(x + (x2 - x) * f, y + (y2 - y) * f, ns);
    _mouvement();
  }

  void _mouvement() {
    _bouge = true;
    _charger();
    _repos?.cancel();
    _repos = Timer(const Duration(milliseconds: 160), () {
      _bouge = false;
      if (mounted) _charger();
    });
  }

  void _charger() {
    final v = _vue;
    if (v == null || v.ecran.isEmpty) return;
    final t = v.aPlat;
    if (t < 1) {
      final cote = v.ecran.longestSide;
      unawaited(_images.tourner(v.x, v.y, v.rayon / cote, _bouge ? 360 : min(1200, cote * MediaQuery.devicePixelRatioOf(context)).round()));
    }
    _images.vouloir(t > 0 ? _carresVisibles(v, MediaQuery.devicePixelRatioOf(context)).toList() : const []);
  }

  static int niveau(_Vue v, double densite) => (log(v.tour * v.s * min(densite, 1.5) / 256) / ln2).round().clamp(1, 8);

  static Iterable<(int, int, int)> _carresVisibles(_Vue v, double densite) {
    final k = niveau(v, densite), n = 1 << k, cote = v.tour / n;
    final l = v.ecran.width / 2 / v.s, h = v.ecran.height / 2 / v.s;
    final liste = <(double, (int, int, int))>[];
    for (var j = max(0, ((v.y - h) / cote).floor()); j <= min((v.haut / cote).ceil() - 1, ((v.y + h) / cote).floor()); j++) {
      for (var i = ((v.x - l) / cote).floor(); i <= ((v.x + l) / cote).floor() && i < ((v.x - l) / cote).floor() + n; i++) {
        liste.add((((i + 0.5) * cote - v.x).abs() + ((j + 0.5) * cote - v.y).abs(), (k, i % n, j)));
      }
    }
    liste.sort((a, b) => a.$1.compareTo(b.$1));
    return liste.map((c) => c.$2);
  }

  double _sDebut = 1;
  Offset _dernier = Offset.zero;

  void _glisser(ScaleUpdateDetails d) {
    _vol.stop();
    final v = _vue!;
    final bouge = d.localFocalPoint - _dernier;
    _dernier = d.localFocalPoint;
    // Le point sous les doigts y reste.
    final avant = v.s, ns = (_sDebut * d.scale).clamp(v.sMin, _Vue.sMax), f = d.localFocalPoint - v.ecran.center(Offset.zero);
    final k = v.aPlat < 1 ? max(0.25, cos(pi * (0.5 - v.y / v.haut))) : 1.0, l = v.aPlat + (1 - v.aPlat) * k;
    v.poser(v.x - bouge.dx / avant / l + f.dx * (1 / avant - 1 / ns) / l, v.y - bouge.dy / avant + f.dy * (1 / avant - 1 / ns), ns);
    _mouvement();
  }

  void _zoomer(double facteur, [Offset? autour]) {
    final v = _vue!, ns = (v.s * facteur).clamp(v.sMin, _Vue.sMax), f = autour == null ? Offset.zero : autour - v.ecran.center(Offset.zero);
    final x = v.x + f.dx * (1 / v.s - 1 / ns), y = v.y + f.dy * (1 / v.s - 1 / ns);
    if (autour == null) return _aller((x, y, ns));
    _vol.stop();
    v.poser(x, y, ns);
    _mouvement();
  }

  Future<void> _toucher(Offset o) async {
    final v = _vue!, p = v.dessous(o);
    if (p == null) return setState(() => _point = null);
    Json? proche(Object? liste, {bool noms = true}) {
      Json? m;
      var d = 26.0;
      for (final l in listeDe(liste)) {
        final e = (v.place(_n(l['x']), _n(l['y'])) ?? const Offset(-999, -999)) - o;
        if (e.distance < d) (m, d) = (l, e.distance);
      }
      return m;
    }

    final repere = proche(_atlas!['reperes']), lieu = repere != null || v.s < 0.8 ? null : proche(_atlas!['lieux']);
    final q = lieu ?? repere, x = q == null ? p.dx : _n(q['x']), y = q == null ? p.dy : _n(q['y']);
    setState(() {
      _point = Offset(x, y);
      _lieu = lieu;
      _repere = repere;
      _texte = null;
    });
    final t = await noyau.expliquer(x: x, y: y, brume: _brume);
    if (mounted && _point == Offset(x, y)) setState(() => _texte = t);
  }

  Future<void> _nommer() async {
    final p = _point!, lieu = _lieu, repere = _repere;
    final nom = await demanderTexte(context, titre: lieu != null ? 'Renommer ce lieu' : 'Nommer cet endroit', libelle: 'Nom', valeur: '${lieu?['nom'] ?? repere?['nom'] ?? ''}');
    if (nom == null || nom.trim().isEmpty || !mounted) return;
    final e = lieu != null ? await Jeu.instance.nommerLieu(lieu['id'] as int, nom.trim()) : await Jeu.instance.nommerRepere(p.dx.round(), p.dy.round(), nom.trim());
    if (!mounted) return;
    montrerErreur(context, e);
    if (e == null) setState(() => _point = null);
  }

  /// La région connue sous ce point.
  Json? _region(Offset p) => listeDe(_atlas!['contrees']).where((c) {
        final d = _n(c['etendue']) / 2;
        return ((p.dx - _n(c['x']) + _vue!.tour / 2) % _vue!.tour - _vue!.tour / 2).abs() <= d && (p.dy - _n(c['y'])).abs() <= d;
      }).firstOrNull;

  @override
  Widget build(BuildContext context) {
    final a = _atlas, v = _vue;
    final cartes = a == null ? const <Json>[] : listeDe(a['contrees']);
    return Scaffold(
      appBar: AppBar(title: const Text('La carte du monde'), actions: [
        Row(children: [
          const Text('Brume'),
          Switch(
            key: const Key('brume'),
            value: _brume,
            onChanged: (b) => setState(() {
              _brume = _images.brume = b;
              _images.vider();
              _charger();
            }),
          ),
        ]),
        IconButton(key: const Key('globe'), tooltip: 'Voir toute la planète', onPressed: v == null ? null : () => _aller((v.x, v.y, v.sMin)), icon: const Icon(Icons.public)),
        IconButton(key: const Key('ici'), tooltip: 'Revenir au groupe', onPressed: v == null ? null : () => _aller(_cible(null)), icon: const Icon(Icons.my_location)),
      ]),
      body: a == null || v == null
          ? const Center(child: CircularProgressIndicator())
          : SafeArea(
              child: Column(children: [
                if (cartes.length > 1)
                  SingleChildScrollView(
                    scrollDirection: Axis.horizontal,
                    padding: const EdgeInsets.fromLTRB(12, 0, 12, 8),
                    child: Row(children: [
                      for (final c in cartes)
                        Padding(padding: const EdgeInsets.only(right: 8), child: ActionChip(label: Text('${c['nom']}'), onPressed: () => _aller(_cible(c['numero'] as int)))),
                    ]),
                  ),
                Expanded(
                  child: ClipRect(
                    child: LayoutBuilder(builder: (context, c) {
                      _installer(c.biggest);
                      return Stack(fit: StackFit.expand, children: [
                        Listener(
                          onPointerSignal: (e) {
                            if (e is PointerScrollEvent) _zoomer(exp(-e.scrollDelta.dy / 400), e.localPosition);
                          },
                          child: GestureDetector(
                            key: const Key('planete'),
                            onScaleStart: (d) {
                              _vol.stop();
                              _sDebut = v.s;
                              _dernier = d.localFocalPoint;
                            },
                            onScaleUpdate: _glisser,
                            onTapUp: (d) => _toucher(d.localPosition),
                            child: Semantics(
                              label: 'Carte de la planète',
                              child: RepaintBoundary(
                                child: CustomPaint(
                                  painter: _PeintrePlanete(v, _images, a, listeDe(Jeu.instance.vue!['cartes']), Map.of(_fonds), _brume, _point, MediaQuery.devicePixelRatioOf(context)),
                                  child: const SizedBox.expand(),
                                ),
                              ),
                            ),
                          ),
                        ),
                        Positioned(
                          right: 10,
                          top: 10,
                          child: Column(children: [
                            IconButton.filledTonal(key: const Key('approcher'), tooltip: 'Approcher', onPressed: () => _zoomer(2.2), icon: const Icon(Icons.add)),
                            const SizedBox(height: 6),
                            IconButton.filledTonal(key: const Key('eloigner'), tooltip: "S'éloigner", onPressed: () => _zoomer(1 / 2.2), icon: const Icon(Icons.remove)),
                          ]),
                        ),
                        Positioned(
                          left: 10,
                          top: 10,
                          child: Material(
                            color: Theme.of(context).colorScheme.surface.withValues(alpha: 0.85),
                            borderRadius: BorderRadius.circular(8),
                            child: Padding(
                              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
                              child: Text('Monde n° ${a['numero']}. Découvert : ${((a['vue'] as num) / 100).toStringAsFixed(2).replaceAll('.', ',')} %', style: Theme.of(context).textTheme.bodySmall),
                            ),
                          ),
                        ),
                        if (_point != null) Align(alignment: Alignment.bottomCenter, child: _bulle(context)),
                      ]);
                    }),
                  ),
                ),
              ]),
            ),
    );
  }

  Widget _bulle(BuildContext context) {
    final t = Theme.of(context), lieu = _lieu, repere = _repere, region = _region(_point!);
    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 640),
      child: Card(
        margin: const EdgeInsets.all(12),
        child: Padding(
          padding: const EdgeInsets.fromLTRB(16, 10, 8, 8),
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
            Row(children: [
              Expanded(child: Text('${lieu?['nom'] ?? repere?['nom'] ?? region?['nom'] ?? 'Cet endroit'}', style: t.textTheme.titleMedium)),
              IconButton(tooltip: 'Fermer', onPressed: () => setState(() => _point = null), icon: const Icon(Icons.close)),
            ]),
            if (lieu != null) Text('${lieu['sorte']}${region == null ? '' : ', ${region['nom']}'}', style: t.textTheme.bodySmall),
            Padding(
              padding: const EdgeInsets.only(top: 4, right: 8),
              child: ConstrainedBox(constraints: const BoxConstraints(maxHeight: 160), child: SingleChildScrollView(child: Text(_texte ?? '…'))),
            ),
            Wrap(spacing: 4, children: [
              if (lieu == null || lieu['nommable'] == true) TextButton.icon(key: const Key('nommer'), onPressed: _nommer, icon: const Icon(Icons.edit_location_alt_outlined, size: 18), label: Text(lieu == null && repere == null ? 'Nommer cet endroit' : 'Renommer')),
              if (repere != null)
                TextButton.icon(
                  onPressed: () async {
                    final e = await Jeu.instance.nommerRepere((repere['x'] as num).toInt(), (repere['y'] as num).toInt(), '');
                    if (context.mounted) montrerErreur(context, e);
                    if (mounted) setState(() => _point = null);
                  },
                  icon: const Icon(Icons.delete_outline, size: 18),
                  label: const Text('Retirer ce nom'),
                ),
              if (region != null) TextButton.icon(key: const Key('dangers'), onPressed: () => reglerDangers(context, region['numero'] as int), icon: const Icon(Icons.shield_outlined, size: 18), label: const Text('Dangers de la région')),
            ]),
          ]),
        ),
      ),
    );
  }
}

/// Les dangers d'une seule région : elle peut être plus sûre, ou plus rude, que le reste du monde.
Future<void> reglerDangers(BuildContext context, int contree) async {
  final vue = Jeu.instance.vue!;
  final carte = [...listeDe(vue['cartes']), vue['carte'] as Json].where((c) => c['numero'] == contree).firstOrNull;
  if (carte == null) return montrerErreur(context, "Allez d'abord dans cette région.");
  final regles = ReglesJeu(difficulte: Reglages.instance.aventure?.difficulte ?? vue['difficulte'] as String, regles: (vue['regles'] as Json?) ?? {});
  final choix = <String, int>{...((carte['reglages'] as Map?) ?? const {}).cast<String, int>()};
  final ok = await showDialog<bool>(
    context: context,
    builder: (context) => StatefulBuilder(
      builder: (context, maj) => AlertDialog(
        title: Text('Dangers : ${carte['contree']}'),
        content: SizedBox(
          width: 520,
          child: SingleChildScrollView(
            child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
              if ('${carte['caractere'] ?? ''}'.isNotEmpty) Padding(padding: const EdgeInsets.only(bottom: 12), child: Text('${carte['caractere']}')),
              for (final r in Regle.toutes.where((r) => r.zone))
                CurseurRegle(
                  regle: r,
                  valeur: choix[r.cle] ?? regles.valeur(r),
                  origine: regles.valeur(r),
                  changer: (v) => maj(() => v == null || v == regles.valeur(r) ? choix.remove(r.cle) : choix[r.cle] = v),
                ),
            ]),
          ),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context, false), child: const Text('Annuler')),
          FilledButton(key: const Key('valider-dangers'), onPressed: () => Navigator.pop(context, true), child: const Text('Appliquer')),
        ],
      ),
    ),
  );
  if (ok != true) return;
  final e = await Jeu.instance.reglerZone(contree, choix);
  if (context.mounted) montrerErreur(context, e);
}

/// Une règle et son curseur.
class CurseurRegle extends StatelessWidget {
  const CurseurRegle({super.key, required this.regle, required this.valeur, required this.origine, required this.changer, this.note});
  final Regle regle;
  final int valeur, origine;

  /// null : revenir à l'origine.
  final ValueChanged<int?> changer;
  final String? note;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), change = valeur != origine;
    final details = [if (regle.aide.isNotEmpty) regle.aide, ?note].join(' ');
    // Oui ou non : un interrupteur vaut mieux qu'un curseur à deux crans.
    if (regle.min == 0 && regle.max == 1) {
      return SwitchListTile(
        key: Key('regle-${regle.cle}'),
        contentPadding: const EdgeInsets.only(bottom: 10),
        title: Text(regle.nom, style: t.textTheme.bodyLarge?.copyWith(fontWeight: change ? FontWeight.bold : null)),
        subtitle: details.isEmpty ? null : Text(details),
        value: valeur == 1,
        onChanged: (v) => changer((v ? 1 : 0) == origine ? null : (v ? 1 : 0)),
      );
    }
    return Padding(
      padding: const EdgeInsets.only(bottom: 10),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          Expanded(child: Text(regle.nom, style: t.textTheme.bodyLarge?.copyWith(fontWeight: change ? FontWeight.bold : null))),
          if (change)
            IconButton(
              tooltip: "Revenir à l'origine : ${regle.afficher(origine)}",
              visualDensity: VisualDensity.compact,
              onPressed: () => changer(null),
              icon: const Icon(Icons.undo, size: 18),
            ),
          Text(regle.afficher(valeur), style: t.textTheme.titleMedium?.copyWith(color: change ? t.colorScheme.primary : null)),
        ]),
        Row(children: [
          IconButton(tooltip: 'Moins', visualDensity: VisualDensity.compact, onPressed: valeur <= regle.min ? null : () => changer(max(regle.min, valeur - regle.pas)), icon: const Icon(Icons.remove, size: 18)),
          Expanded(
            child: Slider(
              key: Key('regle-${regle.cle}'),
              value: valeur.toDouble(),
              min: regle.min.toDouble(),
              max: regle.max.toDouble(),
              divisions: (regle.max - regle.min) ~/ regle.pas,
              label: regle.afficher(valeur),
              onChanged: (v) => changer(v.round()),
            ),
          ),
          IconButton(tooltip: 'Plus', visualDensity: VisualDensity.compact, onPressed: valeur >= regle.max ? null : () => changer(min(regle.max, valeur + regle.pas)), icon: const Icon(Icons.add, size: 18)),
        ]),
        if (details.isNotEmpty) Text(details, style: t.textTheme.bodySmall),
      ]),
    );
  }
}

class _PeintrePlanete extends CustomPainter {
  _PeintrePlanete(this.v, this.images, this.atlas, this.cartes, this.fonds, this.brume, this.point, this.densite) : super(repaint: Listenable.merge([v, images]));
  final _Vue v;
  final _Images images;
  final Json atlas;
  final List<Json> cartes;
  final Map<int, FondCarte> fonds;
  final bool brume;
  final Offset? point;
  final double densite;

  @override
  void paint(Canvas c, Size size) {
    final t = v.aPlat, cadre = Offset.zero & size;
    if (t < 1) {
      c.save();
      _globe(c, size);
      c.restore();
    }
    if (t > 0) {
      if (t < 1) c.saveLayer(cadre, Paint()..color = Color.fromRGBO(0, 0, 0, t));
      c.drawRect(cadre, Paint()..color = const Color(0xFFCFC09A));
      _carres(c);
      if (t < 1) c.restore();
    }
    if (v.s > 1.1) _signes(c, size);
    _routes(c);
    _noms(c, size);
    if (point case final Offset p) {
      if (v.place(p.dx, p.dy) case final Offset o) {
        c.drawCircle(o, 15, Paint()
          ..color = const Color(0xFFB3261E)
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2.5);
      }
    }
  }

  void _globe(Canvas c, Size size) {
    final cadre = Offset.zero & size, o = cadre.center;
    c.drawRect(cadre, Paint()..shader = const RadialGradient(radius: 0.9, colors: [Color(0xFF1D2A44), Color(0xFF080B16)]).createShader(cadre));
    final g = Random(5), q = Paint();
    for (var i = 0; i < 160; i++) {
      c.drawCircle(Offset(g.nextDouble() * size.width, g.nextDouble() * size.height), 0.4 + g.nextDouble(), q..color = Color.fromRGBO(255, 250, 235, 0.25 + 0.6 * g.nextDouble()));
    }
    final im = images.globe;
    if (im == null) return;
    // L'image peut dater d'un instant : on l'étire jusqu'à la prochaine.
    final cote = v.rayon / images.vueDuGlobe.$3;
    // En reculant vite, l'image de près ne serait qu'un carré au milieu du ciel.
    if (cote < size.longestSide * 0.98 && cote < v.rayon * 2) {
      c.drawCircle(o, v.rayon, Paint()..color = const Color(0xFFCFC6AC));
      c.clipPath(Path()..addOval(Rect.fromCircle(center: o, radius: v.rayon)));
    }
    c.drawImageRect(im, Rect.fromLTWH(0, 0, im.width.toDouble(), im.height.toDouble()), Rect.fromCenter(center: o, width: cote, height: cote), Paint()..filterQuality = FilterQuality.medium);
  }

  void _carres(Canvas c) {
    final p = Paint()..filterQuality = FilterQuality.medium, o = v.ecran.center(Offset.zero);
    for (final (k, i, j) in _EcranMondeState._carresVisibles(v, densite)) {
      final cote = v.tour / (1 << k), l = v.ecran.width / 2 / v.s;
      // Le même carré peut servir à l'est et à l'ouest.
      for (final d in [-v.tour, 0.0, v.tour]) {
        final x = i * cote + d;
        if (x + cote < v.x - l || x > v.x + l) continue;
        final place = Rect.fromLTWH(o.dx + (x - v.x) * v.s, o.dy + (j * cote - v.y) * v.s, cote * v.s + 0.6, cote * v.s + 0.6);
        // À défaut du bon carré, le morceau d'un plus grand.
        for (var (kk, ii, jj, n) = (k, i, j, 1); kk >= 1; (kk, ii, jj, n) = (kk - 1, ii >> 1, jj >> 1, n * 2)) {
          final im = images.carre((kk, ii, jj));
          if (im == null) continue;
          final e = im.width / n;
          c.drawImageRect(im, Rect.fromLTWH((i - ii * n) * e, (j - jj * n) * e, e, e), place, p);
          break;
        }
      }
    }
  }

  /// Arbres, collines, vagues : ce qui a été vu des régions connues.
  void _signes(Canvas c, Size size) {
    final visible = (Offset.zero & size).inflate(v.s * 6), fondu = ((v.s - 1.1) / 0.9).clamp(0.0, 1.0);
    if (fondu < 1) c.saveLayer(Offset.zero & size, Paint()..color = Color.fromRGBO(0, 0, 0, fondu));
    for (final carte in cartes) {
      final f = fonds[carte['numero']], origine = carte['origine'] as List?;
      if (f == null || origine == null) continue;
      final coin = v.place(_n(origine[0]), _n(origine[1]))!;
      final e = _n(carte['etendue']) * v.s;
      if (!visible.overlaps(coin & Size(e, e))) continue;
      final vu = [for (final d in (carte['vu'] as List).cast<List>()) (Offset(_n(d[0]), _n(d[1])), _n(d[2]) * 0.92)];
      for (final (dessin, o, t) in f.signes) {
        final p = coin + o * v.s;
        if (visible.contains(p) && vu.any((d) => (d.$1 - o).distance < d.$2)) dessinerSigne(c, dessin, p, t, v.s);
      }
      for (final r in listeDe(carte['routes'])) {
        if (r['sure'] == true) continue;
        final a = coin + Offset(_n(r['ax']), _n(r['ay'])) * v.s, b = coin + Offset(_n(r['bx']), _n(r['by'])) * v.s;
        _tirets(c, a, b, const Color(0xFF6B4A33), max(1.5, v.s * 0.4));
        ecrireCarte(c, '?', b, TextStyle(color: encre, fontWeight: FontWeight.bold, fontSize: max(13, v.s * 3), fontFamily: 'serif'), halo: const Color(0xFFE2D3AF));
      }
    }
    if (fondu < 1) c.restore();
  }

  void _tirets(Canvas c, Offset a, Offset b, Color q, double l) {
    final d = (b - a).distance, p = Paint()
      ..color = q
      ..strokeCap = StrokeCap.round
      ..strokeWidth = l;
    if (d > 20000) return;
    for (var i = 0.0; i < d; i += l * 4.5) {
      c.drawLine(Offset.lerp(a, b, i / d)!, Offset.lerp(a, b, min(1, (i + l * 2.2) / d))!, p);
    }
  }

  void _routes(Canvas c) {
    if (v.s < 0.35) return;
    for (final r in listeDe(atlas['routes'])) {
      final a = v.place(_n(r['ax']), _n(r['ay'])), b = v.place(_n(r['bx']), _n(r['by']));
      if (a == null || b == null || !(Offset.zero & v.ecran).inflate(60).overlaps(Rect.fromPoints(a, b).inflate(1))) continue;
      if (r['loin'] == true) {
        _tirets(c, a, b, const Color(0xFF7A2F22), max(1.6, v.s * 0.35));
        continue;
      }
      final d = b - a, n = Offset(-d.dy, d.dx) * (0.07 * sin(_n(r['ax']) * 1.7 + _n(r['by'])));
      final m = Path()
        ..moveTo(a.dx, a.dy)
        ..cubicTo(a.dx + d.dx / 3 + n.dx, a.dy + d.dy / 3 + n.dy, a.dx + d.dx * 2 / 3 - n.dx, a.dy + d.dy * 2 / 3 - n.dy, b.dx, b.dy);
      for (final (l, q) in [(max(1.6, v.s * 0.85), const Color(0xFF6B4A33)), (max(0.8, v.s * 0.5), const Color(0xFFEAD9B0))]) {
        c.drawPath(m, Paint()
          ..style = PaintingStyle.stroke
          ..strokeCap = StrokeCap.round
          ..strokeWidth = l
          ..color = q);
      }
    }
  }

  void _noms(Canvas c, Size size) {
    final pris = <Rect>[], visible = (Offset.zero & size).inflate(40);
    void nom(String s, Offset o, {double taille = 12, bool gras = false, Color couleur = encre, double max = 130, bool force = false}) {
      final r = Rect.fromCenter(center: o, width: min(max, s.length * taille * 0.56), height: taille * 1.3);
      if (!force && pris.any(r.overlaps)) return;
      pris.add(r);
      ecrireCarte(c, s, o, TextStyle(color: couleur, fontFamily: 'serif', fontSize: taille, fontWeight: gras ? FontWeight.bold : FontWeight.w500), max: max, halo: const Color(0xFFF3E9D0));
    }

    final s = v.s, r = max(8.0, s * 2.7);
    final lieux = listeDe(atlas['lieux']), ici = lieux.where((l) => l['ici'] == true).firstOrNull;
    final rangs = {'ville': 0, 'village': 1, 'donjon': 2, 'frontiere': 3};
    if (s >= 0.8) {
      final vus = [
        for (final l in lieux)
          if (v.place(_n(l['x']), _n(l['y'])) case final Offset o when visible.contains(o)) (l, o),
      ]..sort((a, b) => ((a.$1['ici'] == true ? -1 : rangs[a.$1['genre']] ?? 4)).compareTo(b.$1['ici'] == true ? -1 : rangs[b.$1['genre']] ?? 4));
      for (final (l, o) in vus) {
        if (l['ici'] == true) _ici(c, o, r * 1.7);
        if (s < 1.6 && l['ici'] != true && l['genre'] != 'ville' && l['genre'] != 'village') continue;
        dessinerLieu(c, '${l['genre']}', '${l['sorte']}', o, s < 1.6 ? r * 0.75 : r, visite: l['visite'] == true || l['ici'] == true);
      }
      for (final (l, o) in vus) {
        final grand = l['genre'] == 'ville' || l['ici'] == true;
        if (s < 1.6 && !grand) continue;
        nom('${l['nom']}', o + Offset(0, r * 1.7 + 8), taille: (s * 2).clamp(11.0, 24.0), gras: grand, max: max(100, s * 18));
      }
    } else if (ici != null) {
      if (v.place(_n(ici['x']), _n(ici['y'])) case final Offset o) {
        _ici(c, o, 8);
        c.drawCircle(o, 3.5, Paint()..color = const Color(0xFFB3261E));
      }
    }
    if (s < 2.4) {
      for (final k in listeDe(atlas['contrees'])) {
        final o = v.place(_n(k['x']), _n(k['y']));
        if (o == null || !visible.contains(o)) continue;
        if (s < 0.8) c.drawCircle(o, 3, Paint()..color = encre);
        nom('${k['nom']}', o + Offset(0, s < 0.8 ? 15 : -_n(k['etendue']) * s / 2 - 8), taille: 15, gras: true, couleur: const Color(0xFF6E241A), max: 220);
      }
    }
    for (final k in listeDe(atlas['reperes'])) {
      final o = v.place(_n(k['x']), _n(k['y']));
      if (o == null || !visible.contains(o)) continue;
      final p = Path()..addPolygon([o, o + const Offset(0, -20), o + const Offset(13, -15.5), o + const Offset(0, -11)], false);
      c.drawPath(p, Paint()..color = const Color(0xFF2F6E86));
      c.drawLine(o, o + const Offset(0, -20), Paint()
        ..color = encre
        ..strokeWidth = 1.8);
      if (s > 0.35) nom('${k['nom']}', o + const Offset(0, 9), taille: 12.5, couleur: const Color(0xFF1F4B5C), force: s > 3);
    }
  }

  void _ici(Canvas c, Offset o, double r) {
    c.drawCircle(o, r, Paint()..color = const Color(0x66F2C14E));
    c.drawCircle(o, r, Paint()
      ..color = const Color(0xFFB3261E)
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2);
  }

  @override
  bool shouldRepaint(_PeintrePlanete o) => o.atlas != atlas || o.brume != brume || o.point != point || o.fonds.length != fonds.length || o.cartes != cartes;
}
