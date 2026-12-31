// Fenêtres de l'IA pour les fiches, d'après Graphiarium : remplir ou compléter une fiche,
// décrire son image.
import 'package:material_ui/material_ui.dart';

import '../ia/assistant.dart';
import '../ia/fiches_ia.dart';
import '../ia/image_lue.dart';
import '../modele.dart';
import '../src/rust/api/projet.dart';

mixin _TravailIa<T extends StatefulWidget> on State<T> {
  bool enCours = false, arrete = false;
  String? erreur;

  Future<void> travailler(Future<void> Function() travail) async {
    setState(() {
      enCours = true;
      arrete = false;
      erreur = null;
    });
    try {
      await travail();
    } catch (e) {
      if (mounted && !arrete) setState(() => erreur = '$e');
    } finally {
      if (mounted) setState(() => enCours = false);
    }
  }

  void arreter() {
    arrete = true;
    AssistantIa.instance.arreter();
  }

  @override
  void dispose() {
    if (enCours) arreter();
    super.dispose();
  }

  List<Widget> etat(ThemeData theme, String travail) => [
        if (enCours)
          Padding(
            padding: const EdgeInsets.only(top: 16),
            child: Row(children: [
              const SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2)),
              const SizedBox(width: 12),
              Expanded(child: Text(travail)),
            ]),
          ),
        if (erreur != null) Padding(padding: const EdgeInsets.only(top: 12), child: Text(erreur!, style: TextStyle(color: theme.colorScheme.error))),
      ];
}

/// Générer ou compléter une fiche. Renvoie les valeurs à écrire dans la fiche.
class DialogueGenererFiche extends StatefulWidget {
  const DialogueGenererFiche({super.key, required this.projet, required this.univers, required this.modele, required this.meta, required this.notes});
  final ProjetInfo projet;
  final String univers;
  final Modele modele;
  final Map<String, dynamic> meta;
  final String notes;

  @override
  State<DialogueGenererFiche> createState() => _DialogueGenererFicheState();
}

class _DialogueGenererFicheState extends State<DialogueGenererFiche> with _TravailIa {
  final _idee = TextEditingController();
  bool _preserver = true, _passages = true;

  /// Propositions de l'IA, et celles que le joueur garde.
  Map<String, dynamic>? _proposition;
  final Set<String> _gardes = {};

  String _actuel(String cle) => '${widget.meta[cle] ?? ''}'.trim();
  bool get _vide => widget.modele.champs.every((c) => c.cle == 'nom' || c.estNombre || _actuel(c.cle).isEmpty);

  @override
  void dispose() {
    _idee.dispose();
    super.dispose();
  }

  Future<void> _generer() => travailler(() async {
        final ia = AssistantIa.instance;
        final passages = _passages ? await passagesSur(widget.projet, _actuel('nom'), ia.taille ~/ 3) : '';
        final reponse = await ia.completer(
          consigneFiche(
              univers: widget.univers,
              modele: widget.modele,
              actuel: widget.meta,
              notes: widget.notes,
              idee: _idee.text,
              passages: passages,
              preserver: _preserver),
          maxJetons: 1500,
          temperature: 0.6,
        );
        if (arrete || !mounted) return;
        final p = lireReponseFiche(reponse, widget.modele)
          ..remove('nom')
          // Rien à proposer pour un champ que l'IA recopie tel quel.
          ..removeWhere((k, v) => _actuel(k) == '$v'.trim() || (_preserver && _actuel(k).isNotEmpty));
        if (p.isEmpty) {
          throw const IaException("L'IA n'a rien proposé de nouveau. Décrivez davantage ce que vous attendez, ou décochez « Garder ce qui est déjà rempli ».");
        }
        setState(() {
          _proposition = p;
          _gardes
            ..clear()
            ..addAll(p.keys);
        });
      });

