//! Ce que changent les exploits et les désastres. Une réussite ou un échec exceptionnel laisse
//! toujours une trace dans la partie : une blessure, un lieu trouvé, une réputation, un avantage.
use crate::hasard::Alea;
use crate::monde::EtatQuete;
use crate::partie::Partie;
use crate::reglementation::{R, regle};
use crate::regles::{Competence, Issue};
use crate::theme::GenreLieu;
use Competence::*;

/// Ce qu'un coup d'élan, ou un moral brisé, change à la prochaine action risquée.
const ELAN: i32 = 20;

impl Partie {
    /// Ce que le dernier exploit ou le dernier désastre change à la prochaine action risquée.
    pub fn elan(&self) -> i32 {
        ELAN * (i32::from(self.avantage) - i32::from(self.desavantage))
    }
    pub(crate) fn prendre_elan(&mut self) -> i32 {
        let e = self.elan();
        (self.avantage, self.desavantage) = (false, false);
        e
    }

    /// L'action a déjà eu une conséquence aussi forte : inutile d'en chercher une autre.
    pub(crate) fn suite_deja_vue(&mut self) {
        self.suites.pop();
    }

    /// À la fin de chaque action du joueur.
    pub(crate) fn appliquer_suites(&mut self) {
        for (qui, c, issue) in std::mem::take(&mut self.suites) {
            if regle(R::Suites) == 0 || self.perdue || !self.groupe.get(qui).is_some_and(|p| p.vivant()) {
                continue;
            }
            if issue == Issue::Exceptionnelle { self.exploit(qui, c) } else { self.desastre(qui, c) }
        }
    }

    /// Peut-on se faire un nom ici ?
    fn en_public(&self) -> bool {
        self.donjon.is_none() && self.habite()
    }

    fn exploit(&mut self, qui: usize, c: Competence) {
        let nom = self.groupe[qui].nom.clone();
        let fait = match c {
            Perception | Survie | Savoir => self.exploit_du_regard(&nom),
            Discretion | Artisanat => {
                self.informer(format!("Exploit : {nom} n'en revient pas les mains vides."));
                self.gagner_or(10, 25);
                true
            }
            Athletisme | Esquive | CombatRapproche | CombatDistance => {
                let pv = self.alea.d(6) + 2;
                let rendus = self.groupe[qui].soigner(pv);
                if rendus > 0 {
                    self.informer(format!("Exploit : {nom} se sent capable de tout, et récupère {rendus} PV."));
                }
                rendus > 0
            }
            Soins => {
                let blesses: Vec<usize> = (0..self.groupe.len()).filter(|i| self.groupe[*i].vivant() && !self.groupe[*i].blessures.is_empty()).collect();
                if !blesses.is_empty() {
                    self.informer(format!("Exploit : {nom} s'occupe aussi des blessures anciennes, qui guériront deux jours plus tôt."));
                    let jour = self.jour();
                    blesses.iter().for_each(|i| self.guerir(*i, 2, jour));
                }
                !blesses.is_empty()
            }
            Persuasion | Intimidation | Tromperie | Commandement if self.en_public() => {
                self.changer_renom(1);
                self.informer(format!("Exploit : on parle de {nom} dans toute la contrée. Votre réputation grandit."));
                true
            }
            Persuasion | Intimidation | Tromperie | Commandement => self.rapprocher(qui, 1),
            Pouvoir => {
                let p = &mut self.groupe[qui];
                let avant = p.energie;
                p.energie = (p.energie + 2).min(p.energie_max());
                let n = p.energie - avant;
                if n > 0 {
                    self.informer(format!("Exploit : la magie revient vers {nom}, qui retrouve {n} point{} d'énergie.", if n > 1 { "s" } else { "" }));
                }
                false // et l'élan en plus
            }
        };
        if !fait {
            self.avantage = true;
            self.informer(format!("Exploit : {nom} entraîne tout le groupe. La prochaine action risquée sera plus facile (+{ELAN} %)."));
        }
    }

