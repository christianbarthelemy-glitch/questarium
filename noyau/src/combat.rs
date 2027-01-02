//! Combat au tour par tour, sans carte : le même code sert à jouer et à simuler.
use crate::reglementation::{R, regle};
use crate::charme::{Atout, Charme, GenreCharme, Sur, degats};
use crate::hasard::Alea;
use crate::personnage::Personnage;
use crate::regles::*;
use crate::theme::{Theme, TypeAdversaire};
use crate::{Erreur, Resultat};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Combattant {
    pub nom: String,
    /// Place dans le groupe, pour un héros.
    pub heros: Option<usize>,
    pub pv: i32,
    pub pv_max: i32,
    pub initiative: i32,
    pub attaque: i32,
    pub defense: i32,
    pub de: i32,
    pub bonus: i32,
    pub armure: i32,
    pub competence: Option<Competence>,
    /// Chances des autres actions (héros seulement).
    pub pouvoir: i32,
    pub energie: i32,
    pub soins: i32,
    pub niveau_soins: i32,
    pub fuite: i32,
    pub parole: i32,
    pub competence_parole: Option<Competence>,
    /// Peut-on parlementer avec lui (adversaires) ?
    pub parle: bool,
    pub chef: bool,
    #[serde(default)]
    pub perd_tour: bool,
    #[serde(default)]
    pub protege: bool,
    #[serde(default)]
    pub aide: bool,
    /// A quitté le combat (adversaire en fuite).
    #[serde(default)]
    pub parti: bool,
    /// Ce que l'IA lui fait faire (adversaires) ; sans ordre, le programme choisit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ordre: Option<Ordre>,
    /// Attaque magique la plus économe : coût et force. Sert au combat automatique.
    #[serde(default)]
    pub trait_: (i32, i32),
    /// Tours qu'il perdra encore après celui-ci : endormi, retenu.
    #[serde(default)]
    pub tours_perdus: i32,
    /// Ce que son arme magique ajoute à un coup qui porte, et combien de fois encore.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frappe: Vec<Charme>,
    #[serde(default)]
    pub charge: i32,
    /// Espèce d'adversaire, pour son portrait.
    #[serde(default)]
    pub sorte: String,
}

/// Décision d'un adversaire joué par l'IA. Les dés restent au programme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Ordre {
    /// S'en prendre à ce héros, tour après tour.
    Viser { cible: usize },
    Proteger,
    Aider { cible: usize },
    Fuir,
}

impl Combattant {
    /// Il attaque et se défend moins bien, jusqu'à la fin du combat.
    pub(crate) fn affaiblir(&mut self, force: i32) {
        self.attaque -= 6 * force;
        self.defense = (self.defense - 3 * force).max(0);
    }
    /// Ce qu'un sort vient de changer chez un héros, reporté dans le combat en cours.
    pub(crate) fn reporter(&mut self, avant: &Combattant, apres: &Combattant) {
        self.attaque += apres.attaque - avant.attaque;
        self.defense += apres.defense - avant.defense;
        self.armure += apres.armure - avant.armure;
        self.bonus += apres.bonus - avant.bonus;
        self.pouvoir += apres.pouvoir - avant.pouvoir;
        self.soins += apres.soins - avant.soins;
        self.fuite += apres.fuite - avant.fuite;
        self.parole += apres.parole - avant.parole;
        self.pv_max = apres.pv_max;
        self.pv = (self.pv + (apres.pv_max - avant.pv_max).max(0) * i32::from(self.pv > 0)).min(self.pv_max);
    }
    pub fn actif(&self) -> bool {
        self.pv > 0 && !self.parti
    }

