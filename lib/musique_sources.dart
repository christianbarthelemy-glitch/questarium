// D'où viennent les musiques : un fichier, un dossier ou une adresse en ligne.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'fichiers_en_place.dart';
import 'reglages.dart';

/// Situations du jeu qui peuvent avoir leur propre musique.
const ambiances = <String, String>{
  'voyage': 'Voyage et nature',
  'ville': 'Ville, village et auberge',
  'donjon': 'Donjon',
  'combat': 'Combat',
  'repos': 'Repos',
  'dramatique': 'Moment dramatique',
};

class MusiqueException implements Exception {
  const MusiqueException(this.message);
  final String message;
  @override
  String toString() => message;
}

/// « aucune », « fichier », « dossier » ou « en_ligne ».
class SourceMusique {
  const SourceMusique({this.genre = 'aucune', this.lieu, this.adresse = '', this.volume = 1, this.copie, this.ici});
  final String genre;
  final EnPlace? lieu;
  final String adresse;
  final double volume;

  /// Nom de sa copie dans le dossier de l'aventure, et où elle est sur cet appareil.
  final String? copie, ici;

  /// D'où elle est lue : la copie si elle est là, sinon l'original.
  String get chemin => ici ?? lieu!.actuel;
  bool get deFichiers => genre == 'fichier' || genre == 'dossier';

  SourceMusique avec({String? genre, EnPlace? lieu, String? adresse, double? volume}) =>
      SourceMusique(genre: genre ?? this.genre, lieu: lieu ?? this.lieu, adresse: adresse ?? this.adresse, volume: volume ?? this.volume,
          copie: genre == null && lieu == null ? copie : null, ici: genre == null && lieu == null ? ici : null);

  SourceMusique copiee(String? copie, String? ici) => SourceMusique(genre: genre, lieu: lieu, adresse: adresse, volume: volume, copie: copie, ici: ici);

  bool get vide => switch (genre) { 'fichier' || 'dossier' => lieu == null, 'en_ligne' => adresse.trim().isEmpty, _ => true };
  String get cle => genre == 'en_ligne' ? adresse.trim() : ici ?? cleOrigine;
  String get cleOrigine => '$genre:${lieu?.signet.isNotEmpty ?? false ? lieu!.signet : lieu?.chemin}';

  Map<String, dynamic> versJson() => {'genre': genre, 'lieu': ?lieu?.versJson(), 'adresse': adresse, 'volume': volume, 'copie': ?copie};
  factory SourceMusique.depuisJson(Object? j) => j is! Map
      ? const SourceMusique()
      : SourceMusique(
          genre: (j['genre'] as String?) ?? 'aucune',
          lieu: EnPlace.depuisJson(j['lieu']),
          adresse: (j['adresse'] as String?) ?? '',
          volume: (j['volume'] as num?)?.toDouble() ?? 1,
          copie: j['copie'] as String?,
        );
}

/// Un morceau : un fichier de l'appareil, ou une adresse.
class Morceau {
  const Morceau(this.nom, this.chemin, {this.enLigne = false});
  final String nom, chemin;
  final bool enLigne;
}

// L'iPad ne lit ni ogg ni opus.
final _audio = RegExp(Platform.isIOS ? r'\.(mp3|m4a|m4b|aac|wav|flac|aiff?|caf)$' : r'\.(mp3|m4a|m4b|aac|wav|flac|ogg|oga|opus|aiff?|wma)$', caseSensitive: false);
List<String> get extensionsMusique => ['mp3', 'm4a', 'aac', 'wav', 'flac', if (!Platform.isIOS) ...['ogg', 'opus']];

String _nom(String chemin) {
  final fin = chemin.split('/').lastWhere((s) => s.isNotEmpty, orElse: () => chemin);
  String clair;
  try {
    clair = Uri.decodeComponent(fin);
  } catch (_) {
    clair = fin;
  }
  return clair.replaceAll(_audio, '');
}

/// Ordre alphabétique d'un humain : « 2 - Forêt » avant « 10 - Village ».
int ordreNaturel(String a, String b) {
  final morceaux = RegExp(r'\d+|\D+');
  final x = morceaux.allMatches(a.toLowerCase()).map((m) => m[0]!).toList(), y = morceaux.allMatches(b.toLowerCase()).map((m) => m[0]!).toList();
  for (var i = 0; i < x.length && i < y.length; i++) {
    final n = BigInt.tryParse(x[i]), p = BigInt.tryParse(y[i]);
    final c = n != null && p != null ? n.compareTo(p) : x[i].compareTo(y[i]);
    if (c != 0) return c;
  }
  return x.length - y.length;
}

