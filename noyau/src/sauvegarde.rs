//! Enregistrement d'une partie dans un dossier lisible.
//!
//! ```text
//! MaPartie/
//!   projet.json, manuscrit/, fiches/, modeles/, medias/    le roman (voir `roman`)
//!   partie/etat.json                tout l'état de la partie, remplacé d'un coup
//!   partie/journal/jour-001.jsonl   récit et tirages, une ligne par entrée
//!   partie/sauvegardes/000123.json  états précédents, pour revenir en arrière
//! ```
//! Le dossier entier est un roman que Graphiarium sait ouvrir ; il ignore `partie/`.
//! L'état tient dans un seul fichier : une coupure de courant ne peut pas laisser
//! des morceaux qui se contredisent.
use crate::partie::{Entree, Partie, VERSION};
use crate::image::Sujet;
use crate::roman::{self, Suivi};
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
    pub roman: Suivi,
}

pub(crate) fn ecrire_atomique(chemin: &Path, contenu: &[u8]) -> Resultat<()> {
    let tmp = chemin.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(contenu)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, chemin)?;
    Ok(())
}

fn lire_partie(chemin: &Path) -> Resultat<Partie> {
    let v: serde_json::Value = serde_json::from_slice(&fs::read(chemin)?)?;
    let version = v["version"].as_u64().unwrap_or(0);
    if version > 0 && version < 5 {
        return Err(Erreur::Regle("Cette partie a été commencée avant la version 0.7 de Questarium, qui ne sait plus la continuer. Rien n'est effacé : son récit reste lisible dans Graphiarium.".into()));
    }
    if version > u64::from(VERSION) {
        return Err(Erreur::Regle("Cette partie vient d'une version plus récente de Questarium.".into()));
    }
    let mut p: Partie = serde_json::from_value(v)?;
    p.version = VERSION;
    let theme = Theme::trouver(&p.theme)?;
    p.monde.habitants.iter_mut().for_each(|h| h.doter(&theme));
    if p.races.is_empty() {
        p.races = theme.races.clone();
    }
    p.eveiller_la_magie();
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
        fs::create_dir_all(dossier.join("partie/journal"))?;
        fs::create_dir(dossier.join("partie/sauvegardes"))?;
        roman::preparer(&dossier, &partie.titre)?;
        let mut s = Session { dossier, partie, journal: vec![], actions: 0, roman: Suivi::neuf() };
        s.enregistrer()?;
        s.garder()?;
        Ok(s)
    }

    pub fn ouvrir(dossier: &Path) -> Resultat<Session> {
        let etat = dossier.join("partie/etat.json");
        // Avant la 0.3, l'état était à la racine : le message le dira.
        let mut partie = lire_partie(&if etat.exists() { etat } else { dossier.join("etat.json") })?;
        roman::preparer(dossier, &partie.titre)?;
        if let Some(t) = roman::titre(dossier) {
            partie.titre = t;
        }
        let mut s = Session { dossier: dossier.into(), partie, journal: vec![], actions: 0, roman: Suivi::lire(dossier) };
        s.lire_journal()?;
        s.roman.completer_modeles(&s.dossier)?;
        s.relire_fiches()?;
        // Une partie d'avant la 0.6, où tout était fini, apprend ici ce qui l'attend.
        let a_jour = s.partie.racontee >= s.partie.derniere;
        s.partie.appliquer_regles();
        s.partie.regarder_le_ciel();
        s.partie.preparer_le_destin();
        s.partie.montrer_la_suite();
        if s.partie.nouvelles.is_empty() {
            s.roman.mettre_a_jour(&s.dossier, &s.partie, &s.journal)?;
        } else {
            if a_jour {
                s.partie.racontee = s.partie.derniere;
            }
            s.enregistrer()?;
        }
        Ok(s)
    }

    /// Reprend ce que le joueur a corrigé dans les fiches.
    pub fn relire_fiches(&mut self) -> Resultat<()> {
        // Le texte sur le monde et la sorte de monde, choisis dans les réglages de l'aventure.
        let reglages = fs::read(self.dossier.join("partie/aventure.json")).ok().and_then(|t| serde_json::from_slice::<serde_json::Value>(&t).ok());
        let genre = reglages.as_ref().and_then(|v| serde_json::from_value(v["type_monde"].clone()).ok()).unwrap_or(self.partie.type_monde);
        // La difficulté se change en cours de route ; dans une histoire cosy, personne ne meurt.
        let difficulte = reglages.as_ref().and_then(|v| serde_json::from_value(v["difficulte"].clone()).ok()).unwrap_or(self.partie.difficulte);
        let mort = reglages.as_ref().and_then(|v| v["mort_definitive"].as_bool()).unwrap_or(self.partie.mort_definitive) && self.partie.tonalite != crate::partie::Tonalite::Cosy;
        // Les règles du jeu de cette aventure, telles que le joueur les a réglées.
        let regles: crate::reglementation::Regles = reglages.as_ref().and_then(|v| serde_json::from_value(v["regles"].clone()).ok()).unwrap_or_else(|| self.partie.regles.clone());
        let univers: String = reglages.map_or(String::new(), |v| v["monde"].as_str().unwrap_or_default().trim().chars().take(4000).collect());
        let change = univers != self.partie.univers || genre != self.partie.type_monde || difficulte != self.partie.difficulte || mort != self.partie.mort_definitive || regles != self.partie.regles;
        self.partie.regles = regles;
        self.partie.difficulte = difficulte;
        self.partie.mort_definitive = mort;
        self.partie.type_monde = genre;
        self.partie.univers = univers;
        let relu = self.roman.relire_fiches(&self.dossier, &mut self.partie)?;
        self.partie.appliquer_regles();
        if relu || change {
            self.enregistrer()?;
        }
        Ok(())
    }

    /// Ce que le joueur change hors du jeu : un nom, un portrait, le danger d'une région.
    pub fn changer(&mut self, f: impl FnOnce(&mut Partie) -> Resultat<()>) -> Resultat<()> {
        let avant = self.partie.clone();
        f(&mut self.partie).and_then(|()| self.enregistrer()).inspect_err(|_| self.partie = avant)
    }

    pub fn illustrer(&mut self, sujet: Sujet, legende: &str, image: &[u8], extension: &str) -> Resultat<()> {
        let medias = self.dossier.join("medias");
        fs::create_dir_all(&medias)?;
        let base = atelier_noyau::slug(legende);
        let nom = (1..).map(|k| if k == 1 { format!("{base}.{extension}") } else { format!("{base}-{k}.{extension}") }).find(|n| !medias.join(n).exists()).unwrap();
        ecrire_atomique(&medias.join(&nom), image)?;
        let chemin = format!("medias/{nom}");
        self.partie.illustrer(sujet, legende, &chemin);
        match sujet {
            Sujet::Heros { numero } => self.roman.image_dessinee(&self.dossier, &format!("heros:{numero}"), "portrait", &chemin)?,
            Sujet::Habitant { numero } => self.roman.image_dessinee(&self.dossier, &format!("habitant:{numero}"), "portrait", &chemin)?,
            Sujet::Lieu { numero } => self.roman.image_dessinee(&self.dossier, &format!("lieu:{numero}"), "image", &chemin)?,
            // Première image d'un lieu : elle va aussi dans sa fiche.
            Sujet::Scene => {
                let l = self.partie.lieu;
                if self.partie.monde.lieux[l].image.is_empty() {
                    self.partie.illustrer(Sujet::Lieu { numero: l }, legende, &chemin);
                    self.roman.image_dessinee(&self.dossier, &format!("lieu:{l}"), "image", &chemin)?;
                }
            }
        }
        self.enregistrer()
    }

    fn fichiers_journal(&self) -> Resultat<Vec<PathBuf>> {
        let mut v: Vec<PathBuf> = match fs::read_dir(self.dossier.join("partie/journal")) {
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

    /// Ajoute le récit de l'IA.
    ///
    /// `nouveau` : ce n'est pas une autre version d'un récit déjà lu, les habitants
    /// et les adversaires font donc ce que l'IA a décidé pour eux.
    pub fn raconter(&mut self, reponse: &str, depuis: u64, nouveau: bool) -> Resultat<()> {
        self.partie.appliquer_regles();
        let (texte, suite) = crate::pnj::separer(reponse);
        // Un récit déjà lu ne s'affiche pas une seconde fois : la phrase du jeu reste.
        let texte = if nouveau && crate::ia::recit_repete(&self.journal, reponse) { String::new() } else { crate::ia::nettoyer_recit(texte) };
        self.partie.raconter(&texte, depuis);
        if nouveau {
            self.partie.jouer_pnj(&crate::pnj::lire_decisions(suite));
            self.partie.invitation = false;
        }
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
        if avant.combat.is_some() && self.partie.combat.is_none() {
            self.relire_fiches()?; // ce qui a été corrigé pendant le combat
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
            self.roman.mettre_a_jour(&self.dossier, &self.partie, &self.journal)?;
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
            let mut f = fs::OpenOptions::new().create(true).append(true).open(self.dossier.join("partie/journal").join(nom))?;
            f.write_all(texte.as_bytes())?;
        }
        ecrire_atomique(&self.dossier.join("partie/etat.json"), &serde_json::to_vec_pretty(&self.partie)?)
    }

    fn garder(&self) -> Resultat<()> {
        let dir = self.dossier.join("partie/sauvegardes");
        fs::create_dir_all(&dir)?;
        ecrire_atomique(&dir.join(format!("{:08}.json", self.partie.derniere)), &serde_json::to_vec(&self.partie)?)?;
        for (chemin, ..) in self.sauvegardes()?.iter().filter(|s| s.0.starts_with(&dir)).skip(SAUVEGARDES) {
            fs::remove_file(chemin)?;
        }
        Ok(())
    }

    /// États précédents, du plus récent au plus ancien : fichier, jour, lieu.
    pub fn sauvegardes(&self) -> Resultat<Vec<(PathBuf, i64, String)>> {
        let json = |d: &str| -> Vec<PathBuf> {
            fs::read_dir(self.dossier.join(d)).into_iter().flatten().filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()
        };
        let mut v = json("partie/sauvegardes");
        v.sort();
        v.reverse();
        // Partie avancée sur deux appareils à la fois : la synchronisation garde l'autre version à côté.
        let conflits = json("partie").into_iter().filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("etat (conflit")));
        Ok(v.into_iter().chain(conflits)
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
        self.partie.titre = roman::titre(&self.dossier).unwrap_or_else(|| self.partie.titre.clone());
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
        ecrire_atomique(&self.dossier.join("partie/etat.json"), &serde_json::to_vec_pretty(&self.partie)?)?;
        self.actions = 0;
        self.roman.oublier_habitants_perdus(&self.partie);
        self.roman.mettre_a_jour(&self.dossier, &self.partie, &self.journal)?;
        self.relire_fiches()
    }
}

