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
import 'planete.dart';

void ecrireCarte(Canvas c, String s, Offset centre, TextStyle style, {double max = 110, Color? fond, Color? halo}) {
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

/// Des points du noyau à une image de l'écran.
Future<ui.Image> imageDePoints(Uint8List points, int large) {
  final fini = Completer<ui.Image>();
  ui.decodeImageFromPixels(points, large, points.length ~/ 4 ~/ large, ui.PixelFormat.rgba8888, fini.complete);
  return fini.future;
}

/// Le terrain d'une contrée : son image peinte, et ce qui se dessine par-dessus.
class FondCarte {
  FondCarte(this.image, this.mer, Json d)
      : bord = (d['bord'] as num).toDouble(),
        signes = [for (final s in listeDe(d['signes'])) (s['dessin'] as String, Offset((s['x'] as num).toDouble(), (s['y'] as num).toDouble()), (s['taille'] as num).toDouble())],
        rivieres = [
          for (final r in d['rivieres'] as List) [for (final p in r as List) Offset(((p as List)[0] as num).toDouble(), (p[1] as num).toDouble())],
        ];
  /// Un terrain d'exemple, qui n'est pas celui d'une partie.
  static Future<FondCarte> terrain(noyau.Terrain t) async => FondCarte(await imageDePoints(t.pixels, t.cote), null, jsonDecode(t.details) as Json);

  final ui.Image image;

  /// Autour d'une île, la mer que l'on voit toujours ; null ailleurs.
  final ui.Image? mer;
  final double bord;
  final List<(String, Offset, double)> signes;
  final List<List<Offset>> rivieres;

  /// Le terrain ne change jamais : une contrée déjà peinte est gardée.
  static final Map<String, Future<FondCarte>> _peints = {};

  /// L'hiver blanchit une région de la planète : chaque saison a son image, et une seule est gardée.
  static Future<FondCarte> de(Json carte) {
    final cle = '${carte['cle']}';
    if (_saisons[cle] != '${carte['saison']}') {
      _saisons[cle] = '${carte['saison']}';
      _peints.remove(cle);
    }
    return _peindre(carte);
  }

  static final _saisons = <String, String>{};
  static Future<FondCarte> _peindre(Json carte) => _peints.putIfAbsent(carte['cle'] as String, () async {
        try {
          final t = await noyau.terrain(contree: carte['numero'] as int);
          ui.Image? mer;
          if (carte['ile'] == true) {
            final masque = Uint8List(t.pixels.length);
            for (var i = 3; i < masque.length; i += 4) {
              if (t.pixels[i] < 255) masque[i] = 255;
            }
            mer = await imageDePoints(masque, t.cote);
          }
          return FondCarte(await imageDePoints(t.pixels, t.cote), mer, jsonDecode(t.details) as Json);
        } catch (_) {
          unawaited(_peints.remove(carte['cle']));
          rethrow;
        }
      });
}

/// Une région d'exemple, entièrement découverte.
class CarteExemple extends StatelessWidget {
  const CarteExemple({super.key, required this.carte, required this.fond});
  final Json carte;
  final FondCarte fond;
  @override
  Widget build(BuildContext context) => AspectRatio(
        aspectRatio: 1,
        child: ClipRRect(
          borderRadius: BorderRadius.circular(8),
          child: Semantics(
            label: 'Exemple de région : ${carte['nom']}',
            child: RepaintBoundary(child: CustomPaint(painter: _PeintreContree(carte, fond, false, sansBrume: true), child: const SizedBox.expand())),
          ),
        ),
      );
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
        child: FutureBuilder<FondCarte>(
          future: FondCarte.de(carte),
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

  void _ouvrir(BuildContext context) => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => Jeu.instance.vue!['planete'] == true ? EcranMonde(contree: carte['numero'] as int) : EcranCartes(numero: carte['numero'] as int)));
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
  _PeintreContree(this.carte, this.fond, this.environs, {this.sansBrume = false});

  /// Un exemple, dans les réglages : tout est montré.
  final bool sansBrume;
  final Json carte;
  final FondCarte? fond;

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
      if (!sansBrume) _brume(canvas, cadre, u, pos, lieux, routes, f.mer, morceau);
    }
    for (final r in routes) {
      if (r['sure'] != true) {
        ecrireCarte(canvas, '?', pos(r['bx'] as num, r['by'] as num), TextStyle(color: encre, fontWeight: FontWeight.bold, fontSize: max(13, u * 3.4), fontFamily: 'serif'), halo: _parchemin);
      }
    }
    // Les signes des lieux gardent une taille lisible sur une petite carte.
    final petit = sansBrume && size.width < 260, r = petit ? 5.0 : max(9.0, u * 2.9);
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
    // Les noms ne se recouvrent pas : d'abord ici, les villes, puis les autres.
    int rang(Json l) => l['ici'] == true ? 0 : l['genre'] == 'ville' ? 1 : l['genre'] == 'village' ? 2 : 3;
    final pris = <Rect>[], taille = max(11.0, u * 2.2), large = max(92.0, u * 20);
    for (final l in petit ? const <Json>[] : ([...lieux]..sort((a, b) => rang(a).compareTo(rang(b))))) {
      final nom = l['nom'] as String, o = pos(l['x'] as num, l['y'] as num) + Offset(0, r * 1.75 + 8), long = nom.length * taille * 0.52;
      final place = Rect.fromCenter(center: o, width: min(large, long), height: taille * (long > large ? 2.5 : 1.25));
      if (size.width < 460 && pris.any(place.overlaps)) continue;
      pris.add(place);
      ecrireCarte(
        canvas,
        nom,
        o,
        TextStyle(color: encre, fontFamily: 'serif', fontSize: taille, fontWeight: l['ici'] == true || l['genre'] == 'ville' ? FontWeight.bold : FontWeight.w500),
        max: large,
        halo: const Color(0xFFF3E9D0),
      );
    }
    if (!petit) dessinerRose(canvas, Offset(size.width - u * 9, size.height - u * 9), u * 5);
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
    for (final v in (carte['vu'] as List? ?? const []).cast<List>()) {
      c.drawCircle(pos(v[0] as num, v[1] as num), u * (v[2] as num), gomme);
    }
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
            child: RepaintBoundary(child: CustomPaint(painter: PeintreDonjon(donjon))),
          ),
        ),
      );
}

