// IA en ligne, reprise de Graphiarium : Claude (Anthropic), Mistral, OpenAI, Gemini,
// OpenRouter, Ollama sur une autre machine, ou toute adresse compatible OpenAI.
//
// Le texte de la partie en cours part alors chez ce service. Les clés d'accès sont
// rangées dans cles-ia.json, dans le dossier privé de l'application ; elles ne vont
// jamais dans le dossier des parties.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import '../reglages.dart';
import '../src/rust/api/ia.dart' show MessageIa;

enum Protocole { openai, anthropic }

class FournisseurIa {
  const FournisseurIa({
    required this.id,
    required this.nom,
    required this.url,
    required this.description,
    this.protocole = Protocole.openai,
    this.modeleParDefaut = '',
    this.pageCles,
    this.cleNecessaire = true,
  });
  final String id;
  final String nom;

  /// Adresse de base de l'API (se termine avant /chat/completions ou /messages).
  final String url;
  final String description;
  final Protocole protocole;
  final String modeleParDefaut;

  /// Page où créer une clé d'accès.
  final String? pageCles;
  final bool cleNecessaire;

  bool get personnalise => id == 'autre';
}

const fournisseursIa = <FournisseurIa>[
  FournisseurIa(
    id: 'anthropic',
    nom: 'Anthropic (Claude)',
    url: 'https://api.anthropic.com/v1',
    description: 'Les modèles Claude. Sonnet : bon équilibre. Opus : plus fin, deux fois plus cher. Haiku : le moins cher.',
    protocole: Protocole.anthropic,
    modeleParDefaut: 'claude-sonnet-5-6',
    pageCles: 'https://console.anthropic.com/settings/keys',
  ),
  FournisseurIa(
    id: 'mistral',
    nom: 'Mistral AI',
    url: 'https://api.mistral.ai/v1',
    description: 'Entreprise française, serveurs en Europe. Très bon en français.',
    modeleParDefaut: 'mistral-large-latest',
    pageCles: 'https://console.mistral.ai/api-keys',
  ),
  FournisseurIa(
    id: 'openai',
    nom: 'OpenAI (ChatGPT)',
    url: 'https://api.openai.com/v1',
    description: 'Les modèles GPT. Choisissez le modèle dans la liste.',
    pageCles: 'https://platform.openai.com/api-keys',
  ),
  FournisseurIa(
    id: 'gemini',
    nom: 'Google Gemini',
    url: 'https://generativelanguage.googleapis.com/v1beta/openai',
    description: 'Les modèles Gemini de Google. Choisissez le modèle dans la liste.',
    pageCles: 'https://aistudio.google.com/apikey',
  ),
  FournisseurIa(
    id: 'openrouter',
    nom: 'OpenRouter',
    url: 'https://openrouter.ai/api/v1',
    description: "Un seul compte pour des centaines de modèles d'éditeurs différents.",
    pageCles: 'https://openrouter.ai/keys',
  ),
  FournisseurIa(
    id: 'ollama',
    nom: 'Ollama (autre ordinateur)',
    url: 'http://localhost:11434/v1',
    description: "Un serveur Ollama chez vous, par exemple un ordinateur puissant du réseau local. Remplacez « localhost » par son adresse.",
    cleNecessaire: false,
  ),
  FournisseurIa(
    id: 'autre',
    nom: 'Autre service (compatible OpenAI)',
    url: '',
    description: "Toute adresse qui parle le langage de l'API OpenAI (LM Studio, vLLM, LocalAI, Groq…).",
    cleNecessaire: false,
  ),
];

/// Ce que l'IA relit de la partie à chaque demande (en jetons).
const contextesEnLigne = <int, String>{
  4000: 'Courte : les dernières scènes',
  8000: 'Moyenne : conseillée',
  16000: 'Longue : plus de souvenirs, plus cher',
  32000: 'Très longue : encore plus cher',
};

FournisseurIa fournisseurIa(String id) => fournisseursIa.firstWhere((f) => f.id == id, orElse: () => fournisseursIa.first);

class IaEnLigneException implements Exception {
  const IaEnLigneException(this.message);
  final String message;
  @override
  String toString() => message;
}

class IaEnLigne {
  IaEnLigne._();
  static final IaEnLigne instance = IaEnLigne._();

  Map<String, String> _cles = {};
  bool _clesLues = false;
  HttpClient? _client;

  FournisseurIa get fournisseur => fournisseurIa(Reglages.instance.iaFournisseur);

  String get url {
    final f = fournisseur;
    final perso = Reglages.instance.iaUrlEnLigne[f.id];
    final u = (perso != null && perso.trim().isNotEmpty) ? perso.trim() : f.url;
    return u.endsWith('/') ? u.substring(0, u.length - 1) : u;
  }

  String get modele {
    final m = Reglages.instance.iaModelesEnLigne[fournisseur.id];
    return (m != null && m.trim().isNotEmpty) ? m.trim() : fournisseur.modeleParDefaut;
  }

  // ------------------------------------------------------------- clés d'accès

