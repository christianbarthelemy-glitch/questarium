//! Lancer des sorts : en combat, dans un donjon, en voyage ou en ville. Le programme sait à tout
//! moment quels sorts peuvent servir ici, sur qui, et avec quelles chances ; il lance le dé et
//! applique les effets, qui sont les mêmes pour un sort appris, un sort inventé ou un objet.
use crate::charme::*;
use crate::combat::{Combat, Combattant, EffetCombat};
use crate::donjon::EtatPassage;
use crate::partie::*;
use crate::personnage::{INVENTE, Personnage};
use crate::recit;
use crate::reglementation::{R, regle};
use crate::regles::*;
use crate::theme::{GenreLieu, Theme};
use crate::{Erreur, Resultat};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use GenreCharme::*;

/// Sur qui, ou sur quoi, on lance un sort.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Vise {
    /// Rien à choisir.
    #[default]
    Rien,
    /// Place dans le groupe.
    Heros { numero: usize },
    /// Place parmi les combattants.
    Adversaire { numero: usize },
    Habitant { numero: usize },
    Lieu { numero: usize },
}

/// Une cible possible, avec les chances de réussir si l'on lance un dé.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Visee {
    pub vise: Vise,
    pub nom: String,
    pub chance: Option<i32>,
}

/// Tout ce que l'on fait avec la magie et les objets magiques.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "geste", rename_all = "snake_case")]
pub enum GesteMagie {
    Lancer { personnage: usize, sort: String, #[serde(default)] vise: Vise },
    /// Un sort écrit librement, que l'IA a traduit en effets.
    Inventer { personnage: usize, sort: Sort, #[serde(default)] vise: Vise },
    /// Garder le dernier sort inventé, sous ce nom.
    Garder { nom: String },
    Mediter { personnage: usize },
    /// Choisir un des sorts auxquels son niveau donne droit.
    Apprendre { personnage: usize, sort: String },
    /// Un maître l'enseigne, dans une ville.
    Lecon { personnage: usize, sort: String },
    Utiliser { personnage: usize, objet: u32, #[serde(default)] vise: Vise },
    Equiper { personnage: usize, objet: u32 },
    Ranger { personnage: usize, objet: u32 },
    Etudier { personnage: usize, objet: u32 },
    /// Apprendre le sort d'un parchemin, qui s'efface.
    Recopier { personnage: usize, objet: u32 },
    /// Verser son énergie dans un objet.
    Verser { personnage: usize, objet: u32 },
    Jeter { objet: u32 },
    /// Lui donner un autre nom et une autre description, écrits par le joueur ou par l'IA.
    Nommer { objet: u32, nom: String, #[serde(default)] description: String },
    Acheter { numero: usize },
    Vendre { objet: u32 },
    Expertiser { objet: u32 },
    Recharger { objet: u32 },
}

/// D'où vient la force du sort.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Source {
    /// L'énergie du magicien. `manque` : ce qu'il lui en faudrait de plus.
    Energie { manque: i32 },
    Parchemin,
    /// Les autres objets réussissent toujours, sauf quand il faut toucher quelqu'un.
    Objet,
}

/// Une heure de méditation rend le tiers de la réserve.
const MEDITATION: i32 = 3;
const LECONS: [i32; 5] = [40, 80, 150, 260, 420];
/// Sorts inventés gardés par partie.
const GRIMOIRE_MAX: usize = 60;

pub(crate) fn erreur<T>(m: impl Into<String>) -> Resultat<T> {
    Err(Erreur::Regle(m.into()))
}

/// Tout le monde peut entendre raison : ni chef, ni bête.
fn raisonnables(a: &[&Combattant]) -> bool {
    a.iter().all(|x| x.parle && !x.chef)
}
fn betes(a: &[&Combattant]) -> bool {
    !a.is_empty() && a.iter().all(|x| !x.parle && !x.chef)
}

impl Partie {
    // ------------------------------------------------- ce qui est possible

    fn nuit(&self) -> bool {
        let (t, m) = (self.temps(), self.minutes % 1440);
        m < i64::from(t.lever) || m > i64::from(t.coucher)
    }
    /// Ceux à qui le groupe fait face, s'il y en a.
    fn en_face(&self) -> Vec<&Combattant> {
        match (&self.combat, &self.menace) {
            (Some(c), _) => c.combattants.iter().filter(|x| x.heros.is_none() && x.actif()).collect(),
            (_, Some(m)) => m.adversaires.iter().collect(),
            _ => vec![],
        }
    }

    /// Cet effet changerait-il quelque chose ici et maintenant ?
    fn effet_utile(&self, e: &Charme) -> bool {
        let (combat, menace, donjon) = (self.combat.is_some(), self.menace.is_some(), self.donjon.is_some());
        let calme = !combat && !menace;
        let blesse = || match &self.combat {
            Some(c) => c.camp(true).any(|i| c.combattants[i].pv < c.combattants[i].pv_max),
            None => self.groupe.iter().any(|p| p.debout() && p.pv < p.pv_max()),
        };
        match e.genre {
            Ameliorer => {
                !combat || !matches!(e.sur(), Sur::Competence(c) if !matches!(c, Competence::CombatRapproche | Competence::CombatDistance | Competence::Esquive | Competence::Pouvoir | Competence::Soins | Competence::Athletisme | Competence::Persuasion | Competence::Intimidation))
            }
            Affaiblir | Blesser | Desarmer | Retenir => combat,
            Endormir | Effrayer => combat || menace,
            Soigner => blesse(),
            Guerir => !combat && self.groupe.iter().any(|p| p.vivant() && !p.blessures.is_empty()),
            Relever => self.combat.as_ref().is_some_and(|c| c.combattants.iter().any(|x| x.heros.is_some() && x.pv == 0)),
            Eclairer => !combat && (donjon || self.nuit()),
            Reveler => calme && match &self.donjon {
                Some(d) => {
                    let d = &self.monde.donjons[d.donjon];
                    d.salles.iter().any(|s| !s.visitee && !s.entrevue) || d.passages.iter().any(|p| p.etat == EtatPassage::Secret)
                }
                None => self.monde.lieux.iter().any(|l| l.contree == self.monde.lieux[self.lieu].contree && !l.connu),
            },
            Ouvrir => calme && self.donjon.as_ref().is_some_and(|d| self.monde.donjons[d.donjon].passages.iter().any(|p| p.autre(d.salle).is_some() && p.etat != EtatPassage::Ouvert)),
            EviterDanger => combat || menace,
            Hater => calme && !donjon && self.marche.is_none() && !self.vent,
            Rejoindre => calme && !self.lieux_visites().is_empty(),
            Abriter => calme && !donjon,
            CielClair => calme && !donjon && self.ciel_clair <= self.minutes && !self.meteo.starts_with("ciel"),
            Eau => !combat && crate::besoins::actifs() && (self.eau < self.eau_max() || self.vivants_ont_soif()),
            Vivres => !combat && regle(R::Vivres) > 0 && self.vivres < self.vivres_max(),
            Reposer => !combat && crate::besoins::actifs() && self.groupe.iter().any(|h| h.vivant() && h.besoins.niveaux()[2] >= 25),
            Confiance => calme && self.abordables().any(|(_, a)| a < 2),
            Intention => calme && self.abordables().next().is_some(),
            Apaiser if e.cible == Cible::Habitant => calme && self.abordables().any(|(_, a)| a < 1),
            Apaiser => !self.en_face().is_empty() && raisonnables(&self.en_face()),
            Betes => if calme { !donjon && !self.habite() } else { betes(&self.en_face()) },
        }
    }

    /// Les habitants conscients à qui l'on peut parler, et ce qu'ils pensent du groupe.
    fn abordables(&self) -> impl Iterator<Item = (usize, i32)> + '_ {
        let jour = self.jour();
        self.presents().filter(move |(_, h)| h.a_terre != Some(jour)).map(|(i, h)| (i, h.attitude))
    }
    fn lieux_visites(&self) -> Vec<usize> {
        let c = self.monde.lieux[self.lieu].contree;
        (0..self.monde.lieux.len()).filter(|i| (*i != self.lieu || self.donjon.is_some()) && self.monde.lieux[*i].contree == c && self.monde.lieux[*i].visite).collect()
    }

    fn chance_de_sort(&self, qui: usize, s: &Sort, vise: Vise, source: Source) -> Option<i32> {
        let bonus = match source {
            Source::Energie { manque } => -10 * manque,
            Source::Parchemin if self.groupe[qui].niveau(Competence::Pouvoir) == 0 => 0,
            Source::Parchemin => 20,
            Source::Objet => 10,
        };
        if let Some(c) = &self.combat {
            let moi = &c.combattants[c.actif()];
            // Seuls ceux que le sort atteindra vraiment comptent.
            let defense = s.effets.iter().filter(|e| e.genre.hostile() && self.effet_utile(e)).flat_map(|e| adversaires_vises(c, e.cible, vise)).map(|i| c.combattants[i].defense).max();
            if source == Source::Objet && defense.is_none() {
                return None;
            }
            let base = if source == Source::Objet { moi.pouvoir.max(moi.attaque) } else { moi.pouvoir };
            return Some(borner(base + bonus - defense.unwrap_or(0) + if moi.aide { regle(R::Aide) } else { 0 }));
        }
        (source != Source::Objet).then(|| self.groupe[qui].chance(Competence::Pouvoir, bonus + regle(R::BonusActions) + self.elan()))
    }

    /// Sur qui ce sort peut agir maintenant. `Err` : pourquoi il ne servirait à rien ici.
    pub(crate) fn visees(&self, qui: usize, s: &Sort, source: Source) -> Result<Vec<Visee>, &'static str> {
        let utiles: Vec<&Charme> = s.effets.iter().filter(|e| self.effet_utile(e)).collect();
        if utiles.is_empty() {
            return Err("Sans effet ici en ce moment");
        }
        let visee = |vise: Vise, nom: String| Visee { vise, nom, chance: self.chance_de_sort(qui, s, vise, source) };
        // Le premier effet qui demande un choix décide.
        for e in utiles {
            let v: Vec<Visee> = match e.cible {
                Cible::Allie => match &self.combat {
                    Some(c) => c
                        .combattants
                        .iter()
                        .filter(|x| if e.genre == Relever { x.pv == 0 } else { x.actif() && (e.genre != Soigner || x.pv < x.pv_max) })
                        .filter_map(|x| Some(visee(Vise::Heros { numero: x.heros? }, if x.pv < x.pv_max { format!("{} ({}/{} PV)", x.nom, x.pv, x.pv_max) } else { x.nom.clone() })))
                        .collect(),
                    None => self
                        .groupe
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.debout() && match e.genre { Soigner => p.pv < p.pv_max(), Guerir => !p.blessures.is_empty(), _ => true })
                        .map(|(i, p)| visee(Vise::Heros { numero: i }, if p.pv < p.pv_max() { format!("{} ({}/{} PV)", p.nom, p.pv, p.pv_max()) } else { p.nom.clone() }))
                        .collect(),
                },
                Cible::Adversaire | Cible::DeuxAdversaires if self.combat.is_some() => {
                    let c = self.combat.as_ref().unwrap();
                    c.camp(false).map(|i| visee(Vise::Adversaire { numero: i }, format!("{} ({}/{} PV)", c.combattants[i].nom, c.combattants[i].pv, c.combattants[i].pv_max))).collect()
                }
                Cible::Habitant => self.abordables().map(|(i, _)| { let h = &self.monde.habitants[i]; visee(Vise::Habitant { numero: i }, format!("{}, {}", h.nom, h.metier)) }).collect(),
                _ if e.genre == Rejoindre => self.lieux_visites().into_iter().map(|i| visee(Vise::Lieu { numero: i }, self.monde.lieux[i].nom.clone())).collect(),
                _ => continue,
            };
            if !v.is_empty() {
                return Ok(v);
            }
        }
        Ok(vec![visee(Vise::Rien, String::new())])
    }

