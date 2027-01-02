// Une image de la partie, ou de quoi la demander.
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import 'visages.dart';

/// Chemin de l'image `chemin` de la partie ouverte.
File fichierImage(String chemin) => File('${Jeu.instance.vue?['dossier']}/$chemin');

void montrerImage(BuildContext context, String chemin, String legende) => Navigator.of(context).push(MaterialPageRoute<void>(
      builder: (_) => Scaffold(
        appBar: AppBar(title: Text(legende)),
        body: SafeArea(child: InteractiveViewer(maxScale: 4, child: Center(child: Image.file(fichierImage(chemin))))),
      ),
    ));

/// Le portrait d'un personnage dans un rond : l'image de la partie, ou le visage de la bibliothèque.
class Portrait extends StatelessWidget {
  const Portrait({super.key, required this.visage, this.chemin = '', this.rayon = 24, this.bord});
  Portrait.de(Json h, {super.key, this.rayon = 24, this.bord})
      : visage = Visage.de(h),
        chemin = h['portrait'] as String? ?? '';
  final Visage visage;
  final String chemin;
  final double rayon;

  /// Un cercle de couleur : c'est à lui de jouer.
  final Color? bord;
  @override
  Widget build(BuildContext context) => Semantics(
        label: 'Portrait de ${visage.nom}',
        image: true,
        child: Container(
          width: rayon * 2,
          height: rayon * 2,
          foregroundDecoration: BoxDecoration(
            shape: BoxShape.circle,
            border: Border.all(color: bord ?? Theme.of(context).colorScheme.outline, width: bord == null ? 1 : 3),
          ),
          child: ClipOval(
            child: Stack(fit: StackFit.expand, children: [
              RepaintBoundary(child: CustomPaint(painter: PeintreVisage(visage))),
              // Une image effacée du dossier laisse voir le visage dessiné.
              if (chemin.isNotEmpty) Image.file(fichierImage(chemin), fit: BoxFit.cover, cacheWidth: (rayon * 5).round(), errorBuilder: (_, _, _) => const SizedBox.shrink()),
            ]),
          ),
        ),
      );
}

/// Le pinceau : demande l'image de `sujet`. Absent si aucune IA d'images n'est prête.
class BoutonDessiner extends StatelessWidget {
  const BoutonDessiner({super.key, required this.sujet, required this.texte, this.discret = false});
  final Json sujet;
  final String texte;

  /// Un simple pinceau, sans texte.
  final bool discret;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Jeu.instance,
        builder: (context, _) {
          final jeu = Jeu.instance;
          if (!jeu.imagesPretes) return const SizedBox.shrink();
          final ici = jeu.dessin == Jeu.cleSujet(sujet);
          Future<void> demander() async {
            final messager = ScaffoldMessenger.of(context);
            final e = await jeu.dessiner(sujet);
            if (e != null) {
              messager
                ..hideCurrentSnackBar()
                ..showSnackBar(SnackBar(content: Text(e)));
            }
          }

          final icone = ici ? const SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2)) : const Icon(Icons.brush_outlined, size: 18);
          final sur = jeu.dessin == null ? demander : null;
          return discret
              ? IconButton(tooltip: texte, onPressed: sur, icon: icone)
              : TextButton.icon(onPressed: sur, icon: icone, label: Text(ici ? 'Dessin en cours…' : texte));
        },
      );
}
