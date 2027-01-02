// La bibliothèque de portraits : un visage dessiné pour chacun, d'après son espèce, son genre,
// son métier et son nom. Le même personnage garde toujours le même visage.
import 'dart:math';

import 'package:flutter/foundation.dart' show mapEquals;
import 'package:material_ui/material_ui.dart';

import '../jeu.dart';

/// De quoi dessiner quelqu'un.
@immutable
class Visage {
  const Visage({required this.nom, this.espece = 'humain', this.genre = '', this.role = '', this.etat = '', this.traits = const {}});

  /// Un héros ou un habitant.
  Visage.de(Json h)
      : this(
          nom: h['nom'] as String,
          espece: (h['race_id'] as String?) ?? 'humain',
          genre: '${h['genre'] ?? ''}',
          role: simplifier('${h['archetype'] ?? h['metier'] ?? ''}'),
          etat: '${h['etat'] ?? ''}',
          traits: ((h['traits'] as Map?) ?? const {}).cast<String, String>(),
        );

  /// Un adversaire : sa sorte dit tout.
  const Visage.adversaire(String nom, String sorte) : this(nom: nom, espece: sorte);

  final String nom, espece, genre, role, etat;

  /// Ce que disent la description et les réglages du joueur ; le reste est tiré du nom.
  final Map<String, String> traits;

  static String simplifier(String s) => s.toLowerCase().replaceAll(RegExp('[éèê]'), 'e').replaceAll('ô', 'o').replaceAll('â', 'a');

  /// Un nombre tiré du nom, pour varier les traits. Un « Gobelin 2 » n'est pas le « Gobelin 1 ».
  int get graine => nom.codeUnits.fold(17, (g, c) => (g * 31 + c) & 0x3FFFFFFF);

  @override
  bool operator ==(Object other) => other is Visage && other.nom == nom && other.espece == espece && other.genre == genre && other.role == role && other.etat == etat && mapEquals(other.traits, traits);
  @override
  int get hashCode => Object.hash(nom, espece, genre, role, etat, Object.hashAllUnordered([for (final e in traits.entries) '${e.key}=${e.value}']));
}

/// Dessine sur un carré de cent de côté, mis à l'échelle.
class PeintreVisage extends CustomPainter {
  PeintreVisage(this.v) : _g = Random(v.graine);
  final Visage v;
  final Random _g;

  String _dit(String cle) => v.traits[cle] ?? '';

  Paint _p(Color c) => Paint()..color = c;
  Paint _t(Color c, double l) => Paint()
    ..color = c
    ..style = PaintingStyle.stroke
    ..strokeCap = StrokeCap.round
    ..strokeJoin = StrokeJoin.round
    ..strokeWidth = l;
  Color _sombre(Color c, [double x = 0.2]) => Color.lerp(c, const Color(0xFF1A1018), x)!;
  Color _claire(Color c, [double x = 0.2]) => Color.lerp(c, const Color(0xFFFFF4DC), x)!;
  T _un<T>(List<T> l) => l[_g.nextInt(l.length)];
  Path _forme(List<(double, double)> p) => Path()..addPolygon([for (final (x, y) in p) Offset(x, y)], true);

  @override
  void paint(Canvas canvas, Size size) {
    // Chaque peinture repart du même tirage.
    final c = canvas;
    c.save();
    c.scale(size.width / 100, size.height / 100);
    PeintreVisage(v)._dessiner(c);
    c.restore();
  }

  void _dessiner(Canvas c) {
    const cadre = Rect.fromLTWH(0, 0, 100, 100);
    final (clair, fonce) = switch (v.espece) {
      'grand-adversaire' || 'liche' => (const Color(0xFF6B3550), const Color(0xFF1C0E1C)),
      'drake' => (const Color(0xFFC06A35), const Color(0xFF431A14)),
      'loup' || 'loup-blanc' || 'ours-blanc' || 'squelette' => (const Color(0xFF7A879C), const Color(0xFF232C3B)),
      'araignee' || 'reine-araignee' => (const Color(0xFF7C6A88), const Color(0xFF251D2E)),
      'gobelin' || 'troll' || 'orque' => (const Color(0xFF9A8F58), const Color(0xFF35301F)),
      'scorpion' || 'serpent' || 'hyene' || 'fauve' => (const Color(0xFFDDB070), const Color(0xFF6E4526)),
      'crabe' => (const Color(0xFF8FB7BF), const Color(0xFF2E5563)),
      'bandit' || 'capitaine' => (const Color(0xFFA0785A), const Color(0xFF38271F)),
      _ => _un(const [
          (Color(0xFFE7C98F), Color(0xFF9A6A3A)),
          (Color(0xFFBFD0B4), Color(0xFF5A7358)),
          (Color(0xFFB9CCD6), Color(0xFF4F6B7F)),
          (Color(0xFFE2BBA0), Color(0xFF8C5347)),
          (Color(0xFFD6C3DA), Color(0xFF6D5A7C)),
        ]),
    };
    c.drawRect(cadre, Paint()..shader = RadialGradient(center: const Alignment(-0.2, -0.4), radius: 0.95, colors: [clair, fonce]).createShader(cadre));
    switch (v.espece) {
      case 'loup':
        _loup(c, _un(const [Color(0xFF7D7F86), Color(0xFF5C5552), Color(0xFF92887C)]));
      case 'loup-blanc':
        _loup(c, const Color(0xFFE6EAEE));
      case 'hyene':
        _loup(c, const Color(0xFFB8935E), taches: true);
      case 'ours-blanc':
        _ours(c, const Color(0xFFEFEBE0));
      case 'fauve':
        _ours(c, const Color(0xFFD29A4E), fauve: true);
      case 'scorpion':
        _scorpion(c);
      case 'serpent':
        _serpent(c);
      case 'crabe':
        _crabe(c);
      case 'araignee' || 'reine-araignee':
        _araignee(c, reine: v.espece != 'araignee');
      case 'drake':
        _dragon(c, const Color(0xFF9C3B2A), const Color(0xFFE2B264), corps: true);
      case 'squelette':
        _crane(c, const Color(0xFFE9DFC6), const Color(0xFF2A1E1A), null);
      case 'liche':
        _capuche(c, const Color(0xFF2B2140), derriere: true);
        _crane(c, const Color(0xFFCFD3B8), const Color(0xFF141018), const Color(0xFF7CF0B0));
        _capuche(c, const Color(0xFF2B2140));
      default:
        _personne(c);
    }
    // Une ombre légère sur un côté donne du volume.
    c.drawRect(cadre, Paint()..shader = const LinearGradient(begin: Alignment(0.1, 0), colors: [Color(0x00100818), Color(0x2E100818)]).createShader(cadre));
    if (v.etat == 'mort' || v.etat == 'hors_de_combat') {
      c.drawRect(cadre, Paint()
        ..color = Color(v.etat == 'mort' ? 0xFF8A8A8A : 0xFFB08A88)
        ..blendMode = v.etat == 'mort' ? BlendMode.saturation : BlendMode.modulate);
      if (v.etat == 'mort') c.drawRect(cadre, _p(const Color(0x66101018)));
    }
  }

  // ------------------------------------------------------------------ humanoïdes

