// Les images du jeu : un service en ligne (Gemini, OpenAI, OpenRouter), un serveur
// d'images sur un ordinateur de la maison, ou un modèle sur cet iPad.
//
// Les clés sont celles de l'IA de texte (cles-ia.json) quand le service est le même.
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import '../reglages.dart';
import 'assistant.dart';
import 'dessin_local.dart';
import 'en_ligne.dart';

class ServiceImages {
  const ServiceImages(this.id, this.nom, this.url, this.description, this.modeleParDefaut, this.pageCles);
  final String id;
  final String nom;
  final String url;
  final String description;
  final String modeleParDefaut;
  final String pageCles;
}

const servicesImages = <ServiceImages>[
  ServiceImages('gemini', 'Google Gemini', 'https://generativelanguage.googleapis.com/v1beta',
      'Garde bien le visage de vos personnages d\'une image à l\'autre. Environ 7 centimes de dollar par image ; '
          'la facturation doit être activée dans Google AI Studio.',
      'gemini-3.1-flash-image', 'https://aistudio.google.com/apikey'),
  ServiceImages('openai', 'OpenAI', 'https://api.openai.com/v1', 'Images de ChatGPT. Environ 1 centime de dollar par image.', 'gpt-image-2',
      'https://platform.openai.com/api-keys'),
  ServiceImages('openrouter', 'OpenRouter', 'https://openrouter.ai/api/v1',
      'Un seul compte pour plusieurs modèles d\'images (Flux, Gemini…), de 1 à 7 centimes de dollar par image. Choisissez le modèle dans la liste.', '',
      'https://openrouter.ai/keys'),
];

ServiceImages serviceImages(String id) => servicesImages.firstWhere((s) => s.id == id, orElse: () => servicesImages.first);

class ImageFaite {
  const ImageFaite(this.octets, this.extension);
  final Uint8List octets;
  final String extension;

  /// D'après les premiers octets : les services n'annoncent pas toujours le bon format.
  factory ImageFaite.lire(Uint8List o) {
    if (o.length < 12) throw const IaException("L'image reçue est vide.");
    if (o[0] == 0xFF && o[1] == 0xD8) return ImageFaite(o, 'jpg');
    if (o[0] == 0x89 && o[1] == 0x50) return ImageFaite(o, 'png');
    if (o[0] == 0x52 && o[8] == 0x57) return ImageFaite(o, 'webp');
    throw const IaException("La réponse reçue n'est pas une image.");
  }
}

class ImagesIa {
  ImagesIa._();
  static final ImagesIa instance = ImagesIa._();

  /// Remplace le dessinateur dans les essais.
  Future<ImageFaite> Function(String description, String format, List<File> references)? doublure;

  /// Adresses de remplacement par service, pour les essais.
  Map<String, String> adresses = {};

  ServiceImages get service => serviceImages(Reglages.instance.imageFournisseur);

  String get _url => adresses[service.id] ?? service.url;

  String get modele {
    final m = Reglages.instance.imageModeles[service.id]?.trim() ?? '';
    return m.isEmpty ? service.modeleParDefaut : m;
  }

  Future<bool> pret() async {
    if (doublure != null) return true;
    final r = Reglages.instance;
    return switch (r.imageSource) {
      'en_ligne' => modele.isNotEmpty && (await IaEnLigne.instance.cle(service.id)).isNotEmpty,
      'serveur' => r.imageServeur.trim().isNotEmpty,
      'local' => await DessinLocal.instance.pret(),
      _ => false,
    };
  }

  /// Dessine une description en anglais. `format` : « 1:1 » ou « 3:2 ».
  /// `references` : portraits de ceux qu'on doit reconnaître (Gemini et OpenRouter).
  Future<ImageFaite> dessiner(String description, {String format = '1:1', List<File> references = const []}) async {
    if (doublure != null) return doublure!(description, format, references);
    final r = Reglages.instance;
    final style = (stylesImages[r.imageStyle] ?? stylesImages.values.first).$2;
    if (r.imageSource == 'local') return ImageFaite.lire(await DessinLocal.instance.dessiner('$style. $description', paysage: format != '1:1'));
    final demande = '$description\n\nStyle: $style. No text, no letters, no frame, no watermark.';
    if (r.imageSource == 'serveur') return _serveur(demande, format);
    if (r.imageSource != 'en_ligne') throw const IaException('Les images sont désactivées : roue dentée, onglet Images.');
    return switch (service.id) {
      'gemini' => _gemini(demande, format, references),
      'openai' => _openai('$_url/images/generations', demande, format == '1:1' ? '1024x1024' : '1536x1024', modele, {}),
      _ => _openrouter(demande, format, references),
    };
  }

