//! Le monde : des contrées, leurs lieux, les routes entre eux et leurs habitants.
use crate::donjon::{Donjon, Forme};
use crate::hasard::Alea;
use crate::personnage::Genre;
use crate::race::{Dons, Race, tirer_race};
use crate::planete::Nature;
use crate::regions::Depart;
use crate::reglementation::{R, part, regle};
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
    /// Position sur la carte de la contrée, de 0 à son étendue.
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
    /// Où l'on peut aller en quittant la région par ici.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub departs: Vec<Depart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nature: Option<Nature>,
    /// Le groupe est monté au sommet.
    #[serde(default)]
    pub sommet: bool,
}

/// Le monde de l'aventure, choisi par le joueur.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeMonde {
    /// De grandes terres, séparées par un désert, un lac ou de hautes montagnes.
    #[default]
    Continents,
    /// Chaque contrée est une île ; on passe de l'une à l'autre par les ports.
    Iles,
}

impl TypeMonde {
    /// Pour l'IA.
    pub fn phrase(self) -> &'static str {
        match self {
            TypeMonde::Continents => "Le monde est fait de grands continents.",
            TypeMonde::Iles => "Le monde est un archipel : chaque contrée est une île, et l'on va de l'une à l'autre en bateau, de port en port.",
        }
    }
}

/// Ce qu'il faut traverser pour passer d'une contrée à l'autre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Passage {
    Mer,
    Desert,
    Lac,
    Montagne,
    /// Des terres sauvages, sans obstacle : seulement la distance.
    Plaine,
}

impl Passage {
    /// Le milieu d'un lieu d'où l'on quitte la contrée.
    pub fn milieu(self) -> &'static str {
        match self {
            Passage::Mer => "port",
            Passage::Desert => "desert",
            Passage::Lac => "lac",
            Passage::Montagne => "montagne",
            Passage::Plaine => "plaine",
        }
    }
    pub fn heures(self, alea: &mut Alea) -> i64 {
        let (a, b) = match self {
            Passage::Mer => (12, 30),
            Passage::Desert => (16, 28),
            Passage::Lac => (10, 16),
            Passage::Montagne => (14, 24),
            Passage::Plaine => (8, 20),
        };
        i64::from(alea.entre(a, b))
    }
}

/// Un côté de la carte occupé par ce qui sépare de la contrée voisine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bord {
    /// 0 ouest, 1 est, 2 nord, 3 sud.
    pub cote: u8,
    pub passage: Passage,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contree {
    pub nom: String,
    pub ile: bool,
    /// Côté de la carte : les lieux sont placés de 0 à cette valeur.
    pub etendue: i32,
    pub bords: Vec<Bord>,
    /// Ce que le joueur a réglé pour cette région seulement.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reglages: BTreeMap<String, i32>,
    /// Sa place sur la planète ; rien pour les mondes d'avant la 0.9.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<crate::planete::Cle>,
    /// Son coin nord-ouest, en unités de distance.
    #[serde(default)]
    pub origine: (i32, i32),
    /// Ce qui y domine : forêt, désert, montagne…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nature: Option<Nature>,
}

/// Ce que contient une contrée selon sa taille.
struct Taille {
    etendue: i32,
    lieux: (i32, i32),
    donjons: (i32, i32),
    villes: usize,
    villages: usize,
    sorties: usize,
}
const TAILLES: [Taille; 4] = [
    Taille { etendue: 100, lieux: (8, 12), donjons: (2, 3), villes: 1, villages: 2, sorties: 1 },
    Taille { etendue: 140, lieux: (14, 18), donjons: (3, 4), villes: 1, villages: 4, sorties: 2 },
    Taille { etendue: 190, lieux: (22, 28), donjons: (5, 6), villes: 2, villages: 6, sorties: 2 },
    Taille { etendue: 250, lieux: (34, 42), donjons: (7, 9), villes: 3, villages: 9, sorties: 3 },
];