  Future<File> _fichierCles() async => File('${await dossierApplication()}${Platform.pathSeparator}cles-ia.json');

  Future<void> _lireCles() async {
    if (_clesLues) return;
    try {
      final f = await _fichierCles();
      if (await f.exists()) _cles = (jsonDecode(await f.readAsString()) as Map).cast<String, String>();
    } catch (_) {}
    _clesLues = true;
  }

  Future<String> cle([String? fournisseurId]) async {
    await _lireCles();
    return _cles[fournisseurId ?? fournisseur.id] ?? '';
  }

  Future<void> enregistrerCle(String fournisseurId, String cle) async {
    await _lireCles();
    cle.trim().isEmpty ? _cles.remove(fournisseurId) : _cles[fournisseurId] = cle.trim();
    final f = await _fichierCles();
    await f.parent.create(recursive: true);
    final tmp = File('${f.path}.tmp');
    await tmp.writeAsString(jsonEncode(_cles), flush: true);
    // Lisible par vous seul (iOS ne lance aucun programme, et le dossier de l'application y est déjà privé).
    if (!Platform.isWindows && !Platform.isIOS) await Process.run('chmod', ['600', tmp.path]);
    await tmp.rename(f.path);
  }

  /// Prêt à servir : un modèle, une adresse et (si le service l'exige) une clé.
  Future<bool> pret() async => url.isNotEmpty && modele.isNotEmpty && (!fournisseur.cleNecessaire || (await cle()).isNotEmpty);

  // ------------------------------------------------------------------ requêtes

  Future<Map<String, String>> _entetes() async {
    final k = await cle();
    return switch (fournisseur.protocole) {
      Protocole.anthropic => {'x-api-key': k, 'anthropic-version': '2023-06-01'},
      Protocole.openai => {if (k.isNotEmpty) 'Authorization': 'Bearer $k'},
    };
  }

  Future<HttpClientResponse> _envoyer(String methode, String chemin, {Object? corps}) async {
    final client = _client = HttpClient()..connectionTimeout = const Duration(seconds: 20);
    try {
      final requete = await client.openUrl(methode, Uri.parse('$url$chemin'));
      (await _entetes()).forEach(requete.headers.set);
      if (corps != null) {
        final octets = utf8.encode(jsonEncode(corps));
        requete.headers.contentType = ContentType.json;
        requete.contentLength = octets.length; // certains serveurs refusent l'envoi « par morceaux »
        requete.add(octets);
      }
      final reponse = await requete.close();
      if (reponse.statusCode >= 300) {
        final texte = await utf8.decodeStream(reponse);
        throw IaEnLigneException(_messageErreur(reponse.statusCode, texte));
      }
      return reponse;
    } on SocketException catch (e) {
      throw IaEnLigneException('Impossible de joindre ${Uri.parse(url).host} : vérifiez la connexion Internet ($e).');
    } on HttpException catch (e) {
      throw IaEnLigneException('Connexion interrompue avec ${Uri.parse(url).host} (${e.message}).');
    } on HandshakeException catch (e) {
      throw IaEnLigneException('Connexion sécurisée refusée par ${Uri.parse(url).host} ($e).');
    }
  }

  String _messageErreur(int code, String corps) {
    var detail = corps;
    try {
      final j = jsonDecode(corps);
      final e = j is Map ? (j['error'] ?? j['detail'] ?? j['message']) : null;
      detail = switch (e) {
        Map m => '${m['message'] ?? m}',
        List l when l.isNotEmpty => '${l.first is Map ? (l.first as Map)['message'] ?? l.first : l.first}',
        null => corps,
        _ => '$e',
      };
    } catch (_) {}
    if (detail.length > 300) detail = '${detail.substring(0, 300)}…';
    final explication = switch (code) {
      401 || 403 => "Clé d'accès refusée",
      404 => 'Modèle ou adresse introuvable',
      402 || 429 => 'Quota dépassé ou crédit épuisé chez ${fournisseur.nom}',
      _ when code >= 500 => '${fournisseur.nom} est indisponible pour le moment',
      _ => 'Requête refusée',
    };
    return '$explication (erreur $code) : $detail';
  }

  /// Modèles proposés par le service.
  Future<List<String>> listerModeles() async {
    final reponse = await _envoyer('GET', '/models${fournisseur.protocole == Protocole.anthropic ? '?limit=100' : ''}');
    final j = jsonDecode(await utf8.decodeStream(reponse));
    final donnees = (j is Map ? (j['data'] ?? j['models']) : j) as List? ?? const [];
    final ids = [
      for (final m in donnees)
        if (m is Map && (m['id'] ?? m['name']) != null) '${m['id'] ?? m['name']}'.replaceFirst(RegExp(r'^models/'), ''),
    ];
    ids.sort();
    return ids;
  }

  /// Modèles (« fournisseur/modèle ») qui ont refusé le réglage de la température.
  final Set<String> _sansTemperature = {};

  /// Modèles Claude (anciens) qui ne connaissent pas le réglage de l'effort.
  final Set<String> _sansEffort = {};

