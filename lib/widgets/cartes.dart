// La carte de la contrée et le plan du donjon, dessinés d'après le noyau.
import 'dart:async';
import 'dart:convert';
import 'dart:math';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../src/rust/api/jeu.dart' as noyau;
import 'dessins.dart';

void _ecrire(Canvas c, String s, Offset centre, TextStyle style, {double max = 110, Color? fond, Color? halo}) {
  TextPainter p(TextStyle st) =>
      TextPainter(text: TextSpan(text: s, style: st), textAlign: TextAlign.center, textDirection: TextDirection.ltr, maxLines: 2, ellipsis: '…')..layout(maxWidth: max);
  final t = p(style);
  final o = centre - Offset(t.width / 2, t.height / 2);
  if (fond != null) c.drawRRect(RRect.fromRectAndRadius((o & t.size).inflate(2), const Radius.circular(3)), Paint()..color = fond);
  if (halo != null) {
    p(TextStyle(
            fontSize: style.fontSize,
            fontWeight: style.fontWeight,
            fontFamily: style.fontFamily,
            foreground: Paint()
              ..style = PaintingStyle.stroke
              ..strokeWidth = 3
              ..strokeJoin = StrokeJoin.round
              ..color = halo))
        .paint(c, o);
  }
  t.paint(c, o);
}

/// Le terrain d'une contrée : son image peinte, et ce qui se dessine par-dessus.
class _Fond {
  _Fond(this.image, this.mer, Json d)
      : bord = (d['bord'] as num).toDouble(),
        signes = [for (final s in listeDe(d['signes'])) (s['dessin'] as String, Offset((s['x'] as num).toDouble(), (s['y'] as num).toDouble()), (s['taille'] as num).toDouble())],
        rivieres = [
          for (final r in d['rivieres'] as List) [for (final p in r as List) Offset(((p as List)[0] as num).toDouble(), (p[1] as num).toDouble())],
        ];
  final ui.Image image;

  /// Autour d'une île, la mer que l'on voit toujours ; null ailleurs.
  final ui.Image? mer;
  final double bord;
  final List<(String, Offset, double)> signes;
  final List<List<Offset>> rivieres;

  /// Le terrain ne change jamais : une contrée déjà peinte est gardée.
  static final Map<String, Future<_Fond>> _peints = {};

  static Future<_Fond> de(Json carte) => _peints.putIfAbsent(carte['cle'] as String, () async {
        try {
          final t = await noyau.terrain(contree: carte['numero'] as int);
          Future<ui.Image> image(Uint8List points) {
            final fini = Completer<ui.Image>();
            ui.decodeImageFromPixels(points, t.cote, t.cote, ui.PixelFormat.rgba8888, fini.complete);
            return fini.future;
          }

          ui.Image? mer;
          if (carte['ile'] == true) {
            final masque = Uint8List(t.pixels.length);
            for (var i = 3; i < masque.length; i += 4) {
              if (t.pixels[i] < 255) masque[i] = 255;
            }
            mer = await image(masque);
          }
          return _Fond(await image(t.pixels), mer, jsonDecode(t.details) as Json);
        } catch (_) {
          unawaited(_peints.remove(carte['cle']));
          rethrow;
        }
      });
}

class CarteContree extends StatelessWidget {
  const CarteContree({super.key, required this.carte, this.agrandir = true});
  final Json carte;

  /// Petite carte à côté du récit : d'une grande contrée, elle montre les environs du groupe.
  final bool agrandir;

