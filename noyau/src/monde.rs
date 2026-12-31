//! Le monde : des contrées, leurs lieux, les routes entre eux et leurs habitants.
use crate::donjon::{Donjon, Forme};
use crate::hasard::Alea;
use crate::personnage::Genre;
use crate::race::{Dons, Race, tirer_race};
use crate::regles::{Carac, Competence, chance};
use crate::theme::{GenreLieu, Theme, TypeLieu};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lieu {
    pub nom: String,
    pub genre: GenreLieu,
    /// Nom du type dans le thème : « Forêt », « Village »…
    pub sorte: String,
    pub milieu: String,
    pub description: String,
    pub contree: usize,
    /// Position sur la carte de la contrée, de 0 à 100.
    pub x: i32,
    pub y: i32,
    pub connu: bool,
    pub visite: bool,
    #[serde(default)]
    pub donjon: Option<usize>,
    /// Jour de la dernière exploration, pour un lieu sauvage.
    #[serde(default)]
    pub explore: Option<i64>,
    /// Image dessinée par l'IA (chemin dans le dossier de la partie).
    #[serde(default)]
    pub image: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub a: usize,
    pub b: usize,
    pub heures: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Habitant {
    pub nom: String,
    pub metier: String,
    pub temperament: String,
    pub lieu: usize,
    /// De −2 (hostile) à 2 (ami).
    pub attitude: i32,
    #[serde(default)]
    pub rencontre: bool,
    /// Jour de la dernière discussion : une par jour.
    #[serde(default)]
    pub discute: Option<i64>,
    /// Jour où le groupe l'a laissé sans connaissance.
    #[serde(default)]
    pub a_terre: Option<i64>,
    #[serde(default)]
    pub mort: bool,
    /// Ce que l'IA a imaginé en le jouant pour la première fois, et que le joueur peut corriger.
    #[serde(default)]
    pub apparence: String,
    #[serde(default)]
    pub voix: String,
    #[serde(default)]
    pub but: String,
    /// Connu de l'IA seule, jusqu'à ce que l'habitant se confie.
    #[serde(default)]
    pub secret: String,
    /// Ce qu'il retient de ses échanges avec le groupe, du plus ancien au plus récent.
    #[serde(default)]
    pub memoire: Vec<String>,
    /// Il voyage avec le groupe.
    #[serde(default)]
    pub suit: bool,
    /// Jour de son dernier don au groupe : un par jour.
    #[serde(default)]
    pub don: Option<i64>,
    #[serde(default)]
    pub portrait: String,
    #[serde(default)]
    pub genre: Genre,
    /// Ses caractéristiques et ses compétences, comme celles du groupe.
    #[serde(default)]
    pub caracs: BTreeMap<Carac, i32>,
    #[serde(default)]
    pub competences: BTreeMap<Competence, u8>,
    /// Écart voulu par le joueur, dans la fiche, avec la vie que donne la constitution.
    #[serde(default)]
    pub vie_bonus: i32,
    /// Identifiant dans les races de l'aventure.
    #[serde(default)]
    pub race: String,
    #[serde(default)]
    pub dons: Dons,
    /// Où il vit, s'il a suivi le groupe ailleurs.
    #[serde(default)]
    pub foyer: Option<usize>,
    /// Jour où il est parti vaquer à ses affaires : on ne peut pas le voir ce jour-là.
    #[serde(default)]
    pub absent: Option<i64>,
    /// Sa place dans le groupe, s'il est devenu un personnage du joueur.
    #[serde(default)]
    pub recrute: Option<usize>,
    /// Jour où il a refusé de rejoindre le groupe.
    #[serde(default)]
    pub refus: Option<i64>,
}

/// Toujours le même nombre pour un même texte.
fn graine(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, o| (h ^ u64::from(o)).wrapping_mul(0x0100_0000_01b3))
}

