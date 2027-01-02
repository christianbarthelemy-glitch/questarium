// L'ambiance d'un lieu : un décor peint en tête de scène, et des couleurs pour tout l'écran
// de jeu. Tout se déduit du lieu, de l'heure et du temps qu'il fait, sans aucune IA.
import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../reglages.dart';
import 'image_partie.dart';

/// Ce qui décide du décor et des couleurs.
@immutable
class Ambiance {
  const Ambiance({required this.genre, required this.milieu, required this.heure, required this.meteo, this.graine = 0, this.donjon = false, this.lever = 6.5, this.coucher = 19.5, this.saison = '', this.nature = ''});

  factory Ambiance.de(Json vue) {
    final lieu = vue['lieu'] as Json;
    return Ambiance(
      genre: lieu['genre'] as String? ?? 'village',
      milieu: lieu['milieu'] as String? ?? '',
      heure: ((vue['minutes'] as num?) ?? 720) / 60,
      meteo: vue['meteo'] as String? ?? '',
      graine: lieu['numero'] as int? ?? 0,
      donjon: vue['donjon'] != null,
      lever: _heure(vue['lever'], 6.5),
      coucher: _heure(vue['coucher'], 19.5),
      saison: '${vue['saison'] ?? ''}',
      nature: '${lieu['nature'] ?? ''}',
    );
  }

  /// Minutes depuis minuit, en heures.
  static double _heure(Object? m, double defaut) => m is num ? m / 60 : defaut;

  final String genre, milieu, meteo, saison, nature;

  /// Quand le soleil se lève et se couche : cela dépend de la saison et de la latitude.
  final double lever, coucher;
  final double heure;
  final int graine;

  /// Sous terre.
  final bool donjon;

  /// 1 en plein jour, 0 en pleine nuit.
  double get jour => min((heure - lever + 1.2) / 2.4, (coucher + 1.5 - heure) / 2.8).clamp(0.0, 1.0);

  /// L'heure qu'il serait par une journée de printemps, pour choisir la couleur du ciel.
  double get soleil {
    double entre(double h, double a, double b, double x, double y) => x + (y - x) * ((h - a) / max(0.01, b - a)).clamp(0.0, 1.0);
    return heure < lever ? entre(heure, 0, lever, 0, 6.5) : heure < coucher ? entre(heure, lever, coucher, 6.5, 19.5) : entre(heure, coucher, 24, 19.5, 24);
  }
  bool get sombre => donjon || jour < 0.35;

  /// Ce que le temps enlève de couleur.
  double get gris => switch (meteo) { 'vent froid' => 0.15, 'froid mordant' => 0.12, 'nuages bas' => 0.45, 'averses' => 0.45, 'pluie fine' || 'brouillard' || 'neige' => 0.6, 'vent de sable' => 0.7, 'pluie battante' => 0.72, 'orage' || 'tempête de neige' => 0.8, _ => 0 };
  bool get pluie => const {'pluie fine', 'averses', 'pluie battante', 'orage'}.contains(meteo);
  bool get neige => meteo == 'neige' || meteo == 'tempête de neige';

  /// De la neige au sol : il en tombe, ou c'est un pays de glaces.
  bool get blanc => !donjon && (neige || milieu == 'neige' || const {'glace', 'toundra'}.contains(nature) && saison == 'hiver' || meteo == 'froid mordant' && saison == 'hiver');

  String get paysage => donjon ? 'donjon' : genre == 'ville' || genre == 'village' ? (milieu == 'port' ? 'port' : genre) : milieu.isEmpty ? 'route' : milieu;

  Color get teinte => switch (paysage) {
        'donjon' => const Color(0xFFD07A2A),
        'ville' => const Color(0xFF9A5B2E),
        'village' => const Color(0xFF8C6A2C),
        'port' || 'lac' || 'cote' => const Color(0xFF2F6E86),
        'neige' => const Color(0xFF4F7C9C),
        'savane' || 'plaine' => const Color(0xFF8C7A2C),
        'jungle' => const Color(0xFF2F7A4B),
        'foret' => const Color(0xFF3F7045),
        'marais' => const Color(0xFF5E6E3A),
        'montagne' || 'forteresse' => const Color(0xFF5A6B85),
        'landes' => const Color(0xFF8A5A72),
        'desert' => const Color(0xFFB4712B),
        'grotte' => const Color(0xFF6A5A78),
        _ => const Color(0xFF6F7436),
      };

  Color get _papier => switch (paysage) {
        'ville' || 'village' => const Color(0xFFF6EBD3),
        'port' || 'lac' || 'cote' => const Color(0xFFEFF0E6),
        'neige' => const Color(0xFFF0F3F4),
        'savane' => const Color(0xFFF8EDCB),
        'jungle' => const Color(0xFFEAF1DC),
        'foret' || 'marais' => const Color(0xFFF1F0DD),
        'desert' => const Color(0xFFF9EACB),
        'montagne' || 'forteresse' => const Color(0xFFF0EFEA),
        _ => const Color(0xFFF5EDDC),
      };

  /// Les couleurs de l'écran : parchemin le jour, pénombre la nuit et sous terre.
  ThemeData theme(ThemeData base, {required bool sombre}) {
    final s = ColorScheme.fromSeed(seedColor: teinte, brightness: sombre ? Brightness.dark : Brightness.light);
    final fond = sombre
        ? (donjon ? const Color(0xFF17110C) : const Color(0xFF121520))
        : Color.lerp(_papier, const Color(0xFFE3E4E2), gris * 0.55)!;
    Color monter(double x) => Color.lerp(fond, sombre ? s.primary : teinte, x)!;
    return base.copyWith(
      brightness: s.brightness,
      colorScheme: s.copyWith(
        surface: fond,
        surfaceContainerLowest: monter(0.01),
        surfaceContainerLow: monter(0.04),
        surfaceContainer: monter(0.06),
        surfaceContainerHigh: monter(0.09),
        surfaceContainerHighest: monter(0.13),
      ),
      scaffoldBackgroundColor: fond,
    );
  }

  @override
  bool operator ==(Object other) =>
      other is Ambiance && other.genre == genre && other.milieu == milieu && other.heure == heure && other.meteo == meteo && other.graine == graine && other.donjon == donjon && other.lever == lever && other.coucher == coucher && other.saison == saison && other.nature == nature;
  @override
  int get hashCode => Object.hash(genre, milieu, heure, meteo, graine, donjon, lever, coucher, saison, nature);
}

/// Donne à l'écran de jeu les couleurs du lieu. « Clair » et « Sombre », choisis dans les
/// réglages, restent respectés : seule la teinte suit alors l'aventure.
class CouleursDuLieu extends StatelessWidget {
  const CouleursDuLieu({super.key, required this.vue, required this.child});
  final Json vue;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final r = Reglages.instance;
    if (!r.couleursDuLieu) return child;
    final a = Ambiance.de(vue), base = Theme.of(context);
    final sombre = switch (r.theme) { ThemeMode.system => a.sombre, ThemeMode.dark => true, ThemeMode.light => false };
    // ThemeData neuf : les styles de texte doivent suivre la clarté.
    final neuf = ThemeData(brightness: sombre ? Brightness.dark : Brightness.light, useMaterial3: true, splashFactory: base.splashFactory);
    return AnimatedTheme(duration: const Duration(milliseconds: 500), data: a.theme(neuf, sombre: sombre), child: child);
  }
}

/// Le décor en tête de scène, avec le nom du lieu, l'heure et le temps.
class DecorScene extends StatelessWidget {
  const DecorScene({super.key, required this.vue, required this.hauteur, this.sous});
  final Json vue;
  final double hauteur;

  /// Ce qui se pose sur le bas du décor (les adversaires, pendant un combat).
  final Widget? sous;