/// Le donjon à la plume, sur parchemin : sol clair là où l'on est, pénombre ailleurs, hachures
/// pour la roche, et chaque chose trouvée dessinée à sa place.
class PeintreDonjon extends CustomPainter {
  PeintreDonjon(this.d);
  final Json d;

  /// Un nombre stable entre 0 et 1 pour chaque case : rien ne bouge d'une image à l'autre.
  static double _grain(int x, int y, [int k = 0]) {
    final v = sin(x * 127.1 + y * 311.7 + k * 74.7) * 43758.5453;
    return v - v.floorToDouble();
  }

  static Paint _plein(Color c) => Paint()..color = c;
  static Paint _plume(double l, [Color c = encre]) => Paint()
    ..color = c
    ..style = PaintingStyle.stroke
    ..strokeCap = StrokeCap.round
    ..strokeJoin = StrokeJoin.round
    ..strokeWidth = l;

  @override
  void paint(Canvas canvas, Size size) {
    final largeur = (d['largeur'] as num).toInt(), hauteur = (d['hauteur'] as num).toInt(), u = size.width / largeur;
    final feuille = Offset.zero & size;
    canvas.save();
    canvas.clipRect(feuille);
    canvas.drawRect(feuille, _plein(const Color(0xFFE4D3AA)));
    // Les bords brunis par le temps.
    final bord = size.shortestSide * 0.4;
    for (final (r, sens) in [
      (Rect.fromLTWH(0, 0, bord, size.height), (Alignment.centerLeft, Alignment.centerRight)),
      (Rect.fromLTWH(size.width - bord, 0, bord, size.height), (Alignment.centerRight, Alignment.centerLeft)),
      (Rect.fromLTWH(0, 0, size.width, bord), (Alignment.topCenter, Alignment.bottomCenter)),
      (Rect.fromLTWH(0, size.height - bord, size.width, bord), (Alignment.bottomCenter, Alignment.topCenter)),
    ]) {
      canvas.drawRect(r, Paint()..shader = LinearGradient(begin: sens.$1, end: sens.$2, colors: const [Color(0x667A5426), Color(0x007A5426)]).createShader(r));
    }
    for (var i = 0; i < 26; i++) {
      canvas.drawCircle(Offset(_grain(i, 3) * size.width, _grain(i, 9) * size.height), (1 + _grain(i, 5) * 3) * u, _plein(Color(_grain(i, 1) > 0.5 ? 0x0E7A5A30 : 0x12FFF4D6)));
    }
    Rect carre(int x, int y) => Rect.fromLTWH(x * u, y * u, u + 0.4, u + 0.4);
    Offset milieu(List<dynamic> c) => Offset(((c[0] as num) + 0.5) * u, ((c[1] as num) + 0.5) * u);
    (int, int) cle(Object? c) => (((c as List)[0] as num).toInt(), (c[1] as num).toInt());

    // Ce qui est ouvert : 0 couloir, 1 salle, 2 salle où l'on se trouve, 3 couloir qui se perd dans le noir.
    final sol = <(int, int), int>{};
    final portes = <((int, int), (int, int), bool)>[];
    final suites = <(Offset, int)>[];
    for (final p in listeDe(d['passages'])) {
      final cases = p['cases'] as List, vers = p['vers'] as Json?;
      if (cases.isEmpty) continue;
      // Un couloir non emprunté ne montre que ses premières cases.
      final debut = vers != null && '${cases.first}' == '${vers['case']}' ? cases.reversed.toList() : cases;
      for (final (i, c) in (vers == null ? debut : debut.take(4)).indexed) {
        sol[cle(c)] = vers != null && i > 1 ? 3 : 0;
      }
      portes.add((cle(debut.first), cle(debut[min(1, debut.length - 1)]), p['verrouille'] == true));
      if (vers != null) suites.add((milieu(debut[min(3, debut.length - 1)] as List), vers['numero'] as int));
    }
    final salles = listeDe(d['salles']);
    for (final salle in salles) {
      for (final c in salle['cases'] as List) {
        sol[cle(c)] = salle['ici'] == true ? 2 : 1;
      }
    }

    // La roche : des hachures serrées tout autour des salles.
    final trait = _plume(max(0.6, u * 0.09), const Color(0xB0503A26));
    for (var y = -1; y <= hauteur; y++) {
      for (var x = -1; x <= largeur; x++) {
        if (sol.containsKey((x, y))) continue;
        var pres = 9;
        for (var dy = -2; dy <= 2; dy++) {
          for (var dx = -2; dx <= 2; dx++) {
            if ((sol[(x + dx, y + dy)] ?? 3) != 3) pres = min(pres, max(dx.abs(), dy.abs()));
          }
        }
        if (pres > 2 || (pres == 2 && _grain(x, y, 4) > 0.45)) continue;
        final o = Offset((x + 0.5 + (_grain(x, y, 2) - 0.5) * 0.3) * u, (y + 0.5 + (_grain(x, y, 3) - 0.5) * 0.3) * u), a = _grain(x, y) * pi;
        final v = Offset(cos(a), sin(a)) * u * 0.52, n = Offset(-sin(a), cos(a)) * u * 0.3;
        for (var k = -1; k <= 1; k++) {
          canvas.drawLine(o + n * k.toDouble() - v, o + n * k.toDouble() + v, trait);
        }
      }
    }

    // Le sol, puis ses dalles.
    for (final MapEntry(key: (x, y), value: v) in sol.entries) {
      final base = switch (v) { 0 => const Color(0xFFDCCBA2), 1 => const Color(0xFFE6D7B2), 2 => const Color(0xFFFFF3D2), _ => const Color(0xFF8D7753) };
      canvas.drawRect(carre(x, y), _plein(Color.lerp(base, const Color(0xFFA78B5E), _grain(x, y) * 0.16)!));
    }
    final joint = _plume(max(0.4, u * 0.045), const Color(0x38503A26));
    for (final (x, y) in sol.keys) {
      canvas.drawLine(Offset(x * u, y * u), Offset((x + 1) * u, y * u), joint);
      final dx = x + (y.isEven ? 0.0 : 0.5);
      canvas.drawLine(Offset(dx * u, y * u), Offset(dx * u, (y + 1) * u), joint);
      if (_grain(x, y, 1) > 0.93) canvas.drawPath(Path()..addPolygon([Offset((x + 0.2) * u, (y + 0.3) * u), Offset((x + 0.5) * u, (y + 0.45) * u), Offset((x + 0.6) * u, (y + 0.8) * u)], false), joint);
    }
    // La pénombre des salles que l'on a quittées, la torche de celle où l'on est.
    for (final salle in salles) {
      final cases = [for (final c in salle['cases'] as List) cle(c)];
      if (cases.isEmpty) continue;
      var boite = carre(cases.first.$1, cases.first.$2);
      for (final (x, y) in cases) {
        boite = boite.expandToInclude(carre(x, y));
      }
      final ici = salle['ici'] == true, o = boite.center, r = boite.longestSide * 0.72;
      final ombre = Paint()
        ..shader = RadialGradient(
          colors: ici ? const [Color(0x55FFC35A), Color(0x22A8642A)] : const [Color(0x18402C18), Color(0x8A2A1D14)],
        ).createShader(Rect.fromCircle(center: o, radius: r));
      for (final (x, y) in cases) {
        canvas.drawRect(carre(x, y), ombre);
      }
    }

    // Les murs, avec leur ombre portée au nord et à l'ouest.
    final mur = _plume(max(1.4, u * 0.24));
    for (final MapEntry(key: (x, y), value: v) in sol.entries) {
      if (v == 3) continue;
      if (!sol.containsKey((x, y - 1))) {
        canvas.drawRect(Rect.fromLTWH(x * u, y * u, u + 0.4, u * 0.45), _plein(const Color(0x30301E10)));
        canvas.drawLine(Offset(x * u, y * u), Offset((x + 1) * u, y * u), mur);
      }
      if (!sol.containsKey((x - 1, y))) {
        canvas.drawRect(Rect.fromLTWH(x * u, y * u, u * 0.45, u + 0.4), _plein(const Color(0x30301E10)));
        canvas.drawLine(Offset(x * u, y * u), Offset(x * u, (y + 1) * u), mur);
      }
      if (!sol.containsKey((x, y + 1))) canvas.drawLine(Offset(x * u, (y + 1) * u), Offset((x + 1) * u, (y + 1) * u), mur);
      if (!sol.containsKey((x + 1, y))) canvas.drawLine(Offset((x + 1) * u, y * u), Offset((x + 1) * u, (y + 1) * u), mur);
    }
    for (final ((x, y), (x2, y2), fermee) in portes) {
      _porte(canvas, carre(x, y).center, u, couche: y2 != y || (x2 == x && sol[(x - 1, y)] == null), fermee: fermee);
    }

    final chiffre = max(10.0, u * 1.5), r = max(5.5, u * 0.95);
    for (final salle in salles) {
      final ici = salle['ici'] == true, o = milieu(salle['centre'] as List), bas = o + Offset(0, chiffre * 0.95 + r * 0.9);
      switch (salle['signe']) {
        case 'entree':
          _escalier(canvas, bas, u);
        case 'danger':
          _crane(canvas, bas, r, vaincu: false);
        case 'gardien_vaincu':
          _crane(canvas, bas, r, vaincu: true);
        case 'coffre' || 'coffre_vide':
          _coffre(canvas, bas, r, ouvert: salle['signe'] != 'coffre');
        case 'piege':
          _piege(canvas, bas, r);
        case 'cle':
          _cle(canvas, bas, r);
      }
      if (ici) {
        canvas.drawCircle(o + Offset(u * 0.1, u * 0.14), chiffre * 0.82, _plein(const Color(0x55201008)));
        canvas.drawCircle(o, chiffre * 0.82, _plein(const Color(0xFFA62B1F)));
        canvas.drawCircle(o, chiffre * 0.68, _plume(max(0.8, u * 0.08), const Color(0xCCFFE9B8)));
      }
      ecrireCarte(canvas, '${salle['numero']}', o, TextStyle(color: ici ? Colors.white : encre, fontSize: chiffre * (ici ? 0.86 : 1), fontFamily: 'serif', fontWeight: FontWeight.bold));
    }
    for (final (o, n) in suites) {
      ecrireCarte(canvas, '$n ?', o, const TextStyle(color: Color(0xFFFFF3D2), fontSize: 11, fontFamily: 'serif', fontWeight: FontWeight.bold), fond: const Color(0xDD3B2A1C));
    }
    canvas.drawRect(feuille.deflate(u * 0.4), _plume(max(0.8, u * 0.1), const Color(0x993B2A1C)));
    canvas.restore();
  }

