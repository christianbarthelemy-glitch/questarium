// Les dessins de la carte : montagnes, arbres, villes… tracés à la plume sur le terrain.
// `u` est la longueur, à l'écran, d'une unité de la carte (qui en compte cent de côté).
import 'dart:math';

import 'package:material_ui/material_ui.dart';

const encre = Color(0xFF3B2A1C);

Paint _plein(int c) => Paint()..color = Color(c);
Paint _trait(double l, [Color c = encre]) => Paint()
  ..color = c
  ..style = PaintingStyle.stroke
  ..strokeWidth = l
  ..strokeJoin = StrokeJoin.round
  ..strokeCap = StrokeCap.round;

void dessinerSigne(Canvas c, String dessin, Offset o, double taille, double u) {
  final t = taille * u;
  Path forme(List<(double, double)> p, {bool ferme = true}) =>
      Path()..addPolygon([for (final (x, y) in p) o + Offset(x, y) * t], ferme);
  final fin = max(0.5, u * 0.14);
  c.drawOval(Rect.fromCenter(center: o + Offset(0.3, 0.1) * t, width: switch (dessin) { 'montagne' => 6.6, 'colline' => 0, 'sapin' || 'feuillu' => 2.2, _ => 0 } * t, height: 0.8 * t),
      Paint()..color = const Color(0x33301E10));
  switch (dessin) {
    case 'montagne':
      // Le versant à l'ombre, la neige, puis le contour. L'abscisse du sommet varie d'une montagne à l'autre.
      final s = sin(o.dx * 3.1 + o.dy) * 0.5;
      final contour = forme([(-3.2, 0.2), (-1.9, -1.7), (-1.3, -2.0), (s, -4.4), (0.9 + s, -2.9), (1.5, -2.4), (3.2, 0.2)]);
      c.drawPath(contour, _plein(0xFFB9A58A));
      c.drawPath(forme([(s, -4.4), (0.9 + s, -2.9), (1.5, -2.4), (3.2, 0.2), (0.4, 0.2), (0.7 + s, -1.4), (0.1 + s, -2.3)]), _plein(0xFF87725A));
      c.drawPath(forme([(s, -4.4), (0.75 + s, -3.15), (0.35 + s, -2.95), (0.05 + s, -3.3), (-0.4 + s * 0.8, -2.9), (-0.75 + s * 0.6, -3.3)]), _plein(0xFFF6F3EC));
      c.drawPath(contour, _trait(fin * 1.3));
      c.drawPath(forme([(0.1 + s, -2.3), (0.7 + s, -1.4), (0.4, -0.3)], ferme: false), _trait(fin * 0.8));
      c.drawPath(forme([(1.7, -1.4), (1.9, -0.5)], ferme: false), _trait(fin * 0.8));
    case 'colline':
      final p = Path()
        ..moveTo(o.dx - 2.6 * t, o.dy + 0.2 * t)
        ..quadraticBezierTo(o.dx - 0.6 * t, o.dy - 3.6 * t, o.dx + 2.6 * t, o.dy + 0.2 * t);
      c.drawPath(p, _plein(0xFFB7AE79));
      c.drawPath(p, _trait(fin));
      for (final x in [0.7, 1.3]) {
        c.drawLine(o + Offset(x, -1.2 + x * 0.3) * t, o + Offset(x + 0.35, -0.4 + x * 0.1) * t, _trait(fin * 0.8));
      }
    case 'sapin':
      c.drawLine(o, o + Offset(0, -0.8) * t, _trait(fin * 1.6));
      final p = forme([(0, -3.4), (0.7, -2.2), (0.4, -2.2), (1.1, -0.6), (-1.1, -0.6), (-0.4, -2.2), (-0.7, -2.2)]);
      c.drawPath(p, _plein(0xFF4F6B46));
      c.drawPath(forme([(0, -3.4), (0.7, -2.2), (0.4, -2.2), (1.1, -0.6), (0.1, -0.6)]), _plein(0xFF3B5437));
      c.drawPath(p, _trait(fin * 0.8));
    case 'feuillu':
      c.drawLine(o, o + Offset(0, -1) * t, _trait(fin * 1.8));
      final p = Path.combine(
          PathOperation.union,
          Path()..addOval(Rect.fromCircle(center: o + Offset(-0.45, -1.5) * t, radius: 0.85 * t)),
          Path()
            ..addOval(Rect.fromCircle(center: o + Offset(0.5, -1.45) * t, radius: 0.8 * t))
            ..addOval(Rect.fromCircle(center: o + Offset(0.05, -2.15) * t, radius: 0.85 * t)));
      c.drawPath(p, _plein(0xFF6F8A4B));
      c.drawCircle(o + Offset(-0.25, -2.2) * t, 0.45 * t, _plein(0xFF89A35C));
      c.drawPath(p, _trait(fin * 0.8));
    case 'palmier':
      c.drawPath(
          Path()
            ..moveTo(o.dx, o.dy)
            ..quadraticBezierTo(o.dx + 0.1 * t, o.dy - 1.4 * t, o.dx + 0.5 * t, o.dy - 2.4 * t),
          _trait(fin * 1.8, const Color(0xFF6B4A33)));
      for (final (x, y) in [(-1.1, -2.1), (-0.8, -3.0), (0.2, -3.5), (1.3, -3.1), (1.9, -2.2)]) {
        c.drawPath(
            Path()
              ..moveTo(o.dx + 0.5 * t, o.dy - 2.4 * t)
              ..quadraticBezierTo(o.dx + (0.5 + x) / 2 * t, o.dy + (y - 0.9) * t, o.dx + x * t, o.dy + y * t)
              ..quadraticBezierTo(o.dx + (0.5 + x) / 2 * t, o.dy + (y - 0.2) * t, o.dx + 0.5 * t, o.dy - 2.4 * t),
            _plein(0xFF5C8246));
      }
    case 'acacia':
      c.drawPath(forme([(0, 0), (0, -1.3), (-0.7, -2.0), (0, -1.3), (0.8, -2.0)], ferme: false), _trait(fin * 1.4, const Color(0xFF5A4030)));
      final haut = Rect.fromCenter(center: o + Offset(0, -2.2) * t, width: 3.2 * t, height: 0.95 * t);
      c.drawOval(haut, _plein(0xFF8A934A));
      c.drawOval(haut, _trait(fin * 0.8));
    case 'cactus':
      final p = forme([(-0.9, -1.1), (-0.9, -0.7), (0, -0.7)], ferme: false)
        ..addPolygon([o, o + Offset(0, -2) * t], false)
        ..addPolygon([o + Offset(0, -1) * t, o + Offset(0.8, -1) * t, o + Offset(0.8, -1.6) * t], false);
      c.drawPath(p, _trait(0.62 * t));
      c.drawPath(p, _trait(0.4 * t, const Color(0xFF6E8C55)));
    case 'herbe':
      final p = _trait(fin, const Color(0xFF7F8447));
      for (final x in [-0.5, 0.0, 0.5]) {
        c.drawLine(o + Offset(x * 0.5, 0) * t, o + Offset(x * 1.3, -0.9) * t, p);
      }
    case 'neige':
      final p = _trait(fin, const Color(0xFF8FA6B5));
      for (var i = 0; i < 3; i++) {
        final v = Offset(cos(i * pi / 3), sin(i * pi / 3)) * 0.6 * t;
        c.drawLine(o - v, o + v, p);
      }
    case 'roseaux':
      final p = _trait(fin, const Color(0xFF55633A));
      for (final (x, h) in [(-0.7, 1.1), (-0.2, 1.6), (0.3, 1.3), (0.8, 0.9)]) {
        c.drawLine(o + Offset(x * 0.7, 0) * t, o + Offset(x, -h) * t, p);
      }
      c.drawLine(o + Offset(-1.1, 0.15) * t, o + Offset(1.1, 0.15) * t, _trait(fin * 0.8, const Color(0xFF5F8792)));
    case 'bruyere':
      final p = _trait(fin, const Color(0xFF7A5B63));
      for (final x in [-0.6, 0.0, 0.6]) {
        c.drawLine(o + Offset(x * 0.4, 0) * t, o + Offset(x, -0.8) * t, p);
      }
    case 'vague':
      final p = Path()..moveTo(o.dx - 1.6 * t, o.dy);
      for (var i = 0; i < 2; i++) {
        p
          ..relativeQuadraticBezierTo(0.4 * t, -0.8 * t, 0.8 * t, 0)
          ..relativeQuadraticBezierTo(0.4 * t, 0.8 * t, 0.8 * t, 0);
      }
      c.drawPath(p, _trait(fin, const Color(0xAA3F6378)));
  }
}

