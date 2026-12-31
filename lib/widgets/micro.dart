// Le micro à côté du texte : ce qu'on dit s'ajoute à ce qu'on a écrit.
import 'package:material_ui/material_ui.dart';

import '../dictee.dart';
import '../musique.dart';

class BoutonMicro extends StatefulWidget {
  const BoutonMicro({super.key, required this.controleur});
  final TextEditingController controleur;
  @override
  State<BoutonMicro> createState() => _BoutonMicroState();
}

class _BoutonMicroState extends State<BoutonMicro> {
  bool _active = false, _visible = true;
  String _provisoire = '';
  late final Dictee _dictee = Dictee(
    onTexte: (t) {
      if (!_visible) return;
      final c = widget.controleur, avant = c.text.trimRight();
      final colle = avant.isEmpty || RegExp(r'^[,.…]').hasMatch(t);
      c.value = TextEditingValue(text: '$avant${colle ? '' : ' '}$t', selection: TextSelection.collapsed(offset: avant.length + (colle ? 0 : 1) + t.length));
    },
    onProvisoire: (t) => _changer(() => _provisoire = t),
    onEtat: (a, erreur) {
      Musique.instance.dictee(a);
      _changer(() => _active = a);
      if (erreur != null && _visible) {
        ScaffoldMessenger.of(context)
          ..hideCurrentSnackBar()
          ..showSnackBar(SnackBar(content: Text(erreur)));
      }
    },
  );

  void _changer(VoidCallback f) {
    if (_visible) setState(f);
  }

  @override
  void dispose() {
    _visible = false;
    if (_active) {
      _dictee.arreter();
      Musique.instance.dictee(false);
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => IconButton(
        tooltip: _active ? 'Arrêter la dictée${_provisoire.isEmpty ? '' : ' : $_provisoire'}' : 'Dicter',
        isSelected: _active,
        onPressed: _dictee.basculer,
        icon: const Icon(Icons.mic_none),
        selectedIcon: Icon(Icons.mic, color: Theme.of(context).colorScheme.error),
      );
}
