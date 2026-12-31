// Réglages des images : service en ligne, ordinateur de la maison, ou modèle sur l'iPad.
import 'dart:async';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../fichiers_en_place.dart';
import '../ia/dessin_local.dart';
import '../ia/en_ligne.dart';
import '../ia/images.dart';
import '../ia/telechargement_ia.dart' show enOctets;
import '../jeu.dart';
import '../reglages.dart';
import 'musique.dart' show PropreAventure;
import 'liste_centree.dart';

class ReglagesImages extends StatefulWidget {
  const ReglagesImages({super.key});
  @override
  State<ReglagesImages> createState() => _ReglagesImagesState();
}

class _ReglagesImagesState extends State<ReglagesImages> {
  final _cle = TextEditingController();
  final _modele = TextEditingController();
  late final _serveur = TextEditingController(text: Reglages.instance.imageServeur);
  late final _modeleServeur = TextEditingController(text: Reglages.instance.imageModeles['serveur'] ?? '');
  final _local = DessinLocal.instance;
  Set<String> _installes = {}, _commences = {};
  String? _choisi;
  List<String>? _modeles;
  bool _voirCle = false, _attente = false;
  String? _message;
  ImageFaite? _essai;

  @override
  void initState() {
    super.initState();
    _local.addListener(_actualiser);
    Reglages.instance.addListener(_actualiser);
    _remplir();
    _actualiser();
  }

  @override
  void dispose() {
    _local.removeListener(_actualiser);
    Reglages.instance.removeListener(_actualiser);
    for (final c in [_cle, _modele, _serveur, _modeleServeur]) {
      c.dispose();
    }
    super.dispose();
  }

  Future<void> _actualiser() async {
    final l = {
      for (final m in modelesDessin)
        if (await _local.installe(m.id)) m.id,
    };
    final p = {
      for (final m in modelesDessin)
        if (await _local.commence(m.id)) m.id,
    };
    final c = await _local.choisi();
    if (mounted) {
      setState(() {
        _installes = l;
        _commences = p;
        _choisi = c;
      });
    }
  }

  Future<void> _remplir() async {
    final k = await IaEnLigne.instance.cle(ImagesIa.instance.service.id);
    if (!mounted) return;
    setState(() {
      _cle.text = k;
      _modele.text = ImagesIa.instance.modele;
      _modeles = null;
      _message = null;
      _essai = null;
    });
  }

  Future<void> _regler(void Function(Reglages r) f) async {
    Jeu.instance.reprendreDessins();
    await Reglages.instance.modifier(f);
  }

  Future<void> _choisirModele(String cle, String m) => _regler((r) => r.imageModeles = {...r.imageModeles, cle: m.trim()});

  Future<void> _utiliser(String id) async {
    await _choisirModele('local', id);
    await _actualiser();
    await Jeu.instance.verifierIa();
  }

  Future<void> _prendreFichier() async {
    final f = Platform.isIOS ? await FichiersEnPlace.dossier() : await FichiersEnPlace.fichier("Modèle d'images", ['safetensors', 'gguf', 'ckpt']);
    if (f == null) return;
    if (Platform.isIOS && !await Directory('${f.actuel}/TextEncoder.mlmodelc').exists()) {
      setState(() => _message = 'Ce dossier ne contient pas un modèle Core ML complet (TextEncoder.mlmodelc, Unet.mlmodelc, VAEDecoder.mlmodelc…).');
      return;
    }
    await _regler((r) => r.imageModeles = {...r.imageModeles, 'perso': f.chemin, 'perso_signet': f.signet});
    await _utiliser('perso');
  }

