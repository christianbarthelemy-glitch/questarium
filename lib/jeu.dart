// L'état affiché : ce que le noyau renvoie, sans rien calculer ici.
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'ia/assistant.dart';
import 'reglages.dart';
import 'src/rust/api/jeu.dart' as noyau;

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

  /// « comprendre » ou « raconter » pendant que l'IA travaille.
  String? travailIa;

  /// Récit en train de s'écrire.
  String brouillon = '';

  /// Problème de l'IA à montrer, sans bloquer la partie.
  String? erreurIa;

  bool _passer = false;

  /// Dossier des parties. QUESTARIUM_DOSSIER permet d'en choisir un autre (essais).
  static Future<String> racine() async {
    final e = Platform.environment['QUESTARIUM_DOSSIER'];
    if (e != null && e.isNotEmpty) return e;
    final d = await getApplicationDocumentsDirectory();
    return '${d.path}${Platform.pathSeparator}Questarium';
  }

  static List<Json> themes() => listeDe(jsonDecode(noyau.themes()));

  static Future<List<Json>> parties() async => listeDe(jsonDecode(await noyau.parties(racine: await racine())));

  /// Lance un appel au noyau ; renvoie le message d'erreur, ou null si tout va bien.
  Future<String?> _appeler(Future<String> Function() appel, {bool raconter = false}) => _seul(() async {
        vue = jsonDecode(await appel()) as Json;
        if (raconter) await _raconter(null);
      });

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
      brouillon = '';
      notifyListeners();
    }
  }

  static String _message(Object e) => e.toString().replaceFirst('AnyhowException(', '').replaceFirst(RegExp(r'\)$'), '');

  Future<void> verifierIa() async {
    iaPrete = await AssistantIa.instance.pret();
    notifyListeners();
  }

  Future<String?> creer(Json options) async {
    final graine = BigInt.from(Random.secure().nextInt(1 << 32)) << 20 | BigInt.from(Random.secure().nextInt(1 << 20));
    final dossier = await racine();
    await _liberer();
    return _appeler(() => noyau.nouvellePartie(racine: dossier, options: jsonEncode(options), graine: graine));
  }

  /// La partie qu'on vient de quitter peut encore finir un récit : on l'arrête d'abord.
  Future<void> _liberer() async {
    passer();
    while (occupe) {
      await Future<void>.delayed(const Duration(milliseconds: 30));
    }
  }

  Future<String?> ouvrir(String dossier) => _liberer().then((_) => _ouvrir(dossier));
  Future<String?> _ouvrir(String dossier) => _appeler(() => noyau.ouvrirPartie(dossier: dossier));
  Future<String?> agir(Json action) => _appeler(() => noyau.agir(action: jsonEncode(action)), raconter: true);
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
        vue = jsonDecode(resultat ?? await noyau.agirSansIa(intention: intention)) as Json;
        await _raconter(null);
      });

  /// Raconte ce qui ne l'a pas été, ou autrement ce qui commence à [reprise].
  Future<String?> raconter({int? reprise}) => _seul(() => _raconter(reprise));

  Future<void> _raconter(int? reprise) async {
    final ia = AssistantIa.instance;
    if (_passer || !Reglages.instance.iaRecits || !await ia.pret()) return;
    try {
      final d = await noyau.demandeRecit(reprise: reprise == null ? null : BigInt.from(reprise), taille: ia.taille);
      if (d == null) return;
      final demande = jsonDecode(d) as Json;
      travailIa = 'raconter';
      notifyListeners();
      final texte = StringBuffer();
      await for (final t in ia.generer(lireMessages(demande['messages']))) {
        texte.write(t);
        brouillon = texte.toString();
        notifyListeners();
      }
      var recit = texte.toString().trim();
      // Récit interrompu : on garde les phrases finies, et rien si l'on reprenait un récit déjà complet.
      if (_passer) recit = reprise != null ? '' : recit.substring(0, recit.lastIndexOf(RegExp(r'[.!?…»]')) + 1);
      if (recit.isEmpty) {
        if (!_passer) erreurIa = "L'IA n'a rien répondu.";
        return;
      }
      vue = jsonDecode(await noyau.raconter(recit: recit, depuis: BigInt.from(demande['depuis'] as int))) as Json;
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

  /// Trois débuts d'aventure pour ce groupe.
  static Future<List<String>> debuts(Json options, String idee) async {
    final demande = lireMessages(jsonDecode(await noyau.demandeDebuts(options: jsonEncode(options), idee: idee)));
    final l = noyau.lireDebuts(reponse: await AssistantIa.instance.completer(demande, maxJetons: 900));
    if (l.isEmpty) throw const IaException("L'IA n'a rien proposé d'utilisable. Réessayez.");
    return l;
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