  @override
  Widget build(BuildContext context) {
    final dessin = AspectRatio(
      aspectRatio: 1,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(8),
        child: FutureBuilder<_Fond>(
          future: _Fond.de(carte),
          builder: (context, s) => Semantics(
            label: 'Carte de la contrée ${carte['contree']}',
            child: RepaintBoundary(child: CustomPaint(painter: _PeintreContree(carte, s.data, agrandir), child: const SizedBox.expand())),
          ),
        ),
      ),
    );
    if (!agrandir) return dessin;
    return Stack(children: [
      GestureDetector(onTap: () => _ouvrir(context), child: dessin),
      Positioned(
        right: 6,
        top: 6,
        child: IconButton.filledTonal(tooltip: 'Agrandir la carte', onPressed: () => _ouvrir(context), icon: const Icon(Icons.open_in_full, size: 18)),
      ),
    ]);
  }

  void _ouvrir(BuildContext context) => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => EcranCartes(numero: carte['numero'] as int)));
}

/// Toutes les cartes de l'aventure : celles des contrées terminées restent là.
class EcranCartes extends StatefulWidget {
  const EcranCartes({super.key, required this.numero});
  final int numero;
  @override
  State<EcranCartes> createState() => _EcranCartesState();
}

class _EcranCartesState extends State<EcranCartes> {
  late int _numero = widget.numero;
  final _vue = TransformationController();
  String _cadree = '';

  @override
  void dispose() {
    _vue.dispose();
    super.dispose();
  }

  /// Au départ, la carte est centrée sur le groupe, ou entière s'il est ailleurs.
  void _cadrer(Json carte, Size ecran, double cote, double mini) {
    final cle = '${carte['numero']} $ecran';
    if (_cadree == cle) return;
    _cadree = cle;
    final ici = listeDe(carte['lieux']).where((l) => l['ici'] == true).firstOrNull;
    final z = ici == null ? mini : 1.0, u = cote * z / ((carte['etendue'] as num) + 16);
    double place(double libre, num? centre) {
      if (cote * z <= libre || centre == null) return (libre - cote * z) / 2;
      return (libre / 2 - (centre + 8) * u).clamp(libre - cote * z, 0.0);
    }

    _vue.value = Matrix4.diagonal3Values(z, z, 1)..setTranslationRaw(place(ecran.width, ici?['x'] as num?), place(ecran.height, ici?['y'] as num?), 0);
  }

  @override
  Widget build(BuildContext context) {
    final cartes = listeDe(Jeu.instance.vue!['cartes']);
    final carte = cartes.firstWhere((c) => c['numero'] == _numero);
    String nom(Json c) => '${c['contree']}${c['ici'] == true ? ' (vous êtes ici)' : c['finie'] == true ? ' (terminée)' : ''}';
    return Scaffold(
      appBar: AppBar(title: Text(nom(carte))),
      body: SafeArea(
        child: Column(children: [
          if (cartes.length > 1)
            SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.fromLTRB(12, 0, 12, 8),
              child: Row(children: [
                for (final c in cartes)
                  Padding(
                    padding: const EdgeInsets.only(right: 8),
                    child: ChoiceChip(label: Text(nom(c)), selected: c['numero'] == _numero, onSelected: (_) => setState(() => _numero = c['numero'] as int)),
                  ),
              ]),
            ),
          Expanded(
            child: LayoutBuilder(builder: (context, c) {
              final petit = min(c.maxWidth, c.maxHeight);
              final cote = max(petit, ((carte['etendue'] as num) + 16) * 5.2), mini = petit / cote;
              _cadrer(carte, c.biggest, cote, mini);
              return InteractiveViewer(
                transformationController: _vue,
                constrained: false,
                minScale: mini,
                maxScale: 5,
                boundaryMargin: EdgeInsets.symmetric(horizontal: max(0, c.maxWidth - petit), vertical: max(0, c.maxHeight - petit)),
                child: SizedBox.square(dimension: cote, child: CarteContree(key: ValueKey(_numero), carte: carte, agrandir: false)),
              );
            }),
          ),
        ]),
      ),
    );
  }
}

class _PeintreContree extends CustomPainter {
  _PeintreContree(this.carte, this.fond, this.environs);
  final Json carte;
  final _Fond? fond;

