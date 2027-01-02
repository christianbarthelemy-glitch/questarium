//! Actions libres : le joueur écrit ce qu'il veut. L'IA traduit son texte en un plan
//! (qui, quelle compétence, quels effets) ; le programme fixe la difficulté minimale,
//! lance le dé et applique les effets. Rien n'est refusé : au pire, l'action n'a pas
//! d'effet chiffré et reste dans les souvenirs du monde.
use crate::reglementation::{R, regle};
use crate::combat::{Combat, Combattant, EffetCombat};
use crate::donjon::EtatPassage;
use crate::monde::{EtatQuete, Habitant};
use crate::partie::*;
use crate::recit;
use crate::regles::*;
use crate::theme::GenreLieu;
use crate::{Erreur, Resultat};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreEffet {
    Blesser,
    Etourdir,
    Affaiblir,
    Chasser,
    Proteger,
    Avantage,
    Soigner,
    Fuir,
    Apaiser,
    Facher,
    Information,
    GagnerOr,
    PerdreOr,
    GagnerObjet,
    PerdreObjet,
    GagnerRemede,
    OuvrirPassage,
    DecouvrirLieu,
    Aller,
    Sortir,
    Dormir,
    Combattre,
    Tuer,
    EviterDanger,
}

use GenreEffet::*;

