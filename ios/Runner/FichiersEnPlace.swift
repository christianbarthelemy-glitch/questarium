import Flutter
import UIKit
import UniformTypeIdentifiers

/// Choisit un fichier ou un dossier dans l'app Fichiers et l'utilise là où il est, sans copie.
/// Canal « questarium/fichiers », appelé par lib/fichiers_en_place.dart.
final class FichiersEnPlace: NSObject, UIDocumentPickerDelegate {
  private var reponse: FlutterResult?

  func repondre(_ appel: FlutterMethodCall, _ resultat: @escaping FlutterResult) {
    let a = appel.arguments as? [String: Any] ?? [:]
    switch appel.method {
    case "choisir":
      choisir(dossier: a["dossier"] as? Bool ?? false, extensions: a["extensions"] as? [String] ?? [], resultat)
    case "retrouver":
      guard let texte = a["signet"] as? String, let donnees = Data(base64Encoded: texte) else {
        resultat(nil)
        return
      }
      var perime = false
      guard let url = try? URL(resolvingBookmarkData: donnees, bookmarkDataIsStale: &perime) else {
        resultat(nil)
        return
      }
      // L'accès reste ouvert tant que l'application tourne.
      _ = url.startAccessingSecurityScopedResource()
      resultat(url.path)
    default:
      resultat(FlutterMethodNotImplemented)
    }
  }

  private func choisir(dossier: Bool, extensions: [String], _ resultat: @escaping FlutterResult) {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    guard var ecran = scenes.flatMap({ $0.windows }).first(where: { $0.isKeyWindow })?.rootViewController else {
      resultat(FlutterError(code: "fichiers", message: "aucune fenêtre ouverte", details: nil))
      return
    }
    while let dessus = ecran.presentedViewController { ecran = dessus }
    reponse?(nil)
    reponse = resultat
    // Une extension que l'iPad ne connaît pas (gguf) reçoit un type provisoire qui lui convient ;
    // « data » laisse aussi choisir les fichiers au type inconnu.
    let types = dossier ? [UTType.folder] : extensions.compactMap { UTType(filenameExtension: $0) } + (extensions.contains("mp3") ? [.audio] : [.data])
    let choix = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: false)
    choix.delegate = self
    ecran.present(choix, animated: true)
  }

  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    let resultat = reponse
    reponse = nil
    guard let url = urls.first else {
      resultat?(nil)
      return
    }
    _ = url.startAccessingSecurityScopedResource()
    do {
      let signet = try url.bookmarkData()
      resultat?(["chemin": url.path, "signet": signet.base64EncodedString()])
    } catch {
      resultat?(FlutterError(code: "fichiers", message: error.localizedDescription, details: nil))
    }
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    reponse?(nil)
    reponse = nil
  }
}