/// Éloignement du centre d'une île, de 0 au milieu à 1 au bord de la carte : un carré aux coins ronds.
pub(crate) fn rayon_ile(x: f32, y: f32, etendue: f32) -> f32 {
    let f = |v: f32| (v / etendue * 2.0 - 1.0).abs().powf(2.2);
    (f(x) + f(y)).powf(1.0 / 2.2)
}
/// Là où passe le rivage d'une île.
pub(crate) const RIVAGE: f32 = 0.80;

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
    /// Réglés à la main sous le portrait, puis remplis par l'IA.
    #[serde(default, skip_serializing_if = "crate::apparence::Traits::vide")]
    pub traits: crate::apparence::Traits,
    #[serde(default, skip_serializing_if = "crate::apparence::Traits::vide")]
    pub traits_ia: crate::apparence::Traits,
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
    /// Son but et son secret ont été choisis.
    #[serde(default)]
    pub anime: bool,
    /// Le groupe sait ce qu'il veut, et l'a aidé à l'obtenir.
    #[serde(default)]
    pub but_su: bool,
    #[serde(default)]
    pub but_fait: bool,
    /// Jour où le groupe a essayé de l'aider.
    #[serde(default)]
    pub aide: Option<i64>,
    /// Jour où il a proposé de parler contre de l'argent.
    #[serde(default)]
    pub offre: Option<i64>,
    /// Jour où il a salué le retour du groupe.
    #[serde(default)]
    pub salue: i64,
    /// Son camp, parmi les factions de l'histoire.
    #[serde(default)]
    pub faction: Option<usize>,
}

/// Toujours le même nombre pour un même texte.
pub(crate) fn graine(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, o| (h ^ u64::from(o)).wrapping_mul(0x0100_0000_01b3))
}

const MEMOIRE_MAX: usize = 12;