  void _porte(Canvas c, Offset o, double u, {required bool couche, required bool fermee}) {
    final r = couche ? Rect.fromCenter(center: o, width: u * 1.05, height: u * 0.5) : Rect.fromCenter(center: o, width: u * 0.5, height: u * 1.05);
    c.drawRect(r, _plein(fermee ? const Color(0xFF9B3A26) : const Color(0xFF9A6B3D)));
    for (final f in const [-0.25, 0.25]) {
      couche ? c.drawLine(Offset(o.dx + u * f, r.top), Offset(o.dx + u * f, r.bottom), _plume(max(0.5, u * 0.06))) : c.drawLine(Offset(r.left, o.dy + u * f), Offset(r.right, o.dy + u * f), _plume(max(0.5, u * 0.06)));
    }
    c.drawRect(r, _plume(max(0.9, u * 0.12)));
    if (fermee) {
      c.drawArc(Rect.fromCircle(center: o - Offset(0, u * 0.18), radius: u * 0.2), pi, pi, false, _plume(max(0.8, u * 0.1), const Color(0xFF3B2A1C)));
      c.drawRect(Rect.fromCenter(center: o + Offset(0, u * 0.08), width: u * 0.56, height: u * 0.44), _plein(const Color(0xFFF2C14E)));
      c.drawRect(Rect.fromCenter(center: o + Offset(0, u * 0.08), width: u * 0.56, height: u * 0.44), _plume(max(0.5, u * 0.06)));
    }
  }

