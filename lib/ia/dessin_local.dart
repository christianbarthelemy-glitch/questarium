// Dessiner sur l'appareil même, sans Internet.
//   iPad  : Stable Diffusion au format Core ML, par la bibliothèque d'Apple (ios/Runner/Dessinateur.swift).
//   Linux : stable-diffusion.cpp, un programme à part posé à côté de Questarium (dossier « dessin »),
//           avec un choix de modèles selon la puissance de l'ordinateur.
// Les modèles sont téléchargés une fois, depuis Hugging Face.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../fichiers_en_place.dart';
import '../reglages.dart';
import 'assistant.dart';
import 'telechargement_ia.dart';

/// Un fichier à prendre dans un dépôt Hugging Face : le premier dont le nom convient.
class FichierDessin {
  const FichierDessin(this.option, this.depot, this.motif);

  /// Option de stable-diffusion.cpp qui reçoit ce fichier.
  final String option;
  final String depot;
  final String motif;
}

class ModeleDessin {
  const ModeleDessin(this.id, this.titre, this.description, this.taille,
      {this.coreMl, this.fichiers = const [], this.pas = 22, this.fidelite = 7, this.methode = 'dpm++2m', this.calendrier = 'karras', this.cote = 512, this.eviter = true});
  final String id;
  final String titre;
  final String description;
  final String taille;

  /// iPad : dépôt des fichiers compilés pour Core ML.
  final String? coreMl;
  final List<FichierDessin> fichiers;
  final int pas;
  final double fidelite;
  final String methode;
  final String calendrier;

  /// Côté d'une image carrée ; un paysage a la même surface.
  final int cote;

  /// Le modèle comprend-il ce qu'il faut éviter ?
  final bool eviter;
}

const _modelesIpad = <ModeleDessin>[
  ModeleDessin('sd21', 'Stable Diffusion 2.1', 'Le plus soigné des deux pour les paysages et les lieux.', '1 Go', coreMl: 'apple/coreml-stable-diffusion-2-1-base-palettized'),
  ModeleDessin('sd15', 'Stable Diffusion 1.5', 'Un peu plus vif, plus libre dans les styles dessinés.', '1 Go', coreMl: 'apple/coreml-stable-diffusion-v1-5-palettized'),
];

const _vaeFlux = FichierDessin('--vae', 'Comfy-Org/z_image_turbo', r'(^|/)ae\.safetensors$');
const _vaeFlux2 = FichierDessin('--vae', 'Comfy-Org/flux2-dev', r'(^|/)flux2-vae\.safetensors$');

const _modelesOrdinateur = <ModeleDessin>[
  ModeleDessin('dreamshaper8', 'DreamShaper 8 (léger)',
      'Stable Diffusion 1.5 entraîné pour le fantastique. Pour un ordinateur ordinaire, même sans carte graphique, mais alors en plusieurs minutes par image.', '2 Go',
      fichiers: [FichierDessin('-m', 'Lykon/DreamShaper', r'^DreamShaper_8_pruned\.safetensors$')]),
  ModeleDessin('klein4', 'FLUX.2 klein 4B (moyen)', 'Bien plus fidèle à la description. Carte graphique de 6 Go conseillée.', '6 Go',
      fichiers: [
        FichierDessin('--diffusion-model', 'leejet/FLUX.2-klein-4B-GGUF', r'(?i)q4_(k|0)[^/]*\.gguf$'),
        FichierDessin('--llm', 'unsloth/Qwen3-4B-GGUF', r'(?i)q4_k_m\.gguf$'),
        _vaeFlux2,
      ],
      pas: 4, fidelite: 1, methode: 'euler', calendrier: '', cote: 768, eviter: false),
  ModeleDessin('zimage', 'Z-Image Turbo (soigné)', 'Visages, mains et lumières nettement plus réussis. Carte graphique de 8 Go conseillée.', '7 Go',
      fichiers: [
        FichierDessin('--diffusion-model', 'leejet/Z-Image-Turbo-GGUF', r'(?i)q4_(k|0)[^/]*\.gguf$'),
        FichierDessin('--llm', 'unsloth/Qwen3-4B-Instruct-2507-GGUF', r'(?i)q4_k_m\.gguf$'),
        _vaeFlux,
      ],
      pas: 8, fidelite: 1, methode: 'euler', calendrier: '', cote: 768, eviter: false),
  ModeleDessin('zimage8', 'Z-Image Turbo, haute précision (lourd)', "Le même, moins compressé, en images plus grandes. Pour une carte graphique de 12 Go ou plus.", '12 Go',
      fichiers: [
        FichierDessin('--diffusion-model', 'leejet/Z-Image-Turbo-GGUF', r'(?i)q8_0\.gguf$'),
        FichierDessin('--llm', 'unsloth/Qwen3-4B-Instruct-2507-GGUF', r'(?i)q8_0\.gguf$'),
        _vaeFlux,
      ],
      pas: 8, fidelite: 1, methode: 'euler', calendrier: '', cote: 1024, eviter: false),
];