  void _personne(Canvas c) {
    final e = v.espece, r = v.role;
    final felin = e == 'felide', dragon = e == 'sang-dragon';
    final gobelin = e == 'gobelin', orque = e == 'orque', troll = e == 'troll', demi = e == 'demi-orc';
    final nain = e == 'nain', elfe = e == 'elfe', gnome = e == 'gnome';
    final hostile = gobelin || orque || troll || e == 'grand-adversaire';
    final femme = v.genre == 'feminin' || (v.genre != 'masculin' && !hostile && _g.nextBool());
    final tireVieux = !hostile && (r == 'erudit' || r == 'pretre' ? _g.nextDouble() < 0.6 : _g.nextDouble() < 0.16);
    final vieux = switch (_dit('age')) { 'vieux' => true, '' => tireVieux && const {'', 'gris', 'blancs'}.contains(_dit('cheveux')), _ => false };

    final tirePeau = _un(switch (e) {
      'elfe' => const [Color(0xFFF3DCC6), Color(0xFFE9C9A4), Color(0xFFC99A72), Color(0xFFD8C4CF)],
      'nain' => const [Color(0xFFE3AE8B), Color(0xFFD79A76), Color(0xFFB97B58)],
      'gnome' => const [Color(0xFFE8BD97), Color(0xFFCF9F78), Color(0xFFDDB4A0)],
      'demi-orc' => const [Color(0xFF9FAE84), Color(0xFF8A9C7C), Color(0xFFA5A582)],
      'gobelin' => const [Color(0xFF8DA84C), Color(0xFF7C9A45), Color(0xFFA3A64E)],
      'orque' => const [Color(0xFF6F8553), Color(0xFF5F774E), Color(0xFF7D8158)],
      'troll' => const [Color(0xFF7D8F8A), Color(0xFF6D8478)],
      'grand-adversaire' => const [Color(0xFFD9CDD0)],
      'felide' => const [Color(0xFFD69A55), Color(0xFF8D8A8C), Color(0xFF55483F), Color(0xFFE2C9A2)],
      'sang-dragon' => const [Color(0xFFA5442F), Color(0xFF5E7F55), Color(0xFF51708F), Color(0xFFB58A3C)],
      _ => const [Color(0xFFF2CFB0), Color(0xFFE6B78F), Color(0xFFCF9A6E), Color(0xFFA97148), Color(0xFF7E5235), Color(0xFF5E3B28)],
    });
    // Blonde ou rousse, sans autre précision : un teint plutôt clair.
    final blond = e == 'humain' && const {'blonds', 'roux'}.contains(_dit('cheveux')) && tirePeau.computeLuminance() < 0.3;
    final peau = _couleurPeau(_dit('peau'), felin: felin) ?? (blond ? const Color(0xFFF0C9A8) : tirePeau);
    final tirePoil = vieux
        ? _un(const [Color(0xFFD9D6D0), Color(0xFFB4B0AB)])
        : _un(switch (e) {
            'elfe' => const [Color(0xFFEBD9A0), Color(0xFFD9D9DF), Color(0xFF6B3E26), Color(0xFF2B2A33), Color(0xFFB5622E)],
            'nain' => const [Color(0xFFB2521F), Color(0xFF6B3A1E), Color(0xFF3A2519), Color(0xFFCB9444)],
            'gnome' => const [Color(0xFFF0EDE4), Color(0xFFD97B3C), Color(0xFF8C6BB0), Color(0xFF6B3E26)],
            'demi-orc' || 'orque' => const [Color(0xFF1F1B1C), Color(0xFF33261F)],
            'troll' => const [Color(0xFF3F4A33), Color(0xFF2F3A35)],
            'grand-adversaire' => const [Color(0xFF17141C)],
            _ => const [Color(0xFF2A1C17), Color(0xFF4A2E1E), Color(0xFF7A4A28), Color(0xFFC08A46), Color(0xFF9C4322), Color(0xFF181519)],
          });
    final poil = switch (_dit('cheveux')) {
      'blonds' => const Color(0xFFE2BD6B),
      'roux' => const Color(0xFFB8501F),
      'chatains' => const Color(0xFF7A4E2C),
      'bruns' => const Color(0xFF4A2E1E),
      'noirs' => const Color(0xFF1B171A),
      'gris' => const Color(0xFF9B9894),
      'blancs' => const Color(0xFFEDEAE3),
      'bleus' => const Color(0xFF3D6FA8),
      'verts' => const Color(0xFF4F8A4E),
      'violets' => const Color(0xFF7D559E),
      _ => tirePoil,
    };

    // La largeur et la hauteur du visage, et sa place.
    final l = switch (e) { 'nain' => 22.5, 'elfe' => 17.5, 'troll' => 24.0, 'orque' => 23.0, 'demi-orc' => 21.5, 'halfelin' => 20.5, 'gnome' => 20.0, 'gobelin' => 20.0, _ => 19.5 } - (femme ? 1.2 : 0);
    final h = switch (e) { 'nain' => 23.0, 'gobelin' => 20.0, 'gnome' => 22.0, 'halfelin' => 22.5, 'troll' => 25.0, _ => 25.0 };
    final cy = switch (e) { 'nain' || 'gnome' || 'halfelin' || 'gobelin' => 50.0, _ => 46.0 };

    final coiffure = _dit('coiffure');
    final tireCoiffe = _coiffe(r, e);
    final chapeau = switch (_dit('coiffe')) {
      'aucune' => '',
      'casque' => 'casque',
      'capuche' => 'capuche',
      'chapeau' => const {'pointu', 'plume', 'toque', 'bonnet'}.contains(tireCoiffe) ? tireCoiffe : r.startsWith('mag') ? 'pointu' : 'plume',
      // Des cheveux décrits se voient : rien ne les cache, sauf si on l'a voulu.
      _ => (tireCoiffe == 'casque' || tireCoiffe == 'capuche') && (coiffure != '' || _dit('cheveux') != '') ? '' : tireCoiffe,
    };
    final tireLong = femme ? _g.nextDouble() < 0.72 : (elfe ? _g.nextDouble() < 0.6 : _g.nextDouble() < 0.18);
    final tireChauve = !femme && !elfe && !felin && _g.nextDouble() < (orque || troll ? 0.5 : 0.12);
    final long = switch (coiffure) { '' => tireLong, 'longs' => true, _ => false };
    final chauve = (coiffure == '' ? tireChauve && _dit('cheveux') == '' : coiffure == 'chauve') || dragon || gobelin;
    final ras = coiffure == 'ras' && !chauve;

    if (chapeau == 'capuche') _capuche(c, _tenue(r, e).$1, derriere: true, y: cy - 46);
    // Les cheveux qui tombent derrière.
    if (long && !chauve && !felin) {
      c.drawPath(
          Path()
            ..moveTo(50 - l - 4, cy - 6)
            ..quadraticBezierTo(50 - l - 9, cy + 24, 50 - l - 3, cy + 38)
            ..lineTo(50 + l + 3, cy + 38)
            ..quadraticBezierTo(50 + l + 9, cy + 24, 50 + l + 4, cy - 6)
            ..quadraticBezierTo(50, cy - h - 18, 50 - l - 4, cy - 6),
          _p(_sombre(poil, 0.28)));
    }
    _buste(c, r, e, cy + h, peau, l);
    _oreilles(c, e, l, cy, peau);

    // Le visage.
    final tete = Path();
    final menton = femme || elfe ? 0.5 : nain || orque || troll || demi ? 0.82 : 0.66;
    tete
      ..moveTo(50 - l, cy - 6)
      ..cubicTo(50 - l, cy - h * 1.12, 50 + l, cy - h * 1.12, 50 + l, cy - 6)
      ..cubicTo(50 + l, cy + h * 0.5, 50 + l * menton, cy + h * 0.98, 50, cy + h)
      ..cubicTo(50 - l * menton, cy + h * 0.98, 50 - l, cy + h * 0.5, 50 - l, cy - 6);
    c.drawPath(tete, _p(peau));
    c.save();
    c.clipPath(tete);
    c.drawPath(Path()..addOval(Rect.fromCenter(center: Offset(50 + l * 1.25, cy + 6), width: l * 1.7, height: h * 2.6)), _p(_sombre(peau, 0.13)));
    if (felin) _pelage(c, peau, cy, l, h);
    if (dragon) {
      for (var y = cy - h; y < cy + h; y += 5) {
        for (var x = 50 - l + ((y / 5).round().isEven ? 0 : 2.6); x < 50 + l; x += 5.2) {
          if ((x - 50).abs() < l * 0.55 && y > cy - h * 0.5) continue;
          c.drawArc(Rect.fromCenter(center: Offset(x, y), width: 5, height: 4.4), 0, pi, false, _t(_sombre(peau, 0.35), 0.7));
        }
      }
    }
    if (!felin && !dragon && !hostile) {
      for (final x in [-0.55, 0.5]) {
        c.drawCircle(Offset(50 + l * x, cy + 9), 5, _p(const Color(0xFFD8553F).withValues(alpha: nain || gnome ? 0.24 : 0.12)));
      }
    }
    c.restore();

    final oy = cy + 1;
    _yeux(c, e, l, oy, peau, chauve && _dit('cheveux') == '' ? _sombre(peau, 0.5) : poil, femme: femme, vieux: vieux, hostile: hostile || e == 'bandit' || e == 'capitaine');
    if (felin) {
      _museau(c, cy, peau);
    } else {
      // Le nez, puis la bouche.
      final gros = nain || troll || gnome || gobelin ? 1.7 : orque || demi ? 1.45 : 1.0;
      if (gobelin) {
        c.drawPath(_forme([(47.5, oy + 1), (52.5, oy + 1), (55, oy + 9), (50, oy + 15), (46.5, oy + 9)]), _p(_sombre(peau, 0.16)));
      } else if (gros > 1.2) {
        c.drawOval(Rect.fromCenter(center: Offset(50, oy + 8.5), width: 7.4 * gros, height: 6 * gros), _p(_sombre(peau, 0.12)));
        c.drawOval(Rect.fromCenter(center: Offset(48.8, oy + 7.6), width: 4 * gros, height: 3 * gros), _p(_claire(peau, 0.14)));
      } else if (dragon) {
        for (final x in [-2.6, 2.6]) {
          c.drawOval(Rect.fromCenter(center: Offset(50 + x, oy + 10), width: 1.8, height: 2.6), _p(_sombre(peau, 0.6)));
        }
      } else {
        c.drawPath(
            Path()
              ..moveTo(51, oy + 1)
              ..lineTo(53.4, oy + 9.2)
              ..quadraticBezierTo(50, oy + 11.6, 47.4, oy + 9.4),
            _t(_sombre(peau, 0.3), 1.3));
      }
      final by = cy + h * 0.68;
      final rouge = Color.lerp(peau, const Color(0xFF9B2F2B), femme ? 0.55 : 0.34)!;
      if (hostile && e != 'grand-adversaire') {
        c.drawPath(
            Path()
              ..moveTo(50 - 9, by - 1)
              ..quadraticBezierTo(50, by + 5, 50 + 9, by - 1)
              ..quadraticBezierTo(50, by + 1, 50 - 9, by - 1),
            _p(const Color(0xFF32151A)));
        for (final x in gobelin ? [-6.0, -2.5, 2.0, 5.5] : <double>[]) {
          c.drawPath(_forme([(50 + x - 1.2, by), (50 + x + 1.2, by), (50 + x, by + 3.2)]), _p(const Color(0xFFF1E8C8)));
        }
      } else {
        final sourire = e == 'bandit' || e == 'capitaine' || e == 'grand-adversaire' ? -0.6 : 1.2 + _g.nextDouble() * 1.8;
        c.drawPath(
            Path()
              ..moveTo(43.5, by)
              ..quadraticBezierTo(50, by + sourire, 56.5, by)
              ..quadraticBezierTo(50, by + sourire + (femme ? 4.6 : 3), 43.5, by),
            _p(rouge));
        c.drawPath(
            Path()
              ..moveTo(43, by)
              ..quadraticBezierTo(50, by + sourire, 57, by),
            _t(_sombre(rouge, 0.45), 0.9));
      }
      if (orque || demi || troll) {
        final d = demi ? 4.2 : 7.5;
        for (final x in [-6.6, 6.6]) {
          c.drawPath(_forme([(50 + x - 1.7, by + 1), (50 + x + 1.7, by + 1), (50 + x * 1.12, by - d)]), _p(const Color(0xFFF1E8C8)));
        }
      }
    }

    // La barbe.
    final tireBarbu = e != 'bandit' && !femme && !elfe && !felin && !dragon && !gobelin && !troll && (nain || _g.nextDouble() < (vieux ? 0.75 : e == 'capitaine' ? 0.9 : e == 'grand-adversaire' ? 1 : gnome ? 0.6 : 0.42));
    final tireLongue = nain || (vieux && _g.nextBool()), barbe = felin || dragon ? 'aucune' : _dit('barbe');
    if (barbe == '' ? tireBarbu : barbe == 'courte' || barbe == 'longue') _barbe(c, e, l, h, cy, poil, longue: barbe == '' ? tireLongue : barbe == 'longue');
    if (barbe == 'moustache') {
      final y = cy + h * 0.6;
      for (final x in [-1, 1]) {
        c.drawPath(
            Path()
              ..moveTo(50, y - 2)
              ..quadraticBezierTo(50 + x * 9, y - 3, 50 + x * 14, y + 5)
              ..quadraticBezierTo(50 + x * 6, y + 3.5, 50, y + 2)
              ..close(),
            _p(poil));
      }
    }
    final tresses = coiffure == 'tresses' || (coiffure == '' && nain && femme);
    if (tresses && !felin && !dragon) {
      for (final x in [-1, 1]) {
        for (var i = 0; i < 4; i++) {
          c.drawOval(Rect.fromCenter(center: Offset(50 + x * (l + 2), cy + 14 + i * 7.5), width: 7, height: 8.5), _p(i.isEven ? poil : _sombre(poil, 0.15)));
        }
      }
    }

    if (ras && !felin) {
      c.save();
      c.clipPath(tete);
      c.drawPath(
          Path()
            ..moveTo(50 - l - 2, cy - 4)
            ..lineTo(50 - l - 2, cy - h - 8)
            ..lineTo(50 + l + 2, cy - h - 8)
            ..lineTo(50 + l + 2, cy - 4)
            ..quadraticBezierTo(50 + l * 0.8, cy - h * 0.6, 50, cy - h * 0.6)
            ..quadraticBezierTo(50 - l * 0.8, cy - h * 0.6, 50 - l - 2, cy - 4),
          _p(Color.lerp(peau, poil, 0.62)!));
      c.restore();
    } else if (!chauve && !felin && chapeau != 'casque' && chapeau != 'capuche') {
      if (coiffure == 'boucles') {
        for (final (k, f) in [(1.0, 0.18), (0.78, 0.0)]) {
          for (var i = 0; i <= 12; i++) {
            final a = pi * (1.08 - i * 1.16 / 12);
            c.drawCircle(Offset(50 + cos(a) * (l + 2) * (k == 1 ? 1.08 : 0.8), cy - 4 - sin(a) * h * (k == 1 ? 0.95 : 0.78)), 6.4, _p(f > 0 ? _sombre(poil, f) : poil));
          }
        }
        for (final x in [-1, 1]) {
          for (var i = 0; i < 3; i++) {
            c.drawCircle(Offset(50 + x * (l + 2.5), cy + i * 7.5), 5.6 - i * 0.4, _p(i.isEven ? poil : _sombre(poil, 0.12)));
          }
        }
      }
      _cheveux(c, l, h, cy, poil, femme: femme, orque: (orque || demi) && coiffure == '', style: coiffure == 'attaches' ? 2 : null, chignon: coiffure == 'attaches');
    }
    if (dragon) {
      for (final x in [-1, 1]) {
        c.drawPath(
            Path()
              ..moveTo(50 + x * (l - 4), cy - h * 0.72)
              ..quadraticBezierTo(50 + x * (l + 6), cy - h - 4, 50 + x * (l + 4), cy - h - 18)
              ..quadraticBezierTo(50 + x * (l - 4), cy - h - 6, 50 + x * (l - 12), cy - h * 0.86)
              ..close(),
            _p(const Color(0xFFE0D2AE)));
      }
      for (var i = 0; i < 3; i++) {
        c.drawPath(_forme([(50 - 3.4 + i * 0.6, cy - h * 0.82 + i * 6), (50 + 3.4 - i * 0.6, cy - h * 0.82 + i * 6), (50, cy - h * 0.82 + i * 6 - 8)]), _p(_sombre(peau, 0.28)));
      }
    }
    if (vieux) {
      for (final y in [0.52, 0.6]) {
        c.drawLine(Offset(43, cy - h * y), Offset(57, cy - h * y), _t(_sombre(peau, 0.2), 0.7));
      }
    }
    final cicatrice = _dit('cicatrice');
    final tireBalafre = e == 'capitaine' || e == 'orque' || (!femme && (r == 'guerrier' || r == 'garde') && _g.nextDouble() < 0.4);
    final marque = _t(Color.lerp(peau, const Color(0xFFA8362E), 0.62)!, 1.7);
    if (cicatrice == '' ? tireBalafre : cicatrice == 'oeil') c.drawLine(Offset(50 + l * 0.34, cy - 11), Offset(50 + l * 0.6, cy + 13), marque);
    if (cicatrice == 'joue') {
      c.drawLine(Offset(50 + l * 0.34, cy + 7), Offset(50 + l * 0.72, cy + 15), marque);
      for (final k in [0.3, 0.7]) {
        final o = Offset(50 + l * (0.34 + 0.38 * k), cy + 7 + 8 * k);
        c.drawLine(o + const Offset(1, -2), o + const Offset(-1, 2), _t(marque.color, 1));
      }
    }
    if (cicatrice == 'bandeau') {
      final noir = _p(const Color(0xFF241C1A)), o = Offset(50 + l * 0.46, cy + 1);
      c.drawLine(Offset(50 - l, cy - 10), o + const Offset(0, -2), _t(noir.color, 2));
      c.drawLine(o + const Offset(0, -2), Offset(50 + l, cy - 4), _t(noir.color, 2));
      c.drawPath(
          Path()
            ..moveTo(o.dx - 6.5, o.dy - 4.5)
            ..lineTo(o.dx + 6.5, o.dy - 4.5)
            ..quadraticBezierTo(o.dx + 5.5, o.dy + 6.5, o.dx, o.dy + 6.5)
            ..quadraticBezierTo(o.dx - 5.5, o.dy + 6.5, o.dx - 6.5, o.dy - 4.5),
          noir);
    }
    if (e == 'bandit') {
      c.drawPath(
          Path()
            ..moveTo(50 - l - 1, cy + 4)
            ..quadraticBezierTo(50, cy + 10, 50 + l + 1, cy + 4)
            ..lineTo(50 + l - 2, cy + 18)
            ..lineTo(50, cy + h + 9)
            ..lineTo(50 - l + 2, cy + 18)
            ..close(),
          _p(const Color(0xFF7B2F2A)));
      c.drawLine(Offset(50 - l + 3, cy + 12), Offset(50 + l - 3, cy + 12), _t(const Color(0xFF5B201E), 1));
    }
    _poserCoiffe(c, chapeau, r, e, l, h, cy);
  }

