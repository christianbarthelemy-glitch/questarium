import CoreML
import Flutter
import StableDiffusion
import UIKit

/// Dessine sur l'iPad avec Stable Diffusion (Core ML, moteur neuronal), sans Internet.
/// Canal « questarium/dessin », appelé par lib/ia/dessin_local.dart.
final class Dessinateur {
  private let file = DispatchQueue(label: "questarium.dessin", qos: .userInitiated)
  private let verrou = NSLock()
  private var arretDemande = false

  // Touchés seulement depuis « file ».
  private var atelier: StableDiffusionPipeline?
  private var dossier = ""

  func repondre(_ appel: FlutterMethodCall, _ resultat: @escaping FlutterResult) {
    switch appel.method {
    case "dessiner":
      guard let a = appel.arguments as? [String: Any], let modele = a["modele"] as? String,
        let description = a["description"] as? String
      else {
        resultat(FlutterError(code: "dessin", message: "demande incomplète", details: nil))
        return
      }
      demanderArret(false)
      file.async { [self] in
        let reponse: Any?
        do {
          reponse = try dessiner(
            modele: modele, description: description, eviter: a["eviter"] as? String ?? "",
            pas: a["pas"] as? Int ?? 22, graine: UInt32(truncatingIfNeeded: a["graine"] as? Int ?? 0)
          ).map { FlutterStandardTypedData(bytes: $0) }
        } catch {
          atelier = nil
          reponse = FlutterError(code: "dessin", message: error.localizedDescription, details: nil)
        }
        DispatchQueue.main.async { resultat(reponse) }
      }
    case "arreter":
      demanderArret(true)
      resultat(nil)
    case "liberer":
      // Rend la mémoire avant de charger l'IA qui raconte.
      demanderArret(true)
      file.async { [self] in
        atelier?.unloadResources()
        atelier = nil
        DispatchQueue.main.async { resultat(nil) }
      }
    default:
      resultat(FlutterMethodNotImplemented)
    }
  }

  private func demanderArret(_ oui: Bool) {
    verrou.lock()
    arretDemande = oui
    verrou.unlock()
  }

  private var arrete: Bool {
    verrou.lock()
    defer { verrou.unlock() }
    return arretDemande
  }

  /// Le résultat est vide si le dessin a été interrompu, ou écarté par le filtre du modèle.
  private func dessiner(modele: String, description: String, eviter: String, pas: Int, graine: UInt32) throws -> Data? {
    try autoreleasepool {
      if atelier == nil || dossier != modele {
        atelier = nil
        let reglages = MLModelConfiguration()
        reglages.computeUnits = .cpuAndNeuralEngine
        // reduceMemory : chaque partie du modèle n'est en mémoire que le temps de servir.
        atelier = try StableDiffusionPipeline(
          resourcesAt: URL(fileURLWithPath: modele, isDirectory: true), controlNet: [],
          configuration: reglages, reduceMemory: true)
        dossier = modele
      }
      var demande = StableDiffusionPipeline.Configuration(prompt: description)
      demande.negativePrompt = eviter
      demande.stepCount = pas
      demande.seed = graine
      demande.guidanceScale = 7.5
      demande.schedulerType = .dpmSolverMultistepScheduler
      let images = try atelier!.generateImages(configuration: demande) { _ in !self.arrete }
      guard let image = images.first ?? nil else { return nil }
      return UIImage(cgImage: image).pngData()
    }
  }
}