    /// Les sorts que l'on peut lancer maintenant : qui, lequel. L'IA les reçoit après les autres actions.
    pub fn sorts_offerts(&self) -> Vec<(usize, Sort)> {
        let t = self.theme();
        let mut v = vec![];
        for qui in self.lanceurs() {
            let p = &self.groupe[qui];
            for s in p.sorts.iter().filter_map(|s| t.sort(s)) {
                if self.energie_de(qui) >= s.cout() && self.visees(qui, s, Source::Energie { manque: 0 }).is_ok() {
                    v.push((qui, s.clone()));
                }
            }
        }
        v
    }
    /// Qui peut agir : en combat, seulement celui dont c'est le tour.
    fn agissants(&self) -> Vec<usize> {
        match &self.combat {
            _ if self.perdue => vec![],
            Some(c) => c.combattants[c.actif()].heros.into_iter().collect(),
            None => (0..self.groupe.len()).filter(|i| self.groupe[*i].debout()).collect(),
        }
    }
    pub(crate) fn lanceurs(&self) -> Vec<usize> {
        self.agissants().into_iter().filter(|i| self.groupe[*i].niveau(Competence::Pouvoir) > 0).collect()
    }
    pub(crate) fn energie_de(&self, qui: usize) -> i32 {
        self.combat.as_ref().and_then(|c| c.combattants.iter().find(|x| x.heros == Some(qui))).map_or(self.groupe[qui].energie, |x| x.energie)
    }
    fn regler_energie(&mut self, qui: usize, energie: i32) {
        self.groupe[qui].energie = energie;
        if let Some(x) = self.combat.as_mut().and_then(|c| c.combattants.iter_mut().find(|x| x.heros == Some(qui))) {
            x.energie = energie;
        }
    }
    fn doit_pouvoir_agir(&self, qui: usize) -> Resultat<()> {
        if self.agissants().contains(&qui) { Ok(()) } else { erreur("Ce personnage ne peut pas agir maintenant.") }
    }
    /// Méditer, apprendre, acheter : rien de tout cela sous la menace.
    pub(crate) fn au_calme(&self) -> Resultat<()> {
        if self.combat.is_some() || self.menace.is_some() || self.perdue { erreur("Ce n'est pas le moment.") } else { Ok(()) }
    }
    pub(crate) fn peut_mediter(&self, qui: usize) -> bool {
        let p = &self.groupe[qui];
        p.debout() && p.energie < p.energie_max() && p.medite != Some(self.jour())
    }