/// Les morceaux d'une source, dans l'ordre alphabétique.
Future<List<Morceau>> morceauxDeSource(SourceMusique s) async {
  if (s.vide) return const [];
  if (s.genre == 'en_ligne') return _enLigne(s.adresse.trim());
  final chemin = s.chemin;
  if (s.copie != null && s.ici == null && FileSystemEntity.typeSync(chemin) == FileSystemEntityType.notFound) {
    throw MusiqueException("« ${s.lieu!.nom} » n'est pas encore arrivé sur cet appareil : ce sera fait à la prochaine synchronisation.");
  }
  if (s.genre == 'fichier') {
    if (!await File(chemin).exists()) throw MusiqueException('Le fichier « ${s.lieu!.nom} » est introuvable.');
    return [Morceau(_nom(s.lieu!.nom), chemin)];
  }
  if (!await Directory(chemin).exists()) throw MusiqueException('Le dossier « ${s.lieu!.nom} » est introuvable.');
  final l = [
    await for (final f in Directory(chemin).list())
      if (_audio.hasMatch(f.path) && !f.path.split('/').last.startsWith('.')) Morceau(_nom(f.path), f.path),
  ]..sort((a, b) => ordreNaturel(a.nom, b.nom));
  if (l.isEmpty) throw MusiqueException('Le dossier « ${s.lieu!.nom} » ne contient aucune musique lisible (${extensionsMusique.join(', ')}).');
  return l;
}

Future<List<Morceau>> _enLigne(String adresse) async {
  final uri = Uri.tryParse(adresse.contains('://') ? adresse : 'https://$adresse');
  if (uri == null || !uri.isScheme('http') && !uri.isScheme('https') || uri.host.isEmpty) throw MusiqueException('Cette adresse n\'est pas valable : $adresse');
  final client = HttpClient()..connectionTimeout = const Duration(seconds: 15);
  try {
    // Lien de partage public d'un Nextcloud : https://cloud.exemple.fr/s/AbCd1234
    final partage = RegExp(r'^(.*?)/(?:index\.php/)?s/([A-Za-z0-9]+)/?$').firstMatch(uri.path);
    if (partage != null) return await _partageNextcloud(client, uri, partage[1]!, partage[2]!);
    if (_audio.hasMatch(uri.path)) return [Morceau(_nom(uri.path), '$uri', enLigne: true)];

    final r = await (await client.getUrl(uri)).close().timeout(const Duration(seconds: 20));
    if (r.statusCode != 200) throw MusiqueException('Cette adresse répond « erreur ${r.statusCode} ».');
    final type = (r.headers.value('content-type') ?? '').toLowerCase();
    final liste = type.contains('mpegurl') || type.contains('scpls') || RegExp(r'\.(m3u8?|pls)$', caseSensitive: false).hasMatch(uri.path);
    // Une radio : on n'attend pas la fin du flux, il n'y en a pas.
    if (!liste && !type.startsWith('text/')) return [Morceau(uri.host, '$uri', enLigne: true)];
    final texte = await r.transform(const Utf8Decoder(allowMalformed: true)).join().timeout(const Duration(seconds: 20));
    if (texte.contains('#EXT-X-')) return [Morceau(uri.host, '$uri', enLigne: true)];
    final vus = <String>{};
    final adresses = liste
        ? [
            for (final l in const LineSplitter().convert(texte).map((l) => l.trim()))
              if (RegExp(r'^File\d+=(.+)$', caseSensitive: false).firstMatch(l) case final m?) m[1]! else if (l.isNotEmpty && !l.startsWith('#') && !l.startsWith('[') && !RegExp(r'^\w+=').hasMatch(l)) l,
          ]
        : [
            for (final m in RegExp(r'''href\s*=\s*["']([^"']+)["']''', caseSensitive: false).allMatches(texte))
              if (_audio.hasMatch(m[1]!.split(RegExp('[?#]')).first)) m[1]!.replaceAll('&amp;', '&'),
          ];
    final l = [
      for (final a in adresses)
        if (vus.add(a)) Morceau(_nom(a.split(RegExp('[?#]')).first), '${uri.resolve(a)}', enLigne: true),
    ];
    if (l.isEmpty) throw const MusiqueException('Aucune musique trouvée à cette adresse. Il faut un fichier audio, une radio, une liste m3u ou pls, une page qui liste des fichiers, ou un partage Nextcloud.');
    if (!liste) l.sort((a, b) => ordreNaturel(a.nom, b.nom));
    return l;
  } on SocketException {
    throw MusiqueException('${uri.host} est injoignable.');
  } on TimeoutException {
    throw MusiqueException('${uri.host} ne répond pas.');
  } on HandshakeException {
    throw MusiqueException('La connexion sécurisée avec ${uri.host} a échoué.');
  } finally {
    client.close(force: true);
  }
}

