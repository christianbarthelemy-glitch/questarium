// La musique : ses réglages, et la note en haut de l'écran de jeu.
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../fichiers_en_place.dart';
import '../ia/telechargement_ia.dart' show enOctets;
import '../musique.dart';
import '../musique_copie.dart';
import '../musique_sources.dart';
import '../reglages.dart';
import '../synchro.dart';
import 'liste_centree.dart';
import 'partie.dart' show ouvrirReglages;
import 'reglages.dart' show OngletReglages;

class EcranMusique extends StatefulWidget {
  const EcranMusique({super.key});
  @override
  State<EcranMusique> createState() => _EcranMusiqueState();
}

/// « Propre à cette aventure » : ces réglages valent pour elle seule, ou pour toutes.
class PropreAventure extends StatelessWidget {
  const PropreAventure(this.groupe, {super.key, this.nommer = false});
  final String groupe;

  /// Dans la liste de l'aventure : dire de quoi il s'agit.
  final bool nommer;

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: Reglages.instance, builder: (context, _) => _interrupteur(context));

  Widget _interrupteur(BuildContext context) {
    final r = Reglages.instance;
    final (nom, aide) = groupesAventure[groupe]!;
    if (r.aventure == null) return const SizedBox.shrink();
    final propre = r.propre(groupe);
    return SwitchListTile(
      key: Key('propre-$groupe'),
      contentPadding: const EdgeInsets.symmetric(vertical: 4),
      title: Text(nommer ? nom : 'Propre à cette aventure'),
      subtitle: Text(nommer
          ? '${propre ? 'Propre à cette aventure.' : 'Comme dans les réglages généraux.'} $aide'
          : propre
              ? 'Les choix ci-dessous ne valent que pour cette aventure, sur tous vos appareils.'
              : 'Cette aventure suit les réglages généraux.'),
      value: propre,
      onChanged: (v) async {
        if (!v && groupe == 'musique' && CopieMusiques.active && !await SauverMusiques.renoncer(context)) return;
        await r.modifier((r) => r.rendrePropre(groupe, v));
      },
    );
  }
}

/// Copier les musiques choisies dans le dossier de l'aventure, pour qu'elles suivent sa sauvegarde.
class SauverMusiques extends StatefulWidget {
  const SauverMusiques({super.key});

  /// Retire les copies, après accord ; renvoie faux si le joueur préfère les garder.
  static Future<bool> renoncer(BuildContext context) async {
    final m = Reglages.instance.musiqueChoisie;
    final absents = {for (final s in m.toutes) if (s.copie != null && FileSystemEntity.typeSync(s.lieu!.actuel) == FileSystemEntityType.notFound) s.lieu!.nom};
    final ok = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: const Text('Ne plus sauver les musiques avec cette aventure ?'),
        content: Text("Leur copie est retirée du dossier de l'aventure, ici et sur vos autres appareils. Vos fichiers d'origine ne changent pas."
            '${absents.isEmpty ? '' : '\n\nOriginal introuvable sur cet appareil : ${absents.join(', ')}. Cette musique ne jouerait plus ici.'}'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, false), child: const Text('Garder la copie')),
          FilledButton(onPressed: () => Navigator.pop(c, true), child: const Text('Retirer la copie')),
        ],
      ),
    );
    if (ok == true) await CopieMusiques.instance.desactiver();
    return ok == true;
  }

  @override
  State<SauverMusiques> createState() => _SauverMusiquesState();
}

class _SauverMusiquesState extends State<SauverMusiques> {
  String _cle = '';
  int? _octets;

