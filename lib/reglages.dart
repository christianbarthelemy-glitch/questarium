// Réglages de cet appareil.
// Les parties sont ailleurs (voir jeu.dart) ; les clés d'accès aussi (cles-ia.json).
import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'musique_sources.dart' show SourceMusique;

/// Dossier privé de l'application. QUESTARIUM_DOSSIER permet d'en choisir un autre (essais).
Future<String> dossierApplication() async {
  final e = Platform.environment['QUESTARIUM_DOSSIER'];
  if (e != null && e.isNotEmpty) return '$e${Platform.pathSeparator}.reglages';
  return (await getApplicationSupportDirectory()).path;
}

/// Polices proposées pour le récit. Les noms génériques (serif, sans-serif, monospace)
/// existent partout ; les autres sont utilisées si elles sont installées.
const policesProposees = <String, String>{
  'serif': 'Avec empattements (classique)',
  'sans-serif': 'Sans empattements',
  'monospace': 'Machine à écrire',
  'Ubuntu': 'Ubuntu',
  'Noto Serif': 'Noto Serif',
  'Liberation Serif': 'Liberation Serif',
  'DejaVu Serif': 'DejaVu Serif',
  'Georgia': 'Georgia',
};

/// Styles des images : ce que voit le joueur, et ce qu'on dit au modèle (en anglais).
const stylesImages = <String, (String, String)>{
  'peinture': ('Peinture', 'fantasy oil painting, rich colors, dramatic light, detailed'),
  'aquarelle': ('Aquarelle', 'watercolor illustration, soft washes, visible paper texture'),
  'encre': ('Encre et plume', 'black ink drawing with cross-hatching, old book engraving'),
  'bd': ('Bande dessinée', 'european comic book art, clean lines, flat colors'),
  'enluminure': ('Enluminure', 'medieval illuminated manuscript miniature, gold leaf, ornate'),
  'realiste': ('Réaliste', 'cinematic realistic photograph, natural light, shallow depth of field'),
};

/// Le style que le joueur décrit lui-même.
const styleAutre = 'autre';

/// Une musique principale, et en option une par ambiance.
class ReglagesMusique {
  const ReglagesMusique({this.principale = const SourceMusique(), this.ambiances = const {}, this.fichiers});
  final SourceMusique principale;
  final Map<String, SourceMusique> ambiances;

  /// Fichiers copiés dans le dossier de l'aventure, avec leur taille ; null si on ne les y sauve pas.
  final Map<String, int>? fichiers;

  /// Les mêmes réglages, chaque source passée par [f].
  ReglagesMusique changer(SourceMusique Function(SourceMusique s) f, {Map<String, int>? fichiers}) =>
      ReglagesMusique(principale: f(principale), ambiances: {for (final e in ambiances.entries) e.key: f(e.value)}, fichiers: fichiers);

  Iterable<SourceMusique> get toutes => [principale, ...ambiances.values];
  Map<String, dynamic> versJson() => {'principale': principale.versJson(), 'ambiances': {for (final e in ambiances.entries) e.key: e.value.versJson()}, 'fichiers': ?fichiers};
  factory ReglagesMusique.depuisJson(Object? j) => j is! Map
      ? const ReglagesMusique()
      : ReglagesMusique(
          principale: SourceMusique.depuisJson(j['principale']),
          ambiances: {for (final e in ((j['ambiances'] as Map?) ?? const {}).entries) '${e.key}': SourceMusique.depuisJson(e.value)},
          fichiers: j['fichiers'] is Map ? {for (final e in (j['fichiers'] as Map).entries) if (e.value is int) '${e.key}': e.value as int} : null,
        );
}

/// Dossier des musiques copiées, dans celui de l'aventure. Le point le met à part de la synchronisation ordinaire.
const dossierMusiques = '.musiques';

/// Ce qu'on peut régler pour une seule aventure.
const groupesAventure = <String, (String, String)>{
  'images': ('Style des images', 'Aquarelle pour une aventure, bande dessinée pour une autre.'),
  'musique': ('Musiques', 'Musique principale et ambiances.'),
  'cartes': ("Présentation de l'univers", "Ce que montrent les cartes des fiches, et leur taille."),
};