  /// Seulement les environs du groupe, si la contrée est grande.
  final bool environs;

  static const _parchemin = Color(0xFFE2D3AF);

  @override
  void paint(Canvas canvas, Size size) {
    final cadre = Offset.zero & size;
    canvas.drawRect(cadre, Paint()..color = _parchemin);
    final f = fond, bord = f?.bord ?? 8.0;
    final entiere = (carte['etendue'] as num) + 2 * bord, largeur = environs ? min(entiere, 124.0) : entiere;
    final u = size.width / largeur;
    final ici = listeDe(carte['lieux']).where((l) => l['ici'] == true).firstOrNull;
    // Le coin de la carte que l'on montre.
    double coin(num? v) => v == null ? 0 : (v + bord - largeur / 2).clamp(0.0, entiere - largeur);
    final ox = coin(ici?['x'] as num?), oy = coin(ici?['y'] as num?);
    Offset pos(num x, num y) => Offset((x + bord - ox) * u, (y + bord - oy) * u);
    var morceau = Rect.zero;
    if (f != null) {
      final pt = f.image.width / entiere;
      morceau = Rect.fromLTWH(ox * pt, oy * pt, largeur * pt, largeur * pt);
      canvas.drawImageRect(f.image, morceau, cadre, Paint()..filterQuality = FilterQuality.medium);
      for (final r in f.rivieres) {
        for (var i = 1; i < r.length; i++) {
          // La rivière s'élargit vers la mer.
          final p = Paint()
            ..strokeCap = StrokeCap.round
            ..color = const Color(0xFF7FA3AE)
            ..strokeWidth = u * (0.35 + 0.9 * i / r.length);
          canvas.drawLine(pos(r[i - 1].dx, r[i - 1].dy), pos(r[i].dx, r[i].dy), p);
        }
      }
    }
    final lieux = listeDe(carte['lieux']), routes = listeDe(carte['routes']);
    for (final r in routes) {
      _route(canvas, pos(r['ax'] as num, r['ay'] as num), pos(r['bx'] as num, r['by'] as num), u, sure: r['sure'] == true);
    }
    if (f != null) {
      final visible = cadre.inflate(u * 6);
      for (final (dessin, o, t) in f.signes) {
        final p = pos(o.dx, o.dy);
        if (visible.contains(p)) dessinerSigne(canvas, dessin, p, t, u);
      }
      _brume(canvas, cadre, u, pos, lieux, routes, f.mer, morceau);
    }
    for (final r in routes) {
      if (r['sure'] != true) {
        _ecrire(canvas, '?', pos(r['bx'] as num, r['by'] as num), TextStyle(color: encre, fontWeight: FontWeight.bold, fontSize: max(13, u * 3.4), fontFamily: 'serif'), halo: _parchemin);
      }
    }
    // Les signes des lieux gardent une taille lisible sur une petite carte.
    final r = max(9.0, u * 2.9);
    for (final l in lieux) {
      final p = pos(l['x'] as num, l['y'] as num), ici = l['ici'] == true;
      if (ici) {
        canvas.drawCircle(p, r * 1.75, Paint()..color = const Color(0x66F2C14E));
        canvas.drawCircle(
            p,
            r * 1.75,
            Paint()
              ..color = const Color(0xFFB3261E)
              ..style = PaintingStyle.stroke
              ..strokeWidth = 2);
      }
      dessinerLieu(canvas, l['genre'] as String, l['sorte'] as String, p, r, visite: l['visite'] == true || ici);
    }
    for (final l in lieux) {
      final ici = l['ici'] == true;
      _ecrire(
        canvas,
        l['nom'] as String,
        pos(l['x'] as num, l['y'] as num) + Offset(0, r * 1.75 + 8),
        TextStyle(color: encre, fontFamily: 'serif', fontSize: max(11, u * 2.2), fontWeight: ici || l['genre'] == 'ville' ? FontWeight.bold : FontWeight.w500),
        max: max(92, u * 20),
        halo: const Color(0xFFF3E9D0),
      );
    }
    dessinerRose(canvas, Offset(size.width - u * 9, size.height - u * 9), u * 5);
    canvas.drawRect(
        cadre.deflate(u * 0.9),
        Paint()
          ..color = encre
          ..style = PaintingStyle.stroke
          ..strokeWidth = max(1, u * 0.3));
  }