  void _mesurer(ReglagesMusique m) {
    final cle = m.toutes.map((s) => s.cle).join('|');
    if (cle == _cle) return;
    _cle = cle;
    _octets = null;
    CopieMusiques.octets(m).then((o) {
      if (mounted && cle == _cle) setState(() => _octets = o);
    });
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Listenable.merge([Reglages.instance, CopieMusiques.instance, Synchro.instance]),
        builder: (context, _) {
          final m = Reglages.instance.musiqueChoisie, t = Theme.of(context), copie = CopieMusiques.instance;
          final active = CopieMusiques.active, locales = m.toutes.any((s) => s.deFichiers && !s.vide);
          _mesurer(m);
          final o = _octets, taille = o == null || o == 0 ? '' : ' (${enOctets(o)})';
          final a = copie.avancement, envoi = Synchro.instance.musiques;
          return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            SwitchListTile(
              key: const Key('sauver-musiques'),
              contentPadding: const EdgeInsets.symmetric(vertical: 4),
              title: const Text('Sauver les musiques avec cette aventure'),
              subtitle: Text(active
                  ? "Copiées dans son dossier$taille, elles la suivent sur vos appareils synchronisés."
                  : locales
                      ? "Copie les fichiers choisis$taille dans le dossier de l'aventure : elles la suivront sur vos appareils synchronisés. Vos fichiers d'origine ne bougent pas."
                      : "Les fichiers que vous choisirez seront copiés dans le dossier de l'aventure. Une adresse en ligne la suit déjà."),
              value: active,
              onChanged: a != null ? null : (v) => v ? copie.activer() : SauverMusiques.renoncer(context),
            ),
            if (a != null) ...[LinearProgressIndicator(value: a.$2 == 0 ? null : a.$1 / a.$2), const SizedBox(height: 4), Text('Copie : ${a.$1} sur ${a.$2}', style: t.textTheme.bodySmall)],
            if (copie.erreur != null) Text(copie.erreur!, style: t.textTheme.bodySmall?.copyWith(color: t.colorScheme.error)),
            if (active && envoi != null) Text(envoi, style: t.textTheme.bodySmall),
          ]);
        },
      );
}

class _EcranMusiqueState extends State<EcranMusique> {
  ReglagesMusique get _choix => Reglages.instance.musiqueChoisie;
  Future<void> _changer(SourceMusique principale, Map<String, SourceMusique> ambiances) async {
    await Reglages.instance.modifier((r) => r.musiqueChoisie = ReglagesMusique(principale: principale, ambiances: ambiances, fichiers: _choix.fichiers));
    if (CopieMusiques.active) await CopieMusiques.instance.accorder();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Reglages.instance,
        builder: (context, _) {
          final r = Reglages.instance, t = Theme.of(context), c = _choix;
          final propre = r.propre('musique');
          titre(String s, [String? aide]) => Padding(
                padding: const EdgeInsets.only(top: 24, bottom: 8),
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text(s, style: t.textTheme.titleMedium),
                  if (aide != null) Text(aide, style: t.textTheme.bodySmall),
                ]),
              );
          return ListeCentree(largeurMax: 720, padding: const EdgeInsets.all(20), children: [
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: const Text('Jouer de la musique pendant la partie'),
              subtitle: const Text('Questarium ne fournit pas de musique : choisissez la vôtre.'),
              value: r.musiqueActive,
              onChanged: (v) => r.modifier((r) => r.musiqueActive = v),
            ),
            if (r.musiqueActive) ...[
              _Volume('Volume général', r.musiqueVolume, (v) => r.modifier((r) => r.musiqueVolume = v)),
              Row(children: [
                SizedBox(width: 210, child: Text('Fondu entre les morceaux : ${r.musiqueFondu == 0 ? 'aucun' : '${r.musiqueFondu} s'}')),
                Expanded(child: Slider(value: r.musiqueFondu.toDouble(), max: 10, divisions: 10, label: '${r.musiqueFondu} s', onChanged: (v) => r.modifier((r) => r.musiqueFondu = v.round()))),
              ]),
              const SizedBox(height: 8),
              SegmentedButton<bool>(
                segments: const [
                  ButtonSegment(value: false, icon: Icon(Icons.sort_by_alpha), label: Text('Ordre alphabétique')),
                  ButtonSegment(value: true, icon: Icon(Icons.shuffle), label: Text('Au hasard')),
                ],
                selected: {r.musiqueHasard},
                onSelectionChanged: (s) => r.modifier((r) => r.musiqueHasard = s.first),
              ),
              const PropreAventure('musique'),
              if (r.aventure != null) const SauverMusiques(),
              titre('Musique principale', 'Un fichier est joué en boucle. Un dossier est joué en entier, puis recommence au premier morceau.'),
              _ChoixSource(
                key: ValueKey('principale-$propre'),
                source: c.principale,
                changer: (s) => _changer(s, _choix.ambiances),
              ),
              titre('Une musique par ambiance (facultatif)', "Le jeu change d'ambiance selon la situation. Sans choix ici, la musique principale continue. Après un combat, la musique d'avant reprend où elle en était."),
              for (final e in ambiances.entries)
                ExpansionTile(
                  key: PageStorageKey('ambiance-${e.key}-$propre'),
                  tilePadding: EdgeInsets.zero,
                  childrenPadding: const EdgeInsets.only(bottom: 16),
                  shape: const Border(),
                  leading: Icon(iconesAmbiances[e.key]),
                  title: Text(e.value),
                  subtitle: Text(_resume(c.ambiances[e.key])),
                  children: [
                    _ChoixSource(
                      source: c.ambiances[e.key] ?? const SourceMusique(),
                      changer: (s) => _changer(_choix.principale, {..._choix.ambiances, e.key: s}),
                    ),
                  ],
                ),
            ],
          ]);
        },
      );
}