/// Les réglages propres à une aventure. Ils sont rangés dans son dossier et la suivent sur
/// tous les appareils synchronisés ; ce qui n'y est pas suit les réglages généraux.
class ReglagesAventure {
  ReglagesAventure(this.dossier, this._json);
  final String dossier;
  final Map<String, dynamic> _json;

  static File _fichier(String dossier) => File([dossier, 'partie', 'aventure.json'].join(Platform.pathSeparator));

  static ReglagesAventure lire(String dossier) {
    try {
      return ReglagesAventure(dossier, (jsonDecode(_fichier(dossier).readAsStringSync()) as Map).cast<String, dynamic>());
    } catch (_) {
      return ReglagesAventure(dossier, {});
    }
  }

  void _enregistrer() {
    final f = _fichier(dossier), texte = const JsonEncoder.withIndent('  ').convert(_json);
    try {
      if (f.existsSync() ? f.readAsStringSync() == texte : _json.isEmpty) return;
      final tmp = File('${f.path}.tmp')..writeAsStringSync(texte, flush: true);
      tmp.renameSync(f.path);
    } catch (_) {}
  }

  String get nom => dossier.split(RegExp(r'[/\\]')).last;
  bool propre(String groupe) => _json[groupe] is Map;
  bool _connu(String groupe) => _json.containsKey(groupe);

  /// Ce que le joueur veut que l'IA sache de ce monde.
  String get monde => (_json['monde'] as String?) ?? '';
  set monde(String v) => _json['monde'] = v;

  /// « continents » ou « iles », pour les contrées à venir ; null : comme au départ.
  String? get typeMonde => _json['type_monde'] as String?;
  set typeMonde(String? v) => _json['type_monde'] = v;

  /// Difficulté et mort définitive changées en cours de route ; null : comme au départ.
  String? get difficulte => _json['difficulte'] as String?;
  set difficulte(String? v) => _json['difficulte'] = v;
  /// Les règles changées pour cette aventure ; null : celles de la partie.
  Map<String, dynamic>? get regles => (_json['regles'] as Map?)?.cast<String, dynamic>();
  set regles(Map<String, dynamic>? v) => _json['regles'] = v;
  bool? get mortDefinitive => _json['mort_definitive'] as bool?;
  set mortDefinitive(bool? v) => _json['mort_definitive'] = v;
}

class Reglages extends ChangeNotifier {
  Reglages._();
  static final Reglages instance = Reglages._();

  /// Réglages de l'aventure ouverte, ou null depuis l'accueil.
  ReglagesAventure? aventure;

  void ouvrirAventure(String dossier) {
    aventure = ReglagesAventure.lire(dossier);
    // Avant la 0.5, les musiques d'une partie n'étaient rangées que sur cet appareil.
    final locale = musiqueParties[aventure!.nom];
    if (locale != null && !aventure!._connu('musique')) {
      aventure!._json['musique'] = locale.versJson();
      aventure!._enregistrer();
    }
    notifyListeners();
  }

  void fermerAventure() {
    if (aventure == null) return;
    aventure = null;
    notifyListeners();
  }

  bool propre(String groupe) => aventure?.propre(groupe) ?? false;

  /// L'aventure prend ses propres réglages, qui partent des réglages généraux, ou les rend.
  void rendrePropre(String groupe, bool oui) {
    final a = aventure;
    if (a == null || a.propre(groupe) == oui) return;
    final depart = switch (groupe) {
      'images' => {'style': _imageStyle, 'perso': _imageStylePerso},
      'musique' => musique.versJson(),
      _ => {for (final e in _cartes.entries) e.key: e.value},
    };
    a._json[groupe] = oui ? depart : null;
    if (groupe == 'musique') {
      musiqueParties = {
        for (final e in musiqueParties.entries)
          if (e.key != a.nom) e.key: e.value,
        if (oui) a.nom: musique,
      };
    }
  }

  T _lire<T>(String groupe, String cle, T general) {
    final m = aventure?._json[groupe];
    if (m is! Map) return general;
    final v = m[cle];
    if (general is double) return (v is num ? v.toDouble() : general) as T;
    return v is T ? v : general;
  }