List<ModeleDessin> get modelesDessin => Platform.isIOS ? _modelesIpad : _modelesOrdinateur;

const _aEviter = 'text, letters, watermark, frame, deformed hands, extra limbs, blurry, low quality';

class DessinLocal extends ChangeNotifier {
  DessinLocal._();
  static final DessinLocal instance = DessinLocal._();
  static const _canal = MethodChannel('questarium/dessin');
  static String depots = Platform.environment['QUESTARIUM_HF_URL'] ?? 'https://huggingface.co';

  /// Linux : le programme de dessin livré avec le paquet.
  static String programme =
      Platform.environment['QUESTARIUM_DESSINATEUR'] ?? '${File(Platform.resolvedExecutable).parent.path}/dessin/sd-cli';

  static bool get possible => Platform.isIOS || (Platform.isLinux && File(programme).existsSync());

  /// Téléchargement en cours : modèle, octets reçus, total.
  String? enCours;
  int recus = 0, total = 0;
  String? erreur;
  bool _annuler = false, _arrete = false;
  Process? _processus;

  Future<Directory> _dossier(String id) async => Directory('${await dossierApplication()}/modeles-images/$id');
  Future<File> _complet(String id) async => File('${(await _dossier(id)).path}/complet');

  Future<bool> installe(String id) async => id == 'perso' ? fichierPerso.isNotEmpty && await FileSystemEntity.type(fichierPerso) != FileSystemEntityType.notFound : (await _complet(id)).exists();

  /// Un modèle que le joueur a déjà, laissé à sa place : un fichier (Stable Diffusion, SDXL…)
  /// sur ordinateur, un dossier Core ML sur iPad.
  String get fichierPerso {
    final m = Reglages.instance.imageModeles;
    return FichiersEnPlace.cheminDe(m['perso'] ?? '', m['perso_signet'] ?? '');
  }

  int get persoPas => int.tryParse(Reglages.instance.imageModeles['perso_pas'] ?? '') ?? 25;
  double get persoFidelite => double.tryParse(Reglages.instance.imageModeles['perso_fidelite'] ?? '') ?? 7;
  int get persoCote => int.tryParse(Reglages.instance.imageModeles['perso_cote'] ?? '') ?? 1024;

  /// Le modèle choisi s'il est là, sinon le premier installé.
  Future<String?> choisi() async {
    final voulu = Reglages.instance.imageModeles['local'];
    for (final id in [?voulu, for (final m in modelesDessin) m.id, 'perso']) {
      if (await installe(id)) return id;
    }
    return null;
  }

  Future<bool> pret() async => possible && await choisi() != null;

