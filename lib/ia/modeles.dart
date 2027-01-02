// Modèles d'IA locale : sélection conseillée, recherche sur Hugging Face,
// Repris de Graphiarium. Estimation de la mémoire nécessaire et compatibilité avec l'appareil.
import 'dart:convert';
import 'dart:io';

import '../fichiers_en_place.dart';
import '../reglages.dart';
import '../src/rust/api/ia.dart';

/// QUESTARIUM_HF_URL permet d'utiliser une copie de Hugging Face (essais).
final _hf = Platform.environment['QUESTARIUM_HF_URL'] ?? 'https://huggingface.co';

/// Un fichier de modèle (GGUF) téléchargeable.
class FichierModele {
  const FichierModele({
    required this.depot,
    required this.fichier,
    required this.taille,
    this.projection,
    this.tailleProjection = 0,
    this.signet = '',
    this.nom,
    this.description = '',
    this.parametres = 0,
    this.architecture = '',
    this.contexteMax = 0,
    this.licence = '',
  });

  /// Dépôt Hugging Face, par exemple « ggml-org/gemma-4-E4B-it-GGUF ».
  final String depot;
  final String fichier;
  final int taille;

  /// Fichier « mmproj » qui permet de lire les images (facultatif).
  final String? projection;
  final int tailleProjection;

  /// iPad : droit de relire un modèle resté dans l'app Fichiers.
  final String signet;

  final String? nom;
  final String description;

  /// Nombre de paramètres (0 si inconnu).
  final int parametres;
  final String architecture;
  final int contexteMax;
  final String licence;

  String get titre => nom ?? fichier.split(RegExp(r'[/\\]')).last.replaceAll('.gguf', '');
  String get url => '$_hf/$depot/resolve/main/$fichier';
  String? get urlProjection => projection == null || local ? null : '$_hf/$depot/resolve/main/$projection';

  /// Dossier local du dépôt.
  /// Modèle importé depuis un fichier de l'appareil (pas de téléchargement).
  bool get local => depot == local_;
  static const local_ = 'local';

  String dossier(String racine) => '$racine/${depot.replaceAll('/', '__')}';
  String chemin(String racine) => local ? FichiersEnPlace.cheminDe(fichier, signet) : '${dossier(racine)}/${fichier.split('/').last}';
  String? cheminProjection(String racine) =>
      projection == null ? null : local ? projection : '${dossier(racine)}/${projection!.split('/').last}';

  /// Identifiant unique (dépôt + fichier).
  String get cle => '$depot/$fichier';

  /// Paramètres estimés d'après la taille du fichier et la quantification du nom.
  double get milliardsDeParametres {
    if (parametres > 0) return parametres / 1e9;
    final n = fichier.toUpperCase();
    final octetsParParametre = n.contains('Q8') ? 1.06 : n.contains('Q6') ? 0.82 : n.contains('Q5') ? 0.69 : n.contains('Q3') ? 0.45
        : n.contains('Q2') ? 0.35 : n.contains('F16') || n.contains('BF16') ? 2.0 : n.contains('F32') ? 4.0 : 0.57;
    return taille / octetsParParametre / 1e9;
  }

  Map<String, dynamic> versJson() => {
        'depot': depot,
        'fichier': fichier,
        'taille': taille,
        'projection': ?projection,
        'tailleProjection': tailleProjection,
        if (signet.isNotEmpty) 'signet': signet,
        'nom': ?nom,
        'parametres': parametres,
        'architecture': architecture,
        'contexteMax': contexteMax,
        'licence': licence,
      };

  static FichierModele depuisJson(Map<String, dynamic> j) => FichierModele(
        depot: j['depot'] as String,
        fichier: j['fichier'] as String,
        taille: (j['taille'] as num?)?.toInt() ?? 0,
        projection: j['projection'] as String?,
        tailleProjection: (j['tailleProjection'] as num?)?.toInt() ?? 0,
        signet: (j['signet'] as String?) ?? '',
        nom: j['nom'] as String?,
        parametres: (j['parametres'] as num?)?.toInt() ?? 0,
        architecture: (j['architecture'] as String?) ?? '',
        contexteMax: (j['contexteMax'] as num?)?.toInt() ?? 0,
        licence: (j['licence'] as String?) ?? '',
      );
}

