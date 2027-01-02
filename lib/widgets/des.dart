// Les dés roulent à l'écran avant de montrer ce que le noyau a tiré, avec leur bruit.
import 'dart:async';
import 'dart:math';

import 'package:audioplayers/audioplayers.dart';
import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../reglages.dart';

const issues = <String, String>{
  'exceptionnelle': 'réussite exceptionnelle',
  'reussite': 'réussite',
  'echec': 'échec',
  'echec_critique': 'échec critique',
};

/// Le bruit des dés. Un son qui ne part pas ne gêne jamais le jeu.
class SonDes {
  static AudioPlayer? _lecteur;

  /// Pour les essais : reçoit les sons au lieu de les jouer.
  static void Function(String nom)? ecoute;

  static Future<void> jouer(String nom) async {
    if (!Reglages.instance.sonDes) return;
    if (ecoute != null) return ecoute!(nom);
    try {
      var p = _lecteur;
      if (p == null) {
        p = _lecteur = AudioPlayer();
        // Une erreur de lecture arrive aussi par ce flux : sans écoute, elle remonterait.
        p.eventStream.listen((_) {}, onError: (Object _) {});
        await p.setAudioContext(AudioContext(
          iOS: AudioContextIOS(category: AVAudioSessionCategory.playback, options: const {AVAudioSessionOptions.mixWithOthers}),
          android: const AudioContextAndroid(contentType: AndroidContentType.sonification, usageType: AndroidUsageType.game, audioFocus: AndroidAudioFocus.none),
        ));
      }
      await p.stop();
      await p.play(AssetSource('sons/$nom.wav'), volume: 0.55).timeout(const Duration(seconds: 3));
    } catch (_) {}
  }
}

/// Posé par-dessus le récit : lance les dés des derniers jets du journal, puis s'efface.
class LancerDes extends StatefulWidget {
  const LancerDes({super.key, required this.journal, this.heros = const {}});
  final List<Json> journal;
  final Set<String> heros;
  @override
  State<LancerDes> createState() => _LancerDesState();
}

class _LancerDesState extends State<LancerDes> with SingleTickerProviderStateMixin {
  static const _roule = 0.36, _reste = 0.86;
  late final _temps = AnimationController(vsync: this, duration: const Duration(milliseconds: 2600))
    ..addStatusListener((s) {
      if (s == AnimationStatus.completed && mounted) setState(() => _jets = const []);
    })
    ..addListener(_bruit);
  late int _vu = _dernier(widget.journal);
  List<Json> _jets = const [];
  bool _annonce = false;

  static int _dernier(List<Json> j) => j.isEmpty ? 0 : j.last['n'] as int? ?? 0;

  @override
  void didUpdateWidget(LancerDes ancien) {
    super.didUpdateWidget(ancien);
    if (identical(ancien.journal, widget.journal)) return;
    final fin = _dernier(widget.journal), vu = _vu;
    _vu = fin;
    if (fin <= vu || !Reglages.instance.desAnimes) return;
    final jets = [for (final e in widget.journal) if ((e['n'] as int? ?? 0) > vu && e['tirage'] != null) e['tirage'] as Json];
    // Un récit qui s'ajoute n'interrompt pas des dés qui roulent.
    if (jets.isEmpty) return;
    // Ceux des héros d'abord : ce sont les dés du joueur.
    final heros = jets.where((j) => widget.heros.contains(j['qui'])).toList();
    _jets = (heros.isEmpty ? jets : heros).take(3).toList();
    _annonce = false;
    _temps.forward(from: 0);
    unawaited(SonDes.jouer('des'));
  }

  /// Le résultat d'un jet hors du commun se fait entendre quand le dé s'arrête.
  void _bruit() {
    if (_annonce || _temps.value < _roule) return;
    _annonce = true;
    final i = {for (final j in _jets) j['issue']};
    if (i.contains('exceptionnelle')) {
      unawaited(SonDes.jouer('exploit'));
    } else if (i.contains('echec_critique')) {
      unawaited(SonDes.jouer('desastre'));
    }
  }

  @override
  void dispose() {
    _temps.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (_jets.isEmpty) return const SizedBox.shrink();
    final s = Theme.of(context).colorScheme, t = Theme.of(context).textTheme;
    return AnimatedBuilder(
      animation: _temps,
      builder: (context, _) {
        final v = _temps.value, roule = (v / _roule).clamp(0.0, 1.0);
        final voile = v > _reste ? 1 - (v - _reste) / (1 - _reste) : (v / 0.05).clamp(0.0, 1.0);
        return Opacity(
          opacity: voile,
          child: GestureDetector(
            key: const Key('des'),
            // Toucher les dés les range tout de suite.
            onTap: () => setState(() {
              _jets = const [];
              _temps.stop();
            }),
            child: Card(
              elevation: 6,
              color: s.surfaceContainerHigh.withValues(alpha: 0.96),
              child: Padding(
                padding: const EdgeInsets.fromLTRB(12, 12, 12, 10),
                child: Row(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
                  for (final (i, j) in _jets.indexed)
                    SizedBox(
                      width: 128,
                      child: Column(mainAxisSize: MainAxisSize.min, children: [
                        SizedBox(width: 82, height: 82, child: CustomPaint(painter: PeintreDe(valeur: j['de'] as int, issue: j['issue'] as String, avance: roule, graine: i * 31 + (j['de'] as int)))),
                        const SizedBox(height: 4),
                        Text('${j['quoi']}', maxLines: 1, overflow: TextOverflow.ellipsis, style: t.labelLarge),
                        Text('${j['qui']}, ${j['chance']} %', maxLines: 1, overflow: TextOverflow.ellipsis, style: t.labelSmall),
                        // Rien n'est dit avant que le dé s'arrête, mais sa place est gardée.
                        Opacity(opacity: roule < 1 ? 0 : 1, child: Text(issues[j['issue']] ?? '', textAlign: TextAlign.center, style: t.labelLarge?.copyWith(color: PeintreDe.couleur(j['issue'] as String, sombre: s.brightness == Brightness.dark)))),
                      ]),
                    ),
                ]),
              ),
            ),
          ),
        );
      },
    );
  }
}