const iconesAmbiances = <String, IconData>{
  'voyage': Icons.terrain,
  'ville': Icons.location_city,
  'donjon': Icons.meeting_room_outlined,
  'combat': Icons.shield_outlined,
  'repos': Icons.bedtime_outlined,
  'dramatique': Icons.bolt,
};

String _resume(SourceMusique? s) => s == null || s.vide ? 'Musique principale' : (s.genre == 'en_ligne' ? s.adresse : s.lieu!.nom);

class _Volume extends StatelessWidget {
  const _Volume(this.libelle, this.valeur, this.changer);
  final String libelle;
  final double valeur;
  final ValueChanged<double> changer;
  @override
  Widget build(BuildContext context) => Row(children: [
        SizedBox(width: 210, child: Text('$libelle : ${(valeur * 100).round()} %')),
        Expanded(child: Slider(value: valeur.clamp(0, 1), divisions: 20, label: '${(valeur * 100).round()} %', onChanged: changer)),
      ]);
}

/// Choisir un fichier, un dossier ou une adresse, avec son volume.
class _ChoixSource extends StatefulWidget {
  const _ChoixSource({super.key, required this.source, required this.changer});
  final SourceMusique source;
  final ValueChanged<SourceMusique> changer;
  @override
  State<_ChoixSource> createState() => _ChoixSourceState();
}

class _ChoixSourceState extends State<_ChoixSource> {
  late final _adresse = TextEditingController(text: widget.source.adresse);
  String? _constat;
  bool _cherche = false, _rate = false;

  @override
  void dispose() {
    _adresse.dispose();
    super.dispose();
  }

  Future<void> _verifier(SourceMusique s) async {
    if (s.vide) return setState(() => _constat = null);
    setState(() => _cherche = true);
    String constat;
    var rate = false;
    try {
      final l = await morceauxDeSource(s);
      constat = l.length == 1 ? '« ${l.first.nom} », en boucle.' : '${l.length} morceaux : ${l.take(4).map((m) => m.nom).join(', ')}${l.length > 4 ? '…' : '.'}';
    } catch (e) {
      constat = '$e';
      rate = true;
    }
    if (!mounted) return;
    setState(() {
      _cherche = false;
      _constat = constat;
      _rate = rate;
    });
  }

  Future<void> _prendre(SourceMusique s) async {
    widget.changer(s);
    await _verifier(s);
  }

  Future<void> _choisir(bool dossier) async {
    final EnPlace? f;
    try {
      f = dossier ? await FichiersEnPlace.dossier() : await FichiersEnPlace.fichier('Musique', extensionsMusique);
    } catch (e) {
      return setState(() {
        _constat = 'Impossible d\'ouvrir le sélecteur de fichiers : $e';
        _rate = true;
      });
    }
    if (f != null && mounted) await _prendre(widget.source.avec(genre: dossier ? 'dossier' : 'fichier', lieu: f));
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.source, t = Theme.of(context);
    final enLigne = s.genre == 'en_ligne';
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Wrap(spacing: 8, runSpacing: 8, children: [
        for (final (genre, icone, nom) in const [
          ('fichier', Icons.audio_file_outlined, 'Un fichier'),
          ('dossier', Icons.folder_outlined, 'Un dossier'),
          ('en_ligne', Icons.language, 'En ligne'),
        ])
          ChoiceChip(
            avatar: Icon(icone, size: 18),
            showCheckmark: false,
            label: Text(nom),
            selected: s.genre == genre,
            onSelected: (_) => genre == 'en_ligne' ? _prendre(s.avec(genre: genre)) : _choisir(genre == 'dossier'),
          ),
        if (s.genre != 'aucune') TextButton(onPressed: () => _prendre(s.avec(genre: 'aucune')), child: const Text('Retirer')),
      ]),
      if (enLigne)
        Padding(
          padding: const EdgeInsets.only(top: 12),
          child: TextField(
            controller: _adresse,
            keyboardType: TextInputType.url,
            autocorrect: false,
            onSubmitted: (v) => _prendre(s.avec(adresse: v.trim())),
            decoration: InputDecoration(
              border: const OutlineInputBorder(),
              labelText: 'Adresse',
              hintText: 'https://',
              helperText: 'Fichier audio, radio, liste m3u ou pls, page qui liste des fichiers, ou lien de partage public Nextcloud.',
              helperMaxLines: 3,
              suffixIcon: IconButton(tooltip: 'Utiliser cette adresse', icon: const Icon(Icons.check), onPressed: () => _prendre(s.avec(adresse: _adresse.text.trim()))),
            ),
          ),
        )
      else if (!s.vide)
        Padding(padding: const EdgeInsets.only(top: 8), child: Text(s.ici != null ? '${s.lieu!.nom}\nSauvé avec cette aventure.' : '${s.lieu!.actuel}\nLu à sa place, sans copie.', style: t.textTheme.bodySmall)),
      if (_cherche)
        const Padding(padding: EdgeInsets.only(top: 8), child: LinearProgressIndicator())
      else if (_constat != null)
        Padding(padding: const EdgeInsets.only(top: 8), child: Text(_constat!, style: t.textTheme.bodyMedium?.copyWith(color: _rate ? t.colorScheme.error : null))),
      if (!s.vide) _Volume('Son volume', s.volume, (v) => widget.changer(widget.source.avec(volume: v))),
    ]);
  }
}