  void _escalier(Canvas c, Offset o, double u) {
    for (var i = 0; i < 4; i++) {
      final r = Rect.fromCenter(center: o + Offset(0, (i - 1) * u * 0.36), width: (2.1 - i * 0.32) * u, height: u * 0.34);
      c.drawRect(r, _plein(Color.lerp(const Color(0xFFF6ECD0), const Color(0xFF6B5738), i / 4)!));
      c.drawRect(r, _plume(max(0.6, u * 0.07)));
    }
  }

  void _coffre(Canvas c, Offset o, double r, {required bool ouvert}) {
    final t = max(0.8, r * 0.11), corps = Rect.fromCenter(center: o + Offset(0, r * 0.2), width: r * 2, height: r * 0.95);
    if (!ouvert) c.drawCircle(o, r * 1.7, Paint()..shader = const RadialGradient(colors: [Color(0x88FFD45E), Color(0x00FFD45E)]).createShader(Rect.fromCircle(center: o, radius: r * 1.7)));
    c.drawRect(corps, _plein(ouvert ? const Color(0xFF8C7250) : const Color(0xFF9A5B2B)));
    final haut = ouvert ? corps.top - r * 0.55 : corps.top;
    final couvercle = Path()
      ..moveTo(corps.left, haut)
      ..quadraticBezierTo(corps.left, haut - r * 0.72, corps.left + r * 0.45, haut - r * 0.72)
      ..lineTo(corps.right - r * 0.45, haut - r * 0.72)
      ..quadraticBezierTo(corps.right, haut - r * 0.72, corps.right, haut)
      ..close();
    if (ouvert) c.drawRect(Rect.fromLTRB(corps.left, haut, corps.right, corps.top), _plein(const Color(0xFF3B2A1C)));
    c.drawPath(couvercle, _plein(ouvert ? const Color(0xFF7D6443) : const Color(0xFF8A4D22)));
    c.drawPath(couvercle, _plume(t));
    c.drawRect(corps, _plume(t));
    for (final x in const [-0.6, 0.6]) {
      c.drawLine(Offset(o.dx + r * x, corps.top), Offset(o.dx + r * x, corps.bottom), _plume(t * 1.3, const Color(0xFF5A4A3A)));
    }
    if (!ouvert) c.drawRect(Rect.fromCenter(center: Offset(o.dx, corps.top + r * 0.12), width: r * 0.42, height: r * 0.48), _plein(const Color(0xFFF2C14E)));
  }