/// Un dé à facettes vu de dessus. `avance` : 0 il est lancé, 1 il s'est arrêté.
class PeintreDe extends CustomPainter {
  const PeintreDe({required this.valeur, required this.issue, required this.avance, this.graine = 0});
  final int valeur, graine;
  final String issue;
  final double avance;

  static Color couleur(String issue, {bool sombre = false}) => switch (issue) {
        'exceptionnelle' => Color(sombre ? 0xFFF0C455 : 0xFF9A6A0C),
        'reussite' => Color(sombre ? 0xFF8CCB8F : 0xFF2F6B3A),
        'echec' => Color(sombre ? 0xFFC9B6A4 : 0xFF6B5648),
        _ => Color(sombre ? 0xFFFF9A8C : 0xFF9C2118),
      };

  @override
  void paint(Canvas c, Size s) {
    final f = 1 - pow(1 - avance, 2.4).toDouble(), fini = avance >= 1;
    final saut = (1 - f) * sin(avance * pi * 5).abs(), r = s.width * 0.42 * (1 + saut * 0.12);
    final o = Offset(s.width / 2 + (1 - f) * s.width * 0.18 * sin(avance * 9 + graine), s.height * 0.52 - saut * s.height * 0.2);
    c.drawOval(Rect.fromCenter(center: Offset(o.dx, s.height * 0.93), width: r * (1.7 - saut * 0.5), height: r * 0.3), Paint()..color = Color.fromRGBO(0, 0, 0, 0.28 - saut * 0.15));
    final base = fini
        ? switch (issue) { 'exceptionnelle' => const Color(0xFFD9A223), 'reussite' => const Color(0xFF3F7D4C), 'echec' => const Color(0xFF6E5A4C), _ => const Color(0xFFA32A20) }
        : const Color(0xFF7A3B2A);
    c.save();
    c.translate(o.dx, o.dy);
    c.rotate((1 - f) * (9 + graine % 4) * (graine.isEven ? 1 : -1));
    Offset p(double k, double a) => Offset(cos(a) * r * k, sin(a) * r * k);
    final bords = [for (var i = 0; i < 6; i++) p(1, -pi / 2 + i * pi / 3)], coeur = [for (var i = 0; i < 3; i++) p(0.64, -pi / 2 + i * 2 * pi / 3)];
    void face(List<Offset> l, double clarte) => c.drawPath(Path()..addPolygon(l, true), Paint()..color = Color.lerp(base, clarte > 0 ? const Color(0xFFFFF3D0) : const Color(0xFF140A08), clarte.abs())!);
    for (var i = 0; i < 3; i++) {
      final a = coeur[i], b = coeur[(i + 1) % 3], x = bords[i * 2], y = bords[i * 2 + 1], z = bords[(i * 2 + 2) % 6];
      face([a, x, y], const [0.22, -0.28, 0.08][i]);
      face([a, y, b], const [0.05, -0.38, -0.05][i]);
      face([b, y, z], const [-0.16, -0.32, 0.16][i]);
    }
    face(coeur, 0.1);
    final arete = Paint()
      ..color = const Color(0x66FFF3D0)
      ..style = PaintingStyle.stroke
      ..strokeJoin = StrokeJoin.round
      ..strokeWidth = max(0.8, r * 0.03);
    c.drawPath(Path()..addPolygon(coeur, true), arete);
    for (var i = 0; i < 3; i++) {
      c.drawLine(coeur[i], bords[i * 2], arete);
      c.drawLine(coeur[i], bords[i * 2 + 1], arete);
      c.drawLine(coeur[(i + 1) % 3], bords[i * 2 + 1], arete);
    }
    c.drawPath(Path()..addPolygon(bords, true), arete..color = const Color(0x99140A08));
    c.restore();
    if (fini && issue == 'exceptionnelle') {
      for (var i = 0; i < 8; i++) {
        final a = i * pi / 4 + 0.2;
        c.drawLine(o + Offset(cos(a), sin(a)) * r * 1.08, o + Offset(cos(a), sin(a)) * r * 1.22, Paint()
          ..color = const Color(0xFFE9B93A)
          ..strokeCap = StrokeCap.round
          ..strokeWidth = r * 0.07);
      }
    }
    final n = fini ? valeur : 1 + ((avance * 23).floor() * 37 + graine * 13) % 100;
    final t = TextPainter(text: TextSpan(text: '$n', style: TextStyle(fontSize: r * (n > 99 ? 0.44 : 0.56), fontFamily: 'serif', fontWeight: FontWeight.bold, color: const Color(0xFFFFF6E0), shadows: const [Shadow(color: Color(0xAA000000), blurRadius: 3)])), textDirection: TextDirection.ltr)..layout();
    t.paint(c, o - Offset(t.width / 2, t.height / 2));
  }

  @override
  bool shouldRepaint(PeintreDe o) => o.avance != avance || o.valeur != valeur || o.issue != issue;
}