impl Habitant {
    pub fn carac(&self, c: Carac) -> i32 {
        self.caracs.get(&c).copied().unwrap_or(5)
    }
    pub fn niveau(&self, c: Competence) -> u8 {
        self.competences.get(&c).copied().unwrap_or(0)
    }
    /// Un villageois est moins endurant qu'un aventurier.
    fn vie_de_base(&self) -> i32 {
        3 + 2 * self.carac(Carac::Constitution)
    }
    pub fn pv_max(&self) -> i32 {
        (self.vie_de_base() + self.dons.vie + self.vie_bonus).max(1)
    }
    pub fn regler_pv_max(&mut self, pv_max: i32) {
        self.vie_bonus = pv_max.clamp(1, 200) - self.vie_de_base() - self.dons.vie;
    }
    pub fn attaque(&self) -> i32 {
        [Competence::CombatRapproche, Competence::CombatDistance].map(|c| chance(self.carac(c.carac()), self.niveau(c), 0)).into_iter().max().unwrap()
    }
    pub fn defense(&self) -> i32 {
        self.carac(Carac::Agilite) + 2 * i32::from(self.niveau(Competence::Esquive))
    }
    /// Une forte volonté résiste mieux aux discours. Le bonus de base vaut pour tout le monde.
    pub fn modificateur_discussion(&self) -> i32 {
        10 + 10 * self.attitude + 3 * (5 - self.carac(Carac::Volonte))
    }

