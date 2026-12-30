//! Enregistrement d'une partie dans un dossier lisible.
//!
//! ```text
//! MaPartie/
//!   etat.json            tout l'état de la partie, remplacé d'un coup
//!   journal/jour-001.jsonl   récit et tirages, une ligne par entrée
//!   sauvegardes/000123.json  états précédents, pour revenir en arrière
//! ```
//! L'état tient dans un seul fichier : une coupure de courant ne peut pas laisser
//! des morceaux qui se contredisent.
use crate::partie::{Entree, Partie, VERSION};
use crate::theme::Theme;
use crate::{Erreur, Resultat};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const SAUVEGARDES: usize = 20;

pub struct Session {
    pub dossier: PathBuf,
    pub partie: Partie,
    pub journal: Vec<Entree>,
    /// Actions depuis la dernière sauvegarde de secours.
    actions: u32,
}

fn ecrire_atomique(chemin: &Path, contenu: &[u8]) -> Resultat<()> {
    let tmp = chemin.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(contenu)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, chemin)?;
    Ok(())
}

fn lire_partie(chemin: &Path) -> Resultat<Partie> {
    let mut p: Partie = serde_json::from_slice(&fs::read(chemin)?)?;
    if p.version > VERSION {
        return Err(Erreur::Regle("Cette partie vient d'une version plus récente de Questarium.".into()));
    }
    Theme::trouver(&p.theme)?;
    if p.version < 2 {
        p.racontee = p.derniere; // l'IA ne raconte pas tout le passé
    }
    p.version = VERSION;
    Ok(p)
}

/// Nom de dossier sûr sur tous les systèmes.
pub fn nom_de_dossier(titre: &str) -> String {
    let s: String = titre.chars().map(|c| if c.is_alphanumeric() || " -_'".contains(c) { c } else { '-' }).take(60).collect();
    let s = s.trim().to_string();
    if s.is_empty() { "Partie".into() } else { s }
}

