// L'univers de la partie ouverte : ses fiches, que le joueur peut lire, corriger et compléter.
import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import '../modele.dart';
import '../modifications.dart';
import '../romans.dart' show mettreDeCote;
import '../src/rust/api/projet.dart';
import '../stockage.dart';
import 'fiche.dart';
import 'saisie.dart';
import 'univers.dart';

/// Les corrections faites dans les fiches entrent dans la partie au retour.
Future<void> _relire(BuildContext context) async {
  await Modifications.instance.toutEnregistrer();
  final erreur = await Jeu.instance.relireFiches();
  if (context.mounted) montrerErreur(context, erreur);
}

Future<void> ouvrirUnivers(BuildContext context) async {
  final ProjetInfo projet;
  try {
    projet = await ouvrirRoman(Jeu.instance.vue!['dossier'] as String);
  } catch (e) {
    return context.mounted ? montrerErreur(context, '$e') : null;
  }
  if (!context.mounted) return;
  await Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => _PageUnivers(projet)));
  if (context.mounted) await _relire(context);
}

/// La fiche d'un personnage ou d'un lieu du jeu (« habitant:3 »).
Future<void> ouvrirFiche(BuildContext context, String cle) async {
  final chemin = await Jeu.ficheDe(cle);
  if (!context.mounted) return;
  if (chemin == null) return montrerErreur(context, "Ce personnage n'a pas encore de fiche : parlez-lui d'abord.");
  final ProjetInfo projet;
  try {
    projet = await ouvrirRoman(Jeu.instance.vue!['dossier'] as String);
  } catch (e) {
    return context.mounted ? montrerErreur(context, '$e') : null;
  }
  if (!context.mounted) return;
  await Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => PageFiche(projet: projet, chemin: chemin)));
  if (context.mounted) await _relire(context);
}

class _PageUnivers extends StatefulWidget {
  const _PageUnivers(this.projet);
  final ProjetInfo projet;
  @override
  State<_PageUnivers> createState() => _PageUniversState();
}

class _PageUniversState extends State<_PageUnivers> {
  late ProjetInfo _projet = widget.projet;
  int _version = 0;

  Future<void> _ouvrir(String chemin) async {
    await Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => PageFiche(projet: _projet, chemin: chemin)));
    await Modifications.instance.toutEnregistrer();
    final p = await ouvrirRoman(_projet.racine);
    if (!mounted) return;
    setState(() {
      _projet = p;
      _version++;
    });
  }

  Future<void> _nouvelle(TypeFicheInfo type) async {
    final sorte = Modele.depuisJson(type.modeleJson).titreSingulier.toLowerCase();
    final nom = await demanderTexte(context, titre: 'Nouvelle fiche : $sorte', libelle: 'Nom');
    if (nom == null || nom.trim().isEmpty) return;
    try {
      final chemin = await creerFiche(racine: _projet.racine, typeFiche: type.id, nom: nom.trim());
      final p = await ouvrirRoman(_projet.racine);
      if (!mounted) return;
      _projet = p;
      await _ouvrir(chemin);
    } catch (e) {
      if (mounted) montrerErreur(context, '$e');
    }
  }

  @override
  Widget build(BuildContext context) => Scaffold(
        appBar: AppBar(title: Text(_projet.titre)),
        body: SafeArea(child: EcranUnivers(key: ValueKey(_version), projet: _projet, onOuvrirFiche: _ouvrir, onNouvelleFiche: _nouvelle)),
      );
}

class PageFiche extends StatelessWidget {
  const PageFiche({super.key, required this.projet, required this.chemin});
  final ProjetInfo projet;
  final String chemin;

  @override
  Widget build(BuildContext context) => Scaffold(
        appBar: AppBar(title: Text(projet.titre)),
        body: SafeArea(
          child: FormulaireFiche(
            projet: projet,
            chemin: chemin,
            onModifie: () {},
            onOuvrirFiche: (c) => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => PageFiche(projet: projet, chemin: c))),
            onSupprimer: (c) async {
              final navigateur = Navigator.of(context);
              await mettreDeCote(projet.racine, c);
              navigateur.pop();
            },
          ),
        ),
      );
}