  static Color? _couleurPeau(String t, {required bool felin}) => switch (t) {
        'pale' => felin ? const Color(0xFFEDE8DE) : const Color(0xFFF7E2D3),
        'claire' => felin ? const Color(0xFFE2C9A2) : const Color(0xFFF0C9A8),
        'halee' => felin ? const Color(0xFFD08A45) : const Color(0xFFD19C6E),
        'brune' => const Color(0xFF9C6840),
        'noire' => felin ? const Color(0xFF3A3434) : const Color(0xFF5E3B28),
        'grise' => const Color(0xFF94989A),
        'verte' => const Color(0xFF7F9A55),
        'bleue' => const Color(0xFF6A8FB5),
        'rouge' => const Color(0xFFB3503C),
        'doree' => const Color(0xFFD2A34B),
        _ => null,
      };

  /// La couleur de la tenue, et celle de ses garnitures.
  (Color, Color) _tenue(String r, String e) => switch (e) {
        'grand-adversaire' => (const Color(0xFF2A1524), const Color(0xFFC79A3E)),
        'garde' => (const Color(0xFF3D5A80), const Color(0xFFB9C2CC)),
        'capitaine' => (const Color(0xFF6E1F22), const Color(0xFFB9A46A)),
        'bandit' => (const Color(0xFF3B332C), const Color(0xFF6B5138)),
        'gobelin' || 'orque' || 'troll' => (const Color(0xFF5A4330), const Color(0xFF8C7A5E)),
        _ => switch (r) {
            'guerrier' || 'guerriere' || 'garde' => (const Color(0xFF7F8A97), const Color(0xFF8E2F2B)),
            'rodeur' || 'rodeuse' || 'chasseur' || 'chasseuse' => (const Color(0xFF4C6840), const Color(0xFF8A6238)),
            'mage' || 'magicien' || 'magicienne' => (const Color(0xFF3F3F86), const Color(0xFFD9B45A)),
            'voleur' || 'voleuse' => (const Color(0xFF3A3A44), const Color(0xFF8C7A5E)),
            'soigneur' || 'soigneuse' || 'pretre' || 'pretresse' => (const Color(0xFFEDE6D4), const Color(0xFFC7A24B)),
            'barde' => (const Color(0xFF9C2F55), const Color(0xFFE0B84E)),
            'aubergiste' => (const Color(0xFF8C5A3A), const Color(0xFFF0E8D8)),
            'forgeron' || 'forgeronne' => (const Color(0xFF5E4A3E), const Color(0xFF3A2A22)),
            'herboriste' => (const Color(0xFF6F8A58), const Color(0xFFE3D9B4)),
            'marchand' || 'marchande' => (const Color(0xFF7A3B6B), const Color(0xFFE0B84E)),
            'meunier' || 'meuniere' => (const Color(0xFFD9CDB4), const Color(0xFF9C8A6C)),
            'tisserand' || 'tisserande' => (const Color(0xFF2F7C80), const Color(0xFFE8C36A)),
            'erudit' || 'erudite' => (const Color(0xFF54463C), const Color(0xFFD8CBA8)),
            _ => const [(Color(0xFF6B7F8C), Color(0xFFD8CBA8)), (Color(0xFF8C6B3F), Color(0xFFE3D9B4)), (Color(0xFF7C4A48), Color(0xFFD8B98C)), (Color(0xFF5D7350), Color(0xFFD9CFA8))][v.graine % 4],
          },
      };