    // ------------------------------------------------------------- agir

    pub(crate) fn magie(&mut self, g: GesteMagie) -> Resultat<()> {
        let t = self.theme();
        match g {
            GesteMagie::Lancer { personnage: qui, sort, vise } => {
                self.doit_pouvoir_agir(qui)?;
                let s = t.sort(&sort).filter(|_| self.groupe[qui].sorts.contains(&sort)).cloned().ok_or_else(|| Erreur::Regle("Ce personnage ne connaît pas ce sort.".into()))?;
                if self.groupe[qui].niveau(Competence::Pouvoir) == 0 || self.energie_de(qui) < s.cout() {
                    return erreur(format!("« {} » demande {} points d'énergie, et il en reste {}.", s.nom, s.cout(), self.energie_de(qui)));
                }
                let source = Source::Energie { manque: 0 };
                let vise = self.viser(qui, &s, vise, source)?;
                self.jeter_un_sort(qui, &s, vise, source, "");
            }
            GesteMagie::Inventer { personnage: qui, mut sort, vise } => {
                self.doit_pouvoir_agir(qui)?;
                sort.borner();
                if sort.effets.is_empty() {
                    return erreur("Ce sort n'a aucun effet.");
                }
                sort.niveau = Sort::niveau_juste(&sort.effets);
                if sort.nom.is_empty() {
                    sort.nom = "Sort sans nom".into();
                }
                sort.id = String::new();
                // Rien n'est refusé : sans assez d'énergie, ou trop savant pour lui, c'est seulement plus difficile.
                let niveau = i32::from(self.groupe[qui].niveau(Competence::Pouvoir));
                let manque = (sort.cout() - self.energie_de(qui)).max(0) + 2 * (i32::from(sort.niveau) - niveau).max(0);
                let source = Source::Energie { manque };
                match self.visees(qui, &sort, source) {
                    Ok(v) => {
                        let vise = v.iter().find(|x| x.vise == vise).unwrap_or(&v[0]).vise;
                        self.jeter_un_sort(qui, &sort, vise, source, "");
                    }
                    Err(_) => {
                        // Le monde ne s'y prête pas : l'énergie reste, et le joueur sait pourquoi.
                        self.informer(format!("{} commence « {} », puis s'arrête : cela ne servirait à rien ici.", self.groupe[qui].nom, sort.nom));
                    }
                }
                if niveau > 0 && i32::from(sort.niveau) <= niveau {
                    self.dernier_sort = Some((qui, sort));
                }
            }
            GesteMagie::Garder { nom } => {
                let Some((qui, mut s)) = self.dernier_sort.take() else { return erreur("Aucun sort à garder.") };
                if self.grimoire.len() >= GRIMOIRE_MAX {
                    return erreur("Le grimoire est plein.");
                }
                if !nom.trim().is_empty() {
                    s.nom = nom;
                }
                s.borner();
                if t.sorts.iter().any(|x| crate::libre::simplifier(&x.nom) == crate::libre::simplifier(&s.nom)) {
                    self.dernier_sort = Some((qui, s));
                    return erreur("Un sort porte déjà ce nom.");
                }
                s.id = format!("{INVENTE}{}", self.grimoire.iter().filter_map(|x| x.id.strip_prefix(INVENTE)?.parse::<usize>().ok()).max().unwrap_or(0) + 1);
                self.groupe[qui].sorts.push(s.id.clone());
                self.informer(format!("{} garde ce sort : « {} ». Il coûte {} points d'énergie.", self.groupe[qui].nom, s.nom, s.cout()));
                self.grimoire.push(s);
            }
            GesteMagie::Mediter { personnage: qui } => {
                self.au_calme()?;
                if !self.groupe.get(qui).is_some_and(|_| self.peut_mediter(qui)) {
                    return erreur("Ce personnage ne peut pas méditer maintenant.");
                }
                self.groupe[qui].medite = Some(self.jour());
                self.passer(60);
                let p = &mut self.groupe[qui];
                let n = (p.energie_max() * regle(R::EnergieRetour) / 100 + MEDITATION - 1) / MEDITATION;
                let n = p.reprendre_energie(n.max(1));
                let texte = format!("{} ferme les yeux. Une heure plus tard, l'air semble plus clair.", p.nom);
                let info = format!("{} retrouve {n} points d'énergie ({} sur {}).", p.nom, p.energie, p.energie_max());
                self.dire(texte);
                self.informer(info);
            }
            GesteMagie::Apprendre { personnage: qui, sort } => {
                let (Some(p), Some(s)) = (self.groupe.get_mut(qui), t.sort(&sort)) else { return erreur("Ce sort n'existe pas.") };
                if p.a_apprendre() == 0 || !p.peut_apprendre(s) {
                    return erreur("Ce personnage ne peut pas apprendre ce sort.");
                }
                p.sorts.push(sort);
                let texte = format!("{} apprend un sort : « {} ».", p.nom, s.nom);
                self.informer(texte);
            }
            GesteMagie::Lecon { personnage: qui, sort } => {
                self.au_calme()?;
                let (Some(p), Some(s)) = (self.groupe.get(qui).filter(|p| p.debout()), t.sort(&sort)) else { return erreur("Ce sort n'existe pas.") };
                let prix = self.prix_lecon(s);
                if !self.chez_l_enchanteur() || !p.peut_apprendre(s) {
                    return erreur("Aucun maître ne peut lui enseigner cela ici.");
                }
                if self.or < prix {
                    return erreur(format!("La leçon coûte {prix} {}.", t.monnaie));
                }
                self.or -= prix;
                self.passer(240);
                let p = &mut self.groupe[qui];
                p.sorts.push(sort);
                p.sorts_en_plus += 1;
                let texte = format!("{} passe quatre heures avec un vieux maître, et apprend « {} » pour {prix} {}.", p.nom, s.nom, t.monnaie);
                self.informer(texte);
            }
            autre => self.manier(autre, &t)?,
        }
        Ok(())
    }