    /// Bien voir, c'est trouver : un passage, un lieu, une piste vers quelqu'un qui a besoin d'aide.
    fn exploit_du_regard(&mut self, nom: &str) -> bool {
        if self.donjon.is_some() {
            self.informer(format!("Exploit : {nom} remarque ce que tout le monde avait manqué."));
            self.gagner_or(8, 20);
            return true;
        }
        let contree = self.monde.lieux[self.lieu].contree;
        if self.decouvrir_lieu(contree) {
            self.informer(format!("Exploit : c'est {nom} qui l'a repéré."));
            return true;
        }
        let cachee = self.monde.quetes.iter().filter(|q| q.etat == EtatQuete::Cachee).map(|q| &self.monde.habitants[q.donneur]).find(|h| !h.mort && h.recrute.is_none() && self.monde.lieux[h.lieu].contree == contree);
        if let Some(texte) = cachee.map(|h| format!("{}, {}, aurait besoin d'aide : {}.", h.nom, h.metier, self.monde.lieux[h.lieu].nom))
            && self.apprendre(None, &texte)
        {
            self.informer(format!("Exploit : {nom} relève une piste. {texte}"));
            return true;
        }
        false
    }

    /// Un lien se noue ou s'abîme avec un compagnon. Faux si l'on est seul.
    fn rapprocher(&mut self, qui: usize, n: i32) -> bool {
        let autres: Vec<usize> = (0..self.groupe.len()).filter(|i| *i != qui && self.groupe[*i].debout()).collect();
        if autres.is_empty() {
            return false;
        }
        let a = *self.alea.choisir(&autres);
        let (x, y) = (self.groupe[qui].nom.clone(), self.groupe[a].nom.clone());
        self.informer(if n > 0 { format!("Exploit : {y} regarde {x} autrement. Leur lien se renforce.") } else { format!("Désastre : {y} en veut à {x}. Leur lien en souffre.") });
        self.lier(qui, a, n);
        true
    }

    fn desastre(&mut self, qui: usize, c: Competence) {
        let nom = self.groupe[qui].nom.clone();
        let fait = match c {
            Athletisme | Esquive | CombatRapproche | CombatDistance => self.accident(qui, c),
            Perception | Survie | Savoir => {
                if self.vivres > 2 && regle(R::Vivres) > 0 && self.alea.pourcent(50) {
                    let n = self.alea.entre(2, 5).min(self.vivres);
                    self.vivres -= n;
                    self.informer(format!("Désastre : {nom} mène le groupe dans un mauvais pas, et {n} rations sont perdues."));
                    true
                } else {
                    self.attirer(&nom) || self.accident(qui, c)
                }
            }
            Discretion | Artisanat if self.en_public() => {
                let n = self.alea.entre(8, 20).min(self.or);
                self.or -= n;
                self.changer_renom(-1);
                let amende = if n > 0 { format!(" Il faut payer {n} {} pour se faire oublier, et", self.theme().monnaie) } else { String::new() };
                self.informer(format!("Désastre : {nom} est pris sur le fait.{amende} votre réputation en souffre.").replace("fait. votre", "fait. Votre"));
                true
            }
            Discretion | Artisanat => self.attirer(&nom) || self.accident(qui, c),
            Soins if self.remedes > 0 => {
                self.remedes -= 1;
                let r = self.theme().remede;
                self.informer(format!("Désastre : {nom} renverse une fiole. Perdu : {r} (il vous en reste {}).", self.remedes));
                true
            }
            Persuasion | Intimidation | Tromperie | Commandement if self.en_public() => {
                self.changer_renom(-1);
                self.informer(format!("Désastre : tout le monde a entendu {nom}. Votre réputation en souffre."));
                true
            }
            Persuasion | Intimidation | Tromperie | Commandement => self.rapprocher(qui, -1),
            Pouvoir => {
                let p = &mut self.groupe[qui];
                let perdu = std::mem::take(&mut p.energie);
                self.informer(format!("Désastre : la magie se retourne contre {nom}{}.", if perdu > 0 { ", et toute son énergie s'échappe" } else { "" }));
                let d = self.alea.d(6) + 1;
                self.blesser_hors_combat(qui, d);
                true
            }
            Soins => false,
        };
        if !fait {
            (self.avantage, self.desavantage) = (false, true);
            self.informer(format!("Désastre : {nom} doute, et le groupe aussi. La prochaine action risquée sera plus difficile (−{ELAN} %)."));
        }
    }