  void _route(Canvas c, Offset a, Offset b, double u, {required bool sure}) {
    // Une route serpente un peu ; elle passe toujours aux mêmes endroits.
    final d = b - a, normale = Offset(-d.dy, d.dx) * (0.07 * sin(a.dx / u * 1.7 + b.dy / u));
    final m = Path()
      ..moveTo(a.dx, a.dy)
      ..cubicTo(a.dx + d.dx / 3 + normale.dx, a.dy + d.dy / 3 + normale.dy, a.dx + d.dx * 2 / 3 - normale.dx, a.dy + d.dy * 2 / 3 - normale.dy, b.dx, b.dy);
    Paint p(double l, Color x) => Paint()
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeWidth = l
      ..color = x;
    if (sure) {
      c.drawPath(m, p(max(3.2, u * 0.95), const Color(0xFF6B4A33)));
      c.drawPath(m, p(max(1.8, u * 0.55), const Color(0xFFEAD9B0)));
      return;
    }
    for (final t in m.computeMetrics()) {
      for (var i = 0.0; i < t.length; i += u * 1.8) {
        c.drawPath(t.extractPath(i, i + u * 0.9), p(max(1.6, u * 0.4), const Color(0xFF6B4A33)));
      }
    }
  }

  /// Ce que le groupe n'a pas vu reste sous le parchemin.
  void _brume(Canvas c, Rect cadre, double u, Offset Function(num, num) pos, List<Json> lieux, List<Json> routes, ui.Image? mer, Rect morceau) {
    c.saveLayer(cadre, Paint());
    c.drawRect(cadre, Paint()..color = _parchemin.withValues(alpha: 0.96));
    if (mer != null) {
      c.drawImageRect(mer, morceau, cadre, Paint()
        ..blendMode = BlendMode.dstOut
        ..filterQuality = FilterQuality.medium);
    }
    final gomme = Paint()
      ..blendMode = BlendMode.dstOut
      ..maskFilter = MaskFilter.blur(BlurStyle.normal, u * 2.6);
    for (final l in lieux) {
      final vu = l['visite'] == true || l['ici'] == true;
      c.drawCircle(pos(l['x'] as num, l['y'] as num), u * (vu ? 17 : 8), gomme);
    }
    for (final r in routes) {
      c.drawLine(
          pos(r['ax'] as num, r['ay'] as num),
          pos(r['bx'] as num, r['by'] as num),
          Paint()
            ..blendMode = BlendMode.dstOut
            ..maskFilter = MaskFilter.blur(BlurStyle.normal, u * 2)
            ..strokeWidth = u * (r['sure'] == true ? 13 : 7)
            ..strokeCap = StrokeCap.round);
    }
    c.restore();
  }

  @override
  bool shouldRepaint(_PeintreContree o) => o.carte != carte || o.fond != fond || o.environs != environs;
}

class PlanDonjon extends StatelessWidget {
  const PlanDonjon({super.key, required this.donjon});
  final Json donjon;
  @override
  Widget build(BuildContext context) => AspectRatio(
        aspectRatio: (donjon['largeur'] as num) / (donjon['hauteur'] as num),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(8),
          child: Semantics(
            label: 'Plan du donjon ${donjon['nom']}, salle ${donjon['salle']}',
            child: RepaintBoundary(child: CustomPaint(painter: _PeintreDonjon(donjon))),
          ),
        ),
      );
}

