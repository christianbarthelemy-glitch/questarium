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

/// Une musique principale, et en option une par ambiance.
class ReglagesMusique {
  const ReglagesMusique({this.principale = const SourceMusique(), this.ambiances = const {}});
  final SourceMusique principale;
  final Map<String, SourceMusique> ambiances;

  Iterable<SourceMusique> get toutes => [principale, ...ambiances.values];
  Map<String, dynamic> versJson() => {'principale': principale.versJson(), 'ambiances': {for (final e in ambiances.entries) e.key: e.value.versJson()}};
  factory ReglagesMusique.depuisJson(Object? j) => j is! Map
      ? const ReglagesMusique()
      : ReglagesMusique(
          principale: SourceMusique.depuisJson(j['principale']),
          ambiances: {for (final e in ((j['ambiances'] as Map?) ?? const {}).entries) '${e.key}': SourceMusique.depuisJson(e.value)},
        );
}

class Reglages extends ChangeNotifier {
  Reglages._();
  static final Reglages instance = Reglages._();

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

  // ----- Images

  /// « en_ligne », « serveur » (un ordinateur chez soi), « local » (cet iPad) ou « aucune ».
  String imageSource = 'aucune';

  /// Service en ligne d'images, et modèle choisi par service.
  String imageFournisseur = 'gemini';
  Map<String, String> imageModeles = {};
  String imageServeur = '';
  String imageStyle = 'peinture';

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

  // ----- Apparence

  ThemeMode theme = ThemeMode.system;
  String policeTexte = 'serif';
  double tailleTexte = 17;
  double interligne = 1.45;

  /// Couleur de la page du récit (null = couleur du thème).
  int? couleurPage;
  double tailleInterface = 1;

  // ----- Dictée : « systeme » (iPad, Android) ou « whisper » (hors ligne).
  String moteurDictee = 'systeme';
  String modeleWhisper = 'small';

  // ----- Cartes de l'univers
  bool carteNom = true;
  bool carteType = true;
  bool carteImage = true;
  bool carteRole = true;
  bool carteRelations = true;
  bool carteScenes = true;
  double tailleCartes = 200;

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
      imageSource = (j['imageSource'] as String?) ?? imageSource;
      imageFournisseur = (j['imageFournisseur'] as String?) ?? imageFournisseur;
      imageServeur = (j['imageServeur'] as String?) ?? imageServeur;
      imageStyle = (j['imageStyle'] as String?) ?? imageStyle;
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
      moteurDictee = (j['moteurDictee'] as String?) ?? moteurDictee;
      modeleWhisper = (j['modeleWhisper'] as String?) ?? modeleWhisper;
      carteNom = (j['carteNom'] as bool?) ?? carteNom;
      carteType = (j['carteType'] as bool?) ?? carteType;
      carteImage = (j['carteImage'] as bool?) ?? carteImage;
      carteRole = (j['carteRole'] as bool?) ?? carteRole;
      carteRelations = (j['carteRelations'] as bool?) ?? carteRelations;
      carteScenes = (j['carteScenes'] as bool?) ?? carteScenes;
      tailleCartes = (j['tailleCartes'] as num?)?.toDouble() ?? tailleCartes;
      dossierRomans = (j['dossierRomans'] as String?) ?? dossierRomans;
      synchroAuto = (j['synchroAuto'] as bool?) ?? synchroAuto;
      imageModeles = textes(j['imageModeles']);
      theme = ThemeMode.values.asNameMap()[j['theme']] ?? theme;
      romansAilleurs = [for (final r in (j['romansAilleurs'] as List? ?? const [])) '$r'];
    } catch (_) {
      // Fichier abîmé : on repart des valeurs par défaut.
    }
  }

  Future<void> modifier(void Function(Reglages r) changement) async {
    changement(this);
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
            'imageModeles': imageModeles,
            'theme': theme.name,
            'romansAilleurs': romansAilleurs,
            'imageSource': imageSource,
            'imageFournisseur': imageFournisseur,
            'imageServeur': imageServeur,
            'imageStyle': imageStyle,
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
            'moteurDictee': moteurDictee,
            'modeleWhisper': modeleWhisper,
            'carteNom': carteNom,
            'carteType': carteType,
            'carteImage': carteImage,
            'carteRole': carteRole,
            'carteRelations': carteRelations,
            'carteScenes': carteScenes,
            'tailleCartes': tailleCartes,
            'dossierRomans': dossierRomans,
            'synchroAuto': synchroAuto,
          }),
          flush: true);
      await tmp.rename(f.path);
    } catch (_) {}
  }
}
