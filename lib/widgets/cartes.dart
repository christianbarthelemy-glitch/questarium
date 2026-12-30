// La carte de la contrée et le plan du donjon, dessinés d'après le noyau.
import 'dart:math';

import 'package:material_ui/material_ui.dart';

import '../jeu.dart';

void _ecrire(Canvas c, String s, Offset centre, TextStyle style, {double max = 110, Color? fond}) {
  final p = TextPainter(text: TextSpan(text: s, style: style), textAlign: TextAlign.center, textDirection: TextDirection.ltr, maxLines: 2, ellipsis: '…')
    ..layout(maxWidth: max);
  final o = centre - Offset(p.width / 2, p.height / 2);
  if (fond != null) c.drawRRect(RRect.fromRectAndRadius((o & p.size).inflate(2), const Radius.circular(3)), Paint()..color = fond);
  p.paint(c, o);
}

class CarteContree extends StatelessWidget {
  const CarteContree({super.key, required this.carte});
  final Json carte;
  @override
  Widget build(BuildContext context) => AspectRatio(
        aspectRatio: 1,
        child: Semantics(
          label: 'Carte de la contrée ${carte['contree']}',
          child: CustomPaint(painter: _PeintreContree(carte, Theme.of(context).colorScheme)),
        ),
      );
}

class _PeintreContree extends CustomPainter {
  _PeintreContree(this.carte, this.s);
  final Json carte;
  final ColorScheme s;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRRect(RRect.fromRectAndRadius(Offset.zero & size, const Radius.circular(8)), Paint()..color = s.surfaceContainerHighest);
    const marge = 40.0;
    Offset pos(num x, num y) => Offset(marge + x / 100 * (size.width - 2 * marge), 24 + y / 100 * (size.height - 64));
    final route = Paint()
      ..color = s.outline
      ..strokeWidth = 2;
    for (final r in listeDe(carte['routes'])) {
      final a = pos(r['ax'] as num, r['ay'] as num), b = pos(r['bx'] as num, r['by'] as num);
      if (r['sure'] == true) {
        canvas.drawLine(a, b, route);
      } else {
        // Piste : on ne sait pas encore où elle mène.
        final d = (b - a).distance;
        for (var i = 0.0; i < d; i += 9) {
          canvas.drawLine(Offset.lerp(a, b, i / d)!, Offset.lerp(a, b, min(1, (i + 4) / d))!, route);
        }
        _ecrire(canvas, '?', b, TextStyle(color: s.onSurfaceVariant, fontWeight: FontWeight.bold, fontSize: 14));
      }
    }
    final lieux = listeDe(carte['lieux']);
    for (final l in lieux) {
      final p = pos(l['x'] as num, l['y'] as num);
      final ici = l['ici'] == true;
      final plein = Paint()..color = l['visite'] == true || ici ? s.primary : s.surface;
      final bord = Paint()
        ..color = s.primary
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2;
      if (ici) canvas.drawCircle(p, 14, Paint()..color = s.tertiary.withValues(alpha: 0.35));
      final forme = switch (l['genre']) {
        'ville' => Path()..addRect(Rect.fromCenter(center: p, width: 16, height: 16)),
        'village' => Path()..addRect(Rect.fromCenter(center: p, width: 10, height: 10)),
        'donjon' => Path()..addPolygon([p + const Offset(0, -9), p + const Offset(9, 7), p + const Offset(-9, 7)], true),
        'frontiere' => Path()..addPolygon([p + const Offset(0, -8), p + const Offset(8, 0), p + const Offset(0, 8), p + const Offset(-8, 0)], true),
        _ => Path()..addOval(Rect.fromCircle(center: p, radius: 6)),
      };
      canvas.drawPath(forme, plein);
      canvas.drawPath(forme, bord);
    }
    for (final l in lieux) {
      final p = pos(l['x'] as num, l['y'] as num);
      _ecrire(
        canvas,
        l['nom'] as String,
        p + const Offset(0, 23),
        TextStyle(color: s.onSurface, fontSize: 11, fontWeight: l['ici'] == true ? FontWeight.bold : FontWeight.normal),
        max: 92,
        fond: s.surfaceContainerHighest.withValues(alpha: 0.8),
      );
    }
  }

  @override
  bool shouldRepaint(_PeintreContree o) => o.carte != carte || o.s != s;
}