  String _coiffe(String r, String e) => switch (e) {
        'grand-adversaire' => 'couronne',
        'garde' || 'capitaine' => 'casque',
        'bandit' => 'capuche',
        'gobelin' || 'orque' || 'troll' => '',
        _ => switch (r) {
            'garde' => 'casque',
            'guerrier' || 'guerriere' => _g.nextDouble() < 0.3 ? 'casque' : '',
            'mage' || 'magicien' || 'magicienne' => _g.nextDouble() < 0.6 ? 'pointu' : '',
            'rodeur' || 'rodeuse' || 'voleur' || 'voleuse' => _g.nextDouble() < 0.55 ? 'capuche' : 'bandeau',
            'barde' => 'plume',
            'chasseur' || 'chasseuse' => 'plume',
            'marchand' || 'marchande' => 'toque',
            'meunier' || 'meuniere' || 'aubergiste' => _g.nextBool() ? 'bonnet' : '',
            'soigneur' || 'soigneuse' || 'pretre' || 'pretresse' => 'cercle',
            'forgeron' || 'forgeronne' => 'bandeau',
            'erudit' || 'erudite' => 'lunettes',
            _ => '',
          },
      };

  void _buste(Canvas c, String r, String e, double bas, Color peau, double l) {
    final (tenue, garni) = _tenue(r, e);
    final large = e == 'orque' || e == 'troll' ? 48.0 : e == 'nain' ? 44.0 : 39.0, y = bas + 3;
    // Le cou.
    c.drawRect(Rect.fromLTRB(50 - l * 0.46, bas - 14, 50 + l * 0.46, y + 10), _p(_sombre(peau, 0.25)));
    final corps = Path()
      ..moveTo(50 - large, 104)
      ..quadraticBezierTo(50 - large + 3, y + 6, 50 - l * 0.62, y + 1)
      ..quadraticBezierTo(50, y + 13, 50 + l * 0.62, y + 1)
      ..quadraticBezierTo(50 + large - 3, y + 6, 50 + large, 104)
      ..close();
    c.drawPath(corps, _p(tenue));
    c.save();
    c.clipPath(corps);
    c.drawRect(Rect.fromLTRB(62, 0, 100, 104), _p(_sombre(tenue, 0.16)));
    final matiere = _dit('tenue');
    final plates = matiere == '' ? r.startsWith('guerri') || r == 'garde' || e == 'garde' || e == 'capitaine' : matiere == 'plaques';
    if (matiere == 'plaques') {
      // Un plastron bombé, sous les épaulières.
      const fer = Color(0xFFA7B1BC);
      c.drawRect(const Rect.fromLTRB(0, 0, 100, 104), _p(fer));
      c.drawRect(const Rect.fromLTRB(52, 0, 100, 104), _p(_sombre(fer, 0.16)));
      c.drawLine(Offset(52, y + 8), const Offset(52, 104), _t(_claire(fer, 0.5), 1.4));
      for (final k in [0.55, 0.85]) {
        c.drawLine(Offset(50 - large, y + (104 - y) * k + 3), Offset(50 + large, y + (104 - y) * k + 3), _t(_sombre(fer, 0.4), 1.2));
      }
    }
    if (matiere == 'mailles') {
      const fer = Color(0xFF7D8791);
      c.drawRect(const Rect.fromLTRB(0, 0, 100, 104), _p(_sombre(fer, 0.28)));
      for (var j = 0; j * 3.2 + y < 106; j++) {
        for (var x = 50 - large + (j.isEven ? 0 : 2); x < 50 + large; x += 4) {
          c.drawArc(Rect.fromCenter(center: Offset(x, y + j * 3.2), width: 4.2, height: 4.2), 0.2, pi - 0.4, false, _t(x > 62 ? fer : _claire(fer, 0.28), 1.1));
        }
      }
      c.drawPath(Path()..addPolygon([Offset(50 - l * 0.7, y + 1), Offset(50, y + 17), Offset(50 + l * 0.7, y + 1)], false), _t(garni, 3.4));
    } else if (matiere == 'cuir') {
      const cuir = Color(0xFF7A4F2E);
      c.drawRect(const Rect.fromLTRB(0, 0, 100, 104), _p(cuir));
      c.drawRect(const Rect.fromLTRB(62, 0, 100, 104), _p(_sombre(cuir, 0.18)));
      for (final x in [-1, 1]) {
        c.drawPath(_forme([(50 + x * l * 0.6, y + 1), (50 + x * large, y + 8), (50 + x * large, y + 26), (50 + x * (large - 14), y + 22)]), _p(_sombre(cuir, 0.3)));
        c.drawLine(Offset(50 + x * l * 0.62, y + 3), Offset(50 + x * 7, 104), _t(_sombre(cuir, 0.42), 1.6));
      }
      for (var i = 0; i < 4; i++) {
        final o = Offset(50, y + 15 + i * 7);
        c.drawLine(o + const Offset(-5, -2), o + const Offset(5, 2), _t(_claire(cuir, 0.45), 1.3));
        c.drawLine(o + const Offset(5, -2), o + const Offset(-5, 2), _t(_claire(cuir, 0.45), 1.3));
      }
    } else if (plates) {
      for (final x in [-1, 1]) {
        final o = Offset(50 + x * large * 0.78, y + 15);
        for (final (t, q) in [(17.0, _sombre(const Color(0xFF9AA5B1), 0.25)), (14.0, const Color(0xFF9AA5B1)), (10.0, const Color(0xFFB9C2CC))]) {
          c.drawCircle(o, t, _p(q));
        }
      }
      c.drawPath(_forme([(50 - 9, y + 6), (50 + 9, y + 6), (50 + 5, 104), (50 - 5, 104)]), _p(garni));
    } else if (r == 'aubergiste' || r.startsWith('forgeron')) {
      c.drawPath(_forme([(38, y + 11), (62, y + 11), (66, 104), (34, 104)]), _p(garni));
      c.drawLine(Offset(39, y + 12), Offset(33, y - 2), _t(garni, 3));
      c.drawLine(Offset(61, y + 12), Offset(67, y - 2), _t(garni, 3));
    } else if (e == 'gobelin' || e == 'orque' || e == 'troll') {
      for (var i = 0; i < 9; i++) {
        final x = 50 - large + i * large / 4;
        c.drawPath(_forme([(x - 7, y + 4), (x + 7, y + 4), (x + 1, y + 17)]), _p(i.isEven ? garni : _sombre(garni, 0.25)));
      }
      c.drawLine(Offset(50 - large, y + 22), Offset(50 + 10, 104), _t(const Color(0xFF2E2119), 4));
    } else {
      // Un col en V, et une broche.
      c.drawPath(Path()..addPolygon([Offset(50 - l * 0.7, y + 1), Offset(50, y + 21), Offset(50 + l * 0.7, y + 1)], false), _t(garni, 3.4));
      if (r != 'meunier') c.drawCircle(Offset(50, y + 21), 2.7, _p(_claire(garni, 0.3)));
    }
    c.restore();
  }

  void _oreilles(Canvas c, String e, double l, double cy, Color peau) {
    for (final x in [-1, 1]) {
      final q = x < 0 ? peau : _sombre(peau, 0.13);
      if (e == 'felide') {
        c.drawPath(_forme([(50 + x * (l + 1), cy - 12), (50 + x * (l + 3), cy - 37), (50 + x * 4, cy - 23)]), _p(q));
        c.drawPath(_forme([(50 + x * (l - 1.5), cy - 16), (50 + x * (l + 0.5), cy - 31), (50 + x * 9, cy - 23)]), _p(const Color(0xFFD99A92)));
        continue;
      }
      if (e == 'sang-dragon') continue;
      final pointe = switch (e) { 'elfe' => (15.0, 15.0), 'gobelin' => (26.0, 10.0), 'demi-orc' || 'orque' => (8.0, 8.0), 'gnome' || 'halfelin' => (7.0, 9.0), 'troll' => (13.0, 2.0), _ => null };
      if (pointe == null) {
        c.drawOval(Rect.fromCenter(center: Offset(50 + x * (l + 0.5), cy + 3), width: 7, height: 11), _p(q));
        c.drawOval(Rect.fromCenter(center: Offset(50 + x * (l + 1), cy + 3), width: 3, height: 6), _p(_sombre(peau, 0.25)));
      } else {
        final (dx, dy) = pointe;
        Path oreille(double k) => Path()
          ..moveTo(50 + x * (l - 2), cy - 3 * k)
          ..quadraticBezierTo(50 + x * (l + dx * 0.5), cy - dy * 0.75 * k, 50 + x * (l + dx * k), cy - dy * k)
          ..quadraticBezierTo(50 + x * (l + dx * 0.6 * k), cy + 5 * k, 50 + x * (l - 2), cy + 9 * k)
          ..close();
        c.drawPath(oreille(1), _p(q));
        c.drawPath(oreille(0.6), _p(_sombre(peau, 0.24)));
      }
    }
  }

