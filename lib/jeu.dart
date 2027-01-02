// L'état affiché : ce que le noyau renvoie, sans rien calculer ici.
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:material_ui/material_ui.dart';

import 'ia/assistant.dart';
import 'ia/consignes.dart';
import 'ia/images.dart';
import 'paysage.dart';
import 'reglages.dart';
import 'src/rust/api/jeu.dart' as noyau;
import 'stockage.dart';

typedef Json = Map<String, dynamic>;

List<Json> listeDe(dynamic v) => (v as List? ?? const []).cast<Json>();

const difficultes = <String, (String, String)>{
  'tranquille': ('Tranquille', 'Les dés sont avec vous. Pour suivre l\'histoire.'),
  'facile': ('Facile', 'Un peu de risque, rarement de drame.'),
  'normal': ('Normal', 'Le jeu tel qu\'il a été équilibré.'),
  'difficile': ('Difficile', 'Chaque combat compte, chaque erreur coûte.'),
  'surhumain': ('Surhumain', 'Survivre est déjà une victoire.'),
};

const tonalites = <String, String>{
  'serieuse': 'Sérieuse',
  'humoristique': 'Humoristique',
  'dramatique': 'Dramatique',
  'cosy': 'Cosy',
  'epique': 'Épique',
  'horreur': 'Horreur',
  'mystere': 'Mystère',
};

class Jeu extends ChangeNotifier {
  Jeu._();
  static final instance = Jeu._();

  Json? vue;

  /// Un appel au noyau ou à l'IA est en cours.
  bool occupe = false;

  /// L'IA est configurée et prête à servir.
  bool iaPrete = false;

  /// Un service ou un modèle d'images est prêt.
  bool imagesPretes = false;

  /// « comprendre » ou « raconter » pendant que l'IA travaille.
  String? travailIa;

  /// « Raconter autrement » : le récit à remplacer, caché pendant ce temps.
  int? reprise;

  /// Récit en train de s'écrire.
  String brouillon = '';

  /// Problème de l'IA à montrer, sans bloquer la partie.
  String? erreurIa;

  bool _passer = false;

  /// Le groupe vient de se reposer (pour la musique).
  bool repos = false;

  static List<Json> themes() => listeDe(jsonDecode(noyau.themes()));

  /// Les parties du dossier, puis celles rangées ailleurs.
  static Future<List<Json>> parties() async {
    Future<List<Json>> dans(String d) async => listeDe(jsonDecode(await noyau.parties(racine: d)));
    final l = await dans((await dossierRomans()).path);
    for (final d in Reglages.instance.romansAilleurs) {
      try {
        l.addAll((await dans(Directory(d).parent.path)).where((p) => p['dossier'] == d && !l.any((q) => q['dossier'] == d)));
      } catch (_) {}
    }
    return l;
  }

  /// Lance un appel au noyau ; renvoie le message d'erreur, ou null si tout va bien.
  Future<String?> _appeler(Future<String> Function() appel, {bool raconter = false, bool relireReglages = false}) => _seul(() async {
        vue = jsonDecode(await appel()) as Json;
        _ouverte = true;
        final dossier = vue!['dossier'] as String;
        if (relireReglages || Reglages.instance.aventure?.dossier != dossier) {
          Reglages.instance.ouvrirAventure(dossier);
          await ConsignesIa.instance.relire(dossier: dossier);
        }
        if (raconter) await _raconter(null);
      });

  /// Ce que le groupe vient de faire dans le paysage en trois dimensions.
  void recevoir(Json v) {
    vue = v;
    notifyListeners();
  }

  /// Une seule chose à la fois ; renvoie le message d'erreur, ou null.
  Future<String?> _seul(Future<void> Function() travail) async {
    if (occupe) return null;
    occupe = true;
    _passer = false;
    erreurIa = null;
    notifyListeners();
    try {
      await travail();
      return null;
    } catch (e) {
      return _passer ? 'Action annulée. Votre texte est toujours là.' : _message(e);
    } finally {
      occupe = false;
      travailIa = null;
      reprise = null;
      brouillon = '';
      notifyListeners();
      unawaited(_dessinerSeul());
    }
  }

  static String _message(Object e) => e.toString().replaceFirst('AnyhowException(', '').replaceFirst(RegExp(r'\)$'), '');