  Widget _modelePerso(ThemeData t) {
    final chemin = _local.fichierPerso;
    Widget nombre(String cle, String titre, String valeur) => SizedBox(
          width: 150,
          child: TextFormField(
            initialValue: valeur,
            keyboardType: TextInputType.number,
            decoration: InputDecoration(labelText: titre, isDense: true, border: const OutlineInputBorder()),
            onChanged: (v) => _choisirModele(cle, v.replaceAll(',', '.')),
          ),
        );
    return Card.outlined(
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text('Un modèle que vous avez déjà', style: t.textTheme.titleSmall),
          Text(
              Platform.isIOS
                  ? (chemin.isEmpty ? 'Un dossier Stable Diffusion au format Core ML compilé, rangé dans l\'app Fichiers. Il reste à sa place.' : chemin.split('/').last)
                  : chemin.isEmpty
                  ? 'Un fichier complet (.safetensors ou .gguf) de la famille Stable Diffusion ou SDXL, par exemple. Il reste à sa place et ne sera jamais supprimé.'
                  : chemin.split('/').last,
              style: t.textTheme.bodySmall),
          const SizedBox(height: 8),
          Wrap(spacing: 8, runSpacing: 12, crossAxisAlignment: WrapCrossAlignment.center, children: [
            OutlinedButton.icon(onPressed: _prendreFichier, icon: const Icon(Icons.folder_open), label: Text(Platform.isIOS ? 'Choisir un dossier' : 'Choisir un fichier')),
            if (chemin.isNotEmpty) ...[
              if (_choisi == 'perso')
                const Chip(avatar: Icon(Icons.check_circle, size: 18), label: Text('Utilisé'))
              else
                FilledButton.tonal(onPressed: () => _utiliser('perso'), child: const Text('Utiliser')),
              if (!Platform.isIOS) ...[
              nombre('perso_cote', 'Taille (pixels)', '${_local.persoCote}'),
              nombre('perso_pas', 'Étapes', '${_local.persoPas}'),
              nombre('perso_fidelite', 'Fidélité (CFG)', '${_local.persoFidelite}'),
              ],
            ],
          ]),
        ]),
      ),
    );
  }

  Future<void> _occupe(Future<void> Function() travail) async {
    setState(() {
      _attente = true;
      _message = null;
    });
    try {
      await travail();
    } catch (e) {
      if (mounted) setState(() => _message = '$e');
    } finally {
      if (mounted) setState(() => _attente = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context), r = Reglages.instance;
    final source = r.imageSource == 'local' && !DessinLocal.possible ? 'aucune' : r.imageSource;
    return ListeCentree(largeurMax: 760, padding: const EdgeInsets.all(20), children: [
      const Text("L'IA dessine les portraits de vos héros et de ceux qu'ils rencontrent, les lieux, et les scènes que vous choisissez. "
          'Les images sont rangées dans la partie, donc aussi dans le roman.'),
      const SizedBox(height: 12),
      SegmentedButton<String>(
        segments: [
          const ButtonSegment(value: 'en_ligne', icon: Icon(Icons.cloud_outlined), label: Text('En ligne')),
          if (DessinLocal.possible) ButtonSegment(value: 'local', icon: Icon(Platform.isIOS ? Icons.tablet_mac : Icons.computer), label: Text(Platform.isIOS ? 'Sur cet iPad' : 'Sur cet ordinateur')),
          const ButtonSegment(value: 'serveur', icon: Icon(Icons.dns_outlined), label: Text('Un autre ordinateur')),
          const ButtonSegment(value: 'aucune', icon: Icon(Icons.block), label: Text('Aucune')),
        ],
        selected: {source},
        onSelectionChanged: (v) => _regler((r) => r.imageSource = v.first),
      ),
      const SizedBox(height: 20),
      if (source == 'en_ligne') ..._enLigne(t),
      if (source == 'serveur') ..._monOrdinateur(t),
      if (source == 'local') ..._surLAppareil(t),
      if (source != 'aucune') ...[
        const SizedBox(height: 20),
        const PropreAventure('images'),
        const SizedBox(height: 8),
        DropdownButtonFormField<String>(
          key: ValueKey('style-${r.propre('images')}'),
          isExpanded: true,
          initialValue: stylesImages.containsKey(r.imageStyle) || r.imageStyle == styleAutre ? r.imageStyle : stylesImages.keys.first,
          decoration: const InputDecoration(labelText: 'Style des images', border: OutlineInputBorder()),
          items: [
            for (final e in stylesImages.entries) DropdownMenuItem(value: e.key, child: Text(e.value.$1)),
            const DropdownMenuItem(value: styleAutre, child: Text('Autre, à décrire…')),
          ],
          onChanged: (v) => _regler((r) => r.imageStyle = v!),
        ),
        if (r.imageStyle == styleAutre)
          Padding(
            padding: const EdgeInsets.only(top: 12),
            child: TextFormField(
              key: ValueKey('perso-${r.propre('images')}'),
              initialValue: r.imageStylePerso,
              onChanged: (v) => _regler((r) => r.imageStylePerso = v),
              decoration: const InputDecoration(labelText: 'Votre style, de préférence en anglais', hintText: 'retro science fiction book cover, airbrush', border: OutlineInputBorder()),
            ),
          ),
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: const Text('Dessiner sans que je le demande'),
          subtitle: Text("Les portraits et les lieux nouveaux, pendant que vous jouez. Sinon, touchez le pinceau quand vous voulez une image."
              '${source == 'en_ligne' ? ' Chaque image est payante.' : ''}'),
          value: r.imageAuto,
          onChanged: (v) => _regler((r) => r.imageAuto = v),
        ),
        const SizedBox(height: 8),
        Wrap(spacing: 12, crossAxisAlignment: WrapCrossAlignment.center, children: [
          FilledButton.tonalIcon(
            icon: const Icon(Icons.brush_outlined),
            label: const Text('Essayer'),
            onPressed: _attente
                ? null
                : () => _occupe(() async {
                      if (!await ImagesIa.instance.pret()) throw const _Manque();
                      final i = await ImagesIa.instance.dessiner('A lonely inn at the edge of a dark pine forest, one lit window, mountains behind, dusk', format: '3:2');
                      if (mounted) setState(() => _essai = i);
                    }),
          ),
          if (_attente) const SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2)),
        ]),
        if (_message != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(_message!, style: TextStyle(color: t.colorScheme.error))),
        if (_essai != null)
          Padding(
            padding: const EdgeInsets.only(top: 12),
            child: ClipRRect(borderRadius: BorderRadius.circular(8), child: Image.memory(_essai!.octets)),
          ),
      ],
    ]);
  }

  List<Widget> _enLigne(ThemeData t) {
    final s = ImagesIa.instance.service;
    return [
      Text('La description de chaque image, et le portrait des personnages à reconnaître, sont envoyés à ce service.', style: t.textTheme.bodySmall),
      const SizedBox(height: 12),
      DropdownButtonFormField<String>(
        isExpanded: true,
        key: ValueKey(s.id),
        initialValue: s.id,
        decoration: const InputDecoration(labelText: 'Service', border: OutlineInputBorder()),
        items: [for (final x in servicesImages) DropdownMenuItem(value: x.id, child: Text(x.nom))],
        onChanged: (v) => _regler((r) => r.imageFournisseur = v!).then((_) => _remplir()),
      ),
      const SizedBox(height: 4),
      Text('${s.description} Claude, lui, ne dessine pas.', style: t.textTheme.bodySmall),
      const SizedBox(height: 12),
      TextField(
        controller: _cle,
        obscureText: !_voirCle,
        autocorrect: false,
        enableSuggestions: false,
        decoration: InputDecoration(
          labelText: "Clé d'accès (API)",
          border: const OutlineInputBorder(),
          helperText: "Rangée sur cet appareil seulement. C'est la même que dans « Assistance IA » si vous y utilisez ce service.",
          helperMaxLines: 2,
          suffixIcon: IconButton(
            tooltip: _voirCle ? 'Masquer' : 'Afficher',
            icon: Icon(_voirCle ? Icons.visibility_off_outlined : Icons.visibility_outlined),
            onPressed: () => setState(() => _voirCle = !_voirCle),
          ),
        ),
        onChanged: (v) => IaEnLigne.instance.enregistrerCle(s.id, v).then((_) => Jeu.instance.verifierIa()),
      ),
      Align(
        alignment: Alignment.centerLeft,
        child: TextButton.icon(
          icon: const Icon(Icons.open_in_new, size: 16),
          label: const Text('Créer une clé sur le site du service'),
          onPressed: () => launchUrl(Uri.parse(s.pageCles)),
        ),
      ),
      Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Expanded(
          child: _modeles == null || _modeles!.isEmpty
              ? TextField(
                  controller: _modele,
                  autocorrect: false,
                  decoration: const InputDecoration(labelText: 'Modèle', border: OutlineInputBorder()),
                  onChanged: (m) => _choisirModele(s.id, m),
                )
              : DropdownButtonFormField<String>(
                  initialValue: _modeles!.contains(_modele.text) ? _modele.text : null,
                  isExpanded: true,
                  decoration: const InputDecoration(labelText: 'Modèle', border: OutlineInputBorder()),
                  items: [for (final m in _modeles!) DropdownMenuItem(value: m, child: Text(m, overflow: TextOverflow.ellipsis))],
                  onChanged: (m) {
                    _modele.text = m!;
                    _choisirModele(s.id, m);
                  },
                ),
        ),
        const SizedBox(width: 8),
        Padding(
          padding: const EdgeInsets.only(top: 6),
          child: OutlinedButton(
            onPressed: _attente
                ? null
                : () => _occupe(() async {
                      final l = await ImagesIa.instance.listerModeles();
                      if (l.isEmpty) throw const _AucunModele();
                      if (mounted) setState(() => _modeles = l);
                    }),
            child: const Text('Choisir dans la liste'),
          ),
        ),
      ]),
    ];
  }

  List<Widget> _monOrdinateur(ThemeData t) => [
        Text('Un logiciel d\'images installé sur un ordinateur de la maison, allumé pendant que vous jouez : LocalAI, ou le serveur de stable-diffusion.cpp. '
            'Rien ne sort de chez vous, et la qualité dépend de la carte graphique.', style: t.textTheme.bodySmall),
        const SizedBox(height: 12),
        TextField(
          controller: _serveur,
          autocorrect: false,
          keyboardType: TextInputType.url,
          decoration: const InputDecoration(labelText: 'Adresse', hintText: 'http://192.168.1.20:8080', border: OutlineInputBorder()),
          onChanged: (v) => _regler((r) => r.imageServeur = v.trim()),
        ),
        const SizedBox(height: 12),
        TextField(
          controller: _modeleServeur,
          autocorrect: false,
          decoration: const InputDecoration(labelText: 'Modèle (facultatif)', border: OutlineInputBorder()),
          onChanged: (v) => _choisirModele('serveur', v),
        ),
      ];

  List<Widget> _surLAppareil(ThemeData t) => [
        Text(Platform.isIOS ? "Stable Diffusion dessine sur l'iPad, sans Internet ni abonnement : une image carrée en une dizaine de secondes ou plus. "
            "C'est nettement moins fin que Gemini : correct pour un paysage, hésitant sur les visages et les mains. "
            "L'IA qui raconte s'arrête le temps du dessin, puis se recharge."
            : "Tout se passe sur cet ordinateur, sans Internet ni abonnement. Plus le modèle est lourd, plus l'image est belle, et plus il faut une bonne carte graphique. "
                "Sans carte graphique, comptez plusieurs minutes par image. Si l'IA qui raconte est aussi locale, elle s'arrête le temps du dessin.", style: t.textTheme.bodySmall),
        const SizedBox(height: 12),
        for (final m in modelesDessin)
          Card.outlined(
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(m.titre, style: t.textTheme.titleSmall),
                Text('${m.description} Environ ${m.taille}.', style: t.textTheme.bodySmall),
                const SizedBox(height: 8),
                if (_local.enCours == m.id) ...[
                  LinearProgressIndicator(value: _local.total > 0 ? _local.recus / _local.total : null),
                  const SizedBox(height: 4),
                  Row(children: [
                    Expanded(child: Text('${enOctets(_local.recus)} sur ${enOctets(_local.total)}', style: t.textTheme.bodySmall)),
                    TextButton(onPressed: _local.annuler, child: const Text('Interrompre')),
                  ]),
                ] else
                  Wrap(spacing: 8, children: [
                    if (!_installes.contains(m.id))
                      FilledButton.tonalIcon(
                          onPressed: _local.enCours == null ? () => _local.telecharger(m).then((_) => Jeu.instance.verifierIa()) : null,
                          icon: const Icon(Icons.download),
                          label: Text(_commences.contains(m.id) ? 'Reprendre' : 'Télécharger'))
                    else ...[
                      if (_choisi == m.id)
                        const Chip(avatar: Icon(Icons.check_circle, size: 18), label: Text('Utilisé'))
                      else
                        FilledButton.tonal(onPressed: () => _utiliser(m.id), child: const Text('Utiliser')),
                      OutlinedButton.icon(
                          onPressed: () => _local.supprimer(m).then((_) => Jeu.instance.verifierIa()), icon: const Icon(Icons.delete_outline), label: const Text('Supprimer')),
                    ],
                  ]),
              ]),
            ),
          ),
        _modelePerso(t),
        if (_local.erreur != null) Text(_local.erreur!, style: TextStyle(color: t.colorScheme.error)),
      ];
}

class _Manque implements Exception {
  const _Manque();
  @override
  String toString() => "Il manque encore quelque chose : la clé et le modèle, l'adresse, ou le modèle à télécharger.";
}

class _AucunModele implements Exception {
  const _AucunModele();
  @override
  String toString() => "Ce service ne propose aucun modèle d'images avec cette clé.";
}