  void _yeux(Canvas c, String e, double l, double y, Color peau, Color poil, {required bool femme, required bool vieux, required bool hostile}) {
    final tire = switch (e) {
      'gobelin' || 'orque' || 'troll' => const Color(0xFFF2C32E),
      'grand-adversaire' => const Color(0xFFD8262A),
      'felide' => _un(const [Color(0xFF9CC53F), Color(0xFFE5B02F), Color(0xFF5FB6C4)]),
      'sang-dragon' => const Color(0xFFF0B429),
      _ => _un(const [Color(0xFF5A3B22), Color(0xFF3E6E8C), Color(0xFF4F7A45), Color(0xFF6D5A3A), Color(0xFF7A8792)]),
    };
    final iris = switch (_dit('yeux')) {
      'bruns' => const Color(0xFF5A3B22),
      'bleus' => const Color(0xFF3A78B0),
      'verts' => const Color(0xFF4C8C43),
      'gris' => const Color(0xFF80898F),
      'noirs' => const Color(0xFF241D1C),
      'dores' => const Color(0xFFE0A62B),
      'rouges' => const Color(0xFFC7312B),
      _ => tire,
    };
    final fente = e == 'felide' || e == 'sang-dragon', d = l * 0.46, larg = (e == 'gobelin' ? 9.4 : femme || fente || e == 'elfe' ? 8.8 : 7.8).toDouble(), haut = hostile ? 4.4 : femme || fente ? 6.0 : 5.0;
    for (final x in [-1, 1]) {
      final o = Offset(50 + x * d, y);
      final oeil = Path()
        ..moveTo(o.dx - larg / 2, o.dy + (x < 0 && hostile ? -1 : 0.6))
        ..quadraticBezierTo(o.dx, o.dy - haut, o.dx + larg / 2, o.dy + (x > 0 && hostile ? -1 : 0.6))
        ..quadraticBezierTo(o.dx, o.dy + haut * 0.8, o.dx - larg / 2, o.dy + (x < 0 && hostile ? -1 : 0.6));
      c.drawPath(oeil, _p(e == 'grand-adversaire' ? const Color(0xFF2B0E14) : fente ? iris : const Color(0xFFFBF6EA)));
      c.save();
      c.clipPath(oeil);
      if (fente) {
        c.drawOval(Rect.fromCenter(center: o, width: 1.9, height: 7), _p(const Color(0xFF14100E)));
      } else {
        c.drawCircle(o, 2.5, _p(iris));
        c.drawCircle(o, 1.25, _p(const Color(0xFF14100E)));
      }
      c.drawCircle(o + const Offset(-0.9, -1), 0.75, _p(Colors.white));
      c.restore();
      c.drawPath(
          Path()
            ..moveTo(o.dx - larg / 2, o.dy + 0.4)
            ..quadraticBezierTo(o.dx, o.dy - haut, o.dx + larg / 2, o.dy + 0.4),
          _t(const Color(0xFF2A1A18), femme ? 1.5 : 1));
      if (e == 'felide' || e == 'sang-dragon') continue;
      final sy = o.dy - haut - 1.6, ep = femme ? 1.4 : e == 'nain' || hostile ? 3.0 : 2.2;
      c.drawLine(Offset(o.dx - x * larg * 0.52, sy + (hostile ? 2.4 : 0.4)), Offset(o.dx + x * larg * 0.58, sy - (hostile ? 1.2 : 0)), _t(e == 'gobelin' || e == 'troll' ? _sombre(peau, 0.35) : _sombre(poil, 0.1), ep));
    }
  }

  void _cheveux(Canvas c, double l, double h, double cy, Color q, {required bool femme, required bool orque, int? style, bool chignon = false}) {
    final haut = cy - h * 0.92, tire = _g.nextInt(4);
    style ??= tire;
    if (orque) {
      // Une crête, ou une queue nouée au sommet.
      c.drawPath(
          Path()
            ..moveTo(44, haut + 6)
            ..quadraticBezierTo(44, haut - 14, 53, haut - 17)
            ..quadraticBezierTo(61, haut - 8, 56, haut + 6)
            ..close(),
          _p(q));
      return;
    }
    final p = Path()
      ..moveTo(50 - l - 1.5, cy - 1)
      ..cubicTo(50 - l - 5, cy - h * 1.32, 50 + l + 5, cy - h * 1.32, 50 + l + 1.5, cy - 1);
    switch (style) {
      case 0: // une raie sur le côté
        p
          ..quadraticBezierTo(50 + l, cy - 12, 50 + l * 0.4, cy - h * 0.62)
          ..quadraticBezierTo(50 - l * 0.2, cy - h * 0.62, 50 - l * 0.5, cy - h * 0.72)
          ..quadraticBezierTo(50 - l * 0.85, cy - h * 0.5, 50 - l - 1.5, cy - 1);
      case 1: // une frange
        p
          ..lineTo(50 + l * 0.86, cy - h * 0.38)
          ..lineTo(50 + l * 0.4, cy - h * 0.52)
          ..lineTo(50 + l * 0.15, cy - h * 0.36)
          ..lineTo(50 - l * 0.2, cy - h * 0.52)
          ..lineTo(50 - l * 0.5, cy - h * 0.36)
          ..lineTo(50 - l * 0.86, cy - h * 0.46);
      case 2: // tirés en arrière
        p
          ..quadraticBezierTo(50 + l * 0.9, cy - h * 0.55, 50 + l * 0.3, cy - h * 0.76)
          ..quadraticBezierTo(50, cy - h * 0.82, 50 - l * 0.3, cy - h * 0.76)
          ..quadraticBezierTo(50 - l * 0.9, cy - h * 0.55, 50 - l - 1.5, cy - 1);
      default: // une raie au milieu
        p
          ..quadraticBezierTo(50 + l * 0.95, cy - h * 0.3, 50, cy - h * 0.84)
          ..quadraticBezierTo(50 - l * 0.95, cy - h * 0.3, 50 - l - 1.5, cy - 1);
    }
    c.drawPath(p..close(), _p(q));
    if (chignon || (femme && style == 2)) c.drawCircle(Offset(50, cy - h * 1.14), 7.5, _p(_sombre(q, 0.1)));
    c.drawPath(
        Path()
          ..moveTo(50 - l * 0.7, cy - h * 0.82)
          ..quadraticBezierTo(50 - l * 0.2, cy - h * 1.06, 50 + l * 0.35, cy - h * 0.96),
        _t(_claire(q, 0.22), 1.6));
  }

  void _barbe(Canvas c, String e, double l, double h, double cy, Color q, {required bool longue}) {
    final bas = longue ? cy + h + 24 : cy + h + 3, by = cy + h * 0.68;
    final p = Path()
      ..fillType = PathFillType.evenOdd
      ..moveTo(50 - l - 0.5, cy + 2)
      ..quadraticBezierTo(50 - l * 1.05, cy + h * 0.8, 50 - (longue ? l * 0.55 : 9), bas - 4)
      ..quadraticBezierTo(50, bas + 4, 50 + (longue ? l * 0.55 : 9), bas - 4)
      ..quadraticBezierTo(50 + l * 1.05, cy + h * 0.8, 50 + l + 0.5, cy + 2)
      ..quadraticBezierTo(50 + l * 0.8, by - 6, 50 + 5, by - 5)
      ..quadraticBezierTo(50, by - 3, 50 - 5, by - 5)
      ..quadraticBezierTo(50 - l * 0.8, by - 6, 50 - l - 0.5, cy + 2)
      ..addOval(Rect.fromCenter(center: Offset(50, by + 1.2), width: 12, height: 4.6));
    c.drawPath(p, _p(q));
    final m = _t(_sombre(q, 0.28), 0.9);
    for (final x in longue ? [-8.0, -3.0, 3.0, 8.0] : [-4.0, 4.0]) {
      c.drawLine(Offset(50 + x, by + 7), Offset(50 + x * 0.7, bas - 4), m);
    }
    if (e == 'nain' && longue) {
      c.drawRRect(RRect.fromRectAndRadius(Rect.fromCenter(center: Offset(50, bas - 8), width: l * 0.95, height: 4.2), const Radius.circular(2)), _p(const Color(0xFFD1A33F)));
    }
  }

  void _pelage(Canvas c, Color q, double cy, double l, double h) {
    final f = _t(_sombre(q, 0.45), 2.1);
    for (final (x, y, a, b) in [(0.0, -0.95, 0.0, -0.55), (-0.3, -0.9, -0.2, -0.58), (0.3, -0.9, 0.2, -0.58)]) {
      c.drawLine(Offset(50 + l * x, cy + h * y), Offset(50 + l * a, cy + h * b), f);
    }
    for (final x in [-1, 1]) {
      for (final y in [0.18, 0.4]) {
        c.drawLine(Offset(50 + x * l, cy + h * y), Offset(50 + x * l * 0.66, cy + h * (y + 0.05)), f);
      }
    }
  }

