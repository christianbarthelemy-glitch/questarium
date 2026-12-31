// Une image du joueur, préparée pour l'IA et pour la partie.
import 'dart:io';
import 'dart:ui' as ui;

/// Copie de l'image en PNG, d'un côté de [cote] points au plus : ce que lisent tous les
/// modèles, même si l'original est une photo d'iPad (HEIC) de plusieurs Mo.
/// L'appelant efface le dossier du fichier rendu.
Future<File> imageEnPng(String chemin, {int cote = 1024}) async {
  final tampon = await ui.ImmutableBuffer.fromUint8List(await File(chemin).readAsBytes());
  final codec = await ui.instantiateImageCodecWithSize(tampon, getTargetSize: (l, h) {
    if (l <= cote && h <= cote) return const ui.TargetImageSize();
    return l > h ? ui.TargetImageSize(width: cote) : ui.TargetImageSize(height: cote);
  });
  final image = (await codec.getNextFrame()).image;
  try {
    final octets = await image.toByteData(format: ui.ImageByteFormat.png);
    final d = await Directory.systemTemp.createTemp('questarium-image');
    final nom = chemin.split(RegExp(r'[/\\]')).last.replaceAll(RegExp(r'\.[^.]*$'), '');
    return await File('${d.path}/${nom.isEmpty ? 'image' : nom}.png').writeAsBytes(octets!.buffer.asUint8List());
  } finally {
    image.dispose();
    codec.dispose();
  }
}