impl Habitant {
    /// Une phrase, à la première personne, qu'il n'oubliera pas.
    pub fn retenir(&mut self, souvenir: &str) {
        if self.memoire.last().is_none_or(|d| d != souvenir) {
            self.memoire.push(souvenir.into());
            if self.memoire.len() > MEMOIRE_MAX {
                self.memoire.remove(0);
            }
        }
    }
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
    /// Jour où le groupe en a entendu parler.
    #[serde(default)]
    pub depuis: Option<i64>,
    /// De 0 à 3 : ce qui arrive quand personne ne s'en occupe.
    #[serde(default)]
    pub aggravee: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Monde {
    pub contrees: Vec<Contree>,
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

    /// Ce qui commence après ce lieu, si l'on peut y quitter la contrée.
    pub fn sortie(&self, lieu: usize) -> Option<Passage> {
        let l = &self.lieux[lieu];
        if let Some(d) = l.departs.first() {
            return Some(d.passage);
        }
        match (l.genre, l.milieu.as_str()) {
            (GenreLieu::Ville, "port") => Some(Passage::Mer),
            (GenreLieu::Frontiere, "plaine") => Some(Passage::Plaine),
            (GenreLieu::Frontiere, "desert") => Some(Passage::Desert),
            (GenreLieu::Frontiere, "lac") => Some(Passage::Lac),
            (GenreLieu::Frontiere, _) => Some(Passage::Montagne),
            _ => None,
        }
    }

    /// Le passage de frontière d'une contrée mène-t-il déjà quelque part ?
    pub fn frontiere_ouverte(&self, lieu: usize) -> bool {
        self.routes_de(lieu).any(|(_, v, _)| self.lieux[v].contree != self.lieux[lieu].contree)
    }

    /// Crée une contrée et renvoie son lieu d'arrivée : un port si l'on vient par la mer,
    /// un village sinon. `venue` : ce que le groupe traverse pour y arriver.
    pub fn ajouter_contree(&mut self, theme: &Theme, races: &[Race], genre: TypeMonde, venue: Option<Passage>, alea: &mut Alea) -> usize {
        let contree = self.contrees.len();
        let ile = genre == TypeMonde::Iles;
        // L'aventure commence dans une contrée petite ou moyenne ; ensuite, tout est possible.
        let d = alea.entre(1, 100);
        let t = &TAILLES[if contree == 0 { usize::from(d > 50) } else { [20, 55, 85].iter().filter(|s| d > **s).count() }];
        let noms = if ile && !theme.iles.is_empty() { &theme.iles } else { &theme.contrees };
        let nom = self.nom_neuf(noms, |m, n| m.contrees.iter().any(|c| c.nom == n), alea);

        let mut bords = vec![];
        if !ile {
            let mut cotes = vec![0, 1, 2, 3];
            alea.melanger(&mut cotes);
            let mut passages = vec![Passage::Desert, Passage::Lac, Passage::Montagne];
            alea.melanger(&mut passages);
            bords.extend(cotes.pop().filter(|_| venue.is_some()).map(|cote| Bord { cote, passage: venue.unwrap() }));
            bords.extend((0..t.sorties).filter_map(|i| Some(Bord { cote: cotes.pop()?, passage: passages[i % passages.len()] })));
        }
        let arrivees = usize::from(!ile && venue.is_some());
        self.contrees.push(Contree { nom, ile, etendue: t.etendue, bords: bords.clone(), reglages: BTreeMap::new(), region: None, origine: (0, 0), nature: None });
        let premier = self.lieux.len();

        let total = alea.entre(t.lieux.0, t.lieux.1) as usize;
        let par_mer = ile || venue == Some(Passage::Mer);
        // Le lieu d'arrivée, puis la ville ou le village que l'on connaît aussi dès le départ.
        let mut plan: Vec<(GenreLieu, Option<Bord>)> = if par_mer { vec![(GenreLieu::Ville, None), (GenreLieu::Village, None)] } else { vec![(GenreLieu::Village, None), (GenreLieu::Ville, None)] };
        plan.extend(bords.iter().skip(arrivees).map(|b| (GenreLieu::Frontiere, Some(*b))));
        plan.extend((1..t.villes).map(|_| (GenreLieu::Ville, None)));
        let villages = t.villages + usize::from(t.etendue == 100 && total >= 10);
        plan.extend((1..villages).map(|_| (GenreLieu::Village, None)));
        let donjons = if t.etendue == 100 { if total >= 11 { 3 } else { 2 } } else { alea.entre(t.donjons.0, t.donjons.1) };
        plan.extend((0..donjons).map(|_| (GenreLieu::Donjon, None)));
        while plan.len() < total {
            plan.push((GenreLieu::Sauvage, None));
        }
        for (i, (g, bord)) in plan.iter().enumerate() {
            let port = *g == GenreLieu::Ville && (ile || (par_mer && i == 0));
            let bord = bord.or_else(|| bords.first().copied().filter(|_| i == 0 && arrivees == 1));
            let (x, y) = self.place(contree, premier, *g, i == 0, bord, alea);
            let milieu = if port { Some("port") } else { bord.filter(|_| *g == GenreLieu::Frontiere).map(|b| b.passage.milieu()) };
            self.ajouter_lieu(theme, contree, *g, milieu, x, y, alea);
        }
        self.relier(premier, alea);
        self.peupler(theme, races, premier, alea);
        self.proposer_quetes(theme, premier, contree, alea);
        // Au départ, on connaît le lieu d'arrivée et la ville ou le village le plus utile.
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

    /// Une place pas trop près des autres. On arrive au centre, ou du côté d'où l'on vient ;
    /// un passage est au bord, et les villes d'une île sont sur la côte.
    fn place(&self, contree: usize, premier: usize, g: GenreLieu, depart: bool, bord: Option<Bord>, alea: &mut Alea) -> (i32, i32) {
        let c = &self.contrees[contree];
        let e = c.etendue;
        let part = |p: i32| e * p / 100;
        let mut mieux = ((e / 2, e / 2), -1);
        let ecart = 22 + (e - 100) / 30;
        for _ in 0..60 {
            let p = if let Some(b) = bord {
                let (fond, large) = if depart { (alea.entre(19, 25), alea.entre(part(25), part(75))) } else { (if b.passage == Passage::Lac { alea.entre(14, 17) } else { alea.entre(10, 13) }, alea.entre(part(18), part(82))) };
                match b.cote {
                    0 => (fond, large),
                    1 => (e - fond, large),
                    2 => (large, fond),
                    _ => (large, e - fond),
                }
            } else if c.ile {
                let (x, y) = (alea.entre(0, e), alea.entre(0, e));
                let r = rayon_ile(x as f32, y as f32, e as f32).max(0.05);
                if g == GenreLieu::Ville {
                    // Ramené sur le rivage, dans la même direction.
                    let k = RIVAGE / r;
                    let sur = |v: i32| (e as f32 / 2.0 + (v as f32 - e as f32 / 2.0) * k).round() as i32;
                    (sur(x), sur(y))
                } else if r < 0.66 {
                    (x, y)
                } else {
                    continue;
                }
            } else if depart {
                (alea.entre(part(35), part(65)), alea.entre(part(35), part(65)))
            } else {
                let marge = |cote: u8| if c.bords.iter().any(|b| b.cote == cote) { 24 } else { 10 };
                (alea.entre(marge(0), e - marge(1)), alea.entre(marge(2), e - marge(3)))
            };
            let d = self.lieux[premier..].iter().map(|l| (l.x - p.0).pow(2) + (l.y - p.1).pow(2)).min().unwrap_or(i32::MAX);
            if d > mieux.1 {
                mieux = (p, d);
            }
            // Assez loin : on s'arrête, pour garder des distances variées.
            if d > ecart * ecart {
                break;
            }
        }
        mieux.0
    }

    fn ajouter_lieu(&mut self, theme: &Theme, contree: usize, g: GenreLieu, milieu: Option<&str>, x: i32, y: i32, alea: &mut Alea) {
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
            departs: vec![],
            nature: None,
            sommet: false,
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
            let salles = alea.entre(regle(R::SallesMin), regle(R::SallesMax)) as usize + contree.min(4);
            lieu.donjon = Some(self.donjons.len());
            self.donjons.push(Donjon::creer(&lieu.nom, forme, salles, ambiances, alea.suivant()));
        } else {
            let mut types: Vec<&TypeLieu> = theme.lieux.iter().filter(|t| t.genre == g).collect();
            // Un port seulement là où l'on attend un port, un col devant les montagnes…
            if g != GenreLieu::Sauvage {
                let juste = |t: &&TypeLieu| if g == GenreLieu::Frontiere { Some(t.milieu.as_str()) == milieu } else { (t.milieu == "port") == (milieu == Some("port")) };
                if types.iter().any(juste) {
                    types.retain(juste);
                }
            }
            let t = *alea.choisir(&types);
            lieu.nom = self.nom_neuf(&t.noms, pris, alea);
            lieu.sorte = t.nom.clone();
            lieu.description = alea.choisir(&t.descriptions).clone();
            if !t.milieu.is_empty() {
                lieu.milieu = t.milieu.clone();
            }
            if let Some(m) = milieu {
                lieu.milieu = m.into();
            }
        }
        self.lieux.push(lieu);
    }

    /// L'arbre le plus court, puis quelques routes en plus parmi les plus courtes.
    pub(crate) fn relier(&mut self, premier: usize, alea: &mut Alea) {
        let n = self.lieux.len();
        let dist = |a: usize, b: usize| {
            let (a, b) = (&self.lieux[a], &self.lieux[b]);
            f64::from((a.x - b.x).pow(2) + (a.y - b.y).pow(2)).sqrt()
        };
        let mut paires: Vec<(usize, usize, f64)> =
            (premier..n).flat_map(|a| (a + 1..n).map(move |b| (a, b))).map(|(a, b)| (a, b, dist(a, b))).collect();
        paires.sort_by(|x, y| x.2.total_cmp(&y.2));
        let mut comp: Vec<usize> = (0..n).collect();
        let (mut routes, mut extra) = (vec![], alea.entre(2, 3) + (n - premier) as i32 / 8);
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
            routes.push(Route { a, b, heures: ((d / 7.0 * f64::from(regle(R::Distances)) / 100.0).round() as i64).max(1) });
        }
        self.routes.extend(routes);
    }