  void _museau(Canvas c, double cy, Color q) {
    final blanc = _claire(q, 0.62);
    for (final x in [-1, 1]) {
      c.drawOval(Rect.fromCenter(center: Offset(50 + x * 5, cy + 14), width: 12.5, height: 10), _p(blanc));
    }
    c.drawOval(Rect.fromCenter(center: Offset(50, cy + 19), width: 10, height: 7), _p(blanc));
    c.drawPath(_forme([(46.2, cy + 7), (53.8, cy + 7), (50, cy + 11.4)]), _p(const Color(0xFF8C4A48)));
    c.drawPath(
        Path()
          ..moveTo(44, cy + 16)
          ..quadraticBezierTo(48.5, cy + 18, 50, cy + 11)
          ..quadraticBezierTo(51.5, cy + 18, 56, cy + 16),
        _t(const Color(0xFF3A2320), 1.1));
    for (final x in [-1, 1]) {
      for (final dy in [-2.5, 0.5, 3.5]) {
        c.drawLine(Offset(50 + x * 9, cy + 13 + dy * 0.4), Offset(50 + x * 27, cy + 12 + dy * 1.6), _t(const Color(0xCCFFF8EA), 0.6));
      }
    }
  }

  /// La capuche passe derrière la tête, puis son bord devant.
  void _capuche(Canvas c, Color q, {bool derriere = false, double y = 0}) {
    c.save();
    c.translate(0, y);
    if (derriere) {
      c.drawPath(
          Path()
            ..moveTo(18, 84)
            ..quadraticBezierTo(14, 8, 50, 6)
            ..quadraticBezierTo(86, 8, 82, 84)
            ..close(),
          _p(_sombre(q, 0.45)));
    } else {
      c.drawPath(
          Path()
            ..fillType = PathFillType.evenOdd
            ..moveTo(14, 90)
            ..quadraticBezierTo(8, 6, 50, 1)
            ..quadraticBezierTo(92, 6, 86, 90)
            ..quadraticBezierTo(50, 84, 14, 90)
            ..moveTo(28, 80)
            ..quadraticBezierTo(22, 20, 50, 15)
            ..quadraticBezierTo(78, 20, 72, 80)
            ..quadraticBezierTo(50, 77, 28, 80),
          _p(q));
      c.drawPath(
          Path()
            ..moveTo(28, 80)
            ..quadraticBezierTo(22, 20, 50, 15)
            ..quadraticBezierTo(78, 20, 72, 80),
          _t(_sombre(q, 0.35), 2));
    }
    c.restore();
  }

  void _poserCoiffe(Canvas c, String coiffe, String r, String e, double l, double h, double cy) {
    final haut = cy - h * 0.92;
    final (tenue, garni) = _tenue(r, e);
    switch (coiffe) {
      case 'casque':
        const fer = Color(0xFF98A3AF);
        final p = Path()
          ..moveTo(50 - l - 3.5, cy + 8)
          ..lineTo(50 - l - 3.5, cy - 8)
          ..cubicTo(50 - l - 2, cy - h * 1.5, 50 + l + 2, cy - h * 1.5, 50 + l + 3.5, cy - 8)
          ..lineTo(50 + l + 3.5, cy + 8)
          ..lineTo(50 + l - 2, cy + 6)
          ..lineTo(50 + l - 2.5, cy - 8)
          ..lineTo(50 - l + 2.5, cy - 8)
          ..lineTo(50 - l + 2, cy + 6)
          ..close();
        c.drawPath(p, _p(fer));
        c.drawRect(Rect.fromLTRB(50 - l - 3.5, cy - 12.5, 50 + l + 3.5, cy - 8), _p(_sombre(fer, 0.3)));
        c.drawRect(Rect.fromLTRB(48, cy - 10, 52, cy + 7), _p(_sombre(fer, 0.2)));
        c.drawPath(
            Path()
              ..moveTo(50 - l * 0.6, cy - h * 0.8)
              ..quadraticBezierTo(50 - l * 0.3, cy - h * 1.14, 50, cy - h * 1.18),
            _t(const Color(0xFFD7DEE5), 2));
        if (e == 'capitaine' || r.startsWith('guerri')) {
          c.drawPath(
              Path()
                ..moveTo(47, cy - h * 1.2)
                ..quadraticBezierTo(50, cy - h * 1.75, 78, cy - h * 1.1)
                ..quadraticBezierTo(60, cy - h * 1.3, 53, cy - h * 1.16)
                ..close(),
              _p(const Color(0xFFA32A28)));
        }
      case 'capuche':
        _capuche(c, tenue, y: cy - 46);
      case 'pointu':
        final q = tenue;
        c.drawPath(
            Path()
              ..moveTo(50 - l + 1, haut + 7)
              ..quadraticBezierTo(44, haut - 16, 62, haut - 30)
              ..quadraticBezierTo(58, haut - 14, 50 + l - 1, haut + 7)
              ..close(),
            _p(q));
        c.drawOval(Rect.fromCenter(center: Offset(50, haut + 8), width: l * 3.3, height: 10.5), _p(_sombre(q, 0.18)));
        c.drawPath(
            Path()
              ..moveTo(50 - l + 1, haut + 5)
              ..quadraticBezierTo(50, haut + 10, 50 + l - 1, haut + 5)
              ..lineTo(50 + l - 2.5, haut + 0.5)
              ..quadraticBezierTo(50, haut + 5, 50 - l + 2.5, haut + 0.5)
              ..close(),
            _p(garni));
      case 'plume':
        final q = r == 'barde' ? tenue : const Color(0xFF5B6B3A);
        c.drawPath(
            Path()
              ..moveTo(50 - l - 3, haut + 9)
              ..quadraticBezierTo(50 - l, haut - 9, 52, haut - 7)
              ..quadraticBezierTo(50 + l + 2, haut - 5, 50 + l + 7, haut + 5)
              ..quadraticBezierTo(50, haut + 7, 50 - l - 3, haut + 9),
            _p(q));
        c.drawPath(
            Path()
              ..moveTo(50 + l * 0.5, haut + 3)
              ..quadraticBezierTo(50 + l + 2, haut - 22, 50 + l + 15, haut - 17)
              ..quadraticBezierTo(50 + l + 7, haut - 7, 50 + l * 0.5, haut + 3),
            _p(r == 'barde' ? const Color(0xFFF3E3B0) : const Color(0xFFB8452E)));
      case 'toque':
        c.drawRRect(RRect.fromRectAndRadius(Rect.fromLTRB(50 - l - 2, haut - 9, 50 + l + 2, haut + 5), const Radius.circular(8)), _p(tenue));
        c.drawRRect(RRect.fromRectAndRadius(Rect.fromLTRB(50 - l - 3, haut + 1, 50 + l + 3, haut + 9), const Radius.circular(4)), _p(const Color(0xFF6B4A32)));
        c.drawCircle(Offset(50, haut + 5), 2.4, _p(garni));
      case 'bonnet':
        c.drawPath(
            Path()
              ..moveTo(50 - l - 2, haut + 10)
              ..cubicTo(50 - l - 4, haut - 15, 50 + l + 4, haut - 15, 50 + l + 2, haut + 10)
              ..quadraticBezierTo(50, haut + 3, 50 - l - 2, haut + 10),
            _p(const Color(0xFFEFE7D6)));
        c.drawPath(
            Path()
              ..moveTo(50 - l - 2, haut + 10)
              ..quadraticBezierTo(50, haut + 3, 50 + l + 2, haut + 10),
            _t(const Color(0xFFC9BDA4), 2.4));
      case 'cercle' || 'bandeau':
        final or = coiffe == 'cercle';
        c.drawPath(
            Path()
              ..moveTo(50 - l - 0.5, cy - h * 0.4)
              ..quadraticBezierTo(50, cy - h * 0.66, 50 + l + 0.5, cy - h * 0.4),
            _t(or ? const Color(0xFFD6AE4A) : garni, or ? 2 : 4));
        if (or) c.drawCircle(Offset(50, cy - h * 0.53), 2.5, _p(const Color(0xFF4FA3A0)));
      case 'lunettes':
        for (final x in [-1, 1]) {
          c.drawCircle(Offset(50 + x * l * 0.46, cy + 1), 6.2, _t(const Color(0xFF8C6A2E), 1.3));
        }
        c.drawLine(Offset(50 - l * 0.46 + 6, cy), Offset(50 + l * 0.46 - 6, cy), _t(const Color(0xFF8C6A2E), 1.3));
      case 'couronne':
        c.drawPath(
            _forme([(50 - l - 1, haut + 9), (50 - l - 5, haut - 12), (50 - l * 0.55, haut - 1), (50 - l * 0.35, haut - 18), (50, haut - 3), (50 + l * 0.35, haut - 18), (50 + l * 0.55, haut - 1), (50 + l + 5, haut - 12), (50 + l + 1, haut + 9)]),
            _p(const Color(0xFF3B3540)));
        c.drawLine(Offset(50 - l - 1, haut + 7), Offset(50 + l + 1, haut + 7), _t(garni, 2.4));
        c.drawCircle(Offset(50, haut + 2), 2.8, _p(const Color(0xFFD8262A)));
    }
  }

  // ------------------------------------------------------------------ bêtes et morts

