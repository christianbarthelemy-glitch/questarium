import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../jeu.dart';
import 'creation.dart';
import 'partie.dart';
import 'reglages_ia.dart';

class EcranAccueil extends StatefulWidget {
  const EcranAccueil({super.key});
  @override
  State<EcranAccueil> createState() => _EcranAccueilState();
}

class _EcranAccueilState extends State<EcranAccueil> {
  late Future<List<Json>> _parties = Jeu.parties();

  Future<void> _jouer() async {
    // Le début, ou ce qui restait à raconter à la dernière fermeture.
    unawaited(Jeu.instance.raconter());
    await Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => const EcranPartie()));
    if (!mounted) return;
    setState(() {
      _parties = Jeu.parties();
    });
  }

  Future<void> _creer() async {
    final creee = await Navigator.of(context).push(MaterialPageRoute<bool>(builder: (_) => const EcranCreation()));
    if (creee == true && mounted) await _jouer();
  }

  Future<void> _ouvrir(Json p) async {
    final erreur = await Jeu.instance.ouvrir(p['dossier'] as String);
    if (!mounted) return;
    erreur == null ? await _jouer() : montrerErreur(context, erreur);
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    return Scaffold(
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 720),
          child: FutureBuilder<List<Json>>(
            future: _parties,
            builder: (context, s) {
              final parties = s.data ?? const <Json>[];
              return ListView(
                padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 48),
                children: [
                  Text('Questarium', style: t.textTheme.displaySmall),
                  const SizedBox(height: 8),
                  Text('Un monde à parcourir, un groupe à mener, et des dés qui ne mentent pas.', style: t.textTheme.bodyLarge),
                  const SizedBox(height: 32),
                  Align(
                    alignment: Alignment.centerLeft,
                    child: Wrap(spacing: 12, runSpacing: 12, children: [
                      FilledButton.icon(
                        onPressed: _creer,
                        icon: const Icon(Icons.add),
                        label: const Text('Nouvelle partie'),
                      ),
                      const BoutonIa(),
                    ]),
                  ),
                  const SizedBox(height: 32),
                  if (s.hasError) Text('La liste des parties est illisible : ${s.error}'),
                  if (parties.isNotEmpty) Text('Reprendre', style: t.textTheme.titleMedium),
                  for (final p in parties)
                    ListTile(
                      contentPadding: EdgeInsets.zero,
                      leading: Icon(p['erreur'] != null
                          ? Icons.error_outline
                          : p['perdue'] == true
                              ? Icons.nights_stay_outlined
                              : Icons.menu_book_outlined),
                      title: Text(p['titre'] as String),
                      subtitle: Text(p['erreur'] as String? ?? '${p['detail']}${p['perdue'] == true ? ' (terminée)' : ''}'),
                      enabled: p['erreur'] == null,
                      onTap: () => _ouvrir(p),
                    ),
                ],
              );
            },
          ),
        ),
      ),
    );
  }
}

/// Ouvre les réglages de l'IA, et dit si elle est prête.
class BoutonIa extends StatelessWidget {
  const BoutonIa({super.key});
  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Jeu.instance,
        builder: (context, _) => OutlinedButton.icon(
          onPressed: () => ouvrirReglagesIa(context),
          icon: Icon(Jeu.instance.iaPrete ? Icons.auto_stories_outlined : Icons.settings_outlined),
          label: Text(Jeu.instance.iaPrete ? "Réglages de l'IA" : "Configurer l'IA"),
        ),
      );
}