  static String _mime(File f) => switch (f.path.split('.').last.toLowerCase()) { 'png' => 'image/png', 'webp' => 'image/webp', _ => 'image/jpeg' };

  Future<ImageFaite> _gemini(String demande, String format, List<File> references) async {
    final j = await _envoyer('$_url/models/$modele:generateContent', {
      'x-goog-api-key': await IaEnLigne.instance.cle('gemini'),
    }, {
      'contents': [
        {
          'parts': [
            {'text': references.isEmpty ? demande : '$demande\nKeep the faces of the people shown in the reference pictures.'},
            for (final f in references)
              {
                'inline_data': {'mime_type': _mime(f), 'data': base64Encode(await f.readAsBytes())}
              },
          ]
        }
      ],
      'generationConfig': {
        'responseModalities': ['IMAGE'],
        'imageConfig': {'aspectRatio': format},
      },
    });
    final candidat = (j['candidates'] as List?)?.firstOrNull as Map?;
    for (final p in ((candidat?['content'] as Map?)?['parts'] as List?) ?? const []) {
      final d = (p as Map)['inlineData'] ?? p['inline_data'];
      if (d is Map && d['data'] is String) return ImageFaite.lire(base64Decode(d['data'] as String));
    }
    final raison = (j['promptFeedback'] as Map?)?['blockReason'] ?? candidat?['finishReason'];
    throw IaException("Gemini n'a pas dessiné cette image${raison == null ? '' : ' ($raison)'}. Réessayez, ou décrivez-la autrement.");
  }

  Future<ImageFaite> _openrouter(String demande, String format, List<File> references) async {
    final cle = await IaEnLigne.instance.cle('openrouter');
    final corps = {
      'model': modele,
      'prompt': demande,
      'aspect_ratio': format,
      if (references.isNotEmpty)
        'input_references': [
          for (final f in references)
            {
              'type': 'image_url',
              'image_url': {'url': 'data:${_mime(f)};base64,${base64Encode(await f.readAsBytes())}'},
            },
        ],
    };
    final entetes = {'Authorization': 'Bearer $cle'};
    try {
      return await _lireDonnees(await _envoyer('$_url/images', entetes, corps));
    } on ErreurService catch (e) {
      // Certains modèles n'acceptent pas les portraits en modèle.
      if (e.code != 400 || references.isEmpty) rethrow;
      return _lireDonnees(await _envoyer('$_url/images', entetes, corps..remove('input_references')));
    }
  }

  Future<ImageFaite> _openai(String url, String demande, String taille, String modele, Map<String, dynamic> plus) async {
    final cle = Reglages.instance.imageSource == 'serveur' ? '' : await IaEnLigne.instance.cle(service.id);
    return _lireDonnees(await _envoyer(url, {if (cle.isNotEmpty) 'Authorization': 'Bearer $cle'},
        {if (modele.isNotEmpty) 'model': modele, 'prompt': demande, 'size': taille, 'n': 1, ...plus}));
  }

  /// Un serveur chez soi : LocalAI, stable-diffusion.cpp, ou tout ce qui parle comme OpenAI.
  Future<ImageFaite> _serveur(String demande, String format) {
    var u = Reglages.instance.imageServeur.trim();
    if (!u.startsWith('http')) u = 'http://$u';
    u = u.replaceFirst(RegExp(r'/+$'), '').replaceFirst(RegExp(r'/v1$'), '');
    return _openai('$u/v1/images/generations', demande, format == '1:1' ? '768x768' : '960x640', Reglages.instance.imageModeles['serveur'] ?? '',
        {'response_format': 'b64_json'});
  }