    /// La cible voulue si elle est possible ; sinon, s'il n'y en a qu'une, celle-là.
    pub(crate) fn viser(&self, qui: usize, s: &Sort, vise: Vise, source: Source) -> Resultat<Vise> {
        let v = self.visees(qui, s, source).map_err(|m| Erreur::Regle(format!("{m}.")))?;
        match v.iter().find(|x| x.vise == vise) {
            Some(x) => Ok(x.vise),
            None if v.len() == 1 => Ok(v[0].vise),
            None => erreur("Choisissez une cible."),
        }
    }

    /// Lance le dé, dépense l'énergie et applique les effets. La cible a déjà été vérifiée.
    pub(crate) fn jeter_un_sort(&mut self, qui: usize, s: &Sort, vise: Vise, source: Source, objet: &str) {
        let nom = self.groupe[qui].nom.clone();
        let sur = match vise {
            Vise::Rien => String::new(),
            Vise::Heros { numero } if numero == qui => " sur soi".into(),
            Vise::Heros { numero } => format!(" sur {}", self.groupe[numero].nom),
            Vise::Adversaire { numero } => format!(" sur {}", self.combat.as_ref().map_or("", |c| &c.combattants[numero].nom)),
            Vise::Habitant { numero } => format!(" sur {}", self.monde.habitants[numero].nom),
            Vise::Lieu { numero } => format!(" vers ce lieu : {}", self.monde.lieux[numero].nom),
        };
        let quoi = if objet.is_empty() { format!("lance « {} »", s.nom) } else { format!("se sert de : {objet}") };
        self.noter(GenreEntree::Geste, format!("{nom} {quoi}{sur}."), None);
        if self.combat.is_none() && self.menace.is_none() {
            self.passer(5);
        }
        let chance = self.chance_de_sort(qui, s, vise, source);
        let issue = match chance {
            None => Issue::Reussite,
            Some(chance) if self.combat.is_some() => {
                let t = self.theme();
                let tirage = tirer(&mut self.alea, &nom, t.competence(Competence::Pouvoir), chance);
                let issue = tirage.issue;
                self.groupe[qui].marquer(Competence::Pouvoir, issue);
                self.noter(GenreEntree::Combat, recit::sort(&nom, &s.nom, issue), Some(tirage));
                issue
            }
            Some(chance) => {
                // `chance` compte déjà l'élan et le coup de pouce de la difficulté.
                let m = chance - self.groupe[qui].chance(Competence::Pouvoir, regle(R::BonusActions) + self.elan());
                let issue = self.essayer(qui, Competence::Pouvoir, m, |q, i| recit::sort(q, &s.nom, i));
                if matches!(issue, Issue::Exceptionnelle | Issue::EchecCritique) {
                    self.suite_deja_vue(); // la magie a ses propres suites
                }
                issue
            }
        };
        if let Source::Energie { .. } = source {
            let cout = s.cout();
            let perdue = match issue {
                Issue::Exceptionnelle => cout - cout / 2,
                Issue::Reussite | Issue::EchecCritique => cout,
                Issue::Echec => (cout + 1) / 2,
            };
            let reste = (self.energie_de(qui) - perdue).max(0);
            self.regler_energie(qui, reste);
            if issue == Issue::Exceptionnelle {
                self.informer(format!("Exploit : le sort est plus fort que prévu, et {nom} n'y laisse que {perdue} points d'énergie."));
            }
        }
        if self.combat.is_some() { self.sort_en_combat(qui, s, vise, issue) } else { self.sort_dans_le_monde(qui, s, vise, issue) }
    }