  Future<void> verifierIa() async {
    iaPrete = await AssistantIa.instance.pret();
    imagesPretes = await ImagesIa.instance.pret();
    notifyListeners();
  }

  /// [numero] : le numéro du monde. Le même, avec les mêmes règles, redonne le même monde.
  Future<String?> creer(Json options, [int? numero]) async {
    final graine = BigInt.from(numero ?? Random.secure().nextInt(999999999) + 1);
    final dossier = (await dossierRomans()).path;
    await dossierModelesAppli();
    await _liberer();
    aRappeler = false;
    return _appeler(() => noyau.nouvellePartie(racine: dossier, options: jsonEncode(options), graine: graine));
  }

  /// La partie qu'on vient de quitter peut encore finir un récit : on l'arrête d'abord.
  Future<void> _liberer() async {
    passer();
    while (occupe) {
      await Future<void>.delayed(const Duration(milliseconds: 30));
    }
  }

  Future<String?> ouvrir(String dossier) async {
    await _liberer();
    final erreur = await _ouvrir(dossier);
    aRappeler = erreur == null && (vue!['precedemment'] as List? ?? const []).length > 1;
    return erreur;
  }

  /// La partie vient d'être reprise : l'écran rappelle où l'on en était.
  bool aRappeler = false;

  Future<String?> _ouvrir(String dossier) => _appeler(() => noyau.ouvrirPartie(dossier: dossier), relireReglages: true);
  Future<String?> agir(Json action) => _appeler(() async {
        final v = await noyau.agir(action: jsonEncode(action));
        repos = const {'auberge', 'camper'}.contains(action['type']);
        return v;
      }, raconter: true);
  Future<String?> restaurer(int numero) => _appeler(() => noyau.restaurer(numero: numero));

  /// Le joueur a écrit ce qu'il fait : l'IA le traduit, le noyau joue, l'IA raconte.
  Future<String?> dire(String intention) => _seul(() async {
        final ia = AssistantIa.instance;
        travailIa = 'comprendre';
        notifyListeners();
        String? resultat;
        // Une réponse illisible est redemandée une fois ; ensuite l'action est tentée quand même.
        for (var essai = 0; essai < 2 && resultat == null && !_passer; essai++) {
          final demande = lireMessages(jsonDecode(await noyau.demandeAction(intention: intention, taille: ia.taille)));
          final reponse = await ia.completer(demande, temperature: 0.2);
          if (!_passer) resultat = await noyau.agirSelonIa(reponse: reponse, intention: intention);
        }
        if (_passer) throw const IaException('annulé');
        repos = false;
        vue = jsonDecode(resultat ?? await noyau.agirSansIa(intention: intention)) as Json;
        await _raconter(null);
      });

  /// Raconte ce qui ne l'a pas été, ou autrement ce qui commence à [reprise].
  Future<String?> raconter({int? reprise}) => _seul(() => _raconter(reprise));

  Future<void> _raconter(int? reprise) async {
    await _raconterAvecIa(reprise);
    if (Paysage.instance.ouvert) unawaited(noyau.rafraichirPaysage(retour: false));
  }

  Future<void> _raconterAvecIa(int? reprise) async {
    final ia = AssistantIa.instance;
    if (_passer || !Reglages.instance.iaRecits || !await ia.pret()) return;
    try {
      late Json demande;
      var recit = '';
      // Un récit que le joueur a déjà lu est redemandé une fois.
      for (var essai = 0; essai < 2; essai++) {
        final d = await noyau.demandeRecit(reprise: reprise == null ? null : BigInt.from(reprise), taille: ia.taille, insister: essai > 0);
        if (d == null) return;
        demande = jsonDecode(d) as Json;
        travailIa = 'raconter';
        this.reprise = reprise;
        brouillon = '';
        notifyListeners();
        final texte = StringBuffer();
        void recommencer() {
          texte.clear();
          brouillon = '';
          notifyListeners();
        }

        await for (final t in ia.generer(lireMessages(demande['messages']), maxJetons: 900, recommencer: recommencer)) {
          texte.write(t);
          // Les décisions des personnages suivent le récit : elles ne sont pas pour le joueur.
          brouillon = noyau.recitSeul(reponse: texte.toString());
          notifyListeners();
        }
        recit = texte.toString().trim();
        if (_passer || recit.isEmpty || !await noyau.recitRepete(reponse: recit)) break;
        if (essai > 0 && reprise != null) {
          erreurIa = "L'IA a redonné presque le même texte : le récit d'avant est gardé.";
          return;
        }
      }
      // Récit interrompu : on garde les phrases finies, et rien si l'on reprenait un récit déjà complet.
      if (_passer) recit = reprise != null ? '' : (recit = noyau.recitSeul(reponse: recit)).substring(0, recit.lastIndexOf(RegExp(r'[.!?…»]')) + 1);
      if (recit.isEmpty) {
        if (!_passer) erreurIa = "L'IA n'a rien répondu.";
        return;
      }
      vue = jsonDecode(await noyau.raconter(reponse: recit, depuis: BigInt.from(demande['depuis'] as int), nouveau: reprise == null)) as Json;
    } catch (e) {
      if (!_passer) erreurIa = _message(e);
    }
  }