  void _ecrire(String groupe, String cle, Object v, void Function() general) {
    if (propre(groupe)) {
      (aventure!._json[groupe] as Map)[cle] = v;
    } else {
      general();
    }
  }

  /// « en_ligne », « local » ou « aucune ».
  String iaSource = 'en_ligne';

  /// L'IA raconte chaque action. Sinon, elle comprend seulement ce qu'on écrit.
  bool iaRecits = true;

  /// Service en ligne choisi, adresses et modèles par service.
  String iaFournisseur = 'anthropic';
  Map<String, String> iaUrlEnLigne = {};
  Map<String, String> iaModelesEnLigne = {};
  int iaContexteEnLigne = 8000;

  /// Modèle local utilisé, modèles téléchargés, mémoire de lecture (jetons).
  Map<String, dynamic>? iaModele;
  List<Map<String, dynamic>> iaInstalles = [];

  /// Téléchargements commencés et pas finis.
  List<Map<String, dynamic>> iaInterrompus = [];
  int iaContexte = 6144;

  /// Linux : l'IA locale utilise la puce graphique. Coupé tout seul si elle fait fermer Questarium.
  bool iaPuce = true;

  /// Réponses d'affilée que la puce graphique n'a pas finies, Questarium s'étant fermé.
  int iaPuceEchecs = 0;

  // ----- Images

  /// « en_ligne », « serveur » (un ordinateur chez soi), « local » (cet iPad) ou « aucune ».
  String imageSource = 'aucune';

  /// Service en ligne d'images, et modèle choisi par service.
  String imageFournisseur = 'gemini';
  Map<String, String> imageModeles = {};
  String imageServeur = '';
  String _imageStyle = 'peinture', _imageStylePerso = '';
  String get imageStyle => _lire('images', 'style', _imageStyle);
  set imageStyle(String v) => _ecrire('images', 'style', v, () => _imageStyle = v);

  /// Le style « autre », décrit par le joueur.
  String get imageStylePerso => _lire('images', 'perso', _imageStylePerso);
  set imageStylePerso(String v) => _ecrire('images', 'perso', v, () => _imageStylePerso = v);

  /// Ce qu'on dit du style au modèle d'images.
  String get styleDemande => imageStyle == styleAutre && imageStylePerso.trim().isNotEmpty ? imageStylePerso.trim() : (stylesImages[imageStyle] ?? stylesImages.values.first).$2;

  /// Dessiner sans qu'on le demande les portraits et les lieux nouveaux.
  bool imageAuto = false;

  // ----- Musique

  bool musiqueActive = true;
  double musiqueVolume = 0.5;
  bool musiqueHasard = false;

  /// Fondu entre deux morceaux, en secondes.
  int musiqueFondu = 3;
  ReglagesMusique musique = const ReglagesMusique();

  /// Musiques propres à une partie (nom de son dossier), sur cet appareil.
  Map<String, ReglagesMusique> musiqueParties = {};

  /// Les musiques à jouer maintenant. Un fichier choisi sur un autre appareil est remplacé par
  /// celui qu'on a choisi ici, s'il y en a un.
  ReglagesMusique get musiqueChoisie {
    final a = aventure;
    if (a == null || !a.propre('musique')) return musique;
    final commune = ReglagesMusique.depuisJson(a._json['musique']), ici = musiqueParties[a.nom] ?? const ReglagesMusique();
    SourceMusique adapter(SourceMusique c, SourceMusique? locale) {
      if (c.vide || c.genre == 'en_ligne') return c;
      if (c.copie != null) {
        final copie = '${a.dossier}/$dossierMusiques/${c.copie}';
        if (FileSystemEntity.typeSync(copie) != FileSystemEntityType.notFound) return c.copiee(c.copie, copie);
      }
      final l = locale == null || locale.vide || locale.genre == 'en_ligne' ? null : locale.avec(volume: c.volume).copiee(c.copie, null);
      if (l != null && l.lieu!.nom == c.lieu!.nom) return l;
      final chemin = c.lieu!.actuel;
      return FileSystemEntity.typeSync(chemin) != FileSystemEntityType.notFound ? c : l ?? c;
    }

    return ReglagesMusique(
      principale: adapter(commune.principale, ici.principale),
      ambiances: {for (final e in commune.ambiances.entries) e.key: adapter(e.value, ici.ambiances[e.key])},
      fichiers: commune.fichiers,
    );
  }