    // --------------------------------------------------------- en combat

    fn sort_en_combat(&mut self, qui: usize, s: &Sort, vise: Vise, issue: Issue) {
        let t = self.theme();
        let utiles: Vec<Charme> = s.effets.iter().filter(|e| self.effet_utile(e)).cloned().collect();
        let mut c = self.combat.take().unwrap();
        let moi = c.actif();
        c.combattants[moi].aide = false;
        let mut effets = vec![];
        if issue.reussie() {
            for e in &utiles {
                let force = e.force + i32::from(issue == Issue::Exceptionnelle);
                let allies = heros_vises(&c, e, vise, moi);
                let ennemis = adversaires_vises(&c, e.cible, vise);
                match e.genre {
                    Ameliorer => {
                        for i in allies {
                            let h = c.combattants[i].heros.unwrap();
                            let avant = Combattant::heros(&t, h, &self.groupe[h]);
                            self.ameliorer(h, e, force, &s.nom);
                            let apres = Combattant::heros(&t, h, &self.groupe[h]);
                            c.combattants[i].reporter(&avant, &apres);
                        }
                    }
                    Blesser => effets.extend(ennemis.into_iter().map(|cible| EffetCombat::Foudroyer { cible, force })),
                    Affaiblir => effets.extend(ennemis.into_iter().map(|cible| EffetCombat::Amoindrir { cible, force })),
                    Desarmer => effets.extend(ennemis.into_iter().map(|cible| EffetCombat::Desarmer { cible, force })),
                    Endormir | Retenir => effets.extend(ennemis.into_iter().map(|cible| EffetCombat::Immobiliser { cible, tours: force })),
                    Effrayer => effets.extend(ennemis.into_iter().map(|cible| if c.combattants[cible].chef { EffetCombat::Amoindrir { cible, force: 2 } } else { EffetCombat::Chasser { cible } })),
                    Soigner | Relever => {
                        for cible in allies {
                            let points = (0..force).map(|_| self.alea.d(6) + 2).sum();
                            effets.push(EffetCombat::Guerir { cible, points });
                        }
                    }
                    EviterDanger => effets.push(EffetCombat::Fuite),
                    Apaiser | Betes => effets.push(EffetCombat::Accord),
                    _ => {}
                }
            }
        }
        if issue == Issue::EchecCritique && regle(R::Suites) == 1 {
            c.combattants[moi].perd_tour = true;
            // Le sort part ailleurs : sur un compagnon s'il devait blesser, sinon sur soi.
            let proches: Vec<usize> = c.camp(true).filter(|i| *i != moi).collect();
            let sur = if s.hostile() && !proches.is_empty() { *self.alea.choisir(&proches) } else { moi };
            let d = self.alea.d(6).min(c.combattants[sur].pv - 1).max(0);
            c.combattants[sur].pv -= d;
            self.noter(GenreEntree::Combat, format!("Désastre : la magie échappe à {} et se retourne contre {} ({d} PV).", self.groupe[qui].nom, if sur == moi { "son maître" } else { &c.combattants[sur].nom }), None);
        }
        // Le résultat est déjà décidé : il ne reste qu'à l'appliquer, et à laisser jouer les autres.
        let mut ev = c.agir_librement(&effets, Issue::Reussite, &mut self.alea);
        ev.extend(c.derouler(&mut self.alea));
        self.suite_combat(c, ev, true);
    }