impl Session {
    /// Crée le dossier de la partie sous `racine`, sans jamais écraser une partie existante.
    pub fn creer(racine: &Path, partie: Partie) -> Resultat<Session> {
        fs::create_dir_all(racine)?;
        let base = nom_de_dossier(&partie.titre);
        let mut dossier = racine.join(&base);
        let mut k = 2;
        loop {
            match fs::create_dir(&dossier) {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    dossier = racine.join(format!("{base} {k}"));
                    k += 1;
                }
                Err(e) => return Err(e.into()),
            }
        }
        fs::create_dir(dossier.join("journal"))?;
        fs::create_dir(dossier.join("sauvegardes"))?;
        let mut s = Session { dossier, partie, journal: vec![], actions: 0 };
        s.enregistrer()?;
        s.garder()?;
        Ok(s)
    }

    pub fn ouvrir(dossier: &Path) -> Resultat<Session> {
        let partie = lire_partie(&dossier.join("etat.json"))?;
        let mut s = Session { dossier: dossier.into(), partie, journal: vec![], actions: 0 };
        s.lire_journal()?;
        Ok(s)
    }

    fn fichiers_journal(&self) -> Resultat<Vec<PathBuf>> {
        let mut v: Vec<PathBuf> = match fs::read_dir(self.dossier.join("journal")) {
            Ok(d) => d.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).collect(),
            Err(_) => vec![],
        };
        v.sort();
        Ok(v)
    }

    /// Relit le journal ; les entrées plus récentes que l'état (coupure, retour en arrière) sont ignorées.
    fn lire_journal(&mut self) -> Resultat<()> {
        self.journal.clear();
        for f in self.fichiers_journal()? {
            for ligne in String::from_utf8_lossy(&fs::read(f)?).lines() {
                if let Ok(e) = serde_json::from_str::<Entree>(ligne)
                    && e.n <= self.partie.derniere
                    && self.journal.last().is_none_or(|d| d.n < e.n)
                {
                    self.journal.push(e);
                }
            }
        }
        Ok(())
    }

    /// Ajoute le récit de l'IA, sans toucher au jeu.
    pub fn raconter(&mut self, texte: &str, depuis: u64) -> Resultat<()> {
        self.partie.raconter(texte, depuis);
        self.enregistrer()
    }

    pub fn agir(&mut self, action: crate::partie::Action) -> Resultat<()> {
        self.agir_en_disant(action, "")
    }

    pub fn agir_en_disant(&mut self, action: crate::partie::Action, paroles: &str) -> Resultat<()> {
        let avant = self.partie.clone();
        self.partie.agir_en_disant(action, paroles)?;
        if let Err(e) = self.enregistrer() {
            // Disque plein, dossier disparu : l'écran et le disque restent d'accord.
            self.partie = avant;
            return Err(e);
        }
        self.actions += 1;
        // On garde un état de secours toutes les dix actions, hors combat.
        if self.actions >= 10 && self.partie.combat.is_none() && self.partie.menace.is_none() && !self.partie.perdue {
            self.garder()?;
            self.actions = 0;
        }
        Ok(())
    }

    /// Le journal d'abord, l'état ensuite : l'état fait foi.
    fn enregistrer(&mut self) -> Resultat<()> {
        let nouvelles = std::mem::take(&mut self.partie.nouvelles);
        let ecrit = self.ecrire(&nouvelles);
        if ecrit.is_ok() {
            self.journal.extend(nouvelles);
        }
        ecrit
    }

    fn ecrire(&self, nouvelles: &[Entree]) -> Resultat<()> {
        if !nouvelles.is_empty() {
            let mut texte = String::new();
            for e in nouvelles {
                texte.push_str(&serde_json::to_string(e)?);
                texte.push('\n');
            }
            let nom = format!("jour-{:04}.jsonl", self.partie.jour());
            let mut f = fs::OpenOptions::new().create(true).append(true).open(self.dossier.join("journal").join(nom))?;
            f.write_all(texte.as_bytes())?;
        }
        ecrire_atomique(&self.dossier.join("etat.json"), &serde_json::to_vec_pretty(&self.partie)?)
    }

    fn garder(&self) -> Resultat<()> {
        let dir = self.dossier.join("sauvegardes");
        fs::create_dir_all(&dir)?;
        ecrire_atomique(&dir.join(format!("{:08}.json", self.partie.derniere)), &serde_json::to_vec(&self.partie)?)?;
        let v = self.sauvegardes()?;
        for (chemin, ..) in v.iter().skip(SAUVEGARDES) {
            fs::remove_file(chemin)?;
        }
        Ok(())
    }

    /// États précédents, du plus récent au plus ancien : fichier, jour, lieu.
    pub fn sauvegardes(&self) -> Resultat<Vec<(PathBuf, i64, String)>> {
        let mut v: Vec<PathBuf> = match fs::read_dir(self.dossier.join("sauvegardes")) {
            Ok(d) => d.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "json")).collect(),
            Err(_) => vec![],
        };
        v.sort();
        v.reverse();
        Ok(v.into_iter()
            .filter_map(|c| {
                let p = lire_partie(&c).ok()?;
                let lieu = p.monde.lieux[p.lieu].nom.clone();
                Some((c, p.jour(), lieu))
            })
            .collect())
    }

    /// Revient à un état précédent. L'état quitté est gardé lui aussi.
    pub fn restaurer(&mut self, numero: usize) -> Resultat<()> {
        let v = self.sauvegardes()?;
        let (chemin, ..) = v.get(numero).ok_or_else(|| Erreur::Regle("Cette sauvegarde n'existe plus.".into()))?;
        let ancienne = lire_partie(chemin)?;
        if !self.partie.perdue {
            self.garder()?;
        }
        // Le journal est réécrit jusqu'à ce point : la suite sera différente.
        self.partie = ancienne;
        self.lire_journal()?;
        let mut par_jour: std::collections::BTreeMap<PathBuf, String> = self.fichiers_journal()?.into_iter().map(|f| (f, String::new())).collect();
        for (f, texte) in &mut par_jour {
            for ligne in String::from_utf8_lossy(&fs::read(f)?).lines() {
                if serde_json::from_str::<Entree>(ligne).is_ok_and(|e| e.n <= self.partie.derniere) {
                    texte.push_str(ligne);
                    texte.push('\n');
                }
            }
        }
        for (f, texte) in par_jour {
            if texte.is_empty() { fs::remove_file(f)? } else { ecrire_atomique(&f, texte.as_bytes())? }
        }
        ecrire_atomique(&self.dossier.join("etat.json"), &serde_json::to_vec_pretty(&self.partie)?)?;
        self.actions = 0;
        Ok(())
    }
}

/// Une partie de la liste d'accueil.
#[derive(serde::Serialize)]
pub struct Resume {
    pub dossier: String,
    pub titre: String,
    pub detail: String,
    pub perdue: bool,
    /// Renseigné si la partie est illisible.
    pub erreur: Option<String>,
    /// Secondes depuis 1970, pour trier.
    pub modifiee: u64,
}

pub fn lister(racine: &Path) -> Resultat<Vec<Resume>> {
    let mut v = vec![];
    let Ok(dir) = fs::read_dir(racine) else { return Ok(v) };
    for d in dir.filter_map(Result::ok).map(|e| e.path()) {
        let etat = d.join("etat.json");
        let Ok(meta) = fs::metadata(&etat) else { continue };
        let modifiee = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |x| x.as_secs());
        let nom = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let dossier = d.to_string_lossy().into_owned();
        v.push(match lire_partie(&etat) {
            Ok(p) => Resume {
                dossier,
                titre: p.titre.clone(),
                detail: format!("Jour {}, {} — {}", p.jour(), p.monde.lieux[p.lieu].nom, p.groupe.iter().map(|h| h.nom.as_str()).collect::<Vec<_>>().join(", ")),
                perdue: p.perdue,
                erreur: None,
                modifiee,
            },
            Err(e) => Resume { dossier, titre: nom, detail: String::new(), perdue: false, erreur: Some(e.to_string()), modifiee },
        });
    }
    v.sort_by_key(|r| std::cmp::Reverse(r.modifiee));
    Ok(v)
}