/// Une partie de la liste d'accueil.
#[derive(serde::Serialize)]
pub struct Resume {
    pub dossier: String,
    pub titre: String,
    /// Où en est l'histoire.
    pub lieu: String,
    pub image: String,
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
    // « .synchro » a lui aussi un etat.json, et « _modeles » n'est pas une partie.
    let reserve = |e: &fs::DirEntry| e.file_name().to_string_lossy().starts_with(['.', '_']);
    for d in dir.filter_map(Result::ok).filter(|e| !reserve(e)).map(|e| e.path()) {
        let mut etat = d.join("partie/etat.json");
        if !etat.exists() {
            etat = d.join("etat.json");
        }
        let Ok(meta) = fs::metadata(&etat) else { continue };
        let modifiee = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |x| x.as_secs());
        let nom = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let dossier = d.to_string_lossy().into_owned();
        v.push(match lire_partie(&etat) {
            Ok(p) => Resume {
                dossier,
                titre: roman::titre(&d).unwrap_or_else(|| p.titre.clone()),
                lieu: format!("Jour {}, {}", p.jour(), p.monde.lieux[p.lieu].nom),
                image: p.monde.lieux[p.lieu].image.clone(),
                detail: p.groupe.iter().filter(|h| h.etat != crate::personnage::Etat::Parti).map(|h| h.nom.as_str()).collect::<Vec<_>>().join(", "),
                perdue: p.perdue,
                erreur: None,
                modifiee,
            },
            Err(e) => Resume { dossier, titre: nom, lieu: String::new(), image: String::new(), detail: String::new(), perdue: false, erreur: Some(e.to_string()), modifiee },
        });
    }
    v.sort_by_key(|r| std::cmp::Reverse(r.modifiee));
    Ok(v)
}