/// Morceaux d'un modèle découpé (« …-00001-of-00003.gguf ») : les chemins de tous les morceaux.
List<String> morceauxDe(String chemin) {
  final m = RegExp(r'-(\d{5})-of-(\d{5})\.gguf$').firstMatch(chemin);
  if (m == null) return [chemin];
  final n = int.parse(m.group(2)!);
  final base = chemin.substring(0, m.start);
  return [for (var i = 1; i <= n; i++) '$base-${'$i'.padLeft(5, '0')}-of-${m.group(2)}.gguf'];
}

/// Complète un modèle de l'appareil d'après son fichier : famille (lue dans l'en-tête GGUF)
/// et taille totale d'un modèle en plusieurs morceaux.
Future<FichierModele> completerDepuisFichier(FichierModele m, String racine) async {
  final chemin = m.chemin(racine);
  if (!await File(chemin).exists()) return m;
  var architecture = m.architecture;
  var taille = m.taille;
  try {
    final i = await infosGguf(chemin: chemin);
    if (i.architecture.isNotEmpty) architecture = i.architecture;
    if (i.morceaux > 1) {
      var total = 0;
      for (final c in morceauxDe(chemin)) {
        final f = File(c);
        if (await f.exists()) total += await f.length();
      }
      if (total > taille) taille = total;
    }
  } catch (_) {}
  if (architecture == m.architecture && taille == m.taille) return m;
  return FichierModele(
    depot: m.depot,
    fichier: m.fichier,
    taille: taille,
    projection: m.projection,
    tailleProjection: m.tailleProjection,
    signet: m.signet,
    nom: m.nom,
    parametres: m.parametres,
    architecture: architecture,
    contexteMax: m.contexteMax,
    licence: m.licence,
  );
}

/// Ce qui empêche de charger un modèle avec cette version, ou null s'il est utilisable :
/// famille inconnue, morceau manquant.
Future<String?> verifierFichier(String chemin) async {
  try {
    final i = await infosGguf(chemin: chemin);
    final familles = await architecturesPrisesEnCharge();
    if (i.architecture.isNotEmpty && !familles.contains(i.architecture)) {
      return "La famille de ce modèle, « ${i.architecture} », n'est pas encore connue du moteur de cette version "
          "de Questarium (llama.cpp). D'autres logiciels, comme LM Studio, utilisent parfois un moteur plus récent. "
          'Choisissez un autre modèle dans les réglages de l\'IA.';
    } else if (i.morceaux > 1) {
      final manquants = [for (final c in morceauxDe(chemin)) if (!await File(c).exists()) c.split(RegExp(r'[/\\]')).last];
      if (manquants.isNotEmpty) {
        return 'Ce modèle est en ${i.morceaux} morceaux, et il en manque à côté du premier : ${manquants.join(', ')}.';
      }
    }
  } catch (e) {
    return 'Ce fichier ne peut pas être lu comme un modèle GGUF ($e).';
  }
  return null;
}

/// Le fichier d'images qui va avec un modèle installé, ou null si l'on n'en connaît pas.
FichierModele? avecProjection(FichierModele m) {
  if (m.projection != null) return m;
  final c = modelesConseilles.where((c) => c.cle == m.cle).firstOrNull;
  if (c != null) return c;
  // Modèle resté à sa place : LM Studio et Hugging Face rangent les deux fichiers ensemble.
  if (!m.local || m.signet.isNotEmpty) return null;
  try {
    for (final f in File(m.fichier).parent.listSync()) {
      final nom = f.path.split('/').last.toLowerCase();
      if (nom.contains('mmproj') && nom.endsWith('.gguf')) {
        return FichierModele.depuisJson({...m.versJson(), 'projection': f.path, 'tailleProjection': File(f.path).lengthSync()});
      }
    }
  } on FileSystemException {
    return null;
  }
  return null;
}

/// Vrai si cette version sait lire ce fichier d'images.
Future<bool> projectionUtilisable(String chemin) async {
  if (!await File(chemin).exists()) return false;
  try {
    final p = await infosGguf(chemin: chemin);
    return p.projection.isEmpty || (await projectionsPrisesEnCharge()).contains(p.projection);
  } catch (_) {
    return false;
  }
}