  void _loup(Canvas c, Color q, {bool taches = false}) {
    c.drawPath(_forme([(14, 102), (20, 68), (12, 60), (24, 54), (20, 42), (80, 42), (76, 54), (88, 60), (80, 68), (86, 102)]), _p(_sombre(q, 0.3)));
    for (final x in [-1, 1]) {
      c.drawPath(_forme([(50 + x * 30, 42), (50 + x * 29, 8), (50 + x * 8, 28)]), _p(_sombre(q, 0.15)));
      c.drawPath(_forme([(50 + x * 26, 36), (50 + x * 26, 17), (50 + x * 13, 29)]), _p(const Color(0xFF4A3A3C)));
    }
    c.drawPath(_forme([(50, 24), (70, 30), (80, 50), (72, 58), (76, 66), (60, 74), (50, 92), (40, 74), (24, 66), (28, 58), (20, 50), (30, 30)]), _p(q));
    c.drawPath(_forme([(50, 50), (62, 60), (60, 74), (50, 92), (40, 74), (38, 60)]), _p(_claire(q, 0.5)));
    c.drawPath(_forme([(50, 24), (56, 50), (50, 60), (44, 50)]), _p(_sombre(q, 0.28)));
    if (taches) {
      for (final (x, y, t) in [(30.0, 34.0, 2.6), (37.0, 29.0, 2.0), (27.0, 46.0, 2.2), (70.0, 34.0, 2.6), (63.0, 29.0, 2.0), (73.0, 46.0, 2.2), (24.0, 80.0, 4.0), (32.0, 92.0, 4.4), (74.0, 82.0, 4.2), (68.0, 95.0, 3.8)]) {
        c.drawCircle(Offset(x, y), t, _p(_sombre(q, 0.55)));
      }
    }
    for (final x in [-1, 1]) {
      c.drawPath(_forme([(50 + x * 10, 51), (50 + x * 23, 43), (50 + x * 21, 51), (50 + x * 14, 54)]), _p(const Color(0xFFF3C63A)));
      c.drawCircle(Offset(50 + x * 16.5, 49.5), 2, _p(const Color(0xFF14100E)));
      c.drawLine(Offset(50 + x * 8, 49), Offset(50 + x * 25, 39), _t(_sombre(q, 0.5), 2.4));
    }
    c.drawOval(const Rect.fromLTRB(43.5, 68, 56.5, 77), _p(const Color(0xFF1B1517)));
    c.drawPath(_forme([(39, 79), (50, 82), (61, 79), (55, 91), (45, 91)]), _p(const Color(0xFF3A1216)));
    for (final x in [-1, 1]) {
      c.drawPath(_forme([(50 + x * 9.5, 79.5), (50 + x * 5.5, 80.5), (50 + x * 7, 88)]), _p(const Color(0xFFF6EFDC)));
    }
  }

  /// Une large tête ronde : l'ours des glaces, ou un grand félin.
  void _ours(Canvas c, Color q, {bool fauve = false}) {
    c.drawOval(const Rect.fromLTRB(4, 62, 96, 140), _p(_sombre(q, 0.22)));
    for (final x in [-1, 1]) {
      c.drawCircle(Offset(50 + x * 25, 23), 11, _p(_sombre(q, 0.14)));
      c.drawCircle(Offset(50 + x * 24, 24), 6, _p(fauve ? const Color(0xFF7E4A34) : const Color(0xFF9A8C88)));
    }
    c.drawOval(const Rect.fromLTRB(17, 16, 83, 84), _p(q));
    c.drawOval(const Rect.fromLTRB(33, 48, 67, 86), _p(_claire(q, 0.55)));
    if (fauve) {
      for (final (x, y, r) in [(50.0, 22.0, 3.0), (42.0, 27.0, 2.6), (58.0, 27.0, 2.6), (50.0, 32.0, 2.4), (34.0, 30.0, 3.0), (66.0, 30.0, 3.0), (24.0, 44.0, 3.0), (76.0, 44.0, 3.0), (25.0, 56.0, 3.2), (75.0, 56.0, 3.2), (29.0, 68.0, 2.8), (71.0, 68.0, 2.8), (18.0, 88.0, 4.5), (34.0, 94.0, 4.0), (66.0, 94.0, 4.0), (82.0, 88.0, 4.5)]) {
        c.drawCircle(Offset(x, y), r, _t(const Color(0xFF4A2D1A), 1.8));
      }
    }
    for (final x in [-1, 1]) {
      c.drawOval(Rect.fromCenter(center: Offset(50 + x * 14, 45), width: fauve ? 11 : 7, height: fauve ? 7 : 6.5), _p(fauve ? const Color(0xFFE8C23A) : const Color(0xFF1D1716)));
      c.drawCircle(Offset(50 + x * 14, 45), 2, _p(const Color(0xFF14100E)));
      c.drawCircle(Offset(50 + x * 14 - 1, 43.8), 0.9, _p(Colors.white));
      c.drawLine(Offset(50 + x * 7, 42), Offset(50 + x * 22, 36.5), _t(_sombre(q, 0.45), 2.6));
    }
    c.drawOval(const Rect.fromLTRB(42.5, 53, 57.5, 62), _p(const Color(0xFF231A1B)));
    c.drawPath(_forme([(38, 69), (50, 66), (62, 69), (58, 81), (42, 81)]), _p(const Color(0xFF45161A)));
    for (final x in [-1, 1]) {
      c.drawPath(_forme([(50 + x * 10, 69), (50 + x * 5.5, 68), (50 + x * 7, 77)]), _p(const Color(0xFFF6EFDC)));
    }
  }

  void _scorpion(Canvas c) {
    const q = Color(0xFF5A3320);
    for (final x in [-1, 1]) {
      for (var i = 0; i < 4; i++) {
        c.drawPath(Path()..addPolygon([Offset(50 + x * 12, 62 + i * 6), Offset(50.0 + x * (30 + i), 56 + i * 9), Offset(50.0 + x * (38 + i), 72 + i * 9)], false), _t(_sombre(q, 0.25), 3.4));
      }
      c.drawPath(Path()..addPolygon([Offset(50 + x * 12, 80), Offset(50 + x * 32, 88), Offset(50 + x * 36, 74)], false), _t(q, 6));
      c.drawOval(Rect.fromCenter(center: Offset(50 + x * 36, 68), width: 15, height: 20), _p(_claire(q, 0.1)));
      c.drawPath(_forme([(50 + x * 36, 70), (50 + x * 31, 50), (50 + x * 37, 58), (50 + x * 43, 50)]), _p(_claire(q, 0.1)));
    }
    final queue = [const Offset(50, 46), const Offset(58, 36), const Offset(62, 25), const Offset(57, 14), const Offset(46, 10)];
    for (final (i, o) in queue.indexed) {
      c.drawCircle(o, 8 - i * 0.7, _p(i.isEven ? q : _claire(q, 0.12)));
    }
    c.drawPath(_forme([(44, 4), (48, 16), (32, 24)]), _p(const Color(0xFFE8B04A)));
    for (var i = 0; i < 5; i++) {
      c.drawOval(Rect.fromCenter(center: Offset(50, 50 + i * 7), width: 24 + i * 2.5, height: 13), _p(i.isEven ? q : _claire(q, 0.12)));
    }
    c.drawOval(const Rect.fromLTRB(35, 76, 65, 97), _p(q));
    for (final x in [-5.0, 5.0]) {
      c.drawCircle(Offset(50 + x, 86), 2.6, _p(const Color(0xFFE9442E)));
    }
  }

  void _serpent(Canvas c) {
    const q = Color(0xFF8A7A34);
    for (final (y, l) in [(92.0, 78.0), (80.0, 62.0), (69.0, 46.0)]) {
      c.drawOval(Rect.fromCenter(center: Offset(50, y), width: l, height: 22), _p(_sombre(q, 0.4)));
      c.drawOval(Rect.fromCenter(center: Offset(50, y - 2), width: l - 3, height: 18), _p(q));
      for (var x = -l / 2 + 9; x < l / 2 - 6; x += 11) {
        c.drawPath(_forme([(50 + x, y - 7), (50 + x + 5, y - 2), (50 + x, y + 4), (50 + x - 5, y - 2)]), _p(const Color(0xFF4A3A1C)));
      }
    }
    c.drawPath(
        Path()
          ..moveTo(42, 70)
          ..cubicTo(34, 54, 60, 50, 46, 34)
          ..lineTo(60, 30)
          ..cubicTo(74, 50, 54, 56, 60, 70)
          ..close(),
        _p(_sombre(q, 0.12)));
    c.drawPath(_forme([(50, 10), (64, 16), (69, 28), (60, 42), (50, 47), (40, 42), (31, 28), (36, 16)]), _p(q));
    c.drawPath(_forme([(50, 12), (57, 22), (50, 34), (43, 22)]), _p(const Color(0xFF4A3A1C)));
    for (final x in [-1, 1]) {
      c.drawPath(_forme([(50 + x * 8, 29), (50 + x * 16, 24), (50 + x * 15, 31), (50 + x * 10, 33)]), _p(const Color(0xFFF6C431)));
      c.drawLine(Offset(50 + x * 12, 25.5), Offset(50 + x * 12, 32), _t(const Color(0xFF14100E), 1.3));
      c.drawLine(const Offset(50, 52), Offset(50 + x * 4, 58), _t(const Color(0xFFC6283A), 1.5));
    }
    c.drawLine(const Offset(50, 44), const Offset(50, 52), _t(const Color(0xFFC6283A), 1.8));
  }

