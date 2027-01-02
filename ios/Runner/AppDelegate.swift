import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  private let dessinateur = Dessinateur()
  private let fichiers = FichiersEnPlace()
  private let paysage = Paysage()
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

    FlutterMethodChannel(name: "questarium/paysage", binaryMessenger: messager)
      .setMethodCallHandler { [paysage] appel, resultat in paysage.repondre(appel, resultat) }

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

/// Le paysage en trois dimensions : un cadre à part, ouvert seulement quand on le demande.
final class Paysage {
  private typealias Montrer = @convention(c) (UnsafePointer<CChar>) -> Int32
  private typealias Cacher = @convention(c) () -> Void
  private var cadre: UnsafeMutableRawPointer?

  /// Dans l'application, ou (simulateur) là où l'essai l'a posé.
  private var dossier: String? {
    var possibles = [(Bundle.main.privateFrameworksPath ?? "") + "/QuestariumPaysage.framework"]
    #if targetEnvironment(simulator)
    possibles.append("/tmp/QuestariumPaysage.framework")
    #endif
    return possibles.first { FileManager.default.fileExists(atPath: $0 + "/QuestariumPaysage") }
  }

  func repondre(_ appel: FlutterMethodCall, _ resultat: @escaping FlutterResult) {
    switch appel.method {
    case "present":
      resultat(dossier != nil)
    case "montrer":
      guard let d = dossier else { return resultat(FlutterError(code: "absent", message: "Le paysage manque dans l'application.", details: nil)) }
      if cadre == nil { cadre = dlopen(d + "/QuestariumPaysage", RTLD_NOW | RTLD_LOCAL) }
      guard let c = cadre, let f = dlsym(c, "paysage_montrer") else {
        return resultat(FlutterError(code: "cadre", message: dlerror().map { String(cString: $0) } ?? "cadre illisible", details: nil))
      }
      let arguments = ["--main-pack", d + "/pays.zip"] + Self.moteur + ["--"] + ((appel.arguments as? String) ?? "").split(separator: "\n").map(String.init)
      let code = arguments.joined(separator: "\n").withCString { unsafeBitCast(f, to: Montrer.self)($0) }
      resultat(code == 0 ? nil : FlutterError(code: "moteur", message: "erreur \(code) du moteur", details: nil))
    case "cacher":
      if let c = cadre, let f = dlsym(c, "paysage_cacher") { unsafeBitCast(f, to: Cacher.self)() }
      resultat(nil)
    default:
      resultat(FlutterMethodNotImplemented)
    }
  }

  /// Le simulateur n'a pas ce que Godot demande à Metal.
  private static var moteur: [String] {
    #if targetEnvironment(simulator)
    return ["--rendering-method", "gl_compatibility"]
    #else
    return []
    #endif
  }
}