class PlanDonjon extends StatelessWidget {
  const PlanDonjon({super.key, required this.donjon});
  final Json donjon;
  @override
  Widget build(BuildContext context) => AspectRatio(
        aspectRatio: (donjon['largeur'] as num) / (donjon['hauteur'] as num),
        child: Semantics(
          label: 'Plan du donjon ${donjon['nom']}, salle ${donjon['salle']}',
          child: CustomPaint(painter: _PeintreDonjon(donjon, Theme.of(context).colorScheme)),
        ),
      );
}

class _PeintreDonjon extends CustomPainter {
  _PeintreDonjon(this.d, this.s);
  final Json d;
  final ColorScheme s;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRRect(RRect.fromRectAndRadius(Offset.zero & size, const Radius.circular(8)), Paint()..color = s.inverseSurface);
    final u = size.width / (d['largeur'] as num);
    Rect carre(List<dynamic> c) => Rect.fromLTWH((c[0] as num) * u, (c[1] as num) * u, u + 0.4, u + 0.4);
    Offset milieu(List<dynamic> c) => Offset(((c[0] as num) + 0.5) * u, ((c[1] as num) + 0.5) * u);
    final passages = listeDe(d['passages']);
    final couloir = Paint()..color = Color.lerp(s.inverseSurface, s.surface, 0.55)!;
    for (final p in passages) {
      // Un couloir non emprunté ne montre que ses premières cases.
      final cases = p['cases'] as List, vers = p['vers'] as Json?;
      if (vers == null) {
        for (final c in cases) {
          canvas.drawRect(carre(c as List), couloir);
        }
      } else {
        final debut = identical(cases.first, vers['case']) || '${cases.first}' == '${vers['case']}' ? cases.reversed.toList() : cases;
        for (final c in debut.take(4)) {
          canvas.drawRect(carre(c as List), couloir);
        }
      }
    }
    for (final salle in listeDe(d['salles'])) {
      final ici = salle['ici'] == true;
      final sol = Paint()..color = ici ? s.primaryContainer : s.surface;
      for (final c in salle['cases'] as List) {
        canvas.drawRect(carre(c as List), sol);
      }
    }
    final chiffre = max(10.0, u * 1.7);
    for (final salle in listeDe(d['salles'])) {
      final ici = salle['ici'] == true, signe = salle['signe'];
      final o = milieu(salle['centre'] as List);
      final couleur = signe == 'danger' ? s.error : (ici ? s.onPrimaryContainer : s.onSurface);
      _ecrire(canvas, '${salle['numero']}${signe == 'danger' ? ' !' : ''}', o, TextStyle(color: couleur, fontSize: chiffre, fontWeight: ici ? FontWeight.bold : FontWeight.normal));
      if (signe == 'entree') {
        _ecrire(canvas, 'entrée', o + Offset(0, chiffre), TextStyle(color: couleur, fontSize: 9));
      }
    }
    for (final p in passages) {
      final vers = p['vers'] as Json?;
      final cases = p['cases'] as List;
      if (vers != null) {
        final debut = '${cases.first}' == '${vers['case']}' ? cases.reversed.toList() : cases;
        final o = milieu(debut[min(3, debut.length - 1)] as List);
        _ecrire(canvas, '${vers['numero']} ?', o, TextStyle(color: s.onTertiaryContainer, fontSize: 10, fontWeight: FontWeight.bold), fond: s.tertiaryContainer);
      }
      if (p['verrouille'] == true) {
        final c = (vers != null && '${cases.first}' == '${vers['case']}' ? cases.last : cases.first) as List;
        canvas.drawRect(carre(c).inflate(1), Paint()..color = s.error);
      }
    }
  }

  @override
  bool shouldRepaint(_PeintreDonjon o) => o.d != d || o.s != s;
}