  @override
  Widget build(BuildContext context) {
    final lieu = vue['lieu'] as Json, d = vue['donjon'] as Json?;
    final image = d == null ? lieu['image'] as String : '';
    const ombre = [Shadow(color: Color(0xCC000000), blurRadius: 6), Shadow(color: Color(0x99000000), blurRadius: 14)];
    final t = Theme.of(context).textTheme;
    final nom = d == null ? lieu['nom'] as String : d['nom'] as String;
    return SizedBox(
      height: hauteur,
      width: double.infinity,
      child: Stack(fit: StackFit.expand, children: [
        Semantics(
          label: 'Décor : $nom, ${vue['heure']}, ${vue['meteo']}',
          child: RepaintBoundary(child: CustomPaint(painter: PeintreDecor(Ambiance.de(vue)))),
        ),
        if (image.isNotEmpty)
          GestureDetector(
            onTap: () => montrerImage(context, image, nom),
            child: Image.file(fichierImage(image), fit: BoxFit.cover, errorBuilder: (_, _, _) => const SizedBox.shrink()),
          ),
        const IgnorePointer(
          child: DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(begin: Alignment.center, end: Alignment.bottomCenter, colors: [Color(0x00000000), Color(0x99000000)]),
            ),
          ),
        ),
        Positioned(
          left: 20,
          right: 20,
          bottom: 10,
          child: sous ??
              IgnorePointer(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
                  Text(nom, maxLines: 1, overflow: TextOverflow.ellipsis, style: t.headlineSmall?.copyWith(color: const Color(0xFFFFF6E2), fontFamily: 'serif', shadows: ombre)),
                  Text(
                    d == null ? '${vue['heure']}, ${vue['meteo']}${vue['degres'] is num ? ', ${vue['degres']} °C' : ''}' : 'Salle ${d['salle']}, à la lueur des torches',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: t.bodyMedium?.copyWith(color: const Color(0xFFF3E6CB), shadows: ombre),
                  ),
                ]),
              ),
        ),
      ]),
    );
  }
}

/// Peint le paysage en plans successifs, du ciel à l'herbe du premier plan.
class PeintreDecor extends CustomPainter {
  PeintreDecor(this.a);
  final Ambiance a;

  static const _ciels = <(double, int, int)>[
    (0, 0xFF0A0F24, 0xFF2A3860),
    (5, 0xFF10163A, 0xFF3A4570),
    (6.5, 0xFF4B5288, 0xFFF2AE83),
    (9, 0xFF6BA3CC, 0xFFE2EDE4),
    (17, 0xFF6BA0C6, 0xFFF0E6CF),
    (19.3, 0xFF453F74, 0xFFF08F58),
    (21.5, 0xFF10163A, 0xFF3A4066),
    (24, 0xFF0A0F24, 0xFF2A3860),
  ];

  (Color, Color) _ciel() {
    var i = 0;
    final heure = a.soleil;
    while (i < _ciels.length - 2 && heure >= _ciels[i + 1].$1) {
      i++;
    }
    final x = _ciels[i], y = _ciels[i + 1], f = ((heure - x.$1) / (y.$1 - x.$1)).clamp(0.0, 1.0);
    final n = 0.25 + 0.75 * a.jour;
    Color temps(Color c, int g) => Color.lerp(c, Color.lerp(const Color(0xFF1B2030), Color(g), n), a.gris)!;
    final orage = a.meteo == 'orage';
    if (a.meteo == 'vent de sable') {
      Color sable(int c) => Color.lerp(const Color(0xFF1B1A20), Color(c), n)!;
      return (sable(0xFFB98D58), sable(0xFFE0BC84));
    }
    return (temps(Color.lerp(Color(x.$2), Color(y.$2), f)!, orage ? 0xFF3A4352 : 0xFF7B8790), temps(Color.lerp(Color(x.$3), Color(y.$3), f)!, orage ? 0xFF8C979C : 0xFFBEC4C2));
  }

  late final _h = _ciel();

  /// La couleur d'un objet à cette distance (0 : tout près, 1 : à l'horizon), à cette heure.
  Color _teinte(int base, double loin) {
    // Les saisons et la neige passent sur les terres, pas sur les maisons.
    base = _terres[base] ?? base;
    final nuit = Color.lerp(Color(base), const Color(0xFF0C1226), (1 - a.jour) * 0.72)!;
    final couvert = Color.lerp(nuit, Color.lerp(const Color(0xFF1B2030), a.meteo == 'orage' ? const Color(0xFF39424E) : const Color(0xFF8B9494), a.jour), a.gris * (a.meteo == 'orage' ? 0.6 : 0.35))!;
    return Color.lerp(couvert, _h.$2, loin * (a.meteo == 'brouillard' ? 0.95 : 0.78))!;
  }

  static const _vertes = [0xFF5F7F6C, 0xFF2F4F3A, 0xFF2A4029, 0xFF6B7560, 0xFF55634A, 0xFF47503F, 0xFF3A4B2E, 0xFF7C8B7B, 0xFF6F7A45, 0xFF4B5530, 0xFF7D9180, 0xFF8A9556, 0xFF55622F, 0xFF5C6455, 0xFF3E4634, 0xFF3B3F34, 0xFF59604A, 0xFF38402C, 0xFF87935A, 0xFF45603A, 0xFF7F8B45, 0xFF4F5C2C, 0xFFC7A878];
  late final Map<int, int> _terres = a.blanc
      ? {for (final c in _vertes) c: Color.lerp(Color(c), const Color(0xFFEEF3F6), const {0xFF2F4F3A, 0xFF55634A, 0xFF45603A}.contains(c) ? 0.3 : 0.84)!.toARGB32()}
      : a.saison == 'automne' && const {'', 'foret', 'plaine', 'route'}.contains(a.milieu)
          ? {for (final c in _vertes) c: Color.lerp(Color(c), const Color(0xFFB5692C), 0.4)!.toARGB32()}
          : const {'desert', 'savane'}.contains(a.nature)
              ? {for (final c in _vertes) c: Color.lerp(Color(c), a.nature == 'desert' ? const Color(0xFFDDB070) : const Color(0xFFC2A24E), 0.72)!.toARGB32()}
          : a.saison == 'hiver' && a.nature != 'jungle'
              ? {for (final c in _vertes) c: Color.lerp(Color(c), const Color(0xFF8F8C7E), 0.42)!.toARGB32()}
              : const {};

  Paint _p(Color c) => Paint()..color = c;

  /// Une ligne d'horizon : douce (collines) ou déchirée (montagnes).
  List<Offset> _crete(Size s, Random g, double y, double haut, {bool pics = false, double pas = 1}) {
    final points = <Offset>[];
    if (pics) {
      var x = -s.height * 0.3;
      var bas = true;
      while (x < s.width + s.height * 0.4) {
        points.add(Offset(x, s.height * (y - (bas ? g.nextDouble() * 0.25 : 0.55 + g.nextDouble() * 0.45) * haut)));
        x += s.height * pas * (0.12 + g.nextDouble() * 0.16);
        bas = !bas;
      }
    } else {
      final p1 = g.nextDouble() * 7, p2 = g.nextDouble() * 7, p3 = g.nextDouble() * 7;
      for (var x = 0.0; x <= s.width + 6; x += 6) {
        final t = x / s.height / pas;
        points.add(Offset(x, s.height * (y - haut * (0.5 + 0.3 * sin(t * 1.3 + p1) + 0.15 * sin(t * 2.9 + p2) + 0.05 * sin(t * 7 + p3)))));
      }
    }
    return points;
  }

  Path _sol(Size s, List<Offset> crete) => Path()
    ..moveTo(crete.first.dx, s.height + 2)
    ..addPolygon([Offset(crete.first.dx, s.height + 2), ...crete, Offset(crete.last.dx, s.height + 2)], true);

  double _y(List<Offset> crete, double x) {
    for (var i = 1; i < crete.length; i++) {
      if (crete[i].dx >= x) {
        final a = crete[i - 1], b = crete[i];
        return a.dy + (b.dy - a.dy) * ((x - a.dx) / max(0.001, b.dx - a.dx));
      }
    }
    return crete.last.dy;
  }

