import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    exclureDonneesPriveesDeICloud()
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
  }

  /// Clés d'accès, réglages et modèles d'IA (plusieurs Go) restent hors des sauvegardes
  /// iCloud. Les parties (Documents) y sont incluses.
  private func exclureDonneesPriveesDeICloud() {
    let fichiers = FileManager.default
    guard var dossier = fichiers.urls(for: .applicationSupportDirectory, in: .userDomainMask).first else { return }
    try? fichiers.createDirectory(at: dossier, withIntermediateDirectories: true)
    var valeurs = URLResourceValues()
    valeurs.isExcludedFromBackup = true
    try? dossier.setResourceValues(valeurs)
  }
}