    /// Complète ce qui manque : genre d'après le prénom, puis caractéristiques et compétences
    /// d'après le métier. Toujours les mêmes pour un même habitant, sans toucher au hasard de la partie.
    pub fn doter(&mut self, theme: &Theme) {
        if self.genre == Genre::NonPrecise {
            self.genre = theme.genre_du_prenom(&self.nom);
        }
        if !self.caracs.is_empty() {
            return;
        }
        let metier = theme.accorder(&self.metier, Genre::Masculin);
        self.metier = theme.accorder(&self.metier, self.genre);
        self.temperament = theme.accorder(&self.temperament, self.genre);
        let mut alea = Alea::new(graine(&format!("{}/{metier}", self.nom)));
        let vides = vec![];
        let talents = theme.talents.get(&metier).unwrap_or(&vides);
        self.caracs = Carac::TOUTES.into_iter().map(|c| (c, alea.entre(4, 6))).collect();
        for (c, n) in talents.iter().zip([3, 2]) {
            self.competences.entry(*c).or_insert(n);
            *self.caracs.get_mut(&c.carac()).unwrap() += 1;
        }
        self.competences.entry(*alea.choisir(&Competence::TOUTES)).or_insert(1);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum But {
    /// Rapporter l'objet gardé au fond du donjon.
    Objet,
    /// Vaincre le gardien.
    Gardien,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatQuete {
    Cachee,
    Proposee,
    Acceptee,
    Accomplie,
    Rendue,
    /// Celui qui la proposait n'est plus là.
    Perdue,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quete {
    pub titre: String,
    pub texte: String,
    pub but: But,
    pub objet: String,
    pub donneur: usize,
    pub donjon: usize,
    pub recompense: i32,
    pub etat: EtatQuete,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Monde {
    pub contrees: Vec<String>,
    pub lieux: Vec<Lieu>,
    pub routes: Vec<Route>,
    pub habitants: Vec<Habitant>,
    pub quetes: Vec<Quete>,
    pub donjons: Vec<Donjon>,
}

impl Monde {
    pub fn routes_de(&self, lieu: usize) -> impl Iterator<Item = (usize, usize, &Route)> {
        self.routes.iter().enumerate().filter_map(move |(i, r)| {
            if r.a == lieu {
                Some((i, r.b, r))
            } else if r.b == lieu {
                Some((i, r.a, r))
            } else {
                None
            }
        })
    }

    pub fn habitants_de(&self, lieu: usize) -> impl Iterator<Item = (usize, &Habitant)> {
        self.habitants.iter().enumerate().filter(move |(_, h)| h.lieu == lieu && !h.mort && h.recrute.is_none())
    }

    /// Le passage de frontière d'une contrée mène-t-il déjà quelque part ?
    pub fn frontiere_ouverte(&self, lieu: usize) -> bool {
        self.routes_de(lieu).any(|(_, v, _)| self.lieux[v].contree != self.lieux[lieu].contree)
    }

    /// Crée une contrée de huit à douze lieux et renvoie son lieu d'arrivée (un village).
    pub fn ajouter_contree(&mut self, theme: &Theme, races: &[Race], alea: &mut Alea) -> usize {
        let contree = self.contrees.len();
        let nom = self.nom_neuf(&theme.contrees, |m, n| m.contrees.iter().any(|c| c == n), alea);
        self.contrees.push(nom);
        let premier = self.lieux.len();

        let total = alea.entre(8, 12);
        let donjons = if total >= 11 { 3 } else { 2 };
        let villages = if total >= 10 { 3 } else { 2 };
        let mut genres = vec![GenreLieu::Village, GenreLieu::Ville, GenreLieu::Frontiere];
        genres.extend((1..villages).map(|_| GenreLieu::Village));
        genres.extend((0..donjons).map(|_| GenreLieu::Donjon));
        while genres.len() < total as usize {
            genres.push(GenreLieu::Sauvage);
        }
        for (i, g) in genres.iter().enumerate() {
            let (x, y) = self.place(premier, *g, i == 0, alea);
            self.ajouter_lieu(theme, contree, *g, x, y, alea);
        }
        self.relier(premier, alea);
        self.peupler(theme, races, premier, alea);
        self.proposer_quetes(theme, premier, alea);
        // Au départ, on connaît le village, ce qui y touche et la ville.
        self.lieux[premier].connu = true;
        self.lieux[premier + 1].connu = true;
        premier
    }

    fn nom_neuf(&self, noms: &[String], pris: impl Fn(&Monde, &str) -> bool, alea: &mut Alea) -> String {
        let libres: Vec<&String> = noms.iter().filter(|n| !pris(self, n)).collect();
        if !libres.is_empty() {
            return (*alea.choisir(&libres)).clone();
        }
        let base = alea.choisir(noms).clone();
        (2..).map(|k| format!("{base} {k}")).find(|n| !pris(self, n)).unwrap()
    }

    /// Une place pas trop près des autres. Le village de départ est au centre, la frontière au bord.
    fn place(&self, premier: usize, g: GenreLieu, depart: bool, alea: &mut Alea) -> (i32, i32) {
        let mut mieux = ((50, 50), -1);
        for _ in 0..40 {
            let p = if depart {
                (alea.entre(35, 65), alea.entre(35, 65))
            } else if g == GenreLieu::Frontiere {
                (*alea.choisir(&[5, 95]), alea.entre(15, 85))
            } else {
                (alea.entre(10, 90), alea.entre(8, 92))
            };
            let d = self.lieux[premier..].iter().map(|l| (l.x - p.0).pow(2) + (l.y - p.1).pow(2)).min().unwrap_or(i32::MAX);
            if d > mieux.1 {
                mieux = (p, d);
            }
            // Assez loin : on s'arrête, pour garder des distances variées.
            if d > 22 * 22 {
                break;
            }
        }
        mieux.0
    }

    fn ajouter_lieu(&mut self, theme: &Theme, contree: usize, g: GenreLieu, x: i32, y: i32, alea: &mut Alea) {
        let pris = |m: &Monde, n: &str| m.lieux.iter().any(|l| l.nom == n);
        let mut lieu = Lieu {
            nom: String::new(),
            genre: g,
            sorte: String::new(),
            milieu: "route".into(),
            description: String::new(),
            contree,
            x,
            y,
            connu: false,
            visite: false,
            donjon: None,
            explore: None,
            image: String::new(),
        };
        if g == GenreLieu::Donjon {
            let forme = *alea.choisir(&[Forme::Forteresse, Forme::Grotte]);
            let (noms, ambiances, sorte) = match forme {
                Forme::Forteresse => (&theme.noms_forteresse, &theme.ambiances_forteresse, "Forteresse"),
                Forme::Grotte => (&theme.noms_grotte, &theme.ambiances_grotte, "Grotte"),
            };
            lieu.nom = self.nom_neuf(noms, pris, alea);
            lieu.sorte = sorte.into();
            lieu.milieu = forme.milieu().into();
            lieu.description = match forme {
                Forme::Forteresse => "Des murs noircis, une herse à moitié levée. Personne n'en revient, dit-on.",
                Forme::Grotte => "Une gueule de pierre d'où sort un souffle froid.",
            }
            .into();
            let salles = alea.entre(6, 9) as usize + contree.min(4);
            lieu.donjon = Some(self.donjons.len());
            self.donjons.push(Donjon::creer(&lieu.nom, forme, salles, ambiances, alea.suivant()));
        } else {
            let types: Vec<&TypeLieu> = theme.lieux.iter().filter(|t| t.genre == g).collect();
            let t = *alea.choisir(&types);
            lieu.nom = self.nom_neuf(&t.noms, pris, alea);
            lieu.sorte = t.nom.clone();
            lieu.description = alea.choisir(&t.descriptions).clone();
            if !t.milieu.is_empty() {
                lieu.milieu = t.milieu.clone();
            }
        }
        self.lieux.push(lieu);
    }

    /// L'arbre le plus court, puis quelques routes en plus parmi les plus courtes.
    fn relier(&mut self, premier: usize, alea: &mut Alea) {
        let n = self.lieux.len();
        let dist = |a: usize, b: usize| {
            let (a, b) = (&self.lieux[a], &self.lieux[b]);
            f64::from((a.x - b.x).pow(2) + (a.y - b.y).pow(2)).sqrt()
        };
        let mut paires: Vec<(usize, usize, f64)> =
            (premier..n).flat_map(|a| (a + 1..n).map(move |b| (a, b))).map(|(a, b)| (a, b, dist(a, b))).collect();
        paires.sort_by(|x, y| x.2.total_cmp(&y.2));
        let mut comp: Vec<usize> = (0..n).collect();
        let (mut routes, mut extra) = (vec![], alea.entre(2, 3));
        for (a, b, d) in paires {
            let boucle = comp[a] == comp[b];
            if boucle && (extra == 0 || !alea.pourcent(40)) {
                continue;
            }
            if boucle {
                extra -= 1;
            }
            let (ca, cb) = (comp[a], comp[b]);
            comp.iter_mut().filter(|c| **c == cb).for_each(|c| *c = ca);
            routes.push(Route { a, b, heures: ((d / 7.0).round() as i64).max(1) });
        }
        self.routes.extend(routes);
    }

    fn peupler(&mut self, theme: &Theme, races: &[Race], premier: usize, alea: &mut Alea) {
        for i in premier..self.lieux.len() {
            let n = match self.lieux[i].genre {
                GenreLieu::Ville => 4,
                GenreLieu::Village => alea.entre(2, 3),
                _ => 0,
            };
            let mut metiers = theme.metiers.clone();
            alea.melanger(&mut metiers);
            for k in 0..n as usize {
                let nom = self.nom_neuf(&theme.prenoms, |m, n| m.habitants.iter().any(|h| h.nom == n), alea);
                self.habitants.push(Habitant {
                    nom,
                    metier: metiers[k % metiers.len()].clone(),
                    temperament: alea.choisir(&theme.temperaments).clone(),
                    lieu: i,
                    attitude: alea.entre(-1, 1),
                    ..Habitant::default()
                });
                self.donner_race(theme, races);
            }
        }
    }

    /// La race du dernier habitant, avec un prénom de son peuple si elle en a. Rien n'est tiré
    /// au hasard de la partie : un monde garde les mêmes lieux et les mêmes quêtes.
    fn donner_race(&mut self, theme: &Theme, races: &[Race]) {
        let mut h = self.habitants.pop().unwrap();
        let g = graine(&format!("{}/{}/{}", h.nom, h.metier, h.lieu)) >> 16;
        if let Some(r) = tirer_race(races, g) {
            h.genre = theme.genre_du_prenom(&h.nom);
            let noms = if h.genre == Genre::Feminin { &r.prenoms_feminins } else { &r.prenoms };
            let libres: Vec<&String> = noms.iter().filter(|n| self.habitants.iter().all(|x| x.nom != **n)).collect();
            if !libres.is_empty() {
                h.nom = libres[(g >> 8) as usize % libres.len()].clone();
            }
            h.doter(theme);
            r.marquer(&mut h.caracs, &mut h.competences);
            h.race = r.id.clone();
            h.dons = r.dons;
        }
        h.doter(theme);
        self.habitants.push(h);
    }

    /// Une quête par donjon, dont une au village d'arrivée.
    fn proposer_quetes(&mut self, theme: &Theme, premier: usize, alea: &mut Alea) {
        let donjons: Vec<(usize, String)> =
            self.lieux[premier..].iter().filter_map(|l| l.donjon.map(|d| (d, l.nom.clone()))).collect();
        let mut donneurs: Vec<usize> = (0..self.habitants.len()).filter(|&h| self.habitants[h].lieu > premier).collect();
        alea.melanger(&mut donneurs);
        let ici = self.habitants.iter().position(|h| h.lieu == premier).unwrap();
        donneurs.insert(0, ici);
        for ((donjon, lieu), donneur) in donjons.into_iter().zip(donneurs) {
            let but = *alea.choisir(&[But::Objet, But::Gardien]);
            let objet = self.nom_neuf(&theme.objets_de_quete, |m, n| m.quetes.iter().any(|q| q.objet == n), alea);
            let (titre, texte) = match but {
                But::Objet => (
                    format!("Rapporter {objet}"),
                    format!("On dit que {objet} se trouve encore au plus profond d'un lieu nommé “{lieu}”."),
                ),
                But::Gardien => (
                    format!("Le maître du lieu : {lieu}"),
                    format!("Quelque chose s'est installé dans un lieu nommé “{lieu}”, et les gens disparaissent."),
                ),
            };
            let recompense = 60 + 40 * self.contrees.len() as i32 + 10 * alea.entre(0, 4);
            self.quetes.push(Quete { titre, texte, but, objet, donneur, donjon, recompense, etat: EtatQuete::Cachee });
        }
    }

    pub fn lieu_du_donjon(&self, d: usize) -> usize {
        self.lieux.iter().position(|l| l.donjon == Some(d)).expect("tout donjon a un lieu")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrees_completes_et_reliees() {
        let t = Theme::trouver("medieval-fantastique").unwrap();
        for g in 0..60 {
            let mut m = Monde::default();
            let mut a = Alea::new(g);
            for c in 0..3 {
                let depart = m.ajouter_contree(&t, &t.races, &mut a);
                let n = m.lieux.len() - depart;
                assert!((8..=12).contains(&n));
                let mut vus = vec![depart];
                let mut i = 0;
                while i < vus.len() {
                    for (_, v, _) in m.routes_de(vus[i]).collect::<Vec<_>>() {
                        if !vus.contains(&v) {
                            vus.push(v);
                        }
                    }
                    i += 1;
                }
                assert_eq!(vus.len(), n, "graine {g}, contrée {c}");
            }
            let mut noms: Vec<_> = m.lieux.iter().map(|l| &l.nom).collect();
            noms.sort();
            noms.dedup();
            assert_eq!(noms.len(), m.lieux.len());
            assert_eq!(m.quetes.len(), m.donjons.len());
        }
    }
}