  set musiqueChoisie(ReglagesMusique m) {
    final a = aventure;
    if (a == null || !a.propre('musique')) {
      musique = m;
      return;
    }
    a._json['musique'] = m.versJson();
    musiqueParties = {...musiqueParties, a.nom: m};
  }

  // ----- Apparence

  ThemeMode theme = ThemeMode.system;
  String policeTexte = 'serif';
  double tailleTexte = 17;
  double interligne = 1.45;

  /// Couleur de la page du récit (null = couleur du thème).
  int? couleurPage;
  double tailleInterface = 1;

  /// Le décor peint en tête de scène, et les couleurs qui suivent le lieu, l'heure et le temps.
  bool decor = true, couleursDuLieu = true;

  /// Les dés qui roulent à l'écran, et leur bruit.
  bool desAnimes = true, sonDes = true;

  /// Marcher dans le paysage en trois dimensions (essai), et ses réglages : qualite, mesures, sensibilite.
  bool paysageActif = false;
  Map<String, dynamic> paysage = {'qualite': 1, 'mesures': true, 'sensibilite': 1.0};

  /// Écran de jeu : part de hauteur de chaque bloc du panneau de gauche, blocs repliés, et
  /// largeur des panneaux (null = selon l'écran).
  Map<String, double> blocs = {};
  Set<String> blocsFermes = {'monde'};
  double? largeurGroupe, largeurLieu;

  // ----- Dictée : « systeme » (iPad, Android) ou « whisper » (hors ligne).
  String moteurDictee = 'systeme';
  String modeleWhisper = 'small';

  // ----- Règles du jeu

  /// D'où part une nouvelle aventure, et les difficultés inventées par le joueur :
  /// chacune est {difficulte, regles} (voir regles.dart).
  Map<String, dynamic>? reglesDefaut;
  List<Map<String, dynamic>> difficultesPerso = [];

  // ----- Cartes de l'univers
  final Map<String, Object> _cartes = {'nom': true, 'type': true, 'image': true, 'role': true, 'relations': true, 'scenes': true, 'taille': 200.0};
  T _carte<T>(String cle) => _lire('cartes', cle, _cartes[cle] as T);
  void _changerCarte(String cle, Object v) => _ecrire('cartes', cle, v, () => _cartes[cle] = v);
  bool get carteNom => _carte('nom');
  set carteNom(bool v) => _changerCarte('nom', v);
  bool get carteType => _carte('type');
  set carteType(bool v) => _changerCarte('type', v);
  bool get carteImage => _carte('image');
  set carteImage(bool v) => _changerCarte('image', v);
  bool get carteRole => _carte('role');
  set carteRole(bool v) => _changerCarte('role', v);
  bool get carteRelations => _carte('relations');
  set carteRelations(bool v) => _changerCarte('relations', v);
  bool get carteScenes => _carte('scenes');
  set carteScenes(bool v) => _changerCarte('scenes', v);
  double get tailleCartes => _carte('taille');
  set tailleCartes(double v) => _changerCarte('taille', v);

  // ----- Sauvegarde

  /// Dossier des parties choisi (null = Documents/Questarium).
  String? dossierRomans;

  /// Parties rangées hors de ce dossier.
  List<String> romansAilleurs = [];

  /// Synchroniser aussi en revenant à l'accueil.
  bool synchroAuto = true;

  /// Droits de relire les fichiers laissés à leur place (iPad).
  Iterable<String> get signets => [
        for (final m in [?iaModele, ...iaInstalles]) (m['signet'] as String?) ?? '',
        imageModeles['perso_signet'] ?? '',
        for (final m in [musique, ...musiqueParties.values].expand((m) => m.toutes)) m.lieu?.signet ?? '',
      ];