  Future<void> telecharger(ModeleDessin m) async {
    if (enCours != null || TelechargementsIa.instance.actif) return;
    enCours = m.id;
    recus = total = 0;
    erreur = null;
    _annuler = false;
    notifyListeners();
    try {
      final d = await _dossier(m.id);
      final fichiers = m.coreMl != null ? await _fichiersCoreMl(m.coreMl!) : await _fichiersOrdinateur(m);
      total = fichiers.fold(0, (a, f) => a + f.taille);
      for (final f in fichiers) {
        if (_annuler) throw const IaException('téléchargement interrompu');
        final cible = File('${d.path}/${f.local}');
        if (!await cible.exists() || await cible.length() != f.taille) {
          await cible.parent.create(recursive: true);
          final avant = recus;
          await telechargerFichier('$depots/${f.depot}/resolve/main/${Uri.encodeFull(f.chemin)}', cible.path, taille: f.taille, avance: (r, _) {
            recus = avant + r;
            notifyListeners();
          });
          recus = avant;
        }
        recus += f.taille;
      }
      await (await _complet(m.id)).writeAsString(jsonEncode({
        for (final f in fichiers)
          if (f.option.isNotEmpty) f.option: f.local,
      }));
      await Reglages.instance.modifier((r) => r.imageModeles = {...r.imageModeles, 'local': m.id});
    } catch (e) {
      erreur = _annuler ? null : 'Téléchargement impossible : $e';
    } finally {
      enCours = null;
      notifyListeners();
    }
  }

  Future<List<_Distant>> _fichiersOrdinateur(ModeleDessin m) async {
    final l = <_Distant>[];
    for (final f in m.fichiers) {
      final motif = f.motif.startsWith('(?i)') ? RegExp(f.motif.substring(4), caseSensitive: false) : RegExp(f.motif);
      final d = (await _lister(f.depot)).where((x) => motif.hasMatch(x.$1)).firstOrNull;
      if (d == null) throw IaException('fichier introuvable dans ${f.depot}');
      l.add(_Distant(f.depot, d.$1, d.$2, d.$1.split('/').last, f.option));
    }
    return l;
  }

  /// Le dossier compilé pour le moteur neuronal, sans les parties qui ne servent qu'à retoucher une image.
  Future<List<_Distant>> _fichiersCoreMl(String depot) async {
    final tout = await _lister(depot);
    final dossiers = {
      for (final (c, _) in tout)
        if (RegExp(r'^(.*/)?(Unet|UnetChunk1)\.mlmodelc/').firstMatch(c) case final r?) r.group(1) ?? '',
    }.toList();
    int rang(String d) => d.contains('split_einsum_v2') ? 0 : (d.contains('split_einsum') ? 1 : 2);
    dossiers.sort((a, b) => rang(a) - rang(b));
    if (dossiers.isEmpty) throw IaException('fichiers compilés introuvables dans $depot');
    return [
      for (final (c, t) in tout)
        if (c.startsWith(dossiers.first) && !RegExp('VAEEncoder|ControlledUnet').hasMatch(c)) _Distant(depot, c, t, c.substring(dossiers.first.length), ''),
    ];
  }

  Future<List<(String, int)>> _lister(String depot) async {
    final client = HttpClient()..connectionTimeout = const Duration(seconds: 20);
    try {
      final rep = await (await client.getUrl(Uri.parse('$depots/api/models/$depot/tree/main?recursive=true'))).close();
      final texte = await utf8.decodeStream(rep);
      if (rep.statusCode != 200) throw IaException('Hugging Face a répondu ${rep.statusCode} pour $depot');
      return [
        for (final f in (jsonDecode(texte) as List).cast<Map<String, dynamic>>())
          if (f['type'] == 'file') (f['path'] as String, (((f['lfs'] as Map?)?['size'] ?? f['size']) as num).toInt()),
      ];
    } on SocketException {
      throw const IaException('Hugging Face est injoignable.');
    } finally {
      client.close(force: true);
    }
  }

  void annuler() {
    _annuler = true;
    interrompreTelechargement();
  }

  /// Des fichiers sont déjà là : le téléchargement reprendra où il en était.
  Future<bool> commence(String id) async => !await installe(id) && await (await _dossier(id)).exists();

  Future<void> supprimer(ModeleDessin m) async {
    await liberer();
    final d = await _dossier(m.id);
    if (await d.exists()) await d.delete(recursive: true);
    notifyListeners();
  }

  Future<Uint8List> dessiner(String description, {required bool paysage}) async {
    final id = await choisi();
    if (id == null) throw const IaException("Aucun modèle d'images n'est installé : roue dentée, onglet Images.");
    return Platform.isIOS ? _surIpad(id, description) : _surOrdinateur(id, description, paysage);
  }