/// Modèles conseillés : Gemma 4 de Google (licence Apache 2.0), bon en français.
const modelesConseilles = <FichierModele>[
  FichierModele(
    depot: 'ggml-org/gemma-4-E2B-it-GGUF',
    fichier: 'gemma-4-E2B-it-Q4_0.gguf',
    taille: 2841481184,
    projection: 'mmproj-gemma-4-E2B-it-Q8_0.gguf',
    tailleProjection: 557368096,
    nom: 'Gemma 4 — Léger (E2B)',
    description: 'Le plus rapide, pour les appareils modestes (8 Go de mémoire). Récits simples.',
    architecture: 'gemma4',
    licence: 'apache-2.0',
    parametres: 5100000000,
  ),
  FichierModele(
    depot: 'ggml-org/gemma-4-E4B-it-GGUF',
    fichier: 'gemma-4-E4B-it-Q4_0.gguf',
    taille: 4590807392,
    projection: 'mmproj-gemma-4-E4B-it-Q8_0.gguf',
    tailleProjection: 559874848,
    nom: 'Gemma 4 — Standard (E4B)',
    description: 'Le meilleur compromis : bon français, récits plus riches. À partir de 12 Go de mémoire.',
    architecture: 'gemma4',
    licence: 'apache-2.0',
    parametres: 8000000000,
  ),
  FichierModele(
    depot: 'ggml-org/gemma-4-12B-it-GGUF',
    fichier: 'gemma-4-12B-it-Q4_0.gguf',
    taille: 7219673216,
    projection: 'mmproj-gemma-4-12B-it-Q8_0.gguf',
    tailleProjection: 158987648,
    nom: 'Gemma 4 — Grand (12B)',
    description: 'Le plus fin, mais lent sans carte graphique. À partir de 16 Go de mémoire.',
    architecture: 'gemma4',
    licence: 'apache-2.0',
    parametres: 12000000000,
  ),
];

/// Tailles de « mémoire de lecture » (contexte, en jetons) proposées.
const contextesIa = <int, String>{
  6144: 'Normale : conseillée',
  8192: 'Longue : plus de souvenirs, plus lent',
  16384: 'Très longue : beaucoup plus lent',
};

enum Compatibilite { bonne, juste, insuffisante, inconnue, nonPriseEnCharge }

class Verdict {
  const Verdict(this.compatibilite, this.memoireNecessaire, this.explication);
  final Compatibilite compatibilite;

  /// Mémoire estimée, en octets.
  final int memoireNecessaire;
  final String explication;
}

String enGo(num octets) => '${(octets / 1e9).toStringAsFixed(1).replaceAll('.', ',')} Go';

/// Mémoire nécessaire : le modèle, la mémoire de lecture (cache des jetons) et une marge.
int memoireNecessaire(FichierModele m, int contexte) {
  final kv = contexte * m.milliardsDeParametres * 16 * 1024; // ≈ 16 Ko par jeton et par milliard de paramètres
  return (m.taille + kv + 0.5e9).round();
}

/// [tablette] : iPad, où la puce graphique n'a droit qu'aux deux tiers de la mémoire environ
/// (8 Go sur un appareil de 12 Go).
Verdict evaluer(FichierModele m, int contexte, InfosMateriel materiel, List<String> architectures, {bool? tablette}) {
  if (m.architecture.isNotEmpty && architectures.isNotEmpty && !architectures.contains(m.architecture)) {
    return Verdict(Compatibilite.nonPriseEnCharge, 0,
        'Famille « ${m.architecture} » non prise en charge par le moteur de cette version.');
  }
  final besoin = memoireNecessaire(m, contexte);
  final total = materiel.ramTotale.toInt();
  if (total <= 0) return Verdict(Compatibilite.inconnue, besoin, 'Environ ${enGo(besoin)} de mémoire nécessaires.');
  final texte = 'Environ ${enGo(besoin)} nécessaires sur ${enGo(total)} de mémoire';
  final (aise, limite) = tablette ?? Platform.isIOS ? (0.55, 0.66) : (0.6, 0.85);
  if (besoin <= total * aise) return Verdict(Compatibilite.bonne, besoin, '$texte : à l\'aise.');
  if (besoin <= total * limite) {
    return Verdict(Compatibilite.juste, besoin, '$texte : fonctionnera, mais fermez les applications gourmandes.');
  }
  return Verdict(Compatibilite.insuffisante, besoin, '$texte : trop lourd pour cet appareil.');
}