class _PeintreDonjon extends CustomPainter {
  _PeintreDonjon(this.d);
  final Json d;

  /// Un nombre stable entre 0 et 1 pour chaque case : dalles et roche ne bougent pas d'une image à l'autre.
  static double _grain(int x, int y, [int k = 0]) {
    final v = sin(x * 127.1 + y * 311.7 + k * 74.7) * 43758.5453;
    return v - v.floorToDouble();
  }

  @override
  void paint(Canvas canvas, Size size) {
    final u = size.width / (d['largeur'] as num);
    canvas.drawRect(Offset.zero & size, Paint()..color = const Color(0xFF2A2521));
    // La roche.
    for (var y = 0; y < d['hauteur']; y++) {
      for (var x = 0; x < d['largeur']; x++) {
        final g = _grain(x, y);
        if (g > 0.6) {
          canvas.drawLine(Offset((x + g) * u, (y + 0.2) * u), Offset((x + g - 0.5) * u, (y + 0.8) * u),
              Paint()
                ..color = const Color(0xFF3A332D)
                ..strokeWidth = max(1, u * 0.12));
        }
      }
    }
    Rect carre(int x, int y) => Rect.fromLTWH(x * u, y * u, u + 0.4, u + 0.4);
    Offset milieu(List<dynamic> c) => Offset(((c[0] as num) + 0.5) * u, ((c[1] as num) + 0.5) * u);
    (int, int) cle(Object? c) => (((c as List)[0] as num).toInt(), (c[1] as num).toInt());

    // Ce qui est ouvert : 0 couloir, 1 salle, 2 salle où l'on se trouve.
    final sol = <(int, int), int>{};
    final portes = <((int, int), bool)>[];
    final suites = <(Offset, int)>[];
    for (final p in listeDe(d['passages'])) {
      final cases = p['cases'] as List, vers = p['vers'] as Json?;
      if (cases.isEmpty) continue;
      // Un couloir non emprunté ne montre que ses premières cases.
      final debut = vers != null && '${cases.first}' == '${vers['case']}' ? cases.reversed.toList() : cases;
      for (final c in vers == null ? debut : debut.take(4)) {
        sol[cle(c)] = 0;
      }
      portes.add((cle(debut.first), p['verrouille'] == true));
      if (vers != null) suites.add((milieu(debut[min(3, debut.length - 1)] as List), vers['numero'] as int));
    }
    for (final salle in listeDe(d['salles'])) {
      for (final c in salle['cases'] as List) {
        sol[cle(c)] = salle['ici'] == true ? 2 : 1;
      }
    }
    // Les dalles.
    for (final MapEntry(key: (x, y), value: v) in sol.entries) {
      final base = switch (v) { 0 => const Color(0xFF9B8D78), 1 => const Color(0xFFC4B596), _ => const Color(0xFFE7D3A0) };
      canvas.drawRect(carre(x, y), Paint()..color = Color.lerp(base, const Color(0xFF6B5D4A), _grain(x, y) * 0.22)!);
      final joint = Paint()
        ..color = const Color(0x40301E10)
        ..strokeWidth = max(0.5, u * 0.06);
      canvas.drawLine(Offset(x * u, y * u), Offset((x + 1) * u, y * u), joint);
      final dx = (y.isEven ? 0.0 : 0.5) + x;
      canvas.drawLine(Offset(dx * u, y * u), Offset(dx * u, (y + 1) * u), joint);
      if (_grain(x, y, 1) > 0.93) {
        canvas.drawLine(Offset((x + 0.2) * u, (y + 0.3) * u), Offset((x + 0.7) * u, (y + 0.7) * u), joint);
      }
    }
    // Les murs, avec leur ombre portée au nord et à l'ouest.
    final mur = Paint()
      ..color = const Color(0xFF15110E)
      ..strokeWidth = max(1.6, u * 0.28)
      ..strokeCap = StrokeCap.round;
    final ombre = Paint()..color = const Color(0x38000000);
    for (final (x, y) in sol.keys) {
      if (!sol.containsKey((x, y - 1))) {
        canvas.drawRect(Rect.fromLTWH(x * u, y * u, u, u * 0.4), ombre);
        canvas.drawLine(Offset(x * u, y * u), Offset((x + 1) * u, y * u), mur);
      }
      if (!sol.containsKey((x - 1, y))) {
        canvas.drawRect(Rect.fromLTWH(x * u, y * u, u * 0.4, u), ombre);
        canvas.drawLine(Offset(x * u, y * u), Offset(x * u, (y + 1) * u), mur);
      }
      if (!sol.containsKey((x, y + 1))) canvas.drawLine(Offset(x * u, (y + 1) * u), Offset((x + 1) * u, (y + 1) * u), mur);
      if (!sol.containsKey((x + 1, y))) canvas.drawLine(Offset((x + 1) * u, y * u), Offset((x + 1) * u, (y + 1) * u), mur);
    }
    for (final ((x, y), fermee) in portes) {
      final r = carre(x, y).deflate(u * 0.12);
      canvas.drawRect(r, Paint()..color = fermee ? const Color(0xFF8E2B20) : const Color(0xFF7A5230));
      canvas.drawRect(
          r,
          Paint()
            ..color = const Color(0xFF15110E)
            ..style = PaintingStyle.stroke
            ..strokeWidth = max(1, u * 0.12));
      if (fermee) {
        canvas.drawCircle(r.center, u * 0.16, Paint()..color = const Color(0xFFF2C14E));
      }
    }
    final chiffre = max(10.0, u * 1.6);
    for (final salle in listeDe(d['salles'])) {
      final ici = salle['ici'] == true, signe = salle['signe'];
      final o = milieu(salle['centre'] as List);
      if (signe == 'entree') _escalier(canvas, o + Offset(0, chiffre * 1.15), u);
      if (signe == 'danger' || signe == 'gardien_vaincu') _crane(canvas, o + Offset(0, chiffre * 1.05), max(5, u * 0.75), vaincu: signe != 'danger');
      if (ici) canvas.drawCircle(o, chiffre * 0.85, Paint()..color = const Color(0xFFB3261E));
      _ecrire(canvas, '${salle['numero']}', o, TextStyle(color: ici ? Colors.white : encre, fontSize: chiffre, fontFamily: 'serif', fontWeight: FontWeight.bold));
    }
    for (final (o, n) in suites) {
      _ecrire(canvas, '$n ?', o, const TextStyle(color: encre, fontSize: 10, fontWeight: FontWeight.bold), fond: const Color(0xFFF2C14E));
    }
  }

  void _escalier(Canvas c, Offset o, double u) {
    for (var i = 0; i < 4; i++) {
      final l = (2 - i * 0.35) * u;
      c.drawRect(Rect.fromCenter(center: o + Offset(0, i * u * 0.32), width: l, height: u * 0.3), Paint()..color = Color.lerp(const Color(0xFFEDE3CC), const Color(0xFF5B4E3E), i / 4)!);
    }
  }

  void _crane(Canvas c, Offset o, double r, {required bool vaincu}) {
    final os = Paint()..color = vaincu ? const Color(0x99D8CCB4) : const Color(0xFFB3261E);
    final trou = Paint()..color = vaincu ? const Color(0x99301E10) : Colors.white;
    c.drawCircle(o, r * 0.8, os);
    c.drawRect(Rect.fromCenter(center: o + Offset(0, r * 0.75), width: r * 0.85, height: r * 0.5), os);
    c.drawCircle(o + Offset(-r * 0.3, 0), r * 0.2, trou);
    c.drawCircle(o + Offset(r * 0.3, 0), r * 0.2, trou);
  }

  @override
  bool shouldRepaint(_PeintreDonjon o) => o.d != d;
}