  @override
  void paint(Canvas c, Size s) {
    c.clipRect(Offset.zero & s);
    if (a.donjon) return _souterrain(c, s);
    final g = Random(a.graine * 7919 + 11), h = s.height, l = s.width;
    c.drawRect(Offset.zero & s, Paint()..shader = LinearGradient(begin: Alignment.topCenter, end: const Alignment(0, 0.55), colors: [_h.$1, _h.$2]).createShader(Offset.zero & s));
    _astres(c, s);
    _nuages(c, s, Random(a.graine + 5));

    void collines(int couleur, double y, double haut, double loin, {bool pics = false, double pas = 1}) =>
        c.drawPath(_sol(s, _crete(s, g, y, haut, pics: pics, pas: pas)), _p(_teinte(couleur, loin)));

    /// Une haute montagne : versant éclairé, versant à l'ombre, neige.
    void sommets(double y, double haut, double loin, double pas) {
      final cr = _crete(s, g, y, haut, pics: true, pas: pas);
      c.drawPath(_sol(s, cr), _p(_teinte(0xFF6E7487, loin)));
      for (var i = 1; i < cr.length - 1; i++) {
        final o = cr[i];
        if (o.dy > cr[i - 1].dy || o.dy > cr[i + 1].dy) continue;
        final base = h * y, droite = cr[i + 1], gauche = cr[i - 1];
        c.drawPath(Path()..addPolygon([o, droite, Offset(droite.dx, base), Offset(o.dx + (droite.dx - o.dx) * 0.15, base), Offset(o.dx + (droite.dx - o.dx) * 0.3, o.dy + (base - o.dy) * 0.45)], true), _p(_teinte(0xFF474C60, loin)));
        Offset vers(Offset b, double f) => Offset.lerp(o, b, f)!;
        final n = min(0.45, h * 0.13 / max(1, droite.dy - o.dy));
        final m = min(0.45, h * 0.13 / max(1, gauche.dy - o.dy));
        c.drawPath(
            Path()..addPolygon([o, vers(droite, n), vers(droite, n * 0.55) + Offset(-h * 0.01, h * 0.035), o + Offset(0, h * 0.05), vers(gauche, m * 0.5) + Offset(h * 0.01, h * 0.035), vers(gauche, m)], true),
            _p(_teinte(0xFFF4F6F8, loin * 0.8)));
      }
    }

    void sapins(double y, double haut, double loin, double taille, double serre, {int couleur = 0xFF2F4F3A, bool melange = false}) {
      final cr = _crete(s, g, y, haut);
      c.drawPath(_sol(s, cr), _p(_teinte(couleur, loin)));
      final chaud = const {'desert', 'savane', 'jungle'}.contains(a.nature);
      for (var x = -h * 0.05; x < l + h * 0.05; x += h * serre * (chaud && a.nature != 'jungle' ? 5 : 1) * (0.6 + g.nextDouble())) {
        if (chaud) {
          final t = h * taille * (0.8 + g.nextDouble() * 0.6), o = Offset(x, _y(cr, x) + h * 0.015), q = _teinte(0xFF4C6B35, loin), bois = _teinte(0xFF4A3524, loin);
          a.nature == 'savane' ? _acacia(c, o, t, q, bois) : _palmier(c, o, t, q, bois, g);
          continue;
        }
        final t = h * taille * (0.65 + g.nextDouble() * 0.6), o = Offset(x, _y(cr, x) + h * 0.015);
        final ombre = _teinte(Color.lerp(Color(couleur), Colors.black, g.nextDouble() * 0.22)!.toARGB32(), loin);
        melange && g.nextDouble() < 0.35 ? _feuillu(c, o, t * 0.8, a.saison == 'automne' ? _teinte(const [0xFFB5622A, 0xFFC98A35, 0xFF9C4A2A][g.nextInt(3)], loin) : ombre, _teinte(0xFF3A2C22, loin)) : _sapin(c, o, t, ombre);
      }
    }

    void eau(double y, double loin) {
      final r = Rect.fromLTRB(0, h * y, l, h + 1);
      c.drawRect(r, Paint()..shader = LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color.lerp(_teinte(0xFF3E7C93, loin), _h.$2, 0.45)!, _teinte(0xFF1F4F66, 0)]).createShader(r));
      final reflet = Paint()
        ..color = Color.lerp(_h.$2, Colors.white, 0.4)!.withValues(alpha: 0.35)
        ..strokeCap = StrokeCap.round;
      for (var i = 0; i < 46; i++) {
        final f = pow(g.nextDouble(), 1.6).toDouble(), x = g.nextDouble() * l, yy = h * (y + 0.01 + (1 - y) * f), d = h * (0.015 + f * 0.11);
        c.drawLine(Offset(x - d, yy), Offset(x + d, yy), reflet..strokeWidth = h * (0.003 + f * 0.007));
      }
    }

    void herbe(int couleur, {double y = 0.98, double haut = 0.13}) {
      final cr = _crete(s, g, y, haut);
      final q = _teinte(couleur, 0);
      c.drawPath(_sol(s, cr), _p(q));
      final brin = Paint()
        ..color = q
        ..strokeWidth = max(1, h * 0.008)
        ..strokeCap = StrokeCap.round;
      for (var x = 0.0; x < l; x += h * 0.018 * (0.6 + g.nextDouble())) {
        final o = Offset(x, _y(cr, x) + 2);
        c.drawLine(o, o + Offset((g.nextDouble() - 0.4) * h * 0.03, -h * (0.02 + g.nextDouble() * 0.04)), brin);
      }
    }

    void chemin(double depart) {
      final x = l * (0.3 + g.nextDouble() * 0.35);
      final p = Path()
        ..moveTo(x, h * depart)
        ..cubicTo(x + h * 0.35, h * (depart + 0.08), x - h * 0.55, h * 0.84, x - h * 0.2, h * 1.02)
        ..lineTo(x + h * 0.38, h * 1.02)
        ..cubicTo(x - h * 0.2, h * 0.84, x + h * 0.46, h * (depart + 0.09), x + h * 0.02, h * depart)
        ..close();
      c.drawPath(p, _p(_teinte(0xFFC7A878, 0.12)));
    }

    switch (a.paysage) {
      case 'foret':
        collines(0xFF5F7F6C, 0.55, 0.16, 0.85);
        sapins(0.62, 0.1, 0.68, 0.24, 0.045);
        sapins(0.74, 0.1, 0.42, 0.36, 0.075, melange: true);
        _brume(c, s, 0.62, 0.18);
        sapins(0.9, 0.1, 0.16, 0.5, 0.14, melange: true);
        herbe(0xFF2A4029);
        for (final x in [-0.01, 0.99]) {
          _tronc(c, s, Offset(l * x, h), h * 0.14, _teinte(0xFF2B211A, 0));
        }
      case 'marais':
        collines(0xFF6B7560, 0.55, 0.08, 0.85);
        sapins(0.6, 0.04, 0.7, 0.13, 0.09, couleur: 0xFF55634A);
        eau(0.62, 0.3);
        _brume(c, s, 0.6, 0.2, force: 0.55);
        for (var i = 0; i < 6; i++) {
          final x = l * (i + g.nextDouble()) / 6, y = h * (0.7 + g.nextDouble() * 0.16);
          c.drawOval(Rect.fromCenter(center: Offset(x, y), width: h * (0.5 + g.nextDouble() * 0.5), height: h * 0.05), _p(_teinte(0xFF4C5733, 0.2)));
          if (i.isEven) _arbreMort(c, Offset(x, y), h * (0.3 + g.nextDouble() * 0.18), _teinte(0xFF33291F, 0.12), g);
        }
        _roseaux(c, s, g, _teinte(0xFF454F2B, 0), _teinte(0xFF5E3D22, 0));
      case 'montagne':
        sommets(0.72, 0.6, 0.7, 2.2);
        sommets(0.84, 0.5, 0.34, 1.7);
        _brume(c, s, 0.7, 0.14);
        sapins(0.92, 0.1, 0.16, 0.2, 0.07);
        herbe(0xFF47503F);
      case 'landes':
        collines(0xFF77788C, 0.55, 0.14, 0.82);
        collines(0xFF7D6A78, 0.7, 0.16, 0.5);
        collines(0xFF7A5266, 0.83, 0.14, 0.24);
        _pierres(c, s, g, l * (0.55 + g.nextDouble() * 0.25), h * 0.8, _teinte(0xFF6B6A68, 0.12), _teinte(0xFF44434A, 0.12));
        herbe(0xFF553647);
      case 'desert':
        sommets(0.62, 0.0, 1, 2);
        collines(0xFFC79A62, 0.6, 0.1, 0.7);
        for (final (y, q, loin) in [(0.72, 0xFFD6A25E, 0.45), (0.84, 0xFFCB8F49, 0.22), (1.0, 0xFFB97B3A, 0.0)]) {
          _dune(c, s, g, y, _teinte(q, loin), _teinte(0xFF8A5527, loin));
        }
        _rocher(c, Offset(l * (0.2 + g.nextDouble() * 0.6), h * 0.77), h * 0.3, _teinte(0xFFA8643A, 0.2), _teinte(0xFF6E3F27, 0.2));
      case 'neige':
        sommets(0.66, 0.4, 0.75, 2);
        for (final (y, q, loin) in [(0.68, 0xFFDDE7EE, 0.5), (0.8, 0xFFE8EFF3, 0.25)]) {
          collines(q, y, 0.14, loin);
        }
        sapins(0.84, 0.05, 0.2, 0.2, 0.3, couleur: 0xFF4D6662);
        collines(0xFFF2F6F8, 0.97, 0.14, 0);
      case 'savane':
        collines(0xFFB79E62, 0.57, 0.1, 0.8);
        collines(0xFFC7A552, 0.7, 0.06, 0.45);
        for (var i = 0; i < 5; i++) {
          final f = g.nextDouble();
          _acacia(c, Offset(l * (i + g.nextDouble()) / 5, h * (0.7 + f * 0.14)), h * (0.2 + f * 0.24), _teinte(0xFF66702F, 0.35 - f * 0.25), _teinte(0xFF4A3524, 0.35 - f * 0.25));
        }
        herbe(0xFFAD8A3C, haut: 0.16);
      case 'jungle':
        collines(0xFF5B8467, 0.52, 0.2, 0.85);
        _brume(c, s, 0.56, 0.2, force: 0.5);
        for (final (y, loin, n, t) in [(0.72, 0.5, 14, 0.4), (0.92, 0.18, 8, 0.66)]) {
          collines(0xFF33603A, y, 0.14, loin);
          for (var i = 0; i < n; i++) {
            final o = Offset(l * (i + g.nextDouble()) / n, h * y);
            i.isEven ? _feuillu(c, o, h * t, _teinte(0xFF2E5A35, loin), _teinte(0xFF3A2C22, loin)) : _palmier(c, o, h * t, _teinte(0xFF3B7040, loin), _teinte(0xFF4A3524, loin), g);
          }
        }
        herbe(0xFF21452A, haut: 0.16);
      case 'cote':
        eau(0.52, 0.6);
        final plage = Path()
          ..moveTo(0, h * 0.74)
          ..cubicTo(l * 0.3, h * 0.66, l * 0.55, h * 0.86, l, h * 0.78)
          ..lineTo(l, h + 2)
          ..lineTo(0, h + 2)
          ..close();
        c.drawPath(plage.shift(Offset(0, -h * 0.02)), _p(Color.lerp(_teinte(0xFFEAF2F0, 0.1), _h.$2, 0.2)!.withValues(alpha: 0.7)));
        c.drawPath(plage, _p(_teinte(a.blanc ? 0xFFE8EFF3 : 0xFFE0C78E, 0.05)));
        for (var i = 0; i < 4; i++) {
          _rocher(c, Offset(l * (0.72 + i * 0.09), h * (0.7 + (i % 2) * 0.06)), h * (0.16 - i * 0.02), _teinte(0xFF8C8478, 0.2), _teinte(0xFF5C564F, 0.2));
        }
        herbe(0xFF7A8A4A, haut: 0.06, y: 1.02);
      case 'lac':
        sommets(0.62, 0.42, 0.72, 1.9);
        sapins(0.64, 0.04, 0.5, 0.13, 0.04);
        eau(0.63, 0.5);
        _barque(c, Offset(l * (0.3 + g.nextDouble() * 0.4), h * 0.76), h * 0.15, _teinte(0xFF4B3323, 0.1), null);
        herbe(0xFF3A4B2E, haut: 0.1);
        _roseaux(c, s, g, _teinte(0xFF47552F, 0), _teinte(0xFF5E3D22, 0), bord: 0.2);
      case 'port':
        collines(0xFF6E8490, 0.58, 0.12, 0.82);
        eau(0.57, 0.6);
        _maisons(c, s, g, 0.66, 0.24, 0.3, l * 0.42, l * 1.02, tours: 1);
        c.drawRect(Rect.fromLTRB(l * 0.4, h * 0.66, l, h * 0.72), _p(_teinte(0xFF6A6259, 0.2)));
        for (var i = 0; i < 3; i++) {
          _barque(c, Offset(l * (0.08 + i * 0.13), h * (0.68 + (i % 2) * 0.1)), h * (0.2 + i * 0.05), _teinte(0xFF4B3323, 0.15), _teinte(0xFFE9DCC0, 0.15));
        }
        for (var x = l * 0.36; x < l; x += h * 0.3) {
          c.drawRect(Rect.fromLTWH(x, h * 0.84, h * 0.035, h * 0.2), _p(_teinte(0xFF2E2119, 0)));
        }
        c.drawRect(Rect.fromLTRB(l * 0.34, h * 0.86, l, h * 0.9), _p(_teinte(0xFF5A412C, 0)));
      case 'ville':
        collines(0xFF7C8B7B, 0.56, 0.14, 0.8);
        _maisons(c, s, g, 0.72, 0.36, 0.52, l * 0.02, l * 0.98, tours: 4);
        _rempart(c, s, 0.78, 0.13, _teinte(0xFF9A8B76, 0.2), _teinte(0xFF6B5E4E, 0.2));
        collines(0xFF6F7A45, 0.9, 0.06, 0.14);
        chemin(0.79);
        herbe(0xFF4B5530, haut: 0.08);
      case 'village':
        collines(0xFF7D9180, 0.56, 0.16, 0.8);
        sapins(0.64, 0.08, 0.6, 0.15, 0.05);
        collines(0xFF8A9556, 0.74, 0.1, 0.36);
        chemin(0.66);
        _maisons(c, s, g, 0.75, 0.24, 0.16, l * 0.1, l * 0.9, tours: 1, espace: 1.5);
        herbe(0xFF55622F, haut: 0.1);
      case 'forteresse':
        sommets(0.7, 0.4, 0.75, 2.1);
        collines(0xFF5C6455, 0.82, 0.24, 0.35);
        _chateau(c, Offset(l * 0.52, h * 0.78), h * 0.52, g);
        herbe(0xFF3E4634);
      case 'grotte':
        sommets(0.66, 0.36, 0.75, 2);
        final cr = _crete(s, g, 1, 0.75, pics: true, pas: 2.3);
        c.drawPath(_sol(s, cr), _p(_teinte(0xFF55504F, 0.2)));
        final o = Offset(l * 0.56, h * 0.93), r = h * 0.3;
        c.drawPath(Path()..addPolygon([for (var i = 0; i <= 10; i++) o + Offset(-cos(pi * i / 10) * r * 1.25, -sin(pi * i / 10) * r * (1.25 + 0.2 * sin(i * 2.3)))], true), _p(_teinte(0xFF322D30, 0)));
        c.drawPath(
            Path()..addPolygon([for (var i = 0; i <= 10; i++) o + Offset(-cos(pi * i / 10) * r, -sin(pi * i / 10) * r * (1 + 0.16 * sin(i * 3.1)))], true),
            Paint()..shader = const RadialGradient(center: Alignment(0, 0.6), colors: [Color(0xFF3A2413), Color(0xFF0B0809)]).createShader(Rect.fromCircle(center: o, radius: r)));
        herbe(0xFF3B3F34, haut: 0.1);
      case 'donjon':
        sommets(0.64, 0.34, 0.78, 2);
        sapins(0.72, 0.08, 0.5, 0.18, 0.06);
        collines(0xFF59604A, 0.88, 0.16, 0.24);
        _ruine(c, Offset(l * 0.55, h * 0.82), h * 0.5, g);
        herbe(0xFF38402C, haut: 0.1);
      default:
        collines(0xFF7D9180, 0.56, 0.16, 0.82);
        collines(0xFF87935A, 0.68, 0.14, 0.52);
        sapins(0.7, 0.08, 0.44, 0.13, 0.11, couleur: 0xFF45603A, melange: true);
        collines(0xFF7F8B45, 0.86, 0.14, 0.2);
        chemin(0.76);
        herbe(0xFF4F5C2C, haut: 0.1);
        if (a.genre == 'frontiere') _borne(c, Offset(l * 0.72, h * 0.9), h * 0.28, _teinte(0xFF77706A, 0), _teinte(0xFF3F3A3A, 0));
    }
    _temps(c, s);
  }

  void _astres(Canvas c, Size s) {
    final h = s.height, l = s.width, voile = (1 - a.gris * 1.15).clamp(0.0, 1.0);
    if (a.jour < 0.5) {
      final g = Random(4), e = Paint();
      for (var i = 0; i < 90; i++) {
        final t = g.nextDouble();
        c.drawCircle(Offset(g.nextDouble() * l, g.nextDouble() * h * 0.5), h * (0.002 + t * 0.004), e..color = Color.fromRGBO(255, 250, 230, (1 - a.jour * 2) * voile * (0.3 + 0.7 * t)));
      }
    }
    // Le soleil va de gauche à droite dans la journée, la lune dans la nuit.
    final debut = a.lever - 0.5, fin = a.coucher + 0.5;
    final soleil = a.heure > debut && a.heure < fin;
    final f = soleil ? (a.heure - debut) / (fin - debut) : ((a.heure + 24 - fin) % 24) / (24 - fin + debut);
    final o = Offset(l * (0.1 + 0.8 * f), h * (0.56 - 0.44 * sin(pi * f)));
    final bas = (1 - sin(pi * f)).clamp(0.0, 1.0);
    final teinte = soleil ? Color.lerp(const Color(0xFFFFF7D8), const Color(0xFFFFC27A), bas)! : const Color(0xFFF1EFDC);
    final r = h * (soleil ? 0.07 : 0.055);
    c.drawCircle(o, r * 7, Paint()..shader = RadialGradient(colors: [teinte.withValues(alpha: (soleil ? 0.55 : 0.22) * voile), teinte.withValues(alpha: 0)]).createShader(Rect.fromCircle(center: o, radius: r * 7)));
    c.drawCircle(o, r, _p(teinte.withValues(alpha: voile)));
    if (!soleil && voile > 0) {
      for (final (x, y, q) in [(-0.3, -0.2, 0.22), (0.25, 0.3, 0.3), (0.35, -0.35, 0.14)]) {
        c.drawCircle(o + Offset(x, y) * r, r * q, _p(const Color(0xFFCFCDB9).withValues(alpha: voile)));
      }
    }
  }

  void _nuages(Canvas c, Size s, Random g) {
    final h = s.height, n = switch (a.meteo) { 'ciel clair' || 'ciel étoilé' || 'chaleur écrasante' || 'froid mordant' => 2, 'vent froid' => 6, 'averses' => 8, 'brouillard' || 'vent de sable' => 0, 'nuages bas' => 11, _ => 13 };
    if (n == 0) return;
    final lourd = a.gris > 0.5;
    for (var i = 0; i < n; i++) {
      final o = Offset((i + g.nextDouble()) / n * s.width, h * (0.06 + g.nextDouble() * (lourd ? 0.2 : 0.3))), t = h * (0.09 + g.nextDouble() * 0.09) * (lourd ? 1.5 : 1);
      final clair = Color.lerp(_h.$2, Colors.white, 0.45 * a.jour)!, fonce = Color.lerp(_h.$1, _h.$2, 0.35)!;
      final corps = Path();
      for (var k = 0; k < 6; k++) {
        corps.addOval(Rect.fromCenter(center: o + Offset((k - 2.5) * t * 0.72, -sin(k * 1.25) * t * 0.35), width: t * (1.1 + g.nextDouble() * 0.7), height: t * (0.7 + g.nextDouble() * 0.5)));
      }
      c.drawPath(corps, _p(Color.lerp(clair, fonce, lourd ? 0.55 : 0.12)!.withValues(alpha: 0.5)));
      c.drawPath(corps.shift(Offset(-t * 0.1, -t * 0.12)), _p(clair.withValues(alpha: lourd ? 0.2 : 0.4)));
    }
  }

  void _brume(Canvas c, Size s, double y, double haut, {double? force}) {
    final f = force ?? (a.meteo == 'brouillard' ? 0.85 : 0.35), h = s.height, plein = _h.$2.withValues(alpha: f), vide = _h.$2.withValues(alpha: 0), m = y + haut / 4;
    // Deux dégradés simples : certains affichages rendent mal un dégradé à trois couleurs.
    for (final (haut, bas, c1, c2) in [(y - haut / 2, m, vide, plein), (m, y + haut, plein, vide)]) {
      final r = Rect.fromLTRB(0, h * haut, s.width, h * bas);
      c.drawRect(r, Paint()..shader = LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [c1, c2]).createShader(r));
    }
  }

  void _temps(Canvas c, Size s) {
    final h = s.height, g = Random(9);
    if (a.meteo == 'brouillard') {
      _brume(c, s, 0.5, 0.35);
      _brume(c, s, 0.8, 0.3, force: 0.55);
    }
    if (a.neige) {
      final fort = a.meteo == 'tempête de neige', q = Paint();
      for (var i = 0; i < (fort ? 420 : 190) * s.width / 900; i++) {
        final t = g.nextDouble(), o = Offset(g.nextDouble() * s.width, g.nextDouble() * h);
        q.color = Color.fromRGBO(250, 252, 255, 0.35 + 0.55 * t);
        if (fort) {
          c.drawLine(o, o + Offset(-h * (0.03 + t * 0.05), h * 0.02), q..strokeWidth = h * (0.006 + t * 0.006));
        } else {
          c.drawCircle(o, h * (0.004 + t * 0.009), q);
        }
      }
      if (fort) c.drawRect(Offset.zero & s, _p(const Color(0x55E8EEF4)));
    }
    if (a.meteo == 'vent de sable') {
      c.drawRect(Offset.zero & s, _p(Color.lerp(const Color(0x882A2018), const Color(0x99D9AF74), a.jour)!));
      final q = Paint()..color = const Color(0x44F6DDAE);
      for (var i = 0; i < 90; i++) {
        final o = Offset(g.nextDouble() * s.width, g.nextDouble() * h), d = h * (0.2 + g.nextDouble() * 0.6);
        c.drawLine(o, o + Offset(d, -d * 0.06), q..strokeWidth = h * (0.004 + g.nextDouble() * 0.01));
      }
    }
    if (a.meteo == 'chaleur écrasante') c.drawRect(Offset.zero & s, _p(const Color(0xFFFFC46B).withValues(alpha: 0.16 * a.jour)));
    if (a.meteo == 'orage') {
      var o = Offset(s.width * 0.24, h * 0.1);
      final eclair = Path()..moveTo(o.dx, o.dy);
      for (var i = 0; i < 7; i++) {
        o += Offset((g.nextDouble() - 0.42) * h * 0.14, h * 0.07);
        eclair.lineTo(o.dx, o.dy);
      }
      c.drawPath(eclair, Paint()
        ..color = const Color(0x66CFE0FF)
        ..style = PaintingStyle.stroke
        ..strokeWidth = h * 0.03
        ..maskFilter = MaskFilter.blur(BlurStyle.normal, h * 0.02));
      c.drawPath(eclair, Paint()
        ..color = const Color(0xFFF6F8FF)
        ..style = PaintingStyle.stroke
        ..strokeJoin = StrokeJoin.round
        ..strokeWidth = h * 0.009);
    }
    if (a.pluie) {
      final n = switch (a.meteo) { 'orage' || 'pluie battante' => 280, 'averses' => 110, _ => 150 }, q = Paint()
        ..color = const Color(0x55E6EEF5)
        ..strokeWidth = max(0.8, h * 0.004);
      for (var i = 0; i < n * s.width / 900; i++) {
        final o = Offset(g.nextDouble() * s.width, g.nextDouble() * h), d = h * (0.05 + g.nextDouble() * 0.05);
        c.drawLine(o, o + Offset(-d * 0.25, d), q);
      }
    }
  }

  // ------------------------------------------------------------------ les éléments

  void _sapin(Canvas c, Offset o, double t, Color q) {
    final p = Path();
    for (var i = 0; i < 4; i++) {
      final y = -t * (0.08 + i * 0.22), w = t * (0.24 - i * 0.045);
      p.addPolygon([o + Offset(-w, y), o + Offset(w, y), o + Offset(0, y - t * 0.34)], true);
    }
    c.drawPath(p, _p(q));
    c.drawRect(Rect.fromLTRB(o.dx - t * 0.02, o.dy - t * 0.1, o.dx + t * 0.02, o.dy + t * 0.02), _p(q));
  }

  void _feuillu(Canvas c, Offset o, double t, Color q, Color bois) {
    c.drawRect(Rect.fromLTRB(o.dx - t * 0.035, o.dy - t * 0.5, o.dx + t * 0.035, o.dy + t * 0.03), _p(bois));
    for (final (x, y, r) in [(-0.17, -0.55, 0.2), (0.17, -0.56, 0.19), (0.0, -0.78, 0.22), (0.02, -0.58, 0.22)]) {
      c.drawCircle(o + Offset(x, y) * t, r * t, _p(q));
    }
    c.drawCircle(o + Offset(-0.07, -0.82) * t, t * 0.12, _p(Color.lerp(q, _h.$2, 0.14)!));
  }

  void _acacia(Canvas c, Offset o, double t, Color q, Color bois) {
    final b = Paint()
      ..color = bois
      ..strokeCap = StrokeCap.round
      ..strokeWidth = t * 0.05;
    c.drawLine(o, o + Offset(t * 0.02, -t * 0.5), b);
    for (final x in [-0.3, -0.08, 0.3]) {
      c.drawLine(o + Offset(t * 0.02, -t * 0.48), o + Offset(x, -0.78) * t, b..strokeWidth = t * 0.03);
    }
    for (final (x, y, l) in [(-0.2, -0.78, 0.7), (0.25, -0.8, 0.66), (0.0, -0.88, 0.8)]) {
      c.drawOval(Rect.fromCenter(center: o + Offset(x, y) * t, width: l * t, height: t * 0.17), _p(q));
    }
  }

  void _palmier(Canvas c, Offset o, double t, Color q, Color bois, Random g) {
    final tete = o + Offset((g.nextDouble() - 0.5) * 0.3, -0.85) * t;
    c.drawPath(
        Path()
          ..moveTo(o.dx, o.dy)
          ..quadraticBezierTo(o.dx, o.dy - t * 0.5, tete.dx, tete.dy),
        Paint()
          ..color = bois
          ..style = PaintingStyle.stroke
          ..strokeWidth = t * 0.05);
    for (var i = 0; i < 8; i++) {
      final a = -pi * (i + 0.3) / 7.6, b = tete + Offset(cos(a) * 0.42, sin(a) * 0.2 + 0.1) * t, m = tete + Offset(cos(a) * 0.24, sin(a) * 0.3 - 0.06) * t;
      c.drawPath(
          Path()
            ..moveTo(tete.dx, tete.dy)
            ..quadraticBezierTo(m.dx, m.dy - t * 0.05, b.dx, b.dy)
            ..quadraticBezierTo(m.dx, m.dy + t * 0.07, tete.dx, tete.dy),
          _p(q));
    }
  }

  void _tronc(Canvas c, Size s, Offset o, double e, Color q) {
    c.drawPath(
        Path()
          ..moveTo(o.dx - e * 0.9, o.dy)
          ..quadraticBezierTo(o.dx - e * 0.3, o.dy - s.height * 0.3, o.dx - e * 0.35, -2)
          ..lineTo(o.dx + e * 0.35, -2)
          ..quadraticBezierTo(o.dx + e * 0.3, o.dy - s.height * 0.3, o.dx + e * 0.9, o.dy)
          ..close(),
        _p(q));
  }

  void _arbreMort(Canvas c, Offset o, double t, Color q, Random g) {
    void branche(Offset a, double angle, double l, double e, int n) {
      final b = a + Offset(cos(angle), sin(angle)) * l;
      c.drawLine(a, b, Paint()
        ..color = q
        ..strokeCap = StrokeCap.round
        ..strokeWidth = e);
      if (n == 0) return;
      branche(b, angle - 0.3 - g.nextDouble() * 0.5, l * 0.68, e * 0.6, n - 1);
      branche(b, angle + 0.3 + g.nextDouble() * 0.5, l * 0.68, e * 0.6, n - 1);
    }

    branche(o, -pi / 2 + (g.nextDouble() - 0.5) * 0.3, t * 0.4, t * 0.07, 4);
  }

  void _roseaux(Canvas c, Size s, Random g, Color tige, Color epi, {double bord = 1}) {
    final h = s.height;
    for (var x = 0.0; x < s.width; x += h * 0.05 * (0.5 + g.nextDouble())) {
      final f = x / s.width;
      if (bord < 1 && f > bord && f < 1 - bord) continue;
      final haut = h * (0.12 + g.nextDouble() * 0.2), b = Offset(x + (g.nextDouble() - 0.5) * h * 0.07, h - haut);
      c.drawLine(Offset(x, h), b, Paint()
        ..color = tige
        ..strokeWidth = max(1, h * 0.009));
      if (g.nextBool()) c.drawRRect(RRect.fromRectAndRadius(Rect.fromCenter(center: b, width: h * 0.018, height: h * 0.06), Radius.circular(h * 0.01)), _p(epi));
    }
  }

  void _pierres(Canvas c, Size s, Random g, double x, double y, Color clair, Color fonce) {
    final h = s.height;
    for (var i = 0; i < 5; i++) {
      final t = h * (0.16 + g.nextDouble() * 0.12), o = Offset(x + (i - 2) * h * 0.17, y + (i - 2).abs() * h * 0.015), e = h * 0.035;
      c.drawPath(Path()..addPolygon([o + Offset(-e, 0), o + Offset(-e * 0.8, -t), o + Offset(e * 0.5, -t * 1.05), o + Offset(e, 0)], true), _p(clair));
      c.drawPath(Path()..addPolygon([o + Offset(e * 0.15, 0), o + Offset(e * 0.1, -t * 1.03), o + Offset(e * 0.5, -t * 1.05), o + Offset(e, 0)], true), _p(fonce));
    }
    c.drawRect(Rect.fromLTRB(x - h * 0.2, y - h * 0.24, x + h * 0.03, y - h * 0.205), _p(clair));
  }

  void _dune(Canvas c, Size s, Random g, double y, Color clair, Color fonce) {
    final h = s.height;
    final cr = _crete(s, g, y, 0.16, pas: 1.4);
    c.drawPath(_sol(s, cr), _p(clair));
    for (var i = 8; i < cr.length - 8; i++) {
      if (cr[i].dy <= cr[i - 1].dy && cr[i].dy < cr[i + 1].dy) {
        final o = cr[i];
        final bout = min(cr.length - 1, i + (h * 0.14).round());
        c.drawPath(
            Path()
              ..moveTo(o.dx, o.dy)
              ..quadraticBezierTo(o.dx + h * 0.1, o.dy + h * 0.16, o.dx - h * 0.2, o.dy + h * 0.34)
              ..lineTo(cr[bout].dx, o.dy + h * 0.4)
              ..lineTo(cr[bout].dx, cr[bout].dy)
              ..addPolygon(cr.sublist(i, bout + 1), false)
              ..close(),
            _p(fonce.withValues(alpha: 0.28)));
      }
    }
  }

  void _rocher(Canvas c, Offset o, double t, Color clair, Color fonce) {
    c.drawPath(Path()..addPolygon([for (final (x, y) in [(-0.9, 0.05), (-0.75, -0.55), (-0.3, -0.62), (-0.2, -1.0), (0.4, -0.95), (0.5, -0.4), (0.9, -0.3), (1.05, 0.05)]) o + Offset(x, y) * t], true), _p(clair));
    c.drawPath(Path()..addPolygon([for (final (x, y) in [(0.1, -0.98), (0.4, -0.95), (0.5, -0.4), (0.9, -0.3), (1.05, 0.05), (0.2, 0.05)]) o + Offset(x, y) * t], true), _p(fonce));
  }

  void _barque(Canvas c, Offset o, double t, Color bois, Color? voile) {
    c.drawPath(
        Path()
          ..moveTo(o.dx - t * 0.6, o.dy - t * 0.14)
          ..quadraticBezierTo(o.dx, o.dy + t * 0.22, o.dx + t * 0.6, o.dy - t * 0.14)
          ..quadraticBezierTo(o.dx, o.dy - t * 0.02, o.dx - t * 0.6, o.dy - t * 0.14),
        _p(bois));
    if (voile == null) return;
    c.drawRect(Rect.fromLTRB(o.dx - t * 0.02, o.dy - t * 1.25, o.dx + t * 0.02, o.dy), _p(bois));
    c.drawPath(
        Path()
          ..moveTo(o.dx + t * 0.04, o.dy - t * 1.15)
          ..quadraticBezierTo(o.dx + t * 0.6, o.dy - t * 0.7, o.dx + t * 0.45, o.dy - t * 0.2)
          ..lineTo(o.dx + t * 0.04, o.dy - t * 0.2)
          ..close(),
        _p(voile));
    c.drawPath(Path()..addPolygon([o + Offset(-t * 0.04, -t * 1.05), o + Offset(-t * 0.42, -t * 0.2), o + Offset(-t * 0.04, -t * 0.2)], true), _p(Color.lerp(voile, Colors.black, 0.14)!));
  }

  /// La lumière des fenêtres, dès que le jour baisse.
  Color get _fenetre => Color.lerp(const Color(0xFF3A2E2A), const Color(0xFFFFC866), (1.2 - a.jour + a.gris * 0.3).clamp(0.0, 1.0))!;

  void _lueur(Canvas c, Offset o, double r) {
    if (a.jour > 0.6) return;
    c.drawCircle(o, r, Paint()..shader = RadialGradient(colors: [Color.fromRGBO(255, 190, 90, 0.4 * (1 - a.jour)), const Color(0x00FFBE5A)]).createShader(Rect.fromCircle(center: o, radius: r)));
  }

  void _maisons(Canvas c, Size s, Random g, double y, double haut, double dense, double x0, double x1, {int tours = 0, double espace = 1}) {
    final h = s.height;
    const toits = [0xFFA8503A, 0xFF8E4331, 0xFF7C5240, 0xFF6B5A4E, 0xFF9B6238];
    const murs = [0xFFE6D6B8, 0xFFD9C4A0, 0xFFCDB592, 0xFFE9DEC8];
    for (var rang = dense > 0.25 ? 1 : 0; rang >= 0; rang--) {
      final loin = 0.16 + rang * 0.2, base = h * (y - rang * 0.1);
      for (var x = x0; x < x1; x += h * 0.19 * espace * (0.7 + g.nextDouble() * 0.7)) {
        final l = h * (0.14 + g.nextDouble() * 0.08), m = h * haut * (0.4 + g.nextDouble() * 0.3), t = h * haut * 0.42;
        final r = Rect.fromLTRB(x, base - m, x + l, base + h * 0.03);
        final mur = _teinte(murs[g.nextInt(murs.length)], loin), toit = _teinte(toits[g.nextInt(toits.length)], loin);
        c.drawRect(r, _p(mur));
        c.drawRect(Rect.fromLTRB(r.left + l * 0.66, r.top, r.right, r.bottom), _p(Color.lerp(mur, Colors.black, 0.14)!));
        c.drawPath(Path()..addPolygon([Offset(r.left - l * 0.1, r.top), Offset(r.left + l * 0.5, r.top - t), Offset(r.right + l * 0.1, r.top)], true), _p(toit));
        c.drawPath(Path()..addPolygon([Offset(r.left + l * 0.66, r.top), Offset(r.left + l * 0.5, r.top - t), Offset(r.right + l * 0.1, r.top)], true), _p(Color.lerp(toit, Colors.black, 0.2)!));
        if (g.nextBool()) c.drawRect(Rect.fromLTRB(r.left + l * 0.2, r.top - t * 0.85, r.left + l * 0.3, r.top - t * 0.3), _p(Color.lerp(mur, Colors.black, 0.3)!));
        for (var k = 0; k < 4; k++) {
          if (g.nextDouble() < 0.35) continue;
          final o = Offset(r.left + l * (k.isEven ? 0.26 : 0.6), r.top + m * (k < 2 ? 0.25 : 0.62));
          c.drawRect(Rect.fromCenter(center: o, width: l * 0.13, height: m * 0.17), _p(Color.lerp(_fenetre, _h.$2, rang * 0.15)!));
          _lueur(c, o, h * 0.06);
        }
      }
      if (rang == 0) {
        for (var i = 0; i < tours; i++) {
          final x = x0 + (x1 - x0) * (i + 0.3 + g.nextDouble() * 0.4) / tours, m = h * haut * (1.05 + g.nextDouble() * 0.45), l = h * 0.085;
          _tour(c, Rect.fromLTRB(x, base - m, x + l, base + h * 0.03), loin + 0.05, pointu: true);
        }
      }
    }
  }

  void _tour(Canvas c, Rect r, double loin, {bool pointu = false, int pierre = 0xFFB7A68C, int ardoise = 0xFF51566B}) {
    final l = r.width, mur = _teinte(pierre, loin);
    c.drawRect(r, _p(mur));
    c.drawRect(Rect.fromLTRB(r.left + l * 0.62, r.top, r.right, r.bottom), _p(Color.lerp(mur, Colors.black, 0.2)!));
    if (pointu) {
      final t = _teinte(ardoise, loin);
      c.drawPath(Path()..addPolygon([Offset(r.left - l * 0.18, r.top), Offset(r.center.dx, r.top - l * 1.9), Offset(r.right + l * 0.18, r.top)], true), _p(t));
      c.drawPath(Path()..addPolygon([Offset(r.left + l * 0.62, r.top), Offset(r.center.dx, r.top - l * 1.9), Offset(r.right + l * 0.18, r.top)], true), _p(Color.lerp(t, Colors.black, 0.25)!));
    } else {
      c.drawRect(Rect.fromLTRB(r.left - l * 0.1, r.top - l * 0.12, r.right + l * 0.1, r.top), _p(mur));
      for (var i = 0; i < 4; i++) {
        c.drawRect(Rect.fromLTWH(r.left - l * 0.1 + i * l * 0.33, r.top - l * 0.32, l * 0.2, l * 0.22), _p(mur));
      }
    }
    final o = Offset(r.center.dx, r.top + l * 0.7);
    c.drawRRect(RRect.fromRectAndCorners(Rect.fromCenter(center: o, width: l * 0.2, height: l * 0.42), topLeft: Radius.circular(l * 0.1), topRight: Radius.circular(l * 0.1)), _p(_fenetre));
    _lueur(c, o, l * 0.9);
  }

  void _rempart(Canvas c, Size s, double y, double haut, Color clair, Color fonce) {
    final h = s.height, r = Rect.fromLTRB(-2, h * (y - haut), s.width + 2, h * (y + 0.14));
    c.drawRect(r, _p(clair));
    for (var x = 0.0; x < s.width; x += h * 0.055) {
      c.drawRect(Rect.fromLTWH(x, r.top - h * 0.03, h * 0.032, h * 0.032), _p(clair));
    }
    final trait = Paint()
      ..color = fonce.withValues(alpha: 0.35)
      ..strokeWidth = max(0.7, h * 0.004);
    for (var i = 1; i < 5; i++) {
      final yy = r.top + r.height * i / 5;
      c.drawLine(Offset(0, yy), Offset(s.width, yy), trait);
      for (var x = (i.isEven ? 0.0 : h * 0.05); x < s.width; x += h * 0.1) {
        c.drawLine(Offset(x, yy), Offset(x, yy - r.height / 5), trait);
      }
    }
  }

  void _chateau(Canvas c, Offset o, double t, Random g) {
    void tour(double x, double l, double haut, {bool pointu = false}) => _tour(c, Rect.fromLTRB(o.dx + (x - l / 2) * t, o.dy - haut * t, o.dx + (x + l / 2) * t, o.dy + t * 0.12), 0.18, pointu: pointu, pierre: 0xFF8D8A88, ardoise: 0xFF4A4250);
    tour(-0.02, 0.26, 0.92, pointu: true);
    tour(0.3, 0.16, 0.74, pointu: true);
    final mur = _teinte(0xFF7E7B7A, 0.16);
    c.drawRect(Rect.fromLTRB(o.dx - 0.72 * t, o.dy - 0.34 * t, o.dx + 0.72 * t, o.dy + 0.14 * t), _p(mur));
    for (var x = -0.72; x < 0.7; x += 0.1) {
      c.drawRect(Rect.fromLTWH(o.dx + x * t, o.dy - 0.39 * t, 0.055 * t, 0.06 * t), _p(mur));
    }
    tour(-0.72, 0.2, 0.52);
    tour(0.72, 0.2, 0.56);
    final porte = Rect.fromLTRB(o.dx - 0.12 * t, o.dy - 0.2 * t, o.dx + 0.12 * t, o.dy + 0.14 * t);
    c.drawRRect(RRect.fromRectAndCorners(porte, topLeft: Radius.circular(0.12 * t), topRight: Radius.circular(0.12 * t)), _p(_teinte(0xFF2A211D, 0.05)));
  }

  void _ruine(Canvas c, Offset o, double t, Random g) {
    final mur = _teinte(0xFF7B766D, 0.14), ombre = _teinte(0xFF4A4644, 0.14);
    for (final (x, l, m) in [(-0.95, 0.16, 0.55), (-0.5, 0.18, 0.95), (0.5, 0.18, 0.85), (0.95, 0.16, 0.4)]) {
      c.drawPath(Path()..addPolygon([for (final (a, b) in [(-0.5, 0.1), (-0.5, -m), (-0.2, -m - 0.07), (0.1, -m + 0.05), (0.5, -m - 0.02), (0.5, 0.1)]) o + Offset(x + a * l, b) * t], true), _p(mur));
      c.drawRect(Rect.fromLTRB(o.dx + (x + l * 0.15) * t, o.dy + (-m + 0.05) * t, o.dx + (x + l * 0.5) * t, o.dy + 0.1 * t), _p(ombre));
    }
    c.drawPath(
        Path()
          ..fillType = PathFillType.evenOdd
          ..addRect(Rect.fromLTRB(o.dx - 0.45 * t, o.dy - 0.66 * t, o.dx + 0.45 * t, o.dy + 0.1 * t))
          ..addRRect(RRect.fromRectAndCorners(Rect.fromLTRB(o.dx - 0.26 * t, o.dy - 0.48 * t, o.dx + 0.26 * t, o.dy + 0.1 * t), topLeft: Radius.circular(0.26 * t), topRight: Radius.circular(0.26 * t))),
        _p(mur));
    final porte = Rect.fromLTRB(o.dx - 0.26 * t, o.dy - 0.48 * t, o.dx + 0.26 * t, o.dy + 0.1 * t);
    c.drawRRect(RRect.fromRectAndCorners(porte, topLeft: Radius.circular(0.26 * t), topRight: Radius.circular(0.26 * t)),
        Paint()..shader = const RadialGradient(center: Alignment(0, 0.7), radius: 0.9, colors: [Color(0xFF7A3F17), Color(0xFF0D0908)]).createShader(porte));
  }

  void _borne(Canvas c, Offset o, double t, Color clair, Color fonce) {
    c.drawPath(
        Path()
          ..moveTo(o.dx - t * 0.18, o.dy)
          ..lineTo(o.dx - t * 0.16, o.dy - t * 0.75)
          ..quadraticBezierTo(o.dx, o.dy - t * 1.05, o.dx + t * 0.16, o.dy - t * 0.75)
          ..lineTo(o.dx + t * 0.18, o.dy)
          ..close(),
        _p(clair));
    c.drawLine(o + Offset(0, -t * 0.75), o + Offset(0, -t * 0.35), Paint()
      ..color = fonce
      ..strokeWidth = t * 0.05);
    c.drawLine(o + Offset(-t * 0.08, -t * 0.62), o + Offset(t * 0.08, -t * 0.62), Paint()
      ..color = fonce
      ..strokeWidth = t * 0.05);
  }

  /// Un couloir voûté, éclairé par deux torches.
  void _souterrain(Canvas c, Size s) {
    final h = s.height, l = s.width, o = Offset(l * 0.5, h * 0.56), g = Random(a.graine + 3);
    c.drawRect(Offset.zero & s, _p(const Color(0xFF1B130E)));
    final e = max(l / h * 0.5, 0.9);
    Path arche(double k) {
      final w = h * e * k * 0.98, m = h * 0.62 * k, pied = o.dy + h * 0.46 * k;
      return Path()
        ..moveTo(o.dx - w, pied)
        ..lineTo(o.dx - w, o.dy - m * 0.2)
        ..quadraticBezierTo(o.dx - w * 0.82, o.dy - m, o.dx, o.dy - m * 1.08)
        ..quadraticBezierTo(o.dx + w * 0.82, o.dy - m, o.dx + w, o.dy - m * 0.2)
        ..lineTo(o.dx + w, pied)
        ..close();
    }

    const ks = [1.25, 0.86, 0.58, 0.38, 0.24, 0.14];
    for (var i = 0; i < ks.length; i++) {
      final f = i / (ks.length - 1);
      c.drawPath(arche(ks[i]), _p(Color.lerp(const Color(0xFF5A4534), const Color(0xFF0C0807), pow(f, 0.7).toDouble())!));
      if (i < ks.length - 1) c.drawPath(arche(ks[i] * 0.93), _p(Color.lerp(const Color(0xFF3B2C21), const Color(0xFF090606), pow(f, 0.7).toDouble())!));
    }
    // Les dalles, qui fuient vers le fond.
    c.save();
    c.clipPath(Path()..addPolygon([Offset(o.dx - h * e * 1.25, h * 1.2), Offset(o.dx - h * e * 0.14, o.dy + h * 0.064), Offset(o.dx + h * e * 0.14, o.dy + h * 0.064), Offset(o.dx + h * e * 1.25, h * 1.2)], true));
    c.drawRect(Rect.fromLTRB(0, o.dy, l, h), Paint()..shader = LinearGradient(begin: Alignment.bottomCenter, end: Alignment.topCenter, colors: const [Color(0xFF6B5340), Color(0xFF140D0A)]).createShader(Rect.fromLTRB(0, o.dy, l, h)));
    final joint = Paint()
      ..color = const Color(0x88120B07)
      ..strokeWidth = max(1, h * 0.007);
    for (var i = -7; i <= 7; i++) {
      c.drawLine(o + Offset(0, h * 0.02), Offset(o.dx + i * h * e * 0.3, h * 1.25), joint);
    }
    for (var k = 0.14; k < 1.3; k *= 1.3) {
      c.drawLine(Offset(0, o.dy + h * 0.46 * k), Offset(l, o.dy + h * 0.46 * k), joint);
    }
    c.restore();
    // Les pierres des murs.
    for (var i = 0; i < 70; i++) {
      final cote = i.isEven ? -1 : 1, k = 0.3 + g.nextDouble() * 0.95, y = (g.nextDouble() - 0.35) * 0.6;
      final x = o.dx + cote * h * e * k * 0.97;
      c.drawLine(Offset(x, o.dy + y * h * k), Offset(x + cote * h * 0.09 * k, o.dy + y * h * k * 1.08), Paint()
        ..color = const Color(0x55140C08)
        ..strokeWidth = max(0.8, h * 0.008 * k));
    }
    for (final cote in const [-1, 1]) {
      _torche(c, Offset(o.dx + cote * h * e * 0.66, o.dy - h * 0.1), h * 0.2, h);
    }
    final fond = Offset.zero & s;
    c.drawRect(fond, Paint()..shader = const RadialGradient(radius: 1.3, colors: [Color(0x00000000), Color(0x90000000)]).createShader(fond));
  }

  void _torche(Canvas c, Offset o, double t, double h) {
    final r = h * 0.75;
    for (final (k, q) in [(1.0, 0x55E0701C), (0.45, 0x77FFA63E)]) {
      c.drawCircle(o, r * k, Paint()..shader = RadialGradient(colors: [Color(q), Color(q & 0xFFFFFF)]).createShader(Rect.fromCircle(center: o, radius: r * k)));
    }
    c.drawPath(Path()..addPolygon([o + Offset(-t * 0.1, t * 0.05), o + Offset(t * 0.1, t * 0.05), o + Offset(t * 0.04, t * 0.9), o + Offset(-t * 0.04, t * 0.9)], true), _p(const Color(0xFF3A2416)));
    for (final (k, q) in [(1.0, 0xFFE8641B), (0.7, 0xFFFFA632), (0.4, 0xFFFFE9A6)]) {
      c.drawPath(
          Path()
            ..moveTo(o.dx - t * 0.2 * k, o.dy)
            ..quadraticBezierTo(o.dx - t * 0.26 * k, o.dy - t * 0.4 * k, o.dx + t * 0.02, o.dy - t * 0.85 * k)
            ..quadraticBezierTo(o.dx + t * 0.3 * k, o.dy - t * 0.35 * k, o.dx + t * 0.2 * k, o.dy)
            ..quadraticBezierTo(o.dx, o.dy + t * 0.16 * k, o.dx - t * 0.2 * k, o.dy),
          _p(Color(q)));
    }
  }

  @override
  bool shouldRepaint(PeintreDecor o) => o.a != a;
}