    pub(crate) fn peupler(&mut self, theme: &Theme, races: &[Race], premier: usize, alea: &mut Alea) {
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

    /// Une quête par donjon, dont une au village d'arrivée. Plus on est loin du départ, plus elle rapporte.
    pub(crate) fn proposer_quetes(&mut self, theme: &Theme, premier: usize, loin: usize, alea: &mut Alea) {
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
            let recompense = part(100 + 40 * loin.min(10) as i32 + 10 * alea.entre(0, 4), R::QueteGain);
            self.quetes.push(Quete { titre, texte, but, objet, donneur, donjon, recompense, etat: EtatQuete::Cachee, depuis: None, aggravee: 0 });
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
        for g in 0..120 {
            let mut m = Monde::default();
            let mut a = Alea::new(g);
            let genre = if g % 2 == 0 { TypeMonde::Iles } else { TypeMonde::Continents };
            for c in 0..4 {
                let venue = (c > 0).then(|| if genre == TypeMonde::Iles { Passage::Mer } else { [Passage::Desert, Passage::Lac, Passage::Montagne][c % 3] });
                let depart = m.ajouter_contree(&t, &t.races, genre, venue, &mut a);
                let contree = m.contrees[c].clone();
                let n = m.lieux.len() - depart;
                let taille = TAILLES.iter().find(|t| t.etendue == contree.etendue).unwrap();
                assert!((taille.lieux.0..=taille.lieux.1).contains(&(n as i32)), "{n}");
                assert!(c > 0 || contree.etendue <= 140);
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
                // On peut toujours en sortir : par un port sur une île, par un passage sinon.
                let sorties: Vec<Passage> = (depart..m.lieux.len()).filter_map(|l| m.sortie(l)).collect();
                assert!(sorties.len() >= taille.sorties.min(taille.villes));
                assert!(sorties.iter().all(|s| (*s == Passage::Mer) == contree.ile) && contree.ile == contree.bords.is_empty());
                assert!(m.lieux[depart..].iter().all(|l| (0..=contree.etendue).contains(&l.x) && (0..=contree.etendue).contains(&l.y)));
            }
            let mut noms: Vec<_> = m.lieux.iter().map(|l| &l.nom).collect();
            noms.sort();
            noms.dedup();
            assert_eq!(noms.len(), m.lieux.len());
            assert_eq!(m.quetes.len(), m.donjons.len());
        }
    }
}
