//! Téléchargement des modèles d'IA, avec reprise. Repris de Graphiarium.

use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

/// Avancement : octets reçus, taille totale (0 si inconnue). Renvoyer `false` annule.
pub type Progression<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

fn agent() -> ureq::Agent {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_body(None)
        .build()
        .into()
}

/// Lecteur qui compte les octets reçus et signale l'avancement (au plus 10 fois par seconde).
struct Compteur<'a, R> {
    interieur: R,
    recus: u64,
    total: u64,
    dernier: Instant,
    progression: Progression<'a>,
}

impl<R: Read> Read for Compteur<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.interieur.read(buf)?;
        self.recus += n as u64;
        if n == 0 || self.dernier.elapsed() >= Duration::from_millis(100) {
            self.dernier = Instant::now();
            if !(self.progression)(self.recus, self.total) {
                return Err(io::Error::other("téléchargement annulé"));
            }
        }
        Ok(n)
    }
}

/// Télécharge un gros fichier (modèle d'IA de plusieurs Go) vers `destination`.
/// Un téléchargement interrompu reprend où il s'était arrêté : les octets déjà
/// reçus sont gardés dans `<destination>.partiel`.
pub fn telecharger_avec_reprise(url: &str, destination: &Path, progression: Progression) -> io::Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut provisoire = destination.as_os_str().to_owned();
    provisoire.push(".partiel");
    let provisoire = std::path::PathBuf::from(provisoire);
    let deja = fs::metadata(&provisoire).map(|m| m.len()).unwrap_or(0);
    let mut requete = agent().get(url);
    if deja > 0 {
        requete = requete.header("Range", &format!("bytes={deja}-"));
    }
    let reponse = requete.call().map_err(|e| io::Error::other(format!("téléchargement impossible : {e}")))?;
    let reprise = deja > 0 && reponse.status().as_u16() == 206;
    let longueur: u64 = reponse
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let depart = if reprise { deja } else { 0 };
    let total = if longueur > 0 { depart + longueur } else { 0 };
    let mut compteur = Compteur { interieur: reponse.into_body().into_reader(), recus: depart, total, dernier: Instant::now(), progression };
    let mut sortie = if reprise {
        fs::OpenOptions::new().append(true).open(&provisoire)?
    } else {
        fs::File::create(&provisoire)?
    };
    io::copy(&mut compteur, &mut sortie)?;
    sortie.flush()?;
    drop(sortie);
    if total > 0 && fs::metadata(&provisoire)?.len() != total {
        return Err(io::Error::other("téléchargement incomplet : relancez-le pour le reprendre"));
    }
    fs::rename(&provisoire, destination)?;
    Ok(())
}