    pub fn heros(theme: &Theme, i: usize, p: &Personnage) -> Combattant {
        let arme = theme.arme(p.arme_tenue());
        let distance = arme.is_some_and(|a| a.distance);
        let competence = if distance { Competence::CombatDistance } else { Competence::CombatRapproche };
        let magique = p.objet_porte(crate::charme::GenreObjet::Arme);
        let m = regle(R::BonusActions);
        let (competence_parole, parole) = [Competence::Persuasion, Competence::Intimidation]
            .map(|c| (c, p.chance(c, m)))
            .into_iter()
            .max_by_key(|x| x.1)
            .unwrap();
        Combattant {
            nom: p.nom.clone(),
            heros: Some(i),
            pv: p.pv,
            pv_max: p.pv_max(),
            initiative: p.carac(Carac::Agilite) + p.dons.initiative,
            attaque: p.chance_brute(competence) + m,
            defense: p.defense(),
            de: arme.map_or(4, |a| a.de),
            bonus: p.carac(if distance { Carac::Agilite } else { Carac::Force }) / 3 + p.apport(Sur::Atout(Atout::Degats)),
            armure: theme.armure(p.armure_tenue()).map_or(0, |a| a.protection) + p.dons.protection + p.apport(Sur::Atout(Atout::Armure)),
            competence: Some(competence),
            pouvoir: p.chance_brute(Competence::Pouvoir) + m,
            energie: p.energie,
            soins: p.chance(Competence::Soins, m),
            niveau_soins: i32::from(p.niveau(Competence::Soins)),
            fuite: p.chance(Competence::Athletisme, m + 10),
            parole,
            competence_parole: Some(competence_parole),
            parle: true,
            chef: false,
            perd_tour: false,
            protege: false,
            aide: false,
            parti: false,
            ordre: None,
            trait_: p.trait_connu(theme),
            tours_perdus: 0,
            frappe: magique.map(|o| o.de_frappe()).unwrap_or_default(),
            // Une arme sans réserve ni limite frappe toujours ainsi.
            charge: magique.map_or(0, |o| if o.reserve_max > 0 { o.reserve } else if o.usages_max > 0 { o.usages } else { i32::MAX }),
            sorte: String::new(),
        }
    }

    /// Un habitant qui se défend.
    pub fn habitant(h: &crate::monde::Habitant) -> Combattant {
        let mut c = Combattant::garde(&h.nom, h.pv_max(), h.attaque());
        c.defense = h.defense();
        c.sorte = "habitant".into();
        c.armure = h.dons.protection;
        c.initiative += h.dons.initiative;
        c
    }

    pub fn garde(nom: &str, pv: i32, attaque: i32) -> Combattant {
        let t = TypeAdversaire {
            id: "garde".into(),
            nom: nom.into(),
            pv,
            attaque,
            defense: 5,
            de: 6,
            bonus: 1,
            armure: 0,
            initiative: 5,
            parle: true,
            chef: false,
            milieux: vec![],
        };
        Combattant::adversaire(&t, nom.into(), 1.0)
    }