    pub(crate) fn ameliorer(&mut self, heros: usize, e: &Charme, force: i32, source: &str) {
        let fin = self.minutes + e.duree();
        let t = self.theme();
        let p = &mut self.groupe[heros];
        p.enchanter(CharmeActif { sur: e.sur(), force, fin, source: source.into() });
        let texte = format!("{} : {}.", p.nom, Charme { force, ..e.clone() }.en_mots(&t, true));
        self.informer(texte);
    }

    // ----------------------------------------------------- dans le monde

    fn sort_dans_le_monde(&mut self, qui: usize, s: &Sort, vise: Vise, issue: Issue) {
        if !issue.reussie() {
            if issue == Issue::EchecCritique && regle(R::Suites) == 1 {
                let nom = self.groupe[qui].nom.clone();
                if self.menace.is_some() || self.alea.pourcent(50) || !self.attirer(&nom) {
                    self.informer(format!("Désastre : la magie se retourne contre {nom}."));
                    let d = self.alea.d(6) + 1;
                    self.blesser_hors_combat(qui, d);
                }
            }
            // Rater son sort tout près du danger, c'est se montrer.
            if s.effets.iter().any(|e| self.menace.is_some() && (e.genre.hostile() || matches!(e.genre, EviterDanger | Apaiser | Betes)))
                && let Some(m) = self.menace.take()
            {
                self.engager(m.adversaires, false);
            }
            return;
        }
        for e in s.effets.iter() {
            if !self.effet_utile(e) {
                continue;
            }
            self.appliquer_charme(qui, e, e.force + i32::from(issue == Issue::Exceptionnelle), vise, &s.nom);
            if self.combat.is_some() || self.perdue {
                return;
            }
        }
    }