  void _crabe(Canvas c) {
    const q = Color(0xFFB8482F);
    for (final x in [-1, 1]) {
      for (var i = 0; i < 4; i++) {
        c.drawPath(Path()..addPolygon([Offset(50.0 + x * 24, 62 + i * 4), Offset(50.0 + x * (40 + i), 62 + i * 7), Offset(50.0 + x * (44 - i * 2), 80 + i * 6)], false), _t(_sombre(q, 0.25), 4));
      }
      c.drawLine(Offset(50 + x * 24, 54), Offset(50 + x * 36, 40), _t(q, 7));
      c.drawOval(Rect.fromCenter(center: Offset(50 + x * 35, 28), width: 22, height: 27), _p(_claire(q, 0.1)));
      c.drawPath(_forme([(50 + x * 35, 30), (50 + x * 27, 10), (50 + x * 35, 15), (50 + x * 42, 8)]), _p(const Color(0xFF8FB7BF)));
      c.drawLine(Offset(50 + x * 9, 50), Offset(50 + x * 9, 37), _t(q, 3));
      c.drawCircle(Offset(50 + x * 9, 35), 4.4, _p(const Color(0xFF1B1517)));
      c.drawCircle(Offset(50 + x * 9 - 1.2, 33.8), 1.3, _p(Colors.white));
    }
    c.drawOval(const Rect.fromLTRB(20, 45, 80, 88), _p(q));
    c.drawOval(const Rect.fromLTRB(27, 48, 66, 66), _p(_claire(q, 0.14)));
    for (final (x, y) in [(36.0, 70.0), (50.0, 62.0), (64.0, 70.0), (43.0, 56.0), (58.0, 55.0)]) {
      c.drawCircle(Offset(x, y), 2.2, _p(_sombre(q, 0.22)));
    }
    c.drawPath(
        Path()
          ..moveTo(40, 79)
          ..quadraticBezierTo(50, 84, 60, 79),
        _t(_sombre(q, 0.5), 1.8));
  }

  void _araignee(Canvas c, {required bool reine}) {
    final q = reine ? const Color(0xFF5B2442) : _un(const [Color(0xFF3B2F33), Color(0xFF4A3628), Color(0xFF38413A)]);
    for (final x in [-1, 1]) {
      for (var i = 0; i < 4; i++) {
        final a = Offset(50 + x * 16, 56 + i * 4), g = Offset(50 + x * (34 + i * 3), 22 + i * 15), b = Offset(50 + x * (47 + i * 1.0), 52 + i * 16);
        c.drawPath(Path()..addPolygon([a, g, b], false), _t(_sombre(q, 0.25), 5.4 - i * 0.5));
        c.drawPath(Path()..addPolygon([a, g], false), _t(_claire(q, 0.12), 1.4));
      }
    }
    c.drawOval(const Rect.fromLTRB(26, 12, 74, 56), _p(_sombre(q, 0.2)));
    c.drawPath(_forme([(50, 18), (57, 27), (50, 36), (43, 27)]), _p(reine ? const Color(0xFFE2B33F) : const Color(0xFFB4402F)));
    c.drawOval(const Rect.fromLTRB(29, 40, 71, 82), _p(q));
    c.drawOval(const Rect.fromLTRB(34, 43, 58, 60), _p(_claire(q, 0.1)));
    for (final (x, y, r) in [(7.0, 59.0, 5.2), (16.0, 55.0, 3.4), (5.0, 49.5, 2.6), (13.0, 47.5, 2.1)]) {
      for (final s in [-1, 1]) {
        c.drawCircle(Offset(50 + s * x, y), r, _p(reine ? const Color(0xFFB7F04A) : const Color(0xFFC92B2B)));
        c.drawCircle(Offset(50 + s * x - r * 0.3, y - r * 0.3), r * 0.3, _p(Colors.white));
      }
    }
    for (final x in [-1, 1]) {
      c.drawPath(
          Path()
            ..moveTo(50 + x * 12, 74)
            ..quadraticBezierTo(50 + x * 17, 88, 50 + x * 4, 95)
            ..quadraticBezierTo(50 + x * 8, 84, 50 + x * 3, 75)
            ..close(),
          _p(const Color(0xFFE8D9B0)));
    }
    if (reine) c.drawPath(_forme([(35, 17), (31, 1), (41, 9), (50, -1), (59, 9), (69, 1), (65, 17)]), _p(const Color(0xFFE2B33F)));
  }

  void _dragon(Canvas c, Color q, Color ventre, {bool corps = false}) {
    c.drawPath(
        Path()
          ..moveTo(40, 104)
          ..quadraticBezierTo(44, 70, 62, 52)
          ..lineTo(88, 40)
          ..quadraticBezierTo(82, 76, 92, 104)
          ..close(),
        _p(_sombre(q, 0.22)));
    for (var i = 0; i < 6; i++) {
      c.drawLine(Offset(44 + i * 2.6, 98 - i * 8), Offset(58 + i * 3, 99 - i * 8.6), _t(ventre, 4));
    }
    for (final (x, y) in [(88.0, 44.0), (89.0, 58.0), (89.0, 74.0), (91.0, 90.0)]) {
      c.drawPath(_forme([(x - 5, y - 6), (x + 9, y - 2), (x - 4, y + 7)]), _p(_sombre(q, 0.5)));
    }
    for (final (x, d) in [(66.0, 0.0), (76.0, 4.0)]) {
      c.drawPath(
          Path()
            ..moveTo(x - 6, 32 + d)
            ..quadraticBezierTo(x + 6, 20, x + 20, 8 + d)
            ..quadraticBezierTo(x + 14, 26, x + 5, 38 + d)
            ..close(),
          _p(const Color(0xFFE8D9B0)));
    }
    c.drawPath(_forme([(12, 50), (18, 42), (40, 34), (54, 24), (74, 28), (86, 42), (80, 58), (62, 64), (52, 62), (34, 62), (16, 60)]), _p(q));
    c.drawPath(_forme([(18, 64), (34, 65), (54, 64), (68, 62), (58, 74), (36, 74), (22, 71)]), _p(_sombre(q, 0.18)));
    c.drawPath(_forme([(15, 59), (34, 61), (58, 62), (36, 67), (19, 65)]), _p(const Color(0xFF3A1216)));
    for (var x = 20.0; x < 50; x += 6) {
      c.drawPath(_forme([(x - 2, 59.5), (x + 2, 60), (x, 65)]), _p(const Color(0xFFF6EFDC)));
    }
    c.drawPath(_forme([(50, 42), (64, 36), (64, 43), (56, 46)]), _p(const Color(0xFFFFD34A)));
    c.drawOval(const Rect.fromLTRB(57.6, 37.5, 60, 45.5), _p(const Color(0xFF14100E)));
    c.drawLine(const Offset(46, 40), const Offset(68, 32), _t(_sombre(q, 0.45), 3));
    c.drawOval(const Rect.fromLTRB(18, 46, 22.5, 49), _p(_sombre(q, 0.6)));
    for (final (x, y) in [(70.0, 46.0), (76.0, 50.0), (69.0, 54.0), (40.0, 44.0), (34.0, 50.0), (46.0, 52.0)]) {
      c.drawArc(Rect.fromCenter(center: Offset(x, y), width: 6, height: 5), 0, pi, false, _t(_sombre(q, 0.32), 1));
    }
  }

  void _crane(Canvas c, Color os, Color creux, Color? lueur) {
    c.drawRect(const Rect.fromLTRB(44, 72, 56, 104), _p(_sombre(os, 0.35)));
    for (var i = 0; i < 4; i++) {
      c.drawLine(Offset(43, 80 + i * 6.5), Offset(57, 80 + i * 6.5), _t(creux, 1.4));
    }
    for (final x in [-1, 1]) {
      c.drawPath(
          Path()
            ..moveTo(50 + x * 6, 92)
            ..quadraticBezierTo(50 + x * 24, 84, 50 + x * 42, 95),
          _t(_sombre(os, 0.15), 5));
    }
    c.drawPath(
        Path()
          ..moveTo(27, 44)
          ..cubicTo(24, 8, 76, 8, 73, 44)
          ..quadraticBezierTo(73, 58, 64, 62)
          ..lineTo(62, 78)
          ..quadraticBezierTo(50, 84, 38, 78)
          ..lineTo(36, 62)
          ..quadraticBezierTo(27, 58, 27, 44),
        _p(os));
    c.drawPath(
        Path()
          ..moveTo(62, 17)
          ..quadraticBezierTo(73, 27, 73, 44)
          ..quadraticBezierTo(73, 58, 64, 62)
          ..lineTo(62, 78)
          ..quadraticBezierTo(58, 80, 56, 80)
          ..quadraticBezierTo(66, 46, 62, 17),
        _p(_sombre(os, 0.16)));
    for (final x in [-1, 1]) {
      final o = Offset(50 + x * 10.5, 46);
      c.drawPath(_forme([(o.dx - 7, o.dy - 5 - x), (o.dx + 7, o.dy - 5 + x), (o.dx + 6, o.dy + 5), (o.dx, o.dy + 7), (o.dx - 6, o.dy + 5)]), _p(creux));
      if (lueur != null) {
        c.drawCircle(o, 8, Paint()..shader = RadialGradient(colors: [lueur, lueur.withValues(alpha: 0)]).createShader(Rect.fromCircle(center: o, radius: 8)));
        c.drawCircle(o, 1.8, _p(Colors.white));
      }
    }
    c.drawPath(_forme([(50, 53), (54, 61), (50, 59.5), (46, 61)]), _p(creux));
    c.drawLine(const Offset(39, 70), const Offset(61, 70), _t(creux, 1.4));
    for (var x = 41.0; x < 61; x += 3.6) {
      c.drawLine(Offset(x, 66), Offset(x, 74.5), _t(creux, 0.9));
    }
    c.drawPath(Path()..addPolygon(const [Offset(38, 18), Offset(42, 26), Offset(39, 31), Offset(44, 36)], false), _t(creux.withValues(alpha: 0.6), 1));
  }

  @override
  bool shouldRepaint(PeintreVisage o) => o.v != v;
}