/// La note en haut de l'écran de jeu.
class BoutonMusique extends StatelessWidget {
  const BoutonMusique({super.key});
  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Listenable.merge([Musique.instance, Reglages.instance]),
        builder: (context, _) {
          final m = Musique.instance;
          return IconButton(
            tooltip: m.erreur ?? (m.morceau == null ? 'Musique' : 'Musique : ${m.morceau!.nom}'),
            onPressed: () => showModalBottomSheet<void>(context: context, showDragHandle: true, isScrollControlled: true, builder: (_) => _Commandes(context)),
            icon: Icon(m.erreur != null || m.enPause || !Reglages.instance.musiqueActive ? Icons.music_off_outlined : Icons.music_note_outlined),
          );
        },
      );
}

class _Commandes extends StatelessWidget {
  const _Commandes(this.ecran);
  final BuildContext ecran;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Listenable.merge([Musique.instance, Reglages.instance]),
        builder: (context, _) {
          final m = Musique.instance, r = Reglages.instance, t = Theme.of(context);
          final rien = !r.musiqueActive || m.source.vide;
          return SafeArea(
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(24, 0, 24, 24),
              child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
                Row(children: [
                  Expanded(
                    child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                      Text(
                        rien ? (r.musiqueActive ? 'Aucune musique choisie' : 'La musique est désactivée') : m.morceau?.nom ?? (m.erreur == null ? 'Préparation…' : 'Musique indisponible'),
                        style: t.textTheme.titleMedium,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                      ),
                      Text('Ambiance : ${ambiances[m.ambiance]}${m.imposee == null ? '' : ' (imposée)'}', style: t.textTheme.bodySmall),
                    ]),
                  ),
                  if (!rien) ...[
                    if (m.erreur != null) IconButton(tooltip: 'Réessayer', onPressed: m.relancer, icon: const Icon(Icons.refresh)),
                    IconButton.filledTonal(tooltip: m.enPause ? 'Reprendre la musique' : 'Mettre la musique en pause', onPressed: m.basculer, icon: Icon(m.enPause ? Icons.play_arrow : Icons.pause)),
                    IconButton(tooltip: 'Morceau suivant', onPressed: m.plusieurs ? m.suivant : null, icon: const Icon(Icons.skip_next)),
                  ],
                ]),
                if (m.erreur != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(m.erreur!, style: TextStyle(color: t.colorScheme.error))),
                const SizedBox(height: 8),
                _Volume('Volume', r.musiqueVolume, (v) => r.modifier((r) => r.musiqueVolume = v)),
                const SizedBox(height: 8),
                Text('Ambiance', style: t.textTheme.titleSmall),
                const SizedBox(height: 8),
                Wrap(spacing: 8, runSpacing: 8, children: [
                  ChoiceChip(label: const Text('Selon le jeu'), selected: m.imposee == null, onSelected: (_) => m.imposer(null)),
                  for (final e in ambiances.entries)
                    ChoiceChip(avatar: Icon(iconesAmbiances[e.key], size: 18), showCheckmark: false, label: Text(e.value), selected: m.imposee == e.key, onSelected: (_) => m.imposer(e.key)),
                ]),
                const SizedBox(height: 12),
                TextButton.icon(
                  onPressed: () {
                    Navigator.pop(context);
                    ouvrirReglages(ecran, onglet: OngletReglages.musique);
                  },
                  icon: const Icon(Icons.settings_outlined),
                  label: Text(rien ? 'Choisir une musique' : 'Réglages de la musique'),
                ),
              ]),
            ),
          );
        },
      );
}