  Future<ImageFaite> _lireDonnees(Map<String, dynamic> j) async {
    final d = (j['data'] as List?)?.firstOrNull;
    if (d is Map && d['b64_json'] is String) return ImageFaite.lire(base64Decode((d['b64_json'] as String).split(',').last));
    if (d is Map && d['url'] is String) {
      final client = HttpClient()..connectionTimeout = const Duration(seconds: 20);
      try {
        final rep = await (await client.getUrl(Uri.parse(d['url'] as String))).close();
        final b = BytesBuilder(copy: false);
        await rep.forEach(b.add);
        return ImageFaite.lire(b.takeBytes());
      } finally {
        client.close(force: true);
      }
    }
    throw const IaException("Le service n'a renvoyé aucune image.");
  }

  /// Modèles d'images proposés par le service.
  Future<List<String>> listerModeles() async {
    final cle = await IaEnLigne.instance.cle(service.id);
    final j = switch (service.id) {
      'gemini' => await _envoyer('$_url/models?pageSize=1000', {'x-goog-api-key': cle}, null),
      'openai' => await _envoyer('$_url/models', {'Authorization': 'Bearer $cle'}, null),
      _ => await _envoyer('$_url/images/models', {if (cle.isNotEmpty) 'Authorization': 'Bearer $cle'}, null),
    };
    final ids = [
      for (final m in ((j['models'] ?? j['data']) as List?) ?? const [])
        if (m is Map) '${m['id'] ?? m['name']}'.replaceFirst('models/', ''),
    ];
    return (service.id == 'openrouter' ? ids : ids.where((i) => i.contains('image') && !i.contains('imagen')).toList())..sort();
  }

  HttpClient? _client;

  void arreter() {
    _client?.close(force: true);
    _client = null;
    unawaited(DessinLocal.instance.arreter());
  }

  Future<Map<String, dynamic>> _envoyer(String url, Map<String, String> entetes, Object? corps) async {
    final hote = Uri.parse(url).host;
    final client = _client = HttpClient()..connectionTimeout = const Duration(seconds: 20);
    try {
      final q = await client.openUrl(corps == null ? 'GET' : 'POST', Uri.parse(url));
      entetes.forEach(q.headers.set);
      if (corps != null) {
        final o = utf8.encode(jsonEncode(corps));
        q.headers.contentType = ContentType.json;
        q.contentLength = o.length;
        q.add(o);
      }
      // Un ordinateur modeste peut mettre plusieurs minutes à dessiner.
      final rep = await q.close().timeout(const Duration(minutes: 10));
      final texte = await utf8.decodeStream(rep);
      if (rep.statusCode >= 300) throw ErreurService(rep.statusCode, texte, hote);
      return (jsonDecode(texte) as Map).cast<String, dynamic>();
    } on SocketException {
      throw IaException('Impossible de joindre $hote.');
    } on HttpException {
      throw IaException('Connexion interrompue avec $hote.');
    } on HandshakeException {
      throw IaException('Connexion sécurisée refusée par $hote.');
    } on TimeoutException {
      throw IaException('$hote ne répond pas.');
    } on FormatException {
      throw IaException('Réponse illisible de $hote.');
    } finally {
      client.close(force: true);
      if (_client == client) _client = null;
    }
  }
}

class ErreurService extends IaException {
  ErreurService(this.code, String corps, String hote) : super(_dire(code, corps, hote));
  final int code;

  static String _dire(int code, String corps, String hote) {
    var detail = corps;
    try {
      final j = jsonDecode(corps);
      final e = j is Map ? (j['error'] ?? j['message']) : null;
      detail = '${e is Map ? e['message'] ?? e : e ?? corps}';
    } catch (_) {}
    if (detail.length > 300) detail = '${detail.substring(0, 300)}…';
    final quoi = switch (code) {
      401 || 403 => "Clé d'accès refusée par $hote",
      404 => 'Modèle introuvable chez $hote',
      402 || 429 => 'Quota dépassé, ou facturation non activée, chez $hote',
      _ when code >= 500 => '$hote est indisponible pour le moment',
      _ => 'Image refusée par $hote',
    };
    return '$quoi (erreur $code) : $detail';
  }
}