  /// Envoie la conversation ; le texte arrive par morceaux.
  Stream<String> generer(List<MessageIa> messages, {String? image, int maxJetons = 1024, double temperature = 0.7}) async* {
    if (modele.isEmpty) throw const IaEnLigneException("Aucun modèle choisi : ouvrez les réglages de l'IA.");
    final anthropic = fournisseur.protocole == Protocole.anthropic;
    // L'image est toujours un PNG réduit (voir image_lue.dart).
    final png = image == null ? null : base64Encode(await File(image).readAsBytes());
    Map<String, dynamic> corps() => anthropic
        ? _corpsAnthropic(messages, png, maxJetons)
        : _corpsOpenAi(messages, png, maxJetons, temperature);
    final chemin = anthropic ? '/messages' : '/chat/completions';
    HttpClientResponse reponse;
    try {
      reponse = await _envoyer('POST', chemin, corps: corps());
    } on IaEnLigneException catch (e) {
      // Un réglage que ce modèle refuse : on le retire, on recommence, et on s'en souvient.
      final cleModele = '${fournisseur.id}/$modele', message = e.message.toLowerCase();
      final fautif = message.contains('temperature') && !anthropic
          ? _sansTemperature
          : anthropic && (message.contains('effort') || message.contains('output_config'))
              ? _sansEffort
              : null;
      if (fautif == null || !fautif.add(cleModele)) rethrow;
      reponse = await _envoyer('POST', chemin, corps: corps());
    }
    try {
      await for (final ligne in reponse.timeout(const Duration(minutes: 3)).transform(utf8.decoder).transform(const LineSplitter())) {
        if (!ligne.startsWith('data:')) continue;
        final donnee = ligne.substring(5).trim();
        if (donnee == '[DONE]') break;
        Map<String, dynamic> j;
        try {
          j = (jsonDecode(donnee) as Map).cast<String, dynamic>();
        } catch (_) {
          continue;
        }
        if (j['error'] != null) {
          throw IaEnLigneException('${(j['error'] is Map ? (j['error'] as Map)['message'] : null) ?? j['error']}');
        }
        if (anthropic && (j['delta'] as Map?)?['stop_reason'] == 'refusal') {
          throw const IaEnLigneException('Claude a refusé de traiter cette scène. Reformulez, ou jouez-la avec les choix proposés.');
        }
        final texte = anthropic
            ? (j['type'] == 'content_block_delta' ? ((j['delta'] as Map?)?['text'] as String?) : null)
            : (((j['choices'] as List?)?.firstOrNull as Map?)?['delta'] as Map?)?['content'] as String?;
        if (texte != null && texte.isNotEmpty) yield texte;
      }
    } on HttpException {
      // Coupure volontaire (bouton Passer) ou perte de connexion.
    } on TimeoutException {
      throw IaEnLigneException('${fournisseur.nom} ne répond plus.');
    } finally {
      _client?.close(force: true);
      _client = null;
    }
  }

  void arreter() {
    _client?.close(force: true);
    _client = null;
  }

  Map<String, dynamic> _corpsOpenAi(List<MessageIa> messages, String? png, int maxJetons, double temperature) {
    // Les modèles récents d'OpenAI refusent max_tokens et une température autre que 1.
    // Leur réflexion compte dans la limite : on lui laisse de la place.
    final openai = fournisseur.id == 'openai';
    return {
      'model': modele,
      'stream': true,
      if (openai) 'max_completion_tokens': maxJetons + 8000 else 'max_tokens': maxJetons + (fournisseur.id == 'ollama' ? 0 : 4000),
      if (!openai && !_sansTemperature.contains('${fournisseur.id}/$modele')) 'temperature': temperature,
      'messages': [
        for (final m in messages)
          {
            'role': m.role,
            'content': png == null || m != messages.last
                ? m.contenu
                : [
                    {
                      'type': 'image_url',
                      'image_url': {'url': 'data:image/png;base64,$png'},
                    },
                    {'type': 'text', 'text': m.contenu},
                  ],
          },
      ],
    };
  }

  Map<String, dynamic> _corpsAnthropic(List<MessageIa> messages, String? png, int maxJetons) {
    final systeme = messages.where((m) => m.role == 'system').map((m) => m.contenu).join('\n\n');
    return {
      'model': modele,
      'stream': true,
      // Les modèles Claude récents réfléchissent toujours avant de répondre, et cette réflexion
      // compte dans max_tokens. Un effort bas la garde courte : le joueur attend.
      'max_tokens': maxJetons + 8000,
      if (!_sansEffort.contains('${fournisseur.id}/$modele')) 'output_config': {'effort': 'low'},
      if (systeme.isNotEmpty) 'system': systeme,
      'messages': [
        for (final m in messages)
          if (m.role != 'system')
            {
              'role': m.role == 'assistant' ? 'assistant' : 'user',
              'content': png == null || m != messages.last
                  ? m.contenu
                  : [
                      {
                        'type': 'image',
                        'source': {'type': 'base64', 'media_type': 'image/png', 'data': png},
                      },
                      {'type': 'text', 'text': m.contenu},
                    ],
            },
      ],
    };
  }
}
