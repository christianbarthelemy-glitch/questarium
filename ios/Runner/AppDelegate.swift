import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  private let dessinateur = Dessinateur()
  private let fichiers = FichiersEnPlace()
  private var tache = UIBackgroundTaskIdentifier.invalid

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    exclureDonneesPriveesDeICloud()
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
    let messager = engineBridge.applicationRegistrar.messenger()

    FlutterMethodChannel(name: "questarium/dessin", binaryMessenger: messager)
      .setMethodCallHandler { [dessinateur] appel, resultat in dessinateur.repondre(appel, resultat) }

    FlutterMethodChannel(name: "questarium/fichiers", binaryMessenger: messager)
      .setMethodCallHandler { [fichiers] appel, resultat in fichiers.repondre(appel, resultat) }

    // Même canal que dans Graphiarium, dont ce code vient.
    FlutterMethodChannel(name: "graphiarium/systeme", binaryMessenger: messager)
      .setMethodCallHandler { [weak self] appel, resultat in
        switch appel.method {
        case "polices":
          resultat(UIFont.familyNames)
        case "debutTache":
          self?.debutTache()
          resultat(nil)
        case "finTache":
          self?.finTache()
          resultat(nil)
        default:
          resultat(FlutterMethodNotImplemented)
        }
      }
  }

  /// Demande à iOS un délai pour finir d'enregistrer et de synchroniser en quittant l'application.
  private func debutTache() {
    finTache()
    tache = UIApplication.shared.beginBackgroundTask(withName: "synchronisation") { [weak self] in
      self?.finTache()
    }
  }

  private func finTache() {
    guard tache != .invalid else { return }
    UIApplication.shared.endBackgroundTask(tache)
    tache = .invalid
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