  bool get iaEnLigne => iaSource == 'en_ligne';
  bool get iaCoupee => iaSource == 'aucune';

  Future<File> _fichier() async => File('${await dossierApplication()}${Platform.pathSeparator}reglages.json');

  Future<void> charger() async {
    try {
      final f = await _fichier();
      if (!await f.exists()) return;
      final j = (jsonDecode(await f.readAsString()) as Map).cast<String, dynamic>();
      Map<String, String> textes(Object? m) => ((m as Map?) ?? const {}).map((k, v) => MapEntry('$k', '$v'));
      iaSource = (j['iaSource'] as String?) ?? iaSource;
      iaRecits = (j['iaRecits'] as bool?) ?? iaRecits;
      iaFournisseur = (j['iaFournisseur'] as String?) ?? iaFournisseur;
      iaUrlEnLigne = textes(j['iaUrlEnLigne']);
      iaModelesEnLigne = textes(j['iaModelesEnLigne']);
      iaContexteEnLigne = (j['iaContexteEnLigne'] as int?) ?? iaContexteEnLigne;
      iaModele = (j['iaModele'] as Map?)?.cast<String, dynamic>();
      iaInstalles = [for (final m in (j['iaInstalles'] as List? ?? const [])) (m as Map).cast<String, dynamic>()];
      iaInterrompus = [for (final m in (j['iaInterrompus'] as List? ?? const [])) (m as Map).cast<String, dynamic>()];
      iaContexte = (j['iaContexte'] as int?) ?? iaContexte;
      iaPuce = (j['iaPuce'] as bool?) ?? iaPuce;
      iaPuceEchecs = (j['iaPuceEchecs'] as int?) ?? iaPuceEchecs;
      imageSource = (j['imageSource'] as String?) ?? imageSource;
      imageFournisseur = (j['imageFournisseur'] as String?) ?? imageFournisseur;
      imageServeur = (j['imageServeur'] as String?) ?? imageServeur;
      _imageStyle = (j['imageStyle'] as String?) ?? _imageStyle;
      _imageStylePerso = (j['imageStylePerso'] as String?) ?? '';
      imageAuto = (j['imageAuto'] as bool?) ?? imageAuto;
      musiqueActive = (j['musiqueActive'] as bool?) ?? musiqueActive;
      musiqueVolume = (j['musiqueVolume'] as num?)?.toDouble() ?? musiqueVolume;
      musiqueHasard = (j['musiqueHasard'] as bool?) ?? musiqueHasard;
      musiqueFondu = (j['musiqueFondu'] as int?) ?? musiqueFondu;
      musique = ReglagesMusique.depuisJson(j['musique']);
      musiqueParties = {for (final e in ((j['musiqueParties'] as Map?) ?? const {}).entries) '${e.key}': ReglagesMusique.depuisJson(e.value)};
      policeTexte = (j['policeTexte'] as String?) ?? policeTexte;
      tailleTexte = (j['tailleTexte'] as num?)?.toDouble() ?? tailleTexte;
      interligne = (j['interligne'] as num?)?.toDouble() ?? interligne;
      couleurPage = (j['couleurPage'] as int?) ?? couleurPage;
      tailleInterface = (j['tailleInterface'] as num?)?.toDouble() ?? tailleInterface;
      blocs = {for (final e in ((j['blocs'] as Map?) ?? const {}).entries) if (e.value is num && (e.value as num) > 0) '${e.key}': (e.value as num).toDouble()};
      decor = (j['decor'] as bool?) ?? decor;
      couleursDuLieu = (j['couleursDuLieu'] as bool?) ?? couleursDuLieu;
      desAnimes = (j['desAnimes'] as bool?) ?? desAnimes;
      sonDes = (j['sonDes'] as bool?) ?? sonDes;
      paysageActif = (j['paysageActif'] as bool?) ?? paysageActif;
      paysage = {...paysage, ...?(j['paysage'] as Map?)?.cast<String, dynamic>()};
      if (j['blocsFermes'] case final List l) blocsFermes = {for (final e in l) '$e'};
      largeurGroupe = (j['largeurGroupe'] as num?)?.toDouble();
      largeurLieu = (j['largeurLieu'] as num?)?.toDouble();
      moteurDictee = (j['moteurDictee'] as String?) ?? moteurDictee;
      modeleWhisper = (j['modeleWhisper'] as String?) ?? modeleWhisper;
      for (final cle in _cartes.keys.toList()) {
        final v = j[cle == 'taille' ? 'tailleCartes' : 'carte${cle[0].toUpperCase()}${cle.substring(1)}'];
        if (v is bool && cle != 'taille') _cartes[cle] = v;
        if (v is num && cle == 'taille') _cartes[cle] = v.toDouble();
      }
      dossierRomans = (j['dossierRomans'] as String?) ?? dossierRomans;
      synchroAuto = (j['synchroAuto'] as bool?) ?? synchroAuto;
      imageModeles = textes(j['imageModeles']);
      theme = ThemeMode.values.asNameMap()[j['theme']] ?? theme;
      reglesDefaut = (j['reglesDefaut'] as Map?)?.cast<String, dynamic>();
      difficultesPerso = [for (final d in (j['difficultesPerso'] as List? ?? const [])) (d as Map).cast<String, dynamic>()];
      romansAilleurs = [for (final r in (j['romansAilleurs'] as List? ?? const [])) '$r'];
    } catch (_) {
      // Fichier abîmé : on repart des valeurs par défaut.
    }
  }