    /// `force` : déjà renforcée par un exploit.
    fn appliquer_charme(&mut self, qui: usize, e: &Charme, force: i32, vise: Vise, source: &str) {
        let heros: Vec<usize> = match (e.cible, vise) {
            (Cible::Soi, _) => vec![qui],
            (Cible::Allie, Vise::Heros { numero }) => vec![numero],
            (Cible::Allie, _) => vec![qui],
            _ => (0..self.groupe.len()).filter(|i| self.groupe[*i].debout()).collect(),
        };
        let habitant = match vise {
            Vise::Habitant { numero } => Some(numero),
            _ => self.abordables().next().map(|x| x.0),
        };
        match e.genre {
            Ameliorer => heros.into_iter().for_each(|i| self.ameliorer(i, e, force, source)),
            Soigner => {
                for i in heros {
                    let points: i32 = (0..force).map(|_| self.alea.d(6) + 2).sum();
                    let r = self.groupe[i].soigner(points);
                    if r > 0 {
                        self.informer(format!("{} récupère {r} PV.", self.groupe[i].nom));
                    }
                }
            }
            Guerir => {
                for i in heros {
                    let b: Vec<String> = { let p = &mut self.groupe[i]; let n = (force as usize).min(p.blessures.len()); p.blessures.drain(..n).map(|b| b.nom.to_lowercase()).collect() };
                    if !b.is_empty() {
                        self.informer(format!("{} ne souffre plus : {}.", self.groupe[i].nom, b.join(", ")));
                    }
                }
            }
            Endormir | Effrayer => {
                let mut m = self.menace.take().unwrap();
                let n = (force as usize * if e.cible == Cible::Adversaires { 99 } else { 1 }).min(m.adversaires.len());
                let partis: Vec<String> = m.adversaires.drain(..n).map(|a| a.nom).collect();
                let noms = recit::liste(&partis.iter().map(String::as_str).collect::<Vec<_>>());
                self.informer(if e.genre == Endormir { format!("Un sommeil lourd les prend : {noms}.") } else { format!("Ils s'enfuient sans se retourner : {noms}.") });
                if m.adversaires.is_empty() {
                    self.dire("La voie est libre.");
                    self.regler_salle();
                } else {
                    self.menace = Some(m);
                }
            }
            EviterDanger => {
                self.menace = None;
                self.informer("Le danger est écarté : personne ne vous a vus.");
            }
            Apaiser if e.cible != Cible::Habitant => {
                self.menace = None;
                self.informer("Les armes s'abaissent. Les adversaires vous laissent passer.");
                self.regler_salle();
            }
            Betes if self.menace.is_some() => {
                self.menace = None;
                self.informer("Les bêtes vous écoutent, puis s'écartent.");
                self.regler_salle();
            }
            Betes => {
                self.dire("Un oiseau se pose tout près, puis un autre. Ils ont beaucoup vu.");
                self.indice();
            }
            Apaiser | Confiance => {
                if let Some(h) = habitant {
                    let n = if e.genre == Confiance { force } else { 1 };
                    let h = &mut self.monde.habitants[h];
                    h.attitude = (h.attitude + n).min(2);
                    h.rencontre = true;
                    let texte = format!("{} est maintenant {}.", h.nom, recit::attitude(h.attitude, h.genre));
                    self.informer(texte);
                }
            }
            Intention => {
                if let Some(h) = habitant {
                    let x = &mut self.monde.habitants[h];
                    x.rencontre = true;
                    if !x.but_su && !x.but.is_empty() {
                        x.but_su = true;
                        let texte = format!("{} a quelque chose en tête : {}.", x.nom, crate::destin::minuscule(&x.but));
                        self.dire(format!("{texte} Cette pensée-là, personne ne vous l'a dite."));
                        self.apprendre(Some(h), &texte);
                    } else {
                        self.confidence(h);
                    }
                }
            }
            Eclairer => {
                let c = Charme { genre: Ameliorer, sur: Some(Sur::Competence(Competence::Perception)), force, cible: Cible::Groupe, minutes: e.duree() };
                heros.into_iter().for_each(|i| self.ameliorer(i, &c, force.min(3), source));
                self.passages_secrets(true);
            }
            Reveler => {
                if let Some(d) = self.donjon.clone() {
                    self.passages_secrets(false);
                    self.monde.donjons[d.donjon].salles.iter_mut().for_each(|s| s.entrevue = true);
                    self.informer("Le plan du donjon se dessine tout entier dans votre esprit.");
                } else {
                    let c = self.monde.lieux[self.lieu].contree;
                    for _ in 0..force {
                        self.decouvrir_lieu(c);
                    }
                    self.voir(self.lieu, 60);
                }
            }
            Ouvrir => self.ouvrir_librement(),
            Hater => {
                self.vent = true;
                self.informer("Le prochain voyage durera deux fois moins longtemps.");
            }
            Rejoindre => {
                if let Vise::Lieu { numero } = vise {
                    self.donjon = None;
                    self.deplacer(numero);
                    self.appliquer_regles();
                    self.regarder_le_ciel();
                    self.dire(format!("L'air se plie comme une étoffe. Un pas, et vous voici ailleurs : {}.", self.monde.lieux[numero].nom));
                }
            }
            Abriter => {
                let depensee = self.groupe[qui].energie_max() - self.groupe[qui].energie;
                self.dire("Des murs de lumière se dressent autour de vous. La nuit passe, sans un bruit.");
                self.dormir(100);
                // Le repos ne rend pas ce que cet abri a coûté.
                self.groupe[qui].energie = self.groupe[qui].energie.min(self.groupe[qui].energie_max() - depensee.min(4));
            }
            CielClair => {
                self.ciel_clair = self.minutes + 1440;
                self.regarder_le_ciel();
                self.dire(format!("Les nuages s'ouvrent. Jusqu'à demain, il fera beau : {}.", self.meteo));
            }
            Eau => {
                self.eau = self.eau_max();
                self.groupe.iter_mut().filter(|h| h.vivant()).for_each(|h| h.besoins.soif = 0);
                self.informer(format!("Eau : {} gourdes, toutes pleines.", self.eau));
            }
            Vivres => {
                let n = (3 * force).min(self.vivres_max() - self.vivres);
                self.vivres += n;
                self.informer(format!("Vivres : {n} rations de plus, vous en avez {}.", self.vivres));
            }
            Reposer => {
                let gardes: Vec<(usize, i64)> = (0..self.groupe.len()).filter(|i| !heros.contains(i)).map(|i| (i, self.groupe[i].besoins.veille)).collect();
                self.reposer(i64::from(4 * force));
                gardes.into_iter().for_each(|(i, v)| self.groupe[i].besoins.veille = v);
                self.informer("La fatigue s'efface.");
            }
            Affaiblir | Blesser | Desarmer | Retenir | Relever => {}
        }
    }

    /// Ouvre les passages cachés, de la salle ou de tout le donjon.
    fn passages_secrets(&mut self, ici: bool) {
        let Some(dd) = self.donjon.clone() else { return };
        let mut n = 0;
        for p in self.monde.donjons[dd.donjon].passages.iter_mut().filter(|p| p.etat == EtatPassage::Secret && (!ici || p.autre(dd.salle).is_some())) {
            p.etat = EtatPassage::Ouvert;
            n += 1;
        }
        if n > 0 {
            self.informer(if n == 1 { "Un passage secret apparaît.".to_string() } else { format!("{n} passages secrets apparaissent.") });
        }
    }

    // ------------------------------------------------------------- le temps