    pub fn adversaire(t: &TypeAdversaire, nom: String, facteur_pv: f64) -> Combattant {
        let pv = ((f64::from(t.pv) * facteur_pv).round() as i32).max(1);
        Combattant {
            nom,
            heros: None,
            pv,
            pv_max: pv,
            initiative: t.initiative,
            attaque: t.attaque,
            defense: t.defense,
            de: t.de,
            bonus: t.bonus,
            armure: t.armure,
            competence: None,
            pouvoir: 0,
            energie: 0,
            soins: 0,
            niveau_soins: 0,
            fuite: 0,
            parole: 0,
            competence_parole: None,
            parle: t.parle,
            chef: t.chef,
            perd_tour: false,
            protege: false,
            aide: false,
            parti: false,
            ordre: None,
            trait_: (0, 0),
            tours_perdus: 0,
            frappe: vec![],
            charge: 0,
            sorte: t.id.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fin {
    Victoire,
    Defaite,
    Fuite,
    Accord,
}

/// Action du combattant dont c'est le tour. Les cibles sont des places dans `combattants`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "geste", rename_all = "snake_case")]
pub enum Geste {
    Attaquer { cible: usize },
    Pouvoir { cible: usize },
    Soigner { cible: usize },
    Remede { cible: usize },
    Proteger,
    Aider { cible: usize },
    Parlementer,
    Fuir,
}

/// Effets d'une action libre réussie (ou ratée) pendant un combat.
#[derive(Clone, Debug, PartialEq)]
pub enum EffetCombat {
    Blesser { cible: usize, force: i32 },
    Etourdir { cible: usize },
    Affaiblir { cible: usize },
    Chasser { cible: usize },
    Proteger { cible: usize },
    Avantage { cible: usize },
    Soigner { cible: usize, force: i32 },
    /// La magie : des dégâts que l'armure n'arrête pas.
    Foudroyer { cible: usize, force: i32 },
    /// Endormi ou retenu, pendant ce nombre de tours.
    Immobiliser { cible: usize, tours: i32 },
    Desarmer { cible: usize, force: i32 },
    Amoindrir { cible: usize, force: i32 },
    Guerir { cible: usize, points: i32 },
    Fuite,
    Accord,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Evenement {
    /// Effet d'une action libre, déjà mis en mots.
    Effet(String),
    Tour(u32),
    Attaque { par: usize, cible: usize, pouvoir: bool, tirage: Tirage, degats: i32, abattu: bool },
    Soin { par: usize, cible: usize, tirage: Tirage, points: i32 },
    Remede { par: usize, cible: usize, points: i32 },
    Protection { par: usize },
    Aide { par: usize, cible: usize },
    Parole { par: usize, tirage: Tirage },
    Fuite { par: usize, tirage: Tirage },
    /// Perd son tour ; `surpris` : attaqué avant d'avoir pu réagir.
    Desarroi { par: usize, surpris: bool },
    Deserte { par: usize },
    Fin(Fin),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Combat {
    pub combattants: Vec<Combattant>,
    pub ordre: Vec<usize>,
    pub curseur: usize,
    pub tour: u32,
    pub remedes: i32,
    /// Une seule tentative de discussion par combat.
    pub discute: bool,
    pub fin: Option<Fin>,
    /// Les adversaires ont été pris par surprise.
    #[serde(default)]
    pub surprise: bool,
}

/// Garde-fou contre un combat sans fin.
const TOURS_MAX: u32 = 100;

impl Combat {
    pub fn nouveau(combattants: Vec<Combattant>, remedes: i32, surprise: bool, alea: &mut Alea) -> Combat {
        let mut ordre: Vec<(i32, i32, usize)> =
            combattants.iter().enumerate().map(|(i, c)| (-c.initiative, alea.d(1000), i)).collect();
        ordre.sort();
        let mut c = Combat {
            ordre: ordre.into_iter().map(|x| x.2).collect(),
            combattants,
            curseur: 0,
            tour: 1,
            remedes,
            discute: false,
            fin: None,
            surprise,
        };
        if surprise {
            c.combattants.iter_mut().filter(|x| x.heros.is_none()).for_each(|x| x.perd_tour = true);
        }
        c.verifier_fin();
        c
    }

    pub fn actif(&self) -> usize {
        self.ordre[self.curseur]
    }
    /// Est-ce à un héros de jouer ?
    pub fn attend_joueur(&self) -> bool {
        let c = &self.combattants[self.actif()];
        self.fin.is_none() && c.heros.is_some() && c.actif() && !c.perd_tour
    }
    pub fn camp(&self, heros: bool) -> impl Iterator<Item = usize> + '_ {
        (0..self.combattants.len()).filter(move |i| self.combattants[*i].heros.is_some() == heros && self.combattants[*i].actif())
    }

    pub fn chance_attaque(&self, par: usize, cible: usize, pouvoir: bool) -> i32 {
        let (a, c) = (&self.combattants[par], &self.combattants[cible]);
        borner(
            if pouvoir { a.pouvoir } else { a.attaque } - c.defense - if c.protege { regle(R::Protection) } else { 0 }
                + if a.aide { regle(R::Aide) } else { 0 },
        )
    }
    pub fn chance_parole(&self, par: usize) -> i32 {
        // Plus l'ennemi est affaibli, plus il écoute.
        let (mut pv, mut max) = (0, 0);
        for c in self.combattants.iter().filter(|c| c.heros.is_none()) {
            pv += if c.actif() { c.pv } else { 0 };
            max += c.pv_max;
        }
        borner(self.combattants[par].parole - 30 + 50 * (max - pv) / max.max(1))
    }
    pub fn peut_parlementer(&self) -> bool {
        !self.discute && self.camp(false).all(|i| self.combattants[i].parle)
    }

    fn valider(&self, g: &Geste) -> Resultat<()> {
        let moi = &self.combattants[self.actif()];
        let vise = |cible: usize, heros: bool, debout: bool| {
            self.combattants.get(cible).is_some_and(|c| c.heros.is_some() == heros && (!debout || c.actif()))
        };
        let ok = match g {
            Geste::Attaquer { cible } => vise(*cible, moi.heros.is_none(), true),
            Geste::Pouvoir { cible } => moi.trait_.1 > 0 && moi.energie >= moi.trait_.0 && vise(*cible, false, true),
            Geste::Soigner { cible } => moi.heros.is_some() && vise(*cible, true, false),
            Geste::Remede { cible } => moi.heros.is_some() && self.remedes > 0 && vise(*cible, true, false),
            Geste::Aider { cible } => *cible != self.actif() && vise(*cible, moi.heros.is_some(), true),
            Geste::Proteger => true,
            Geste::Parlementer => moi.heros.is_some() && self.peut_parlementer(),
            Geste::Fuir => moi.heros.is_some(),
        };
        if ok { Ok(()) } else { Err(Erreur::Regle("Cette action n'est pas possible maintenant.".into())) }
    }

    /// Le combattant actif agit, puis on passe au suivant.
    pub fn agir(&mut self, g: Geste, theme_parole: &str, alea: &mut Alea) -> Resultat<Vec<Evenement>> {
        if self.fin.is_some() {
            return Err(Erreur::Regle("Ce combat est terminé.".into()));
        }
        self.valider(&g)?;
        let moi = self.actif();
        self.combattants[moi].protege = false;
        let nom = self.combattants[moi].nom.clone();
        let mut ev = vec![];
        match g {
            Geste::Attaquer { cible } => self.frapper(moi, cible, false, &mut ev, alea),
            Geste::Pouvoir { cible } => {
                self.combattants[moi].energie -= self.combattants[moi].trait_.0;
                self.frapper(moi, cible, true, &mut ev, alea);
            }
            Geste::Soigner { cible } => {
                let t = tirer(alea, &nom, "Soins", self.combattants[moi].soins);
                let base = alea.d(6) + 2 * self.combattants[moi].niveau_soins;
                let points = match t.issue {
                    Issue::Exceptionnelle => base + 6,
                    Issue::Reussite => base,
                    _ => 0,
                };
                self.combattants[moi].perd_tour = t.issue == Issue::EchecCritique;
                let points = self.rendre(cible, points);
                let issue = t.issue;
                ev.push(Evenement::Soin { par: moi, cible, tirage: t, points });
                let x = &mut self.combattants[cible];
                match issue {
                    Issue::Exceptionnelle if regle(R::Suites) == 1 => {
                        x.aide = true;
                        ev.push(Evenement::Effet(format!("{} repart avec une énergie neuve : sa prochaine attaque sera plus sûre.", x.nom)));
                    }
                    Issue::EchecCritique if regle(R::Suites) == 1 && x.pv > 1 => {
                        let d = alea.d(4).min(x.pv - 1);
                        x.pv -= d;
                        ev.push(Evenement::Effet(format!("Le geste est maladroit : {} perd {d} PV.", x.nom)));
                    }
                    _ => {}
                }
            }
            Geste::Remede { cible } => {
                self.remedes -= 1;
                let points = self.rendre(cible, points_remede(alea));
                ev.push(Evenement::Remede { par: moi, cible, points });
            }
            Geste::Proteger => {
                self.combattants[moi].protege = true;
                ev.push(Evenement::Protection { par: moi });
            }
            Geste::Aider { cible } => {
                self.combattants[cible].aide = true;
                ev.push(Evenement::Aide { par: moi, cible });
            }
            Geste::Parlementer => {
                self.discute = true;
                let t = tirer(alea, &nom, theme_parole, self.chance_parole(moi));
                if t.issue.reussie() {
                    self.fin = Some(Fin::Accord);
                }
                self.combattants[moi].perd_tour = t.issue == Issue::EchecCritique;
                let furieux = t.issue == Issue::EchecCritique && regle(R::Suites) == 1;
                ev.push(Evenement::Parole { par: moi, tirage: t });
                if furieux {
                    self.combattants.iter_mut().filter(|x| x.heros.is_none() && x.pv > 0).for_each(|x| x.aide = true);
                    ev.push(Evenement::Effet("Les mots de trop : la colère rend leur prochaine attaque plus sûre.".into()));
                }
            }
            Geste::Fuir => {
                let t = tirer(alea, &nom, "Fuite", self.combattants[moi].fuite);
                if t.issue.reussie() {
                    self.fin = Some(Fin::Fuite);
                }
                let critique = t.issue == Issue::EchecCritique;
                self.combattants[moi].perd_tour = critique;
                ev.push(Evenement::Fuite { par: moi, tirage: t });
                if critique {
                    ev.extend(self.suite(moi, None, Issue::EchecCritique, alea).map(Evenement::Effet));
                }
            }
        }
        self.verifier_fin();
        self.suivant(&mut ev);
        Ok(ev)
    }

    /// Applique une action libre du combattant actif, puis passe au suivant.
    pub fn agir_librement(&mut self, effets: &[EffetCombat], issue: Issue, alea: &mut Alea) -> Vec<Evenement> {
        let moi = self.actif();
        self.combattants[moi].protege = false;
        let noms: Vec<String> = self.combattants.iter().map(|c| c.nom.clone()).collect();
        let nom = |i: usize| noms[i].clone();
        let mut ev = vec![];
        for e in effets {
            let texte = match *e {
                EffetCombat::Blesser { cible, force } => {
                    let n = nom(cible);
                    let d = [alea.d(6), alea.d(8) + 2, alea.d(10) + 6][force.clamp(0, 2) as usize];
                    let c = &mut self.combattants[cible];
                    c.pv = (c.pv - d).max(0);
                    format!("{n} perd {d} PV.{}", if c.pv == 0 { format!(" {n} s'écroule.") } else { String::new() })
                }
                EffetCombat::Etourdir { cible } => {
                    self.combattants[cible].perd_tour = true;
                    format!("{} va perdre son prochain tour.", nom(cible))
                }
                EffetCombat::Affaiblir { cible } => {
                    let n = nom(cible);
                    let c = &mut self.combattants[cible];
                    c.attaque -= 12;
                    c.defense = (c.defense - 5).max(0);
                    format!("{n} se bat moins bien.")
                }
                EffetCombat::Chasser { cible } => {
                    self.combattants[cible].parti = true;
                    format!("{} quitte le combat.", nom(cible))
                }
                EffetCombat::Proteger { cible } => {
                    self.combattants[cible].protege = true;
                    format!("{} est à couvert.", nom(cible))
                }
                EffetCombat::Avantage { cible } => {
                    self.combattants[cible].aide = true;
                    format!("{} a l'avantage pour sa prochaine attaque.", nom(cible))
                }
                EffetCombat::Soigner { cible, force } => {
                    let points = alea.d(6) + 3 * force;
                    let n = nom(cible);
                    let r = self.rendre(cible, points);
                    format!("{n} récupère {r} PV.")
                }
                EffetCombat::Foudroyer { cible, force } => {
                    let n = nom(cible);
                    let d = degats(alea.d(regle(R::DePouvoir)), force);
                    let c = &mut self.combattants[cible];
                    c.pv = (c.pv - d).max(0);
                    format!("{n} perd {d} PV.{}", if c.pv == 0 { format!(" {n} s'écroule.") } else { String::new() })
                }
                EffetCombat::Immobiliser { cible, tours } => {
                    let c = &mut self.combattants[cible];
                    // Un chef se reprend vite.
                    let tours = if c.chef { 1 } else { tours.max(1) };
                    c.perd_tour = true;
                    c.tours_perdus = c.tours_perdus.max(tours - 1);
                    if tours == 1 { format!("{} va perdre son prochain tour.", nom(cible)) } else { format!("{} va perdre {tours} tours.", nom(cible)) }
                }
                EffetCombat::Amoindrir { cible, force } => {
                    self.combattants[cible].affaiblir(force);
                    format!("{} se bat moins bien.", nom(cible))
                }
                EffetCombat::Desarmer { cible, force } => {
                    let c = &mut self.combattants[cible];
                    c.de = (c.de - 2 * force).max(2);
                    c.bonus = (c.bonus - force).max(0);
                    format!("{} n'a plus d'arme digne de ce nom, et frappera moins fort.", nom(cible))
                }
                EffetCombat::Guerir { cible, points } => {
                    let debout = self.combattants[cible].pv > 0;
                    let r = self.rendre(cible, points);
                    if debout { format!("{} récupère {r} PV.", nom(cible)) } else { format!("{} se relève, avec {r} PV.", nom(cible)) }
                }
                EffetCombat::Fuite => {
                    self.fin = self.fin.or(Some(Fin::Fuite));
                    continue;
                }
                EffetCombat::Accord => {
                    self.fin = self.fin.or(Some(Fin::Accord));
                    continue;
                }
            };
            ev.push(Evenement::Effet(texte));
        }
        if issue == Issue::EchecCritique {
            self.combattants[moi].perd_tour = true;
        }
        let vise = effets.iter().find_map(|e| match *e {
            EffetCombat::Blesser { cible, .. } | EffetCombat::Etourdir { cible } | EffetCombat::Affaiblir { cible } => Some(cible),
            _ => None,
        });
        if self.fin.is_none() {
            ev.extend(self.suite(moi, vise, issue, alea).map(Evenement::Effet));
        }
        self.verifier_fin();
        self.suivant(&mut ev);
        ev
    }

    fn rendre(&mut self, cible: usize, points: i32) -> i32 {
        let c = &mut self.combattants[cible];
        let avant = c.pv;
        c.pv = (c.pv + points).min(c.pv_max);
        c.pv - avant
    }

    fn frapper(&mut self, par: usize, cible: usize, pouvoir: bool, ev: &mut Vec<Evenement>, alea: &mut Alea) {
        let chance = self.chance_attaque(par, cible, pouvoir);
        let a = self.combattants[par].clone();
        let tirage = tirer(alea, &a.nom, "Attaque", chance);
        self.combattants[par].aide = false;
        let (de, bonus) = if pouvoir { (regle(R::DePouvoir) * a.trait_.1 / 2, a.trait_.1) } else { (a.de, a.bonus) };
        let mut degats = match tirage.issue {
            Issue::Exceptionnelle => de + alea.d(6) + bonus,
            Issue::Reussite => alea.d(de) + bonus,
            _ => 0,
        };
        let c = &mut self.combattants[cible];
        if degats > 0 {
            degats = (degats - if pouvoir { 0 } else { c.armure }).max(1);
            c.pv = (c.pv - degats).max(0);
        }
        let abattu = c.pv == 0;
        self.combattants[par].perd_tour = tirage.issue == Issue::EchecCritique;
        let issue = tirage.issue;
        ev.push(Evenement::Attaque { par, cible, pouvoir, tirage, degats, abattu });
        if degats > 0 && !pouvoir {
            self.frappe_magique(par, cible, ev, alea);
        }
        ev.extend(self.suite(par, Some(cible), issue, alea).map(Evenement::Effet));
    }

    /// Ce que l'arme magique ajoute au coup qui vient de porter.
    fn frappe_magique(&mut self, par: usize, cible: usize, ev: &mut Vec<Evenement>, alea: &mut Alea) {
        let a = &mut self.combattants[par];
        if a.frappe.is_empty() || a.charge <= 0 || (self.combattants[cible].pv == 0 && !self.combattants[par].frappe.iter().any(|e| e.genre == GenreCharme::Soigner)) {
            return;
        }
        let a = &mut self.combattants[par];
        if a.charge < i32::MAX {
            a.charge -= 1;
        }
        for e in a.frappe.clone() {
            if e.genre == GenreCharme::Soigner {
                let points = alea.d(3) * e.force;
                let r = self.rendre(par, points);
                if r > 0 {
                    ev.push(Evenement::Effet(format!("L'arme rend {r} PV à {}.", self.combattants[par].nom)));
                }
                continue;
            }
            let x = &mut self.combattants[cible];
            if !x.actif() {
                continue;
            }
            let texte = match e.genre {
                GenreCharme::Blesser => {
                    let d = alea.d(3 * e.force);
                    x.pv = (x.pv - d).max(0);
                    format!("L'arme magique mord encore : {} perd {d} PV.{}", x.nom, if x.pv == 0 { format!(" {} s'écroule.", x.nom) } else { String::new() })
                }
                GenreCharme::Affaiblir | GenreCharme::Desarmer => {
                    x.affaiblir(e.force);
                    format!("L'arme magique engourdit {}, qui se bat moins bien.", x.nom)
                }
                GenreCharme::Endormir | GenreCharme::Retenir if !x.chef && alea.pourcent(35) => {
                    x.perd_tour = true;
                    format!("L'arme magique fige {} : un tour de perdu.", x.nom)
                }
                GenreCharme::Effrayer if !x.chef && x.pv * 2 < x.pv_max => {
                    x.parti = true;
                    format!("Devant cette arme, {} prend la fuite.", x.nom)
                }
                _ => continue,
            };
            ev.push(Evenement::Effet(texte));
        }
    }

    fn desarroi(&self, par: usize) -> Evenement {
        Evenement::Desarroi { par, surpris: self.surprise && self.tour == 1 && self.combattants[par].heros.is_none() }
    }

    fn verifier_fin(&mut self) {
        if self.fin.is_none() {
            if self.camp(true).next().is_none() {
                self.fin = Some(Fin::Defaite);
            } else if self.camp(false).next().is_none() {
                self.fin = Some(Fin::Victoire);
            }
        }
    }

    fn perdre_un_tour(&mut self, i: usize) {
        let x = &mut self.combattants[i];
        x.perd_tour = x.tours_perdus > 0;
        x.tours_perdus = (x.tours_perdus - 1).max(0);
    }

    fn suivant(&mut self, ev: &mut Vec<Evenement>) {
        if let Some(f) = self.fin {
            ev.push(Evenement::Fin(f));
            return;
        }
        loop {
            self.curseur += 1;
            if self.curseur >= self.ordre.len() {
                self.curseur = 0;
                self.tour += 1;
                if self.tour > TOURS_MAX {
                    self.fin = Some(Fin::Fuite);
                    ev.push(Evenement::Fin(Fin::Fuite));
                    return;
                }
                ev.push(Evenement::Tour(self.tour));
            }
            let i = self.actif();
            if !self.combattants[i].actif() {
                continue;
            }
            if self.combattants[i].perd_tour {
                self.perdre_un_tour(i);
                ev.push(self.desarroi(i));
                continue;
            }
            return;
        }
    }

    /// Fait jouer les adversaires jusqu'au prochain tour d'un héros, ou la fin.
    pub fn derouler(&mut self, alea: &mut Alea) -> Vec<Evenement> {
        let mut ev = vec![];
        // Premier tour : le premier combattant peut être surpris.
        if self.fin.is_none() && self.combattants[self.actif()].perd_tour {
            let i = self.actif();
            self.perdre_un_tour(i);
            ev.push(self.desarroi(i));
            self.suivant(&mut ev);
        }
        while self.fin.is_none() && self.combattants[self.actif()].heros.is_none() {
            let i = self.actif();
            let ordre = self.combattants[i].ordre;
            if self.veut_deserter(i) && alea.pourcent(if ordre == Some(Ordre::Fuir) { 80.max(regle(R::Desertion)) } else { regle(R::Desertion) }) {
                self.combattants[i].parti = true;
                ev.push(Evenement::Deserte { par: i });
                self.verifier_fin();
                self.suivant(&mut ev);
                continue;
            }
            let geste = self.geste_adversaire(i, alea);
            ev.extend(self.agir(geste, "", alea).expect("un adversaire actif peut attaquer"));
        }
        ev
    }

    /// Un adversaire intelligent, blessé et en infériorité, peut fuir.
    fn veut_deserter(&self, i: usize) -> bool {
        let c = &self.combattants[i];
        c.parle && !c.chef && c.pv * 3 <= c.pv_max && self.camp(false).count() < self.camp(true).count()
    }

    /// L'ordre de l'IA s'il a encore un sens, sinon une attaque choisie par le programme.
    fn geste_adversaire(&mut self, i: usize, alea: &mut Alea) -> Geste {
        match self.combattants[i].ordre {
            // Trois fois sur quatre : même un ennemi rusé ne fait pas toujours ce qu'il veut.
            Some(Ordre::Viser { cible }) if self.combattants[cible].actif() => {
                if alea.pourcent(75) {
                    return Geste::Attaquer { cible };
                }
            }
            // Se protéger ou aider ne vaut qu'une fois : le combat doit avancer.
            Some(Ordre::Proteger) => {
                self.combattants[i].ordre = None;
                return Geste::Proteger;
            }
            Some(Ordre::Aider { cible }) => {
                self.combattants[i].ordre = None;
                if cible != i && self.combattants[cible].actif() {
                    return Geste::Aider { cible };
                }
            }
            _ => {}
        }
        Geste::Attaquer { cible: self.cible_adversaire(alea) }
    }

    fn cible_adversaire(&self, alea: &mut Alea) -> usize {
        let cibles: Vec<usize> = self.camp(true).collect();
        if alea.pourcent(30) {
            // Achever le plus faible, une fois sur trois.
            return *cibles.iter().min_by_key(|i| self.combattants[**i].pv).unwrap();
        }
        *alea.choisir(&cibles)
    }

    /// Choix raisonnable pour un héros : sert au combat automatique et aux simulations.
    pub fn geste_conseille(&self) -> Geste {
        let moi = self.actif();
        let cible = self.camp(false).min_by_key(|i| (self.combattants[*i].pv, *i)).unwrap_or(0);
        let c = &self.combattants[moi];
        if self.remedes > 0
            && let Some(blesse) = self.camp(true).find(|i| self.combattants[*i].pv * 4 <= self.combattants[*i].pv_max)
        {
            return Geste::Remede { cible: blesse };
        }
        if c.trait_.1 > 0 && c.energie >= c.trait_.0 {
            let vaut = |pouvoir: bool, de: i32, bonus: i32, armure: i32| {
                f64::from(self.chance_attaque(moi, cible, pouvoir)) * (f64::from(de + 1) / 2.0 + f64::from(bonus - armure)).max(1.0)
            };
            if vaut(true, regle(R::DePouvoir) * c.trait_.1 / 2, c.trait_.1, 0) > vaut(false, c.de, c.bonus, self.combattants[cible].armure) {
                return Geste::Pouvoir { cible };
            }
        }
        Geste::Attaquer { cible }
    }

    /// Joue le combat entier avec les choix conseillés.
    pub fn jouer_seul(&mut self, alea: &mut Alea) -> Vec<Evenement> {
        let mut ev = self.derouler(alea);
        while self.fin.is_none() {
            let g = self.geste_conseille();
            ev.extend(self.agir(g, "", alea).expect("le geste conseillé est toujours permis"));
            ev.extend(self.derouler(alea));
        }
        ev
    }
}

pub fn points_remede(alea: &mut Alea) -> i32 {
    alea.d(8) + regle(R::RemedeForce)
}

/// Part de victoires sur des combats simulés, sans tactique ni remède.
pub fn estimer(heros: &[Combattant], adversaires: &[Combattant], essais: u32, alea: &mut Alea) -> f64 {
    let mut gagnes = 0;
    for _ in 0..essais {
        let tous = heros.iter().chain(adversaires).cloned().collect();
        let mut c = Combat::nouveau(tous, 0, false, alea);
        c.jouer_seul(alea);
        gagnes += u32::from(c.fin == Some(Fin::Victoire));
    }
    f64::from(gagnes) / f64::from(essais)
}

fn nommer(t: &TypeAdversaire, n: usize) -> Vec<Combattant> {
    (1..=n).map(|i| Combattant::adversaire(t, if n == 1 { t.nom.clone() } else { format!("{} {i}", t.nom) }, 1.0)).collect()
}

/// Loin du pays de départ, les mêmes adversaires sont plus forts. `force` : ce qu'ils gagnent, en
/// pourcentage de ce qu'ils valent près de chez vous.
pub fn endurcir(adversaires: &mut [Combattant], force: i32) {
    let f = force.max(0);
    let rang = match f {
        ..15 => "",
        15..35 => " féroce",
        35..60 => " redoutable",
        _ => " terrible",
    };
    for a in adversaires {
        a.pv_max = (a.pv_max * (100 + f) + 50) / 100;
        a.pv = a.pv_max;
        a.attaque += f / 5;
        a.defense += f / 12;
        a.bonus += f / 30;
        a.armure += f / 75;
        if !a.chef && !rang.is_empty() {
            // « Gobelin féroce 2 », « Loup féroce (blessure ancienne) » : le reste vient après.
            let coupe = a.nom.find(" (").or_else(|| a.nom.rfind(' ').filter(|i| a.nom[i + 1..].parse::<u32>().is_ok())).unwrap_or(a.nom.len());
            a.nom.insert_str(coupe, rang);
        }
    }
}

/// Compose une rencontre pour des héros débutants, aussi nombreux que ceux du groupe : on simule
/// plusieurs formations et on garde celle dont le résultat est le plus proche du but. L'expérience
/// du groupe n'y change rien ; l'éloignement (`force`), si.
pub fn composer(theme: &Theme, groupe: &[Personnage], milieu: &str, chef: bool, force: i32, alea: &mut Alea) -> Vec<Combattant> {
    let heros: Vec<Combattant> = groupe
        .iter()
        .enumerate()
        .filter(|(_, p)| p.vivant())
        .map(|(i, p)| {
            let mut c = Combattant::heros(theme, i, &p.debutant(theme));
            // Les sorts appris en chemin ne comptent pas non plus.
            c.trait_ = if c.trait_.1 > 0 { (2, 2) } else { c.trait_ };
            c
        })
        .collect();
    let mut types: Vec<&TypeAdversaire> =
        theme.adversaires.iter().filter(|a| a.chef == chef && a.milieux.iter().any(|m| m == milieu)).collect();
    if types.is_empty() {
        types = theme.adversaires.iter().filter(|a| a.chef == chef).collect();
    }
    alea.melanger(&mut types);
    let vise = f64::from(regle(R::Victoires)) / 100.0;
    let mut candidats: Vec<Vec<Combattant>> = vec![];
    if chef {
        // Le chef, plus ou moins endurant, avec une escorte à partir de deux héros.
        let gardes: Vec<&TypeAdversaire> =
            theme.adversaires.iter().filter(|a| !a.chef && a.milieux.iter().any(|m| m == milieu)).collect();
        let garde = (!gardes.is_empty()).then(|| *alea.choisir(&gardes));
        for f in if heros.len() == 1 { [0.2, 0.3, 0.45, 0.65, 1.0] } else { [0.5, 0.75, 1.0, 1.3, 1.7] } {
            for n in 0..=if heros.len() == 1 || garde.is_none() { 0 } else { heros.len() + 1 } {
                let mut c = vec![Combattant::adversaire(types[0], types[0].nom.clone(), f)];
                c.extend(garde.map(|g| nommer(g, n)).unwrap_or_default());
                candidats.push(c);
            }
        }
    } else {
        for t in types.iter().take(3) {
            candidats.extend((1..=2 + 2 * heros.len()).map(|n| nommer(t, n)));
            // Un adversaire seul et affaibli, pour les groupes d'un seul héros.
            candidats.push(vec![Combattant::adversaire(t, format!("{} (blessure ancienne)", t.nom), 0.6)]);
        }
    }
    let mut choisis = candidats
        .into_iter()
        .map(|c| {
            let ecart = (estimer(&heros, &c, 120, alea) - vise).abs();
            // À écart presque égal, on préfère les adversaires les plus endurants : un combat trop court déçoit.
            ((ecart * 40.0).round() as i32, -c.iter().map(|x| x.pv).sum::<i32>(), c)
        })
        .min_by_key(|x| (x.0, x.1))
        .unwrap()
        .2;
    endurcir(&mut choisis, force);
    choisis
}