  Future<Uint8List> _surIpad(String id, String description) async {
    try {
      final o = await _canal.invokeMethod<Uint8List>('dessiner', {
        'modele': id == 'perso' ? fichierPerso : (await _dossier(id)).path,
        'description': description,
        'eviter': _aEviter,
        'pas': 22,
        'graine': _graine(),
      });
      if (o == null) throw const IaException("L'iPad n'a pas pu dessiner cette image. Réessayez.");
      return o;
    } on PlatformException catch (e) {
      throw IaException("L'iPad n'a pas pu dessiner : ${e.message}");
    } on MissingPluginException {
      throw const IaException("Le dessin sur l'appareil manque dans cette version.");
    }
  }

  static int _graine() => DateTime.now().microsecondsSinceEpoch & 0x7FFFFFFF;

  Future<Uint8List> _surOrdinateur(String id, String description, bool paysage) async {
    final m = modelesDessin.where((m) => m.id == id).firstOrNull;
    final d = await _dossier(id);
    final options = m == null ? {'-m': fichierPerso} : (jsonDecode(await (await _complet(id)).readAsString()) as Map).map((k, v) => MapEntry('$k', '${d.path}/$v'));
    final cote = m?.cote ?? persoCote;
    // 5:4 plutôt que 3:2 pour les petits modèles, qui dédoublent les sujets sur une image trop large.
    int multiple(double x) => (x / 64).round() * 64;
    final large = paysage ? multiple(cote * (cote > 512 ? 1.22 : 1.12)) : cote, haut = paysage ? multiple(cote * (cote > 512 ? 0.82 : 0.88)) : cote;
    final temporaire = await Directory.systemTemp.createTemp('questarium-dessin');
    final image = File('${temporaire.path}/image.png');
    final methode = m?.methode ?? 'dpm++2m', calendrier = m?.calendrier ?? 'karras';
    try {
      final p = _processus = await Process.start(programme, [
        for (final o in options.entries) ...[o.key, o.value],
        '-p', description,
        if (m?.eviter ?? persoFidelite > 1) ...['-n', _aEviter],
        '-W', '$large', '-H', '$haut',
        '--steps', '${m?.pas ?? persoPas}',
        '--cfg-scale', '${m?.fidelite ?? persoFidelite}',
        '--sampling-method', methode,
        if (calendrier.isNotEmpty) ...['--scheduler', calendrier],
        '--seed', '${_graine()}',
        '-o', image.path,
      ]);
      _arrete = false;
      final dit = StringBuffer();
      Future<void> ecouter(Stream<List<int>> s) => s.transform(const Utf8Decoder(allowMalformed: true)).forEach(dit.write);
      final (code, _, _) = await (p.exitCode, ecouter(p.stdout), ecouter(p.stderr)).wait;
      if (_arrete) throw const IaException('Dessin interrompu.');
      if (code != 0 || !await image.exists()) {
        final erreurs = dit.toString().split(RegExp('[\r\n]')).where((l) => l.contains('[E]') || l.toLowerCase().contains('error')).toList();
        throw IaException("L'ordinateur n'a pas pu dessiner (mémoire insuffisante pour ce modèle ?)"
            '${erreurs.isEmpty ? ' : code $code' : ' : ${erreurs.last.split(' --- ').first.trim()}'}');
      }
      return await image.readAsBytes();
    } on ProcessException catch (e) {
      throw IaException('Le programme de dessin ne démarre pas : ${e.message}');
    } finally {
      _processus = null;
      await temporaire.delete(recursive: true).catchError((_) => temporaire);
    }
  }

  Future<void> arreter() async {
    if (_processus case final p?) {
      _arrete = true;
      p.kill(ProcessSignal.sigkill);
    }
    await _appel('arreter');
  }

  Future<void> liberer() => _appel('liberer');

  Future<void> _appel(String m) async {
    if (!Platform.isIOS) return;
    try {
      await _canal.invokeMethod<void>(m);
    } catch (_) {}
  }
}

class _Distant {
  const _Distant(this.depot, this.chemin, this.taille, this.local, this.option);
  final String depot, chemin, local, option;
  final int taille;
}