  void _piege(Canvas c, Offset o, double r) {
    final trou = Rect.fromCenter(center: o, width: r * 2.1, height: r * 1.25);
    c.drawOval(trou, _plein(const Color(0xFF33241A)));
    c.drawOval(trou, _plume(max(0.8, r * 0.1)));
    for (final x in const [-0.55, 0.0, 0.55]) {
      c.drawPath(Path()..addPolygon([o + Offset(x - 0.17, 0.38) * r, o + Offset(x + 0.17, 0.38) * r, o + Offset(x, -0.72) * r], true), _plein(const Color(0xFFD9D0BC)));
    }
  }

  void _cle(Canvas c, Offset o, double r) {
    for (final (q, l) in [(encre, r * 0.48), (const Color(0xFFE5AE3A), r * 0.26)]) {
      c.drawCircle(o - Offset(r * 0.6, 0), r * 0.36, _plume(l, q));
      c.drawLine(o - Offset(r * 0.22, 0), o + Offset(r, 0), _plume(l, q));
      c.drawLine(o + Offset(r * 0.6, 0), o + Offset(r * 0.6, r * 0.4), _plume(l, q));
      c.drawLine(o + Offset(r, 0), o + Offset(r, r * 0.46), _plume(l, q));
    }
  }

  void _crane(Canvas c, Offset o, double r, {required bool vaincu}) {
    final os = _plein(vaincu ? const Color(0xFFCDBB94) : const Color(0xFFB3261E)), trou = _plein(vaincu ? const Color(0xFF6B5738) : Colors.white);
    final tete = Path.combine(PathOperation.union, Path()..addOval(Rect.fromCircle(center: o, radius: r * 0.85)), Path()..addRect(Rect.fromCenter(center: o + Offset(0, r * 0.8), width: r * 0.9, height: r * 0.55)));
    if (vaincu) {
      for (final s in const [-1, 1]) {
        c.drawLine(o + Offset(-1.2 * s, 1.2) * r, o + Offset(1.2 * s, -0.4) * r, _plume(r * 0.24, const Color(0xFF8C7650)));
      }
    }
    c.drawPath(tete, os);
    c.drawPath(tete, _plume(max(0.7, r * 0.1)));
    c.drawCircle(o + Offset(-r * 0.32, 0), r * 0.22, trou);
    c.drawCircle(o + Offset(r * 0.32, 0), r * 0.22, trou);
  }

  @override
  bool shouldRepaint(PeintreDonjon o) => o.d != d;
}