/// Dossier où sont rangés les modèles téléchargés.
Future<String> dossierModelesIa() async {
  final base = await dossierApplication();
  final d = Directory('$base/modeles-ia');
  await d.create(recursive: true);
  return d.path;
}

// ------------------------------------------------------------- Hugging Face

/// Un dépôt trouvé sur Hugging Face.
class DepotHf {
  DepotHf(this.id, this.telechargements, this.jaime);
  final String id;
  final int telechargements;
  final int jaime;
}

Future<dynamic> _json(String url) async {
  final client = HttpClient()..connectionTimeout = const Duration(seconds: 20);
  try {
    final req = await client.getUrl(Uri.parse(url));
    req.headers.set('Accept', 'application/json');
    final rep = await req.close();
    final corps = await rep.transform(utf8.decoder).join();
    if (rep.statusCode != 200) throw HttpException('Hugging Face a répondu ${rep.statusCode}');
    return jsonDecode(corps);
  } finally {
    client.close();
  }
}

/// Cherche des dépôts de modèles au format GGUF.
Future<List<DepotHf>> chercherSurHuggingFace(String recherche) async {
  final q = Uri.encodeQueryComponent(recherche.trim());
  final liste = await _json('$_hf/api/models?search=$q&filter=gguf&sort=downloads&direction=-1&limit=40') as List;
  return [
    for (final m in liste.cast<Map<String, dynamic>>())
      DepotHf(m['id'] as String, (m['downloads'] as num?)?.toInt() ?? 0, (m['likes'] as num?)?.toInt() ?? 0),
  ];
}

/// Les fichiers GGUF d'un dépôt (un par quantification).
Future<List<FichierModele>> fichiersDuDepot(String depot) async {
  final infos = await _json('$_hf/api/models/$depot') as Map<String, dynamic>;
  final gguf = (infos['gguf'] as Map?)?.cast<String, dynamic>() ?? const {};
  final licence = ((infos['cardData'] as Map?)?['license'] ?? (infos['tags'] as List? ?? const [])
          .whereType<String>()
          .firstWhere((t) => t.startsWith('license:'), orElse: () => '')
          .replaceFirst('license:', ''))
      .toString();
  final arbre = await _json('$_hf/api/models/$depot/tree/main?recursive=true') as List;
  final fichiers = <(String, int)>[
    for (final f in arbre.cast<Map<String, dynamic>>())
      if (f['type'] == 'file' && (f['path'] as String).toLowerCase().endsWith('.gguf'))
        (f['path'] as String, ((f['lfs'] as Map?)?['size'] ?? f['size'] as num).toInt()),
  ];
  int rang(String n) => n.contains('q8') ? 0 : n.contains('f16') ? 1 : 2;
  final projection = (fichiers.where((f) => f.$1.toLowerCase().contains('mmproj')).toList()
        ..sort((a, b) => rang(a.$1.toLowerCase()) - rang(b.$1.toLowerCase())))
      .firstOrNull;
  // Fichiers en plusieurs morceaux (-00001-of-00003) : non pris en charge ici.
  bool morcele(String n) => RegExp(r'-\d{5}-of-\d{5}\.gguf$').hasMatch(n);
  return [
    for (final f in fichiers)
      if (!f.$1.toLowerCase().contains('mmproj') && !f.$1.split('/').last.startsWith('mtp-') && !morcele(f.$1))
        FichierModele(
          depot: depot,
          fichier: f.$1,
          taille: f.$2,
          projection: projection?.$1,
          tailleProjection: projection?.$2 ?? 0,
          parametres: (gguf['total'] as num?)?.toInt() ?? 0,
          architecture: (gguf['architecture'] as String?) ?? '',
          contexteMax: (gguf['context_length'] as num?)?.toInt() ?? 0,
          licence: licence,
        ),
  ]..sort((a, b) => a.taille.compareTo(b.taille));
}