/// Les musiques d'un dossier partagé par lien public (sans mot de passe).
Future<List<Morceau>> _partageNextcloud(HttpClient client, Uri uri, String base, String jeton) async {
  final entetes = {'authorization': 'Basic ${base64Encode(utf8.encode('$jeton:'))}'};
  final racine = uri.replace(path: '$base/public.php/webdav/', query: null).toString().replaceAll('?', '');
  final q = await client.openUrl('PROPFIND', Uri.parse(racine));
  entetes.forEach(q.headers.set);
  q.headers
    ..set('depth', '1')
    ..contentType = ContentType('application', 'xml', charset: 'utf-8');
  q.write('<?xml version="1.0"?><d:propfind xmlns:d="DAV:"><d:prop><d:getcontenttype/></d:prop></d:propfind>');
  final r = await q.close().timeout(const Duration(seconds: 20));
  final texte = await utf8.decodeStream(r);
  if (r.statusCode == 401) throw const MusiqueException('Ce partage Nextcloud demande un mot de passe : créez un lien sans mot de passe.');
  if (r.statusCode != 207) throw MusiqueException('Ce partage Nextcloud répond « erreur ${r.statusCode} ».');
  final chemins = [for (final m in RegExp(r'<(?:\w+:)?href>([^<]+)</(?:\w+:)?href>').allMatches(texte)) m[1]!.replaceAll('&amp;', '&')];
  final telechargement = uri.replace(path: '$base/s/$jeton/download', query: null, fragment: null).toString().replaceAll(RegExp('[?#]'), '');
  final l = [
    for (final c in chemins)
      if (_audio.hasMatch(c)) Morceau(_nom(c), '$telechargement?path=%2F&files=${Uri.encodeQueryComponent(Uri.decodeComponent(c.split('/').last)).replaceAll('+', '%20')}', enLigne: true),
  ]..sort((a, b) => ordreNaturel(a.nom, b.nom));
  // Le partage d'un seul fichier ne liste que lui-même, sans son nom.
  if (l.isEmpty && chemins.length == 1 && texte.contains('audio/')) return [Morceau('Partage Nextcloud', telechargement, enLigne: true)];
  if (l.isEmpty) throw const MusiqueException('Ce partage Nextcloud ne contient aucune musique lisible.');
  return l;
}

// -------------------------------------------------------------------- réserve

/// Un morceau en ligne est gardé sur l'appareil : il repart sans attendre et sans Internet.
/// Une radio ou un fichier trop gros est lu directement.
Future<Morceau> enReserve(Morceau m) async {
  if (!m.enLigne || !RegExp(r'/download($|\?)').hasMatch(m.chemin) && !_audio.hasMatch(Uri.parse(m.chemin).path)) return m;
  final d = Directory('${await dossierApplication()}/musiques');
  await d.create(recursive: true);
  final h = m.chemin.codeUnits.fold<int>(0x811c9dc5, (a, c) => ((a ^ c) * 0x01000193) & 0xffffffff).toRadixString(16);
  final ext = _audio.firstMatch(Uri.decodeFull(m.chemin.split('?').first))?[0] ?? _audio.firstMatch(Uri.decodeFull(m.chemin))?[0] ?? '.mp3';
  final f = File('${d.path}/$h-${m.chemin.length}$ext');
  if (await f.exists()) return Morceau(m.nom, f.path);
  final client = HttpClient()..connectionTimeout = const Duration(seconds: 15);
  final partiel = File('${f.path}.partiel');
  try {
    final r = await (await client.getUrl(Uri.parse(m.chemin))).close().timeout(const Duration(seconds: 20));
    if (r.statusCode != 200) throw MusiqueException('« ${m.nom} » : erreur ${r.statusCode}.');
    if (r.contentLength > 200 * 1000 * 1000) return m;
    var recus = 0;
    final sortie = partiel.openWrite();
    try {
      await for (final o in r.timeout(const Duration(seconds: 30))) {
        // Un flux sans fin déguisé en fichier.
        if ((recus += o.length) > 200 * 1000 * 1000) return m;
        sortie.add(o);
      }
    } finally {
      await sortie.close();
    }
    await partiel.rename(f.path);
    await _alleger(d, f.path);
    return Morceau(m.nom, f.path);
  } on SocketException {
    throw MusiqueException('« ${m.nom} » est injoignable.');
  } on TimeoutException {
    throw MusiqueException('« ${m.nom} » ne répond pas.');
  } finally {
    client.close(force: true);
    if (await partiel.exists()) await partiel.delete();
  }
}

/// La réserve ne dépasse pas 1 Go : les morceaux les plus anciens s'en vont.
Future<void> _alleger(Directory d, String garde) async {
  final l = [
    await for (final f in d.list())
      if (f is File) (f, await f.stat()),
  ]..sort((a, b) => a.$2.modified.compareTo(b.$2.modified));
  var total = l.fold(0, (a, f) => a + f.$2.size);
  for (final (f, s) in l) {
    if (total <= 1000 * 1000 * 1000) return;
    if (f.path == garde) continue;
    await f.delete();
    total -= s.size;
  }
}