  /// Arrête l'IA ; la partie continue sans attendre.
  void passer() {
    if (travailIa == null) return;
    _passer = true;
    AssistantIa.instance.arreter();
  }

  /// Quitte la partie : ses fichiers peuvent alors être synchronisés ou modifiés.
  Future<void> fermer() async {
    await Paysage.instance.fermer();
    await _liberer();
    noyau.fermerPartie();
    Reglages.instance.fermerAventure();
    await ConsignesIa.instance.fermerAventure();
    _ouverte = false;
  }

  bool _ouverte = false;

  /// Relit la partie ouverte : ses fichiers viennent de changer (synchronisation).
  Future<void> rouvrir() async {
    if (_ouverte && !occupe) await _ouvrir(vue!['dossier'] as String);
  }

  /// Fait entrer dans la partie ce qui a été corrigé dans les fiches de l'univers.
  Future<String?> relireFiches() => _appeler(noyau.relireFiches);

  Future<String?> reglerApparence(String cible, Map<String, String> traits) => _appeler(() => noyau.reglerApparence(cible: cible, traits: jsonEncode(traits)));
  Future<String?> nommerLieu(int lieu, String nom) => _appeler(() => noyau.nommerLieu(lieu: lieu, nom: nom));
  Future<String?> nommerRepere(int x, int y, String nom) => _appeler(() => noyau.nommerRepere(x: x, y: y, nom: nom));
  Future<String?> reglerZone(int contree, Map<String, int> reglages) => _appeler(() => noyau.reglerZone(contree: contree, reglages: jsonEncode(reglages)));

  static Future<String?> ficheDe(String cle) => noyau.ficheDe(cle: cle);

  // ------------------------------------------------------------------ images

  /// Ce qui est en train d'être dessiné (voir [cleSujet]), ou null.
  String? dessin;
  String? erreurImage;
  bool _autoEnPanne = false;

  static String cleSujet(Json sujet) => '${sujet['type']}:${sujet['numero'] ?? ''}';

  /// Demande une image à l'IA et la range dans la partie, sans arrêter le jeu.
  Future<String?> dessiner(Json sujet) async {
    if (dessin != null) return 'Un dessin est déjà en cours.';
    final dossier = vue!['dossier'] as String;
    dessin = cleSujet(sujet);
    erreurImage = null;
    notifyListeners();
    try {
      final d = await noyau.demandeImage(sujet: jsonEncode(sujet));
      if (d == null) return erreurImage = "Il n'y a encore rien à dessiner ici.";
      final demande = jsonDecode(d) as Json;
      final image = await _faireImage(demande, dossier);
      vue = jsonDecode(await noyau.illustrer(
          dossier: dossier, sujet: jsonEncode(sujet), legende: demande['legende'] as String, octets: image.octets, extension_: image.extension)) as Json;
      return null;
    } catch (e) {
      return erreurImage = _message(e);
    } finally {
      dessin = null;
      notifyListeners();
    }
  }

  /// L'image d'une fiche quelconque, d'après ce qui y est écrit. L'appelant la range.
  Future<ImageFaite> dessinerFiche({required String type, required String sorte, required String nom, required String description}) async {
    if (dessin != null) throw const IaException('Un dessin est déjà en cours.');
    dessin = 'fiche:';
    notifyListeners();
    try {
      final d = await noyau.demandeImageFiche(typeFiche: type, sorte: sorte, nom: nom, description: description);
      return await _faireImage(jsonDecode(d) as Json, vue!['dossier'] as String);
    } catch (e) {
      throw IaException(_message(e));
    } finally {
      dessin = null;
      notifyListeners();
    }
  }