    /// Ce qui finit avec le temps qui passe.
    pub(crate) fn dissiper_les_charmes(&mut self) {
        let m = self.minutes;
        let finis: Vec<String> = self.groupe.iter_mut().flat_map(|p| { let n = p.nom.clone(); p.dissiper(m).into_iter().map(move |s| format!("{n} ne sent plus l'effet de « {s} ».")) }).collect();
        finis.into_iter().for_each(|t| self.informer(t));
    }
    /// Une nuit rend l'énergie des magiciens et de certains objets.
    pub(crate) fn recharger_la_nuit(&mut self) {
        let part = regle(R::EnergieRetour);
        for p in self.groupe.iter_mut().filter(|p| p.vivant()) {
            let n = (p.energie_max() * part + 99) / 100;
            p.reprendre_energie(n);
            p.porte.iter_mut().filter(|o| o.recharge == Recharge::Nuit).for_each(|o| o.recharger(part));
        }
        self.sac.iter_mut().filter(|o| o.recharge == Recharge::Nuit).for_each(|o| o.recharger(part));
    }
    /// Une partie d'avant la 0.11 : ses magiciens ont droit à leurs premiers sorts.
    pub(crate) fn eveiller_la_magie(&mut self) {
        let t = self.theme();
        for p in &mut self.groupe {
            if p.sorts.is_empty() && p.niveau_nu(Competence::Pouvoir) > 0 {
                p.apprendre_seul(&t);
                p.energie = p.energie_max();
            }
        }
    }

    pub(crate) fn prix_lecon(&self, s: &Sort) -> i32 {
        self.prix(LECONS[usize::from(s.niveau.clamp(1, 5)) - 1])
    }

    // ------------------------------------------------------------- l'écran

    /// Un sort, tel que l'écran le montre à celui qui peut le lancer.
    pub(crate) fn sort_vu(&self, t: &Theme, qui: usize, s: &Sort, source: Source, cher: bool) -> Value {
        let v = self.visees(qui, s, source);
        let raison = match &v {
            _ if cher => "Pas assez d'énergie",
            Err(m) => m,
            Ok(_) => "",
        };
        json!({
            "id": s.id, "nom": s.nom, "niveau": s.niveau, "cout": s.cout(), "description": s.description, "effet": s.en_mots(t),
            "raison": raison, "cibles": if raison.is_empty() { v.unwrap_or_default() } else { vec![] },
        })
    }

    /// Ce que l'écran doit savoir de la magie.
    pub fn vue_magie(&self) -> Value {
        let t = self.theme();
        let agissants = self.agissants();
        let magiciens: Vec<Value> = self
            .groupe
            .iter()
            .enumerate()
            .filter(|(_, p)| p.vivant() && (p.niveau(Competence::Pouvoir) > 0 || !p.sorts.is_empty()))
            .map(|(i, p): (usize, &Personnage)| {
                let energie = self.energie_de(i);
                let sorts: Vec<Value> = p.sorts.iter().filter_map(|s| t.sort(s)).map(|s| self.sort_vu(&t, i, s, Source::Energie { manque: 0 }, energie < s.cout())).collect();
                let libres = p.a_apprendre();
                let fiche = |s: &Sort, prix: Option<i32>| json!({ "id": s.id, "nom": s.nom, "niveau": s.niveau, "cout": s.cout(), "description": s.description, "effet": s.en_mots(&t), "prix": prix });
                let inconnus = || t.sorts.iter().filter(|s| p.peut_apprendre(s) && !s.id.starts_with(INVENTE));
                json!({
                    "numero": i, "nom": p.nom, "energie": energie, "energie_max": p.energie_max(), "peut_agir": agissants.contains(&i) && p.niveau(Competence::Pouvoir) > 0,
                    "sorts": sorts, "a_apprendre": libres,
                    "possibles": if libres > 0 { inconnus().map(|s| fiche(s, None)).collect() } else { vec![] },
                    "lecons": if self.chez_l_enchanteur() && p.debout() { inconnus().map(|s| fiche(s, Some(self.prix_lecon(s)))).collect() } else { vec![] },
                })
            })
            .collect();
        let mut v = json!({ "magiciens": magiciens, "a_garder": self.dernier_sort.as_ref().map(|(q, s)| json!({ "nom": s.nom, "de": self.groupe[*q].nom, "cout": s.cout(), "effet": s.en_mots(&t) })) });
        v.as_object_mut().unwrap().extend(self.vue_objets(&t, &agissants).as_object().cloned().unwrap());
        v
    }

    /// Un lieu où l'on vend et où l'on enseigne la magie.
    pub(crate) fn chez_l_enchanteur(&self) -> bool {
        self.au_calme().is_ok() && self.donjon.is_none() && self.marche.is_none() && self.monde.lieux[self.lieu].genre == GenreLieu::Ville
    }
}

/// Les adversaires que touche un effet, celui qu'on vise d'abord.
fn adversaires_vises(c: &Combat, cible: Cible, vise: Vise) -> Vec<usize> {
    let mut v: Vec<usize> = c.camp(false).collect();
    if let Vise::Adversaire { numero } = vise {
        v.sort_by_key(|i| (*i != numero, *i));
    }
    v.truncate(match cible {
        Cible::DeuxAdversaires => 2,
        Cible::Adversaires => usize::MAX,
        _ => 1,
    });
    v
}

fn heros_vises(c: &Combat, e: &Charme, vise: Vise, moi: usize) -> Vec<usize> {
    let place = |h: usize| c.combattants.iter().position(|x| x.heros == Some(h));
    match (e.cible, vise) {
        (Cible::Groupe, _) => c.camp(true).collect(),
        (Cible::Allie, Vise::Heros { numero }) => place(numero).into_iter().collect(),
        _ => vec![moi],
    }
}