  Widget _formulaire(ThemeData theme) => Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(_vide
            ? "Décrivez votre idée en quelques mots : l'IA remplit la fiche."
            : "L'IA complète la fiche à partir de ce qu'elle contient déjà."),
        const SizedBox(height: 12),
        TextField(
          controller: _idee,
          minLines: 3,
          maxLines: 6,
          textCapitalization: TextCapitalization.sentences,
          decoration: const InputDecoration(
            border: OutlineInputBorder(),
            labelText: 'Ce que vous voulez (facultatif)',
            hintText: "Ex. : une forgeronne bourrue qui cache qu'elle a été soldate",
          ),
        ),
        const SizedBox(height: 8),
        CheckboxListTile(
          contentPadding: EdgeInsets.zero,
          controlAffinity: ListTileControlAffinity.leading,
          value: _passages,
          onChanged: (v) => setState(() => _passages = v ?? true),
          title: const Text('Tenir compte de la partie'),
          subtitle: const Text("L'IA lit les passages où ce nom apparaît."),
        ),
        CheckboxListTile(
          contentPadding: EdgeInsets.zero,
          controlAffinity: ListTileControlAffinity.leading,
          value: _preserver,
          onChanged: (v) => setState(() => _preserver = v ?? true),
          title: const Text('Garder ce qui est déjà rempli'),
          subtitle: const Text('Seuls les champs vides sont proposés.'),
        ),
      ]);

  Widget _propositions(ThemeData theme) {
    final p = _proposition!;
    return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
      const Text('Cochez ce que vous gardez. Vous pourrez retoucher chaque champ dans la fiche.'),
      const SizedBox(height: 8),
      Flexible(
        child: ListView(shrinkWrap: true, children: [
          for (final c in widget.modele.champs)
            if (p.containsKey(c.cle))
              CheckboxListTile(
                contentPadding: EdgeInsets.zero,
                controlAffinity: ListTileControlAffinity.leading,
                value: _gardes.contains(c.cle),
                onChanged: (v) => setState(() => v == true ? _gardes.add(c.cle) : _gardes.remove(c.cle)),
                title: Text(c.titre, style: theme.textTheme.labelLarge),
                subtitle: Text([if (_actuel(c.cle).isNotEmpty) 'Avant : ${_actuel(c.cle)}', p[c.cle] == true ? 'Oui' : '${p[c.cle]}'].join('\n')),
              ),
        ]),
      ),
    ]);
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return AlertDialog(
      title: Text(_vide ? 'Générer la fiche' : 'Compléter la fiche'),
      content: SizedBox(
        width: 640,
        child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Flexible(child: _proposition == null ? SingleChildScrollView(child: _formulaire(theme)) : _propositions(theme)),
          ...etat(theme, "L'IA rédige la fiche…"),
        ]),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: const Text('Annuler')),
        if (enCours)
          OutlinedButton(onPressed: arreter, child: const Text('Arrêter'))
        else if (_proposition != null) ...[
          TextButton(onPressed: () => setState(() => _proposition = null), child: const Text('Recommencer')),
          FilledButton(
            onPressed: _gardes.isEmpty ? null : () => Navigator.pop(context, {for (final k in _gardes) k: _proposition![k]}),
            child: const Text('Remplir la fiche'),
          ),
        ] else
          FilledButton.icon(onPressed: _generer, icon: const Icon(Icons.auto_awesome), label: Text(_vide ? 'Générer' : 'Compléter')),
      ],
    );
  }
}

/// Décrire l'image d'une fiche. Renvoie le texte, et s'il remplace ce que le champ contient.
class DialogueDecrireImage extends StatefulWidget {
  const DialogueDecrireImage({super.key, required this.image, required this.univers, required this.sujet, required this.champ, required this.dejaRempli});
  final String image, univers, sujet;

  /// Titre du champ qui recevra la description.
  final String champ;
  final bool dejaRempli;

  @override
  State<DialogueDecrireImage> createState() => _DialogueDecrireImageState();
}

class _DialogueDecrireImageState extends State<DialogueDecrireImage> with _TravailIa {
  final _demande = TextEditingController(), _texte = TextEditingController();

  @override
  void dispose() {
    _demande.dispose();
    _texte.dispose();
    super.dispose();
  }

  Future<void> _decrire() => travailler(() async {
        final ia = AssistantIa.instance;
        if (!await ia.voit()) {
          throw const IaException("L'IA choisie ne sait pas encore lire les images : roue dentée, onglet « Assistance IA », « Ajouter la lecture des images » sous le modèle.");
        }
        final png = await imageEnPng(widget.image);
        try {
          final r = await ia.completer(consigneDecrireImage(univers: widget.univers, sujet: widget.sujet, demande: _demande.text), image: png.path, maxJetons: 400, temperature: 0.6);
          if (arrete || !mounted) return;
          final t = r.split('</think>').last.trim();
          if (t.isEmpty) throw const IaException("L'IA n'a rien répondu. Réessayez.");
          setState(() => _texte.text = t);
        } finally {
          await png.parent.delete(recursive: true);
        }
      });

  void _finir(bool remplacer) => Navigator.pop(context, (texte: _texte.text.trim(), remplacer: remplacer));

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context), pret = _texte.text.isNotEmpty;
    return AlertDialog(
      title: const Text("Décrire l'image"),
      content: SizedBox(
        width: 560,
        child: SingleChildScrollView(
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text("L'IA regarde l'image et écrit sa description pour le champ « ${widget.champ} »."),
            const SizedBox(height: 12),
            TextField(
              controller: _demande,
              textCapitalization: TextCapitalization.sentences,
              decoration: const InputDecoration(border: OutlineInputBorder(), labelText: 'Précision (facultatif)', hintText: 'Ex. : seulement le visage et les vêtements'),
            ),
            if (pret) ...[
              const SizedBox(height: 12),
              TextField(controller: _texte, minLines: 4, maxLines: 12, decoration: const InputDecoration(border: OutlineInputBorder(), labelText: 'Description')),
            ],
            ...etat(theme, "L'IA regarde l'image…"),
          ]),
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.pop(context), child: const Text('Annuler')),
        if (enCours)
          OutlinedButton(onPressed: arreter, child: const Text('Arrêter'))
        else ...[
          if (pret) TextButton(onPressed: _decrire, child: const Text('Recommencer')) else FilledButton(onPressed: _decrire, child: const Text('Décrire')),
          if (pret && widget.dejaRempli) OutlinedButton(onPressed: () => _finir(false), child: const Text('Ajouter')),
          if (pret) FilledButton(onPressed: () => _finir(true), child: Text(widget.dejaRempli ? 'Remplacer' : 'Mettre dans la fiche')),
        ],
      ],
    );
  }
}