  Future<ImageFaite> _faireImage(Json demande, String dossier) async {
      // Les modèles d'images comprennent mieux l'anglais : l'IA de texte prépare la description.
      var description = demande['repli'] as String;
      final ia = AssistantIa.instance;
      if (await ia.pret()) {
        try {
          final r = await ia.completer(lireMessages(demande['messages']), maxJetons: 250, temperature: 0.4);
          description = noyau.nettoyerDescription(reponse: r) ?? description;
        } catch (_) {}
      }
      final references = [for (final c in demande['references'] as List) File('$dossier/$c')];
      final finir = await ia.prendreSonTour();
      try {
        if (Reglages.instance.imageSource == 'local') ia.liberer();
        return await ImagesIa.instance.dessiner(description, format: demande['format'] as String, references: references.where((f) => f.existsSync()).toList());
      } finally {
        finir();
      }
  }

  /// Au choix du joueur : dessiner de soi-même le lieu et les personnages qui n'ont pas encore d'image.
  Future<void> _dessinerSeul() async {
    final v = vue;
    if (!_ouverte || !Reglages.instance.imageAuto || !imagesPretes || _autoEnPanne || dessin != null || occupe || v == null) return;
    final dernier = listeDe(v['journal']).lastWhere((e) => e['genre'] == 'conte', orElse: () => const {})['texte'] as String? ?? '';
    final heros = listeDe(v['groupe']).where((h) => h['portrait'] == '' && h['etat'] != 'mort' && h['etat'] != 'parti').firstOrNull;
    final habitant = listeDe(v['habitants']).where((h) => h['portrait'] == '' && dernier.contains(h['nom'] as String)).firstOrNull;
    final lieu = v['lieu'] as Json;
    final sujet = heros != null
        ? {'type': 'heros', 'numero': heros['numero']}
        : lieu['image'] == ''
            ? {'type': 'lieu', 'numero': lieu['numero']}
            : habitant != null
                ? {'type': 'habitant', 'numero': habitant['numero']}
                : null;
    if (sujet == null) return;
    // Un échec (quota, réseau) arrête ces dessins jusqu'au prochain lancement ou réglage.
    if (await dessiner(sujet) != null) {
      _autoEnPanne = true;
    } else {
      unawaited(_dessinerSeul());
    }
  }

  void reprendreDessins() => _autoEnPanne = false;

  /// Trois débuts d'aventure pour ce groupe.
  static Future<List<String>> debuts(Json options, String idee) async {
    await ConsignesIa.instance.relire();
    final demande = lireMessages(jsonDecode(await noyau.demandeDebuts(options: jsonEncode(options), idee: idee)));
    final l = noyau.lireDebuts(reponse: await AssistantIa.instance.completer(demande, maxJetons: 900));
    if (l.isEmpty) throw const IaException("L'IA n'a rien proposé d'utilisable. Réessayez.");
    return l;
  }

  /// Invente ou complète le personnage [numero] d'une nouvelle partie.
  static Future<Json> personnage(Json options, int numero, String idee) async {
    final o = jsonEncode(options);
    await ConsignesIa.instance.relire();
    final demande = lireMessages(jsonDecode(await noyau.demandePersonnage(options: o, numero: numero, idee: idee)));
    final r = await noyau.lirePersonnage(options: o, numero: numero, reponse: await AssistantIa.instance.completer(demande, maxJetons: 700));
    if (r == null) throw const IaException("L'IA n'a rien proposé d'utilisable. Réessayez.");
    return jsonDecode(r) as Json;
  }

  static List<Json> effetsPossibles({required bool combat}) => listeDe(jsonDecode(noyau.effetsPossibles(combat: combat)));

  static Future<List<Json>> sauvegardes() async => listeDe(jsonDecode(await noyau.sauvegardes()));
}

void montrerErreur(BuildContext context, String? message) {
  if (message == null || !context.mounted) return;
  ScaffoldMessenger.of(context)
    ..hideCurrentSnackBar()
    ..showSnackBar(SnackBar(content: Text(message)));
}