    /// Une vraie blessure, qui dure ; sinon des points de vie en moins.
    fn accident(&mut self, qui: usize, c: Competence) -> bool {
        let avant = self.groupe[qui].blessures.clone();
        self.informer(format!("Désastre : {} se fait mal.", self.groupe[qui].nom));
        self.se_blesser(qui, false, Some(c.carac()));
        if self.groupe[qui].blessures == avant {
            self.se_blesser(qui, false, None);
        }
        if self.groupe[qui].blessures == avant {
            let d = self.alea.d(6) + 2;
            self.blesser_hors_combat(qui, d);
        }
        true
    }

    /// Le bruit attire du monde, loin des maisons et quand rien d'autre ne menace.
    pub(crate) fn attirer(&mut self, nom: &str) -> bool {
        let sauvage = self.donjon.is_some() || self.marche.is_some() || matches!(self.monde.lieux[self.lieu].genre, GenreLieu::Sauvage | GenreLieu::Donjon);
        if !sauvage || self.combat.is_some() || self.menace.is_some() || !self.groupe.iter().any(|p| p.debout()) {
            return false;
        }
        let milieu = match &self.donjon {
            Some(d) => self.monde.donjons[d.donjon].forme.milieu().to_string(),
            None => self.milieu_ici(),
        };
        self.informer(format!("Désastre : {nom} fait assez de bruit pour réveiller tout le voisinage."));
        let a = self.rencontrer(&milieu, false);
        self.menacer(a, None, "Attiré par le bruit");
        true
    }
}

impl crate::combat::Combat {
    /// Ce qu'un coup exceptionnel change au reste du combat, pour un héros comme pour un adversaire.
    pub(crate) fn suite(&mut self, par: usize, cible: Option<usize>, issue: Issue, alea: &mut Alea) -> Option<String> {
        if regle(R::Suites) == 0 {
            return None;
        }
        let nom = self.combattants[par].nom.clone();
        let heros = self.combattants[par].heros.is_some();
        let proches: Vec<usize> = self.camp(heros).filter(|i| *i != par).collect();
        match issue {
            Issue::Exceptionnelle => {
                let Some(c) = cible.filter(|c| self.combattants[*c].actif() && self.combattants[*c].heros.is_some() != heros) else {
                    // La cible est tombée : l'élan passe à un compagnon.
                    let a = if proches.is_empty() { par } else { *alea.choisir(&proches) };
                    self.combattants[a].aide = true;
                    return Some(format!("L'élan gagne {} : sa prochaine attaque sera plus sûre.", self.combattants[a].nom));
                };
                let x = &mut self.combattants[c];
                Some(match alea.d(3) {
                    // Un chef ne perd pas ses moyens.
                    1 if !x.chef => {
                        x.perd_tour = true;
                        format!("Sous le choc, {} va perdre son prochain tour.", x.nom)
                    }
                    2 if x.armure > 0 => {
                        x.armure -= 1;
                        format!("La protection de {} est fendue : elle arrête moins bien les coups.", x.nom)
                    }
                    _ => {
                        x.attaque -= 12;
                        x.defense = (x.defense - 5).max(0);
                        format!("La garde de {} est brisée : ce sera plus facile jusqu'à la fin du combat.", x.nom)
                    }
                })
            }
            Issue::EchecCritique => Some(match alea.d(3) {
                1 => {
                    self.combattants[par].attaque -= 10;
                    format!("Quelque chose s'est faussé : {nom} touchera moins bien jusqu'à la fin du combat.")
                }
                2 if !proches.is_empty() => {
                    let a = *alea.choisir(&proches);
                    let d = alea.d(4);
                    let x = &mut self.combattants[a];
                    let d = d.min(x.pv - 1);
                    x.pv -= d;
                    if d > 0 { format!("Le coup perdu de {nom} atteint {} : {d} PV en moins.", x.nom) } else { format!("Le coup perdu de {nom} frôle {}.", x.nom) }
                }
                _ => {
                    let x = &mut self.combattants[par];
                    x.defense = (x.defense - 6).max(0);
                    format!("{nom} se découvre, et sera plus facile à toucher jusqu'à la fin du combat.")
                }
            }),
            _ => None,
        }
    }
}
