import 'package:material_ui/material_ui.dart';

import '../reglages.dart';

/// Une partie du panneau de gauche, avec son titre.
class Bloc {
  const Bloc(this.id, this.titre, this.enfants, {this.part = 1});
  final String id, titre;
  final List<Widget> enfants;

  /// Sa part de la hauteur, tant que le joueur n'y a pas touché.
  final double part;
}

/// Des blocs empilés, chacun avec son ascenseur, comme le panneau de gauche de Graphiarium :
/// les poignées entre eux se glissent pour changer leur taille, et un titre touché replie le
/// sien. Les tailles sont retenues dans les réglages.
class PanneauBlocs extends StatefulWidget {
  const PanneauBlocs({super.key, required this.blocs});
  final List<Bloc> blocs;

  @override
  State<PanneauBlocs> createState() => _PanneauBlocsState();
}

class _PanneauBlocsState extends State<PanneauBlocs> {
  static const _poignee = 14.0, _entete = 36.0, _minimum = 64.0;
  late final Map<String, double> _parts = {...Reglages.instance.blocs};
  final Map<String, ScrollController> _defilements = {};

  @override
  void dispose() {
    for (final c in _defilements.values) {
      c.dispose();
    }
    super.dispose();
  }

  double _part(Bloc b) => _parts[b.id] ?? b.part;
  bool _ouvert(Bloc b) => !Reglages.instance.blocsFermes.contains(b.id);

  /// Le bloc ouvert au-dessus de la poignée grandit, celui du dessous rétrécit, ou l'inverse.
  void _glisser(int i, double dy, double place) {
    final dessus = widget.blocs.take(i).where(_ouvert).lastOrNull, dessous = widget.blocs.skip(i).where(_ouvert).firstOrNull;
    if (dessus == null || dessous == null || place <= 0) return;
    final total = widget.blocs.where(_ouvert).fold<double>(0, (s, b) => s + _part(b));
    final mini = _minimum / place * total, a = _part(dessus), b = _part(dessous);
    if (a + b < 2 * mini) return;
    final d = (dy / place * total).clamp(mini - a > 0 ? 0.0 : mini - a, b - mini < 0 ? 0.0 : b - mini);
    setState(() {
      _parts[dessus.id] = a + d;
      _parts[dessous.id] = b - d;
    });
  }

  Future<void> _retenir() => Reglages.instance.modifier((r) => r.blocs = {..._parts});

  Future<void> _basculer(Bloc b) => Reglages.instance.modifier((r) => r.blocsFermes = _ouvert(b) ? {...r.blocsFermes, b.id} : r.blocsFermes.difference({b.id}));

  Widget _separateur(int i, double place) {
    final couleur = Theme.of(context).colorScheme.outlineVariant;
    return MouseRegion(
      cursor: SystemMouseCursors.resizeRow,
      child: GestureDetector(
        key: Key('poignee-${widget.blocs[i].id}'),
        behavior: HitTestBehavior.opaque,
        onVerticalDragUpdate: (d) => _glisser(i, d.delta.dy, place),
        onVerticalDragEnd: (_) => _retenir(),
        child: Semantics(
          label: 'Glisser pour changer la taille des blocs',
          child: SizedBox(
            height: _poignee,
            child: Row(children: [
              Expanded(child: Divider(height: 1, color: couleur)),
              Container(width: 36, height: 5, margin: const EdgeInsets.symmetric(horizontal: 6), decoration: BoxDecoration(color: couleur, borderRadius: BorderRadius.circular(3))),
              Expanded(child: Divider(height: 1, color: couleur)),
            ]),
          ),
        ),
      ),
    );
  }

  Widget _titre(Bloc b) {
    final t = Theme.of(context);
    return InkWell(
      key: Key('bloc-${b.id}'),
      onTap: () => _basculer(b),
      child: SizedBox(
        height: _entete,
        child: Padding(
          padding: const EdgeInsets.only(left: 14, right: 8),
          child: Row(children: [
            Expanded(child: Text(b.titre, style: t.textTheme.titleSmall, overflow: TextOverflow.ellipsis)),
            Icon(_ouvert(b) ? Icons.expand_less : Icons.expand_more, size: 20, color: t.colorScheme.onSurfaceVariant),
          ]),
        ),
      ),
    );
  }

  Widget _contenu(Bloc b) {
    final c = _defilements.putIfAbsent(b.id, ScrollController.new);
    return Scrollbar(
      controller: c,
      thumbVisibility: true,
      child: ListView(controller: c, primary: false, padding: const EdgeInsets.fromLTRB(12, 0, 12, 8), children: b.enfants),
    );
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(builder: (context, c) {
        final blocs = widget.blocs, ouverts = blocs.where(_ouvert).toList();
        final fixe = blocs.length * _entete + (blocs.length - 1) * _poignee;
        // Sur un écran très bas, tout le panneau défile plutôt que d'écraser les blocs.
        final hauteur = [c.maxHeight, fixe + ouverts.length * _minimum].reduce((a, b) => a > b ? a : b);
        final place = hauteur - fixe, total = ouverts.fold<double>(0, (s, b) => s + _part(b));
        return SingleChildScrollView(
          primary: false,
          child: SizedBox(
            height: hauteur,
            child: Column(children: [
              for (final (i, b) in blocs.indexed) ...[
                if (i > 0) _separateur(i, place),
                _titre(b),
                if (_ouvert(b)) Expanded(flex: (_part(b) / total * 100000).round().clamp(1, 100000), child: _contenu(b)),
              ],
            ]),
          ),
        );
      });
}

/// Une ligne verticale que l'on glisse pour élargir un panneau.
class PoigneeLargeur extends StatelessWidget {
  const PoigneeLargeur({super.key, required this.glisser, required this.fini});
  final ValueChanged<double> glisser;
  final VoidCallback fini;

  @override
  Widget build(BuildContext context) {
    final couleur = Theme.of(context).colorScheme.outlineVariant;
    return MouseRegion(
      cursor: SystemMouseCursors.resizeColumn,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onHorizontalDragUpdate: (d) => glisser(d.delta.dx),
        onHorizontalDragEnd: (_) => fini(),
        child: Semantics(
          label: 'Glisser pour changer la largeur du panneau',
          child: SizedBox(
            width: 12,
            child: Stack(alignment: Alignment.center, children: [
              VerticalDivider(width: 1, color: couleur),
              Container(width: 5, height: 36, decoration: BoxDecoration(color: couleur, borderRadius: BorderRadius.circular(3))),
            ]),
          ),
        ),
      ),
    );
  }
}