impl GenreEffet {
    /// Effets utilisables, avec ce qu'ils font, tels qu'on les présente à l'IA et au joueur.
    pub const COMBAT: [(GenreEffet, &'static str); 11] = [
        (Blesser, "faire perdre des points de vie à la cible"),
        (Etourdir, "la cible perd son prochain tour"),
        (Affaiblir, "la cible attaque et se défend moins bien (désarmée, aveuglée, gênée)"),
        (Chasser, "la cible quitte le combat (peur, chute, piège)"),
        (Proteger, "la cible, un allié, est plus difficile à toucher"),
        (Avantage, "la prochaine attaque de la cible, un allié, est plus sûre"),
        (Soigner, "rendre des points de vie à un allié"),
        (Fuir, "tout le groupe quitte le combat"),
        (Apaiser, "les adversaires acceptent d'arrêter le combat"),
        (GagnerObjet, "le groupe obtient l'objet nommé dans cible"),
        (PerdreObjet, "le groupe perd ou utilise l'objet nommé dans cible"),
    ];
    pub const MONDE: [(GenreEffet, &'static str); 21] = [
        (Blesser, "blesser un personnage du groupe nommé dans cible"),
        (Avantage, "la prochaine action du groupe sera plus facile"),
        (Soigner, "rendre des points de vie à un personnage du groupe"),
        (Apaiser, "l'habitant nommé dans cible apprécie davantage le groupe"),
        (Facher, "l'habitant nommé dans cible apprécie moins le groupe"),
        (Information, "un habitant ou un indice apprend quelque chose d'utile au groupe"),
        (GagnerOr, "trouver, gagner ou voler de l'argent"),
        (PerdreOr, "payer, donner ou perdre de l'argent"),
        (GagnerObjet, "le groupe obtient l'objet nommé dans cible"),
        (PerdreObjet, "le groupe perd, donne ou utilise l'objet nommé dans cible"),
        (GagnerRemede, "obtenir une potion de soins"),
        (OuvrirPassage, "ouvrir ou découvrir un passage de la salle"),
        (DecouvrirLieu, "un nouveau lieu apparaît sur la carte"),
        (Aller, "le groupe part vers le lieu nommé dans cible"),
        (Sortir, "le groupe ressort du donjon"),
        (Dormir, "le groupe dort jusqu'au matin"),
        (Combattre, "un combat commence contre l'habitant nommé dans cible, ou contre les adversaires présents"),
        (Tuer, "l'habitant nommé dans cible meurt"),
        (EviterDanger, "les adversaires repérés ne remarquent rien ou s'en vont"),
        (Fuir, "le groupe recule d'où il vient"),
        (Chasser, "les adversaires repérés s'enfuient"),
    ];
    /// Poids d'un effet favorable : plus il pèse, plus l'action est difficile.
    fn poids(self, f: Force) -> i32 {
        let f = f as i32;
        match self {
            Blesser | Soigner | GagnerOr => 1 + f,
            Etourdir | Fuir | Apaiser | GagnerRemede | DecouvrirLieu | EviterDanger => 2,
            Affaiblir | Proteger | Avantage | Information => 1,
            Chasser | OuvrirPassage | Tuer => 3,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Force {
    Petite,
    #[default]
    Moyenne,
    Grande,
}
impl Force {
    fn plus(self) -> Force {
        if self == Force::Petite { Force::Moyenne } else { Force::Grande }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effet {
    #[serde(rename = "type")]
    pub genre: GenreEffet,
    #[serde(default)]
    pub cible: String,
    #[serde(default)]
    pub force: Force,
}

/// Ce qu'une action libre va tenter. Sans épreuve ni effet, tout le monde y arrive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub personnage: usize,
    pub competence: Competence,
    #[serde(default)]
    pub epreuve: Option<Epreuve>,
    /// En minutes.
    #[serde(default)]
    pub duree: i64,
    #[serde(default)]
    pub reussite: Vec<Effet>,
    #[serde(default)]
    pub echec: Vec<Effet>,
    /// Ce que le monde retiendra.
    #[serde(default)]
    pub souvenir_reussite: String,
    #[serde(default)]
    pub souvenir_echec: String,
}

const EFFETS_MAX: usize = 3;
pub(crate) const OBJETS_MAX: usize = 40;
const SOUVENIRS_MAX: usize = 300;
/// Or qu'on peut gagner en un jour par des actions libres.
const OR_PAR_JOUR: i32 = 60;

/// Sans accents, sans majuscules : « Maelle » désigne bien « Maëlle ».
pub fn simplifier(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            '’' => '\'',
            c => c,
        })
        .collect()
}

/// Cherche un nom dans une liste : exact d'abord, puis approché.
pub fn trouver<'a>(noms: impl Iterator<Item = (usize, &'a str)>, cible: &str) -> Option<usize> {
    let c = simplifier(cible);
    if c.is_empty() {
        return None;
    }
    let noms: Vec<(usize, String)> = noms.map(|(i, n)| (i, simplifier(n))).collect();
    noms.iter().find(|(_, n)| *n == c).or_else(|| noms.iter().find(|(_, n)| c.len() >= 3 && (n.contains(&c) || c.contains(n.as_str())))).map(|x| x.0)
}

pub(crate) fn court(s: &str, n: usize) -> String {
    s.trim().replace(['\n', '\r'], " ").chars().take(n).collect()
}

/// La difficulté demandée, relevée si les effets voulus sont puissants.
pub fn epreuve_juste(demandee: Option<Epreuve>, effets: &[Effet], reste_facile: bool) -> Option<Epreuve> {
    let poids: i32 = effets.iter().map(|e| e.genre.poids(e.force)).sum();
    let minimum = match poids {
        0 => return demandee,
        1 => Epreuve::Facile,
        _ if reste_facile => Epreuve::Facile,
        2 => Epreuve::Normale,
        3 => Epreuve::Difficile,
        _ => Epreuve::Extreme,
    };
    Some(demandee.filter(|d| d.modificateur() < minimum.modificateur()).unwrap_or(minimum))
}

impl Partie {
    pub(crate) fn libre(&mut self, mut plan: Plan, intention: &str) -> Resultat<()> {
        let intention = court(intention, 1500);
        if intention.is_empty() || self.perdue {
            return Err(Erreur::Regle("Décrivez ce que vous voulez faire.".into()));
        }
        // En combat, c'est au combattant dont c'est le tour d'agir.
        if let Some(c) = &self.combat {
            plan.personnage = c.combattants[c.actif()].heros.unwrap_or(plan.personnage);
        }
        if !self.groupe.get(plan.personnage).is_some_and(|p| p.debout()) {
            return Err(Erreur::Regle("Ce personnage n'est pas en état d'agir.".into()));
        }
        plan.reussite.truncate(EFFETS_MAX);
        plan.echec.truncate(EFFETS_MAX);
        let dite = simplifier(&intention);
        self.noter(GenreEntree::Action, intention, None);
        if self.combat.is_some() {
            self.libre_combat(plan);
        } else {
            let interlocuteur = self.interlocuteur(&dite, &plan);
            self.libre_monde(plan, interlocuteur);
        }
        Ok(())
    }

    pub(crate) fn retenir(&mut self, s: &str) {
        let s = court(s, 240);
        if !s.is_empty() && self.souvenirs.last() != Some(&s) {
            self.souvenirs.push(format!("Jour {} : {s}", self.jour()));
            if self.souvenirs.len() > SOUVENIRS_MAX {
                self.souvenirs.remove(0);
            }
        }
    }

    // --------------------------------------------------------- hors combat

    /// À qui le joueur parle, s'il cherche à apprendre quelque chose et que l'IA l'a oublié.
    fn interlocuteur(&self, texte: &str, plan: &Plan) -> Option<usize> {
        let parle = ["demand", "discut", "parle", "interrog", "question", "renseign", "bavard", "convers", "?"].iter().any(|m| texte.contains(m));
        if !parle || self.menace.is_some() || plan.reussite.iter().any(|e| matches!(e.genre, Information | DecouvrirLieu | Combattre | Tuer | Blesser)) {
            return None;
        }
        let jour = self.jour();
        let nomme = |mot: &str| mot.len() >= 3 && texte.contains(&simplifier(mot));
        let mut v: Vec<(usize, &Habitant)> = self.presents().filter(|(_, h)| h.discute != Some(jour) && h.a_terre != Some(jour)).collect();
        if let Some((i, _)) = v.iter().find(|(_, h)| nomme(&h.nom)).or_else(|| v.iter().find(|(_, h)| nomme(&h.metier))) {
            return Some(*i);
        }
        // Un nom absent ou déjà interrogé : on ne fait pas parler quelqu'un d'autre à sa place.
        if self.monde.habitants.iter().any(|h| nomme(&h.nom)) || v.len() != 1 { None } else { v.pop().map(|x| x.0) }
    }

    fn libre_monde(&mut self, plan: Plan, interlocuteur: Option<usize>) {
        let qui = plan.personnage;
        self.passer(plan.duree.clamp(0, 12 * 60));
        // Achever quelqu'un qui est déjà à terre ne demande pas d'adresse.
        let deja_vaincu = plan.reussite.iter().any(|e| e.genre == Tuer && self.habitant_ici(&e.cible).is_some_and(|h| self.monde.habitants[h].a_terre == Some(self.jour())));
        let epreuve = epreuve_juste(plan.epreuve, &plan.reussite, deja_vaincu);
        let issue = match epreuve {
            None => Issue::Reussite,
            Some(e) => {
                let mut m = e.modificateur();
                if plan.competence == Competence::Pouvoir {
                    let p = &mut self.groupe[qui];
                    if p.energie > 1 { p.energie -= 2 } else { m -= 20 }
                }
                self.essayer(qui, plan.competence, m, recit::action_libre)
            }
        };
        let reussie = issue.reussie();
        self.retenir(if reussie { &plan.souvenir_reussite } else { &plan.souvenir_echec });
        for e in if reussie { &plan.reussite } else { &plan.echec } {
            let force = if matches!(issue, Issue::Exceptionnelle | Issue::EchecCritique) { e.force.plus() } else { e.force };
            self.effet_monde(qui, e, force, reussie);
            if self.combat.is_some() || self.perdue {
                return;
            }
        }
        // Un habitant qui veut bien répondre apprend toujours quelque chose au groupe.
        if let Some(h) = interlocuteur.filter(|h| reussie && self.monde.habitants[*h].attitude > -2 && self.presents().any(|x| x.0 == *h)) {
            self.monde.habitants[h].discute = Some(self.jour());
            self.monde.habitants[h].rencontre = true;
            self.confidence(h);
        }
        if !reussie {
            if let Some(m) = self.menace.take() {
                self.engager(m.adversaires, false);
            } else if let Some(h) = plan.reussite.iter().find(|e| e.genre == Tuer).and_then(|e| self.habitant_ici(&e.cible)) {
                self.combattre_habitant(h, false);
            } else if issue == Issue::Echec && plan.echec.is_empty() {
                self.complication(qui);
            }
        }
    }

    /// Les habitants avec qui le groupe peut parler ; dans un donjon, seulement ceux qui l'accompagnent.
    pub fn presents(&self) -> impl Iterator<Item = (usize, &Habitant)> {
        self.monde.habitants_de(self.lieu).filter(|(_, h)| ((self.donjon.is_none() && self.marche.is_none()) || h.suit) && h.absent != Some(self.jour()))
            .filter(|(i, _)| self.occupation(*i).is_none())
    }

    pub(crate) fn habitant_ici(&self, cible: &str) -> Option<usize> {
        trouver(self.presents().map(|(i, h)| (i, h.nom.as_str())), cible).or_else(|| trouver(self.presents().map(|(i, h)| (i, h.metier.as_str())), cible))
    }
    fn heros_nomme(&self, cible: &str) -> Option<usize> {
        trouver(self.groupe.iter().enumerate().filter(|(_, p)| p.vivant()).map(|(i, p)| (i, p.nom.as_str())), cible)
    }

    fn effet_monde(&mut self, qui: usize, e: &Effet, force: Force, reussie: bool) {
        let f = force as i32;
        match e.genre {
            Blesser => {
                if let Some(h) = self.habitant_ici(&e.cible) {
                    self.combattre_habitant(h, reussie);
                } else if self.menace.is_some() {
                    let m = self.menace.take().unwrap();
                    self.engager(m.adversaires, reussie);
                } else {
                    let v = self.heros_nomme(&e.cible).unwrap_or(qui);
                    let d = self.alea.d(4) + 3 * f;
                    self.blesser_hors_combat(v, d);
                }
            }
            Combattre => {
                if let Some(m) = self.menace.take() {
                    self.engager(m.adversaires, reussie);
                } else if let Some(h) = self.habitant_ici(&e.cible) {
                    self.combattre_habitant(h, reussie);
                } else if self.donjon.is_none() {
                    let l = &self.monde.lieux[self.lieu];
                    let milieu = if l.milieu.is_empty() { "route".to_string() } else { l.milieu.clone() };
                    let a = self.rencontrer(&milieu, false);
                    self.engager(a, false);
                }
            }
            Avantage | Proteger => {
                self.avantage = true;
                self.informer("La prochaine action risquée sera plus facile (+20 %).");
            }
            Soigner => {
                let c = self.heros_nomme(&e.cible).unwrap_or(qui);
                let nom = self.groupe[c].nom.clone();
                if self.soignes[c] == Some(self.jour()) {
                    self.informer(format!("{nom} a déjà reçu des soins aujourd'hui."));
                } else if self.groupe[c].pv < self.groupe[c].pv_max() {
                    self.soignes[c] = Some(self.jour());
                    let pv = self.alea.d(6) + 3 * f + 1;
                    let r = self.groupe[c].soigner(pv);
                    self.informer(format!("{nom} récupère {r} PV."));
                }
            }
            Apaiser | Facher => {
                let sens = if e.genre == Apaiser { 1 } else { -1 };
                if let Some(h) = self.habitant_ici(&e.cible) {
                    let h = &mut self.monde.habitants[h];
                    let avant = h.attitude;
                    h.attitude = (h.attitude + sens * if force == Force::Grande { 2 } else { 1 }).clamp(-2, 2);
                    h.rencontre = true;
                    if h.attitude != avant {
                        let texte = format!("{} est maintenant {}.", h.nom, recit::attitude(h.attitude, h.genre));
                        self.informer(texte);
                    }
                } else if sens > 0 && self.menace.take().is_some() {
                    self.informer("Les adversaires vous laissent passer.");
                    self.regler_salle();
                }
            }
            Information => match self.habitant_ici(&e.cible) {
                Some(h) if self.monde.habitants[h].discute != Some(self.jour()) => {
                    self.monde.habitants[h].discute = Some(self.jour());
                    self.monde.habitants[h].rencontre = true;
                    self.confidence(h);
                }
                Some(h) => {
                    let n = self.monde.habitants[h].nom.clone();
                    self.informer(format!("{n} n'a rien de plus à apprendre au groupe aujourd'hui."));
                }
                None => self.indice(),
            },
            GagnerOr => {
                let jour = self.jour();
                if self.or_libre.0 != jour {
                    self.or_libre = (jour, 0);
                }
                let n = [self.alea.entre(2, 8), self.alea.entre(8, 20), self.alea.entre(20, 40)][f as usize].min(OR_PAR_JOUR - self.or_libre.1);
                if n > 0 {
                    self.or_libre.1 += n;
                    self.or += n;
                    let m = self.theme().monnaie;
                    self.informer(format!("Le groupe gagne {n} {m}."));
                } else {
                    self.informer("Il n'y a plus rien à gagner de cette façon aujourd'hui.");
                }
            }
            PerdreOr => {
                let n = [5, 15, 40][f as usize].min(self.or);
                if n > 0 {
                    self.or -= n;
                    let m = self.theme().monnaie;
                    self.informer(format!("Le groupe perd {n} {m}."));
                }
            }
            GagnerObjet | PerdreObjet => self.objet(e),
            GagnerRemede => {
                let jour = self.jour();
                if self.or_libre.0 != jour {
                    self.or_libre = (jour, 0);
                }
                if self.or_libre.1 + 20 <= OR_PAR_JOUR {
                    self.or_libre.1 += 20;
                    self.remedes += 1;
                    let r = self.theme().remede;
                    self.informer(format!("Obtenu : {r} (vous en avez {}).", self.remedes));
                }
            }
            OuvrirPassage => self.ouvrir_librement(),
            DecouvrirLieu => {
                let c = self.monde.lieux[self.lieu].contree;
                if !self.decouvrir_lieu(c) {
                    self.informer("Tous les lieux de cette contrée sont déjà sur votre carte.");
                }
            }
            Aller => self.aller_librement(&e.cible),
            Sortir => self.sortir_librement(),
            Dormir => {
                self.sortir_librement();
                if self.menace.is_none() {
                    let p = regle(R::ReposDehors);
                    self.dormir(p);
                }
            }
            Tuer => {
                if let Some(h) = self.habitant_ici(&e.cible) {
                    self.mourir_habitant(h);
                }
            }
            EviterDanger | Chasser => {
                if self.menace.take().is_some() {
                    self.informer("Le danger est écarté.");
                    if e.genre == Chasser {
                        self.regler_salle();
                    }
                }
            }
            Fuir => self.reculer(),
            Etourdir | Affaiblir => {
                self.avantage = true;
            }
        }
    }

    fn objet(&mut self, e: &Effet) {
        let nom = court(&e.cible, 60);
        if nom.is_empty() {
            return;
        }
        let deja = trouver(self.objets.iter().enumerate().map(|(i, o)| (i, o.as_str())), &nom);
        if e.genre == GagnerObjet {
            if self.objets.len() < OBJETS_MAX {
                self.informer(format!("Objet obtenu : {nom}."));
                self.objets.push(nom);
            }
        } else if let Some(i) = deja {
            let o = self.objets.remove(i);
            self.informer(format!("Objet perdu ou utilisé : {o}."));
        }
    }

    pub(crate) fn indice(&mut self) {
        if let Some(dd) = self.donjon.clone() {
            let d = &self.monde.donjons[dd.donjon];
            let texte = if d.passages.iter().any(|p| p.autre(dd.salle).is_some() && p.etat == EtatPassage::Secret) {
                "Un courant d'air passe entre deux pierres : il y a un passage caché dans cette salle."
            } else if !d.cle_trouvee && d.passages.iter().any(|p| p.etat == EtatPassage::Verrouille) {
                "Des traces récentes le montrent : quelqu'un garde une clé ici, dans une autre salle."
            } else {
                "Rien d'anormal ici : le danger, s'il existe, est plus loin."
            };
            self.apprendre(None, texte);
            self.dire(texte);
        } else {
            let c = self.monde.lieux[self.lieu].contree;
            if !self.decouvrir_lieu(c) {
                self.dire("Les traces confirment ce que vous savez déjà de cette contrée.");
            }
        }
    }

    pub(crate) fn ouvrir_librement(&mut self) {
        let Some(dd) = self.donjon.clone() else { return };
        let ouvre = {
            let d = &mut self.monde.donjons[dd.donjon];
            let p = d
                .passages
                .iter_mut()
                .filter(|p| p.autre(dd.salle).is_some() && p.etat != EtatPassage::Ouvert)
                .min_by_key(|p| p.etat == EtatPassage::Secret);
            p.map(|p| {
                p.etat = EtatPassage::Ouvert;
                p.autre(dd.salle).unwrap()
            })
        };
        match ouvre {
            Some(s) => self.informer(format!("Le passage vers la salle {} est ouvert.", s + 1)),
            None => self.informer("Tous les passages de cette salle sont déjà ouverts."),
        }
    }

    /// Recule, face à une menace comme dans un donjon.
    fn reculer(&mut self) {
        let origine = self.menace.take().and_then(|m| m.origine);
        if let Some(dd) = &mut self.donjon {
            dd.salle = dd.precedente;
        } else if let Some(o) = origine {
            self.deplacer(o);
            self.passer(60);
        }
    }

    /// Le groupe connaît le chemin parcouru : il peut toujours revenir sur ses pas.
    fn sortir_librement(&mut self) {
        if self.donjon.is_some() && self.menace.is_none() {
            self.passer(30);
            self.donjon = None;
            self.dire("Vous revenez sur vos pas jusqu'à l'air libre.");
        }
    }

    fn aller_librement(&mut self, cible: &str) {
        self.sortir_librement();
        if self.menace.is_some() {
            return;
        }
        let connus = self.monde.lieux.iter().enumerate().filter(|(_, l)| l.connu).map(|(i, l)| (i, l.nom.as_str()));
        let Some(but) = trouver(connus, cible) else {
            self.informer("Personne ne sait encore où c'est. Demander son chemin ou suivre une piste peut aider.");
            return;
        };
        if self.etapes_vers(but)[self.lieu].is_none() {
            self.informer(format!("Aucun chemin connu ne mène encore à ce lieu : {}. Il faut suivre une piste.", self.monde.lieux[but].nom));
            return;
        }
        self.aller_par_etapes(but);
    }

    /// Le plus court chemin vers `but` par les routes dont on connaît les deux bouts : pour chaque
    /// lieu d'où l'on peut y aller, l'étape suivante, ses heures, et les heures en tout.
    pub(crate) fn etapes_vers(&self, but: usize) -> Vec<Option<(usize, i64, i64)>> {
        let mut v: Vec<Option<(usize, i64, i64)>> = vec![None; self.monde.lieux.len()];
        v[but] = Some((but, 0, 0));
        let mut a_voir = vec![but];
        while let Some(k) = (0..a_voir.len()).min_by_key(|k| v[a_voir[*k]].map(|e| e.2)) {
            let l = a_voir.swap_remove(k);
            let total = v[l].unwrap().2;
            for (_, w, r) in self.monde.routes_de(l) {
                let (a, b) = (&self.monde.lieux[l], &self.monde.lieux[w]);
                if a.connu && b.connu && (a.visite || b.visite) && v[w].is_none_or(|e| total + r.heures < e.2) {
                    v[w] = Some((l, r.heures, total + r.heures));
                    if !a_voir.contains(&w) {
                        a_voir.push(w);
                    }
                }
            }
        }
        v
    }
    pub(crate) fn premiere_etape(&self, but: usize) -> usize {
        self.etapes_vers(but)[self.lieu].map_or(but, |e| e.0)
    }
    /// Ce que durera vraiment le voyage : chaque étape compte avec la saison et l'allure.
    pub(crate) fn duree_des_etapes(&self, but: usize) -> i64 {
        let v = self.etapes_vers(but);
        let (mut l, mut heures) = (self.lieu, 0);
        while let Some((suivant, h, _)) = v[l].filter(|_| l != but) {
            heures += self.duree(h);
            l = suivant;
        }
        heures
    }

    /// D'étape en étape, jusqu'au but ou jusqu'à ce que quelque chose arrête le groupe.
    pub(crate) fn aller_par_etapes(&mut self, but: usize) {
        let vent = self.vent;
        while self.lieu != but && self.menace.is_none() && self.combat.is_none() && !self.perdue {
            let Some((vers, heures, _)) = self.etapes_vers(but)[self.lieu] else { return };
            self.vent = vent; // il souffle jusqu'au bout
            self.voyager(vers, heures);
            if self.lieu != vers {
                break; // ramenés ailleurs après une défaite
            }
        }
    }

    pub(crate) fn mourir_habitant(&mut self, h: usize) {
        let nom = self.monde.habitants[h].nom.clone();
        self.monde.habitants[h].mort = true;
        self.monde.habitants[h].suit = false;
        self.informer(format!("Mort : {nom}."));
        self.retenir(&format!("Le groupe a tué {nom}, {}.", self.monde.habitants[h].metier.clone()));
        self.perdre_quetes(h);
        self.faveur(h, -2);
        self.changer_renom(-2);
        self.scandale();
    }

    /// Celui qui proposait ces quêtes n'est plus.
    pub(crate) fn perdre_quetes(&mut self, donneur: usize) {
        for q in self.monde.quetes.iter_mut().filter(|q| q.donneur == donneur && q.etat != EtatQuete::Rendue) {
            q.etat = EtatQuete::Perdue;
        }
    }

    /// Tout le monde ici a vu, ou l'apprendra vite.
    fn scandale(&mut self) {
        self.changer_renom(-2);
        let lieu = self.lieu;
        for x in self.monde.habitants.iter_mut().filter(|x| x.lieu == lieu && !x.mort && x.recrute.is_none()) {
            x.attitude = -2;
            x.retenir("J'ai vu le groupe s'en prendre à l'un des nôtres.");
        }
    }

    /// Un habitant se défend, aidé par la garde s'il y en a une.
    pub(crate) fn combattre_habitant(&mut self, h: usize, surprise: bool) {
        let habitant = self.monde.habitants[h].clone();
        let gardes = match self.monde.lieux[self.lieu].genre {
            _ if self.marche.is_some() => 0,
            GenreLieu::Ville => 2,
            GenreLieu::Village => 1,
            _ => 0,
        };
        let mut a = vec![Combattant::habitant(&habitant)];
        a.extend((1..=gardes).map(|i| Combattant::garde(&if gardes == 1 { "Garde".to_string() } else { format!("Garde {i}") }, 16, 52)));
        self.combat_habitant = Some(h);
        self.engager(a, surprise);
    }

    pub(crate) fn suites_habitant(&mut self, c: &Combat, vaincu: bool) {
        let Some(h) = self.combat_habitant.take() else { return };
        let nom = self.monde.habitants[h].nom.clone();
        let a_terre = vaincu && c.combattants.iter().any(|x| x.nom == nom && x.pv == 0);
        if a_terre {
            self.monde.habitants[h].a_terre = Some(self.jour());
            self.informer(format!("{nom} est à terre, sans connaissance."));
        }
        let suite = if a_terre { " et l'a laissé à terre" } else { "" };
        if std::mem::take(&mut self.agresse) {
            self.retenir(&format!("{nom} a attaqué le groupe, qui s'est défendu{suite}."));
        } else {
            self.retenir(&format!("Le groupe s'est battu contre {nom}{suite}."));
            self.scandale();
        }
    }

    // ------------------------------------------------------------- combat

    fn libre_combat(&mut self, plan: Plan) {
        let mut c = self.combat.take().unwrap();
        let moi = c.actif();
        let qui = plan.personnage;
        let nommer = |c: &Combat, cible: &str, heros: bool| {
            trouver(c.combattants.iter().enumerate().filter(|(_, x)| (x.heros.is_some() == heros) && if heros { true } else { x.actif() }).map(|(i, x)| (i, x.nom.as_str())), cible)
        };
        // Traduit les effets écrits en effets de combat ; un ennemi mal nommé devient le premier debout.
        let traduire = |c: &Combat, e: &Effet, force: Force, pour: bool| -> Option<EffetCombat> {
            let ennemi = || nommer(c, &e.cible, false).or_else(|| c.camp(false).next());
            let allie = || nommer(c, &e.cible, true).unwrap_or(moi);
            Some(match e.genre {
                Blesser if !pour => EffetCombat::Blesser { cible: allie(), force: force as i32 },
                Blesser | Combattre | Tuer => match nommer(c, &e.cible, false) {
                    Some(x) => EffetCombat::Blesser { cible: x, force: force as i32 },
                    // Le joueur a le droit de s'en prendre à son propre camp.
                    None => EffetCombat::Blesser { cible: nommer(c, &e.cible, true).or_else(ennemi)?, force: force as i32 },
                },
                Etourdir => EffetCombat::Etourdir { cible: if pour { ennemi()? } else { allie() } },
                Affaiblir => EffetCombat::Affaiblir { cible: if pour { ennemi()? } else { allie() } },
                Chasser if pour => EffetCombat::Chasser { cible: ennemi()? },
                Proteger if pour => EffetCombat::Proteger { cible: allie() },
                Avantage if pour => EffetCombat::Avantage { cible: allie() },
                Soigner if pour => EffetCombat::Soigner { cible: allie(), force: force as i32 },
                Fuir | Sortir | EviterDanger | Aller if pour => EffetCombat::Fuite,
                Apaiser if pour => EffetCombat::Accord,
                _ => return None,
            })
        };
        let mut epreuve = epreuve_juste(plan.epreuve, &plan.reussite, false);
        // Un chef ne se laisse ni chasser ni raisonner comme les autres.
        if plan.reussite.iter().any(|e| {
            matches!(e.genre, Chasser | Etourdir) && nommer(&c, &e.cible, false).is_some_and(|i| c.combattants[i].chef) || e.genre == Apaiser && c.camp(false).any(|i| c.combattants[i].chef || !c.combattants[i].parle)
        }) {
            epreuve = Some(if epreuve == Some(Epreuve::Normale) { Epreuve::Difficile } else { Epreuve::Extreme });
        }
        let Some(epreuve) = epreuve else {
            // Une parole, un geste sans conséquence chiffrée : le tour n'est pas perdu.
            self.retenir(&plan.souvenir_reussite);
            for e in plan.reussite.iter().filter(|e| matches!(e.genre, GagnerObjet | PerdreObjet)) {
                self.objet(e);
            }
            self.combat = Some(c);
            return;
        };
        let mut m = epreuve.modificateur() + regle(R::BonusActions);
        if plan.competence == Competence::Pouvoir {
            if c.combattants[moi].energie > 1 { c.combattants[moi].energie -= 2 } else { m -= 20 }
        }
        if std::mem::take(&mut c.combattants[moi].aide) {
            m += 20;
        }
        // La défense compte dès qu'un adversaire est visé.
        m -= plan
            .reussite
            .iter()
            .filter(|e| matches!(e.genre, Blesser | Etourdir | Affaiblir))
            .filter_map(|e| nommer(&c, &e.cible, false).map(|i| c.combattants[i].defense))
            .max()
            .unwrap_or(0);
        let t = self.theme();
        let nom = self.groupe[qui].nom.clone();
        let tirage = tirer(&mut self.alea, &nom, t.competence(plan.competence), self.groupe[qui].chance(plan.competence, m));
        let issue = tirage.issue;
        self.groupe[qui].marquer(plan.competence, issue);
        self.noter(GenreEntree::Combat, recit::action_libre(&nom, issue), Some(tirage));
        self.retenir(if issue.reussie() { &plan.souvenir_reussite } else { &plan.souvenir_echec });
        let liste = if issue.reussie() { &plan.reussite } else { &plan.echec };
        let effets: Vec<EffetCombat> = liste.iter().filter_map(|e| traduire(&c, e, if matches!(issue, Issue::Exceptionnelle | Issue::EchecCritique) { e.force.plus() } else { e.force }, issue.reussie())).collect();
        for e in liste.iter().filter(|e| matches!(e.genre, GagnerObjet | PerdreObjet)) {
            self.objet(e);
        }
        let mut ev = c.agir_librement(&effets, issue, &mut self.alea);
        ev.extend(c.derouler(&mut self.alea));
        self.suite_combat(c, ev, true);
    }
}