/// Le signe d'un lieu. `r` est sa demi-largeur à l'écran.
void dessinerLieu(Canvas c, String genre, String sorte, Offset o, double r, {required bool visite}) {
  final fin = max(1.0, r * 0.09);
  final mur = _plein(visite ? 0xFFE9DCC0 : 0xFFCFC1A3), toit = _plein(visite ? 0xFFA9472F : 0xFF9A8468), noir = _plein(0xFF33241A);
  Path forme(List<(double, double)> p) => Path()..addPolygon([for (final (x, y) in p) o + Offset(x, y) * r], true);
  void pose(Path p, Paint q) {
    c.drawPath(p, q);
    c.drawPath(p, _trait(fin));
  }

  void maison(double x, double y, double l) {
    pose(forme([(x - l, y), (x - l, y - l), (x + l, y - l), (x + l, y)]), mur);
    pose(forme([(x - l * 1.25, y - l * 0.9), (x, y - l * 2.1), (x + l * 1.25, y - l * 0.9)]), toit);
    c.drawRect(Rect.fromLTRB(o.dx + (x - l * 0.25) * r, o.dy + (y - l * 0.6) * r, o.dx + (x + l * 0.25) * r, o.dy + y * r), noir);
  }

  void tour(double x, double haut, double l, {bool pointue = false}) {
    pose(forme([(x - l, 0.7), (x - l, -haut), (x + l, -haut), (x + l, 0.7)]), mur);
    if (pointue) {
      pose(forme([(x - l * 1.3, -haut), (x, -haut - l * 2.6), (x + l * 1.3, -haut)]), toit);
    } else {
      for (final k in [-0.8, 0.0, 0.8]) {
        pose(forme([(x + (k - 0.25) * l, -haut), (x + (k - 0.25) * l, -haut - l * 0.5), (x + (k + 0.25) * l, -haut - l * 0.5), (x + (k + 0.25) * l, -haut)]), mur);
      }
    }
  }

  c.drawOval(Rect.fromCenter(center: o + Offset(0, r * 0.72), width: r * 2.3, height: r * 0.6), Paint()..color = const Color(0x55301E10));
  final s = sorte.toLowerCase();
  bool parle(String mots) => RegExp(mots).hasMatch(s);
  switch (genre) {
    case 'ville':
      tour(-0.75, 0.55, 0.26, pointue: true);
      tour(0.75, 0.55, 0.26, pointue: true);
      tour(0, 0.95, 0.32, pointue: true);
      pose(forme([(-0.75, 0.75), (-0.75, 0.05), (0.75, 0.05), (0.75, 0.75)]), mur);
      c.drawArc(Rect.fromCenter(center: o + Offset(0, r * 0.75), width: r * 0.5, height: r * 0.95), pi, pi, true, noir);
    case 'village':
      maison(-0.5, 0.35, 0.38);
      maison(0.55, 0.3, 0.34);
      maison(0.05, 0.75, 0.42);
    case 'donjon':
      if (parle('grotte|caverne|mine|terrier|gouffre|souterrain')) {
        pose(
            Path()
              ..moveTo(o.dx - r * 1.1, o.dy + r * 0.75)
              ..quadraticBezierTo(o.dx - r * 0.9, o.dy - r, o.dx, o.dy - r)
              ..quadraticBezierTo(o.dx + r * 0.9, o.dy - r, o.dx + r * 1.1, o.dy + r * 0.75)
              ..close(),
            _plein(0xFF97856C));
        c.drawArc(Rect.fromCenter(center: o + Offset(0, r * 0.75), width: r * 1.1, height: r * 1.9), pi, pi, true, noir);
      } else if (parle('tombe|crypte|temple|sanctuaire|tombeau|mausol')) {
        pose(forme([(-1, 0.75), (-1, 0.5), (1, 0.5), (1, 0.75)]), mur);
        for (final x in [-0.7, -0.23, 0.23, 0.7]) {
          pose(forme([(x - 0.12, 0.5), (x - 0.12, -0.35), (x + 0.12, -0.35), (x + 0.12, 0.5)]), mur);
        }
        pose(forme([(-1.05, -0.35), (0, -1), (1.05, -0.35)]), toit);
      } else {
        // Ruines : deux tours inégales et un mur écroulé.
        tour(-0.6, 0.85, 0.32);
        pose(forme([(-0.28, 0.7), (-0.28, -0.1), (0.05, -0.25), (0.2, 0.15), (0.5, 0.05), (0.5, 0.7)]), mur);
        pose(forme([(0.5, 0.7), (0.5, -0.45), (0.7, -0.2), (0.85, -0.5), (1.05, -0.1), (1.05, 0.7)]), mur);
        c.drawArc(Rect.fromCenter(center: o + Offset(r * 0.1, r * 0.7), width: r * 0.4, height: r * 0.8), pi, pi, true, noir);
      }
    case 'frontiere':
      c.drawLine(o + Offset(0, r * 0.75), o + Offset(0, -r), _trait(fin * 2.4));
      pose(forme([(-0.15, -0.85), (0.75, -0.85), (1.05, -0.6), (0.75, -0.35), (-0.15, -0.35)]), mur);
      pose(forme([(0.15, -0.2), (-0.7, -0.2), (-1, 0.03), (-0.7, 0.26), (0.15, 0.26)]), mur);
    default:
      // Lieu sauvage : un feu de camp devant une tente.
      pose(forme([(-1, 0.7), (-0.2, -0.75), (0.7, 0.7)]), mur);
      pose(forme([(-0.45, 0.7), (-0.2, -0.15), (0.1, 0.7)]), noir);
      c.drawLine(o + Offset(-0.2, -0.75) * r, o + Offset(-0.2, -1.05) * r, _trait(fin));
  }
}

/// Rose des vents.
void dessinerRose(Canvas c, Offset o, double r) {
  c.drawCircle(o, r * 0.72, _trait(r * 0.05));
  for (var i = 0; i < 8; i++) {
    final a = i * pi / 4 - pi / 2, l = i.isEven ? r : r * 0.6;
    final pointe = o + Offset(cos(a), sin(a)) * l;
    for (final cote in [-1, 1]) {
      final b = a + cote * pi / 8;
      final p = Path()..addPolygon([o, o + Offset(cos(b), sin(b)) * r * 0.22, pointe], true);
      c.drawPath(p, _plein(cote < 0 ? 0xFFEFE3C8 : 0xFF6B4A33));
      c.drawPath(p, _trait(r * 0.03));
    }
  }
  final n = TextPainter(text: TextSpan(text: 'N', style: TextStyle(color: encre, fontSize: r * 0.55, fontWeight: FontWeight.bold, fontFamily: 'serif')), textDirection: TextDirection.ltr)..layout();
  n.paint(c, o + Offset(-n.width / 2, -r - n.height));
}