  Future<void> modifier(void Function(Reglages r) changement) async {
    changement(this);
    aventure?._enregistrer();
    notifyListeners();
    try {
      final f = await _fichier();
      await f.parent.create(recursive: true);
      final tmp = File('${f.path}.tmp');
      await tmp.writeAsString(
          const JsonEncoder.withIndent('  ').convert({
            'iaSource': iaSource,
            'iaRecits': iaRecits,
            'iaFournisseur': iaFournisseur,
            'iaUrlEnLigne': iaUrlEnLigne,
            'iaModelesEnLigne': iaModelesEnLigne,
            'iaContexteEnLigne': iaContexteEnLigne,
            'iaModele': iaModele,
            'iaInstalles': iaInstalles,
            'iaInterrompus': iaInterrompus,
            'iaContexte': iaContexte,
            'iaPuce': iaPuce,
            'iaPuceEchecs': iaPuceEchecs,
            'imageModeles': imageModeles,
            'theme': theme.name,
            'romansAilleurs': romansAilleurs,
            'imageSource': imageSource,
            'imageFournisseur': imageFournisseur,
            'imageServeur': imageServeur,
            'imageStyle': _imageStyle,
            'imageStylePerso': _imageStylePerso,
            'imageAuto': imageAuto,
            'musiqueActive': musiqueActive,
            'musiqueVolume': musiqueVolume,
            'musiqueHasard': musiqueHasard,
            'musiqueFondu': musiqueFondu,
            'musique': musique.versJson(),
            'musiqueParties': {for (final e in musiqueParties.entries) e.key: e.value.versJson()},
            'policeTexte': policeTexte,
            'tailleTexte': tailleTexte,
            'interligne': interligne,
            'couleurPage': couleurPage,
            'tailleInterface': tailleInterface,
            'decor': decor,
            'couleursDuLieu': couleursDuLieu,
            'desAnimes': desAnimes,
            'sonDes': sonDes,
            'paysageActif': paysageActif,
            'paysage': paysage,
            'blocs': blocs,
            'blocsFermes': [...blocsFermes],
            'largeurGroupe': ?largeurGroupe,
            'largeurLieu': ?largeurLieu,
            'moteurDictee': moteurDictee,
            'modeleWhisper': modeleWhisper,
            for (final e in _cartes.entries) e.key == 'taille' ? 'tailleCartes' : 'carte${e.key[0].toUpperCase()}${e.key.substring(1)}': e.value,
            'dossierRomans': dossierRomans,
            'synchroAuto': synchroAuto,
            'reglesDefaut': ?reglesDefaut,
            'difficultesPerso': difficultesPerso,
          }),
          flush: true);
      await tmp.rename(f.path);
    } catch (_) {}
  }
}
