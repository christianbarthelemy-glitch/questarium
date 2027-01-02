//! La partie : son état complet, les choix offerts au joueur et leurs conséquences.
use crate::planete::{Cle, Planete, Recette};
use crate::reglementation::{R, Regles, part, regle};
use crate::combat::*;
use crate::destin::Destin;
use crate::donjon::{Contenu, EtatPassage};
use crate::hasard::Alea;
use crate::image::Sujet;
use crate::charme::{ObjetMagique, Sort};
use crate::libre::Plan;
use crate::magie::GesteMagie;
use crate::monde::{But, EtatQuete, Habitant, Monde, Passage, Quete, Route, TypeMonde};
use crate::personnage::{Etat, Fiche, Personnage};
use crate::race::{Dons, Race, trouver_race};
use crate::recit;
use crate::regles::*;
use crate::theme::{GenreLieu, Theme};
use crate::{Erreur, Resultat};
use serde::{Deserialize, Serialize};

/// Les parties d'avant la version 5 (Questarium 0.7) ne s'ouvrent plus : le monde et le
/// découpage du récit ont trop changé.
pub const VERSION: u32 = 6;
pub const GROUPE_MAX: usize = 4;
const JOUR: i64 = 24 * 60;
/// Ce que demande quelqu'un qui ne voulait pas parler.
const PRIX_PAROLE: i32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tonalite {
    Serieuse,
    Humoristique,
    Dramatique,
    Cosy,
    Epique,
    Horreur,
    Mystere,
}

/// Ce que le joueur choisit en commençant.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Options {
    pub titre: String,
    pub theme: String,
    pub tonalite: Tonalite,
    pub difficulte: Difficulte,
    pub mort_definitive: bool,
    /// Début d'aventure écrit par le joueur (facultatif).
    #[serde(default)]
    pub debut: String,
    pub groupe: Vec<Fiche>,
    #[serde(default)]
    pub type_monde: TypeMonde,
    #[serde(default)]
    pub graine: Option<u64>,
    /// Les règles que le joueur a changées.
    #[serde(default)]
    pub regles: Regles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreEntree {
    Recit,
    Action,
    /// Ce que le joueur vient de choisir, en petit : « Vous avancez vers la salle 4. »
    Geste,
    Combat,
    Info,
    /// Texte de l'IA, qui raconte les entrées précédentes.
    Conte,
    /// Image dessinée par l'IA ; le texte est sa légende.
    Image,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entree {
    pub n: u64,
    pub minutes: i64,
    pub genre: GenreEntree,
    pub texte: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tirage: Option<Tirage>,
    /// Pour un conte : première entrée racontée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depuis: Option<u64>,
    /// Lieu où cela se passe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lieu: Option<usize>,
    /// Pour une image : son chemin dans le dossier de la partie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Chapitre de l'histoire où cela se passe.
    #[serde(default)]
    pub chapitre: usize,
}

/// Un chapitre finit avec une quête, un livre quand il ne reste plus de quête.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chapitre {
    pub livre: usize,
    /// « Chapitre 2 », puis le nom de la quête qui l'a terminé.
    pub titre: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DansDonjon {
    pub donjon: usize,
    pub salle: usize,
    pub precedente: usize,
}

/// Des adversaires repérés avant qu'ils ne voient le groupe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Menace {
    pub adversaires: Vec<Combattant>,
    /// D'où vient le groupe, pour rebrousser chemin sur une route.
    pub origine: Option<usize>,
}

/// Ce que le groupe a appris, et de qui.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Information {
    pub jour: i64,
    pub source: String,
    #[serde(default)]
    pub habitant: Option<usize>,
    pub texte: String,
}
const INFORMATIONS_MAX: usize = 300;

fn eau_de_depart() -> i32 {
    8
}
fn vivres_de_depart() -> i32 {
    20
}

/// Un endroit de la planète nommé par le joueur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Repere {
    pub nom: String,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Partie {
    pub version: u32,
    pub titre: String,
    pub theme: String,
    pub tonalite: Tonalite,
    pub difficulte: Difficulte,
    #[serde(default)]
    pub regles: Regles,
    /// Ce qui décide de la planète. Rien pour une aventure d'avant la 0.9 : ses cartes restent les siennes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planete: Option<Recette>,
    /// Ce que le groupe a vu de la planète : des ronds (x, y, rayon).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vu: Vec<(i32, i32, i32)>,
    /// Des endroits de la planète à qui le joueur a donné un nom.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reperes: Vec<Repere>,
    /// Rations portées par le groupe.
    #[serde(default = "vivres_de_depart")]
    pub vivres: i32,
    /// Gourdes pleines, quand on gère la soif.
    #[serde(default = "eau_de_depart")]
    pub eau: i32,
    /// Loin des villages, même si le trajet a commencé dans l'un d'eux.
    #[serde(skip)]
    pub en_route: bool,
    /// Dans le paysage, entre deux lieux.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marche: Option<crate::marche::Marche>,
    pub mort_definitive: bool,
    pub debut: String,
    pub graine: u64,
    pub alea: Alea,
    /// Temps écoulé depuis le premier jour à minuit.
    pub minutes: i64,
    pub meteo: String,
    pub or: i32,
    pub remedes: i32,
    pub groupe: Vec<Personnage>,
    pub monde: Monde,
    pub lieu: usize,
    pub donjon: Option<DansDonjon>,
    pub menace: Option<Menace>,
    pub combat: Option<Combat>,
    /// Jour du dernier soin reçu, par personnage : un par jour.
    pub soignes: Vec<Option<i64>>,
    /// Objets obtenus par des actions libres : une corde, une lettre, un masque…
    #[serde(default)]
    pub objets: Vec<String>,
    /// Objets magiques que personne ne porte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sac: Vec<ObjetMagique>,
    /// Numéro du dernier objet magique entré dans cette partie.
    #[serde(default)]
    pub prochain_objet: u32,
    /// Ce que le groupe a déjà acheté aux enchanteurs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub achats_magiques: Vec<String>,
    /// Les sorts inventés par le joueur et gardés.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grimoire: Vec<Sort>,
    /// Le dernier sort inventé, qu'il peut encore garder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dernier_sort: Option<(usize, Sort)>,
    /// Le prochain voyage dure deux fois moins longtemps.
    #[serde(default)]
    pub vent: bool,
    /// Un sort a chassé les nuages jusqu'à cette minute.
    #[serde(default)]
    pub ciel_clair: i64,
    /// Ce que le monde retient des actes du groupe.
    #[serde(default)]
    pub souvenirs: Vec<String>,
    /// Tout ce que le groupe a appris en parlant ou en cherchant.
    #[serde(default)]
    pub informations: Vec<Information>,
    /// Les races de cette aventure : celles du thème, corrigées ou complétées par le joueur.
    #[serde(default)]
    pub races: Vec<Race>,
    /// Ce que le joueur a écrit sur le monde de cette aventure : lois, coutumes, histoire.
    #[serde(default)]
    pub univers: String,
    /// Le joueur vient de proposer à quelqu'un de l'accompagner.
    #[serde(default)]
    pub invitation: bool,
    /// La prochaine action risquée est plus facile.
    #[serde(default)]
    pub avantage: bool,
    /// La prochaine action risquée est plus difficile.
    #[serde(default)]
    pub desavantage: bool,
    /// Exploits et désastres de l'action en cours, dont les conséquences restent à tirer.
    #[serde(skip)]
    pub suites: Vec<(usize, Competence, Issue)>,
    /// Or gagné par des actions libres : jour, montant.
    #[serde(default)]
    pub or_libre: (i64, i32),
    /// Habitant contre qui le groupe se bat.
    #[serde(default)]
    pub combat_habitant: Option<usize>,
    /// C'est lui qui a attaqué : personne n'en voudra au groupe.
    #[serde(default)]
    pub agresse: bool,
    /// Contrées dont l'histoire est finie, et dont le jeu a déjà montré la suite.
    #[serde(default)]
    pub finies: Vec<usize>,
    /// Pour les contrées à venir ; celles qui existent ne changent pas.
    pub type_monde: TypeMonde,
    /// L'histoire : des livres, des chapitres, et ce qui attend la prochaine action.
    pub livres: Vec<String>,
    pub chapitres: Vec<Chapitre>,
    #[serde(default)]
    pub chapitre_fini: bool,
    /// Titre du livre suivant, quand celui-ci est terminé.
    #[serde(default)]
    pub livre_suivant: Option<String>,
    /// Dernière entrée du journal racontée par l'IA.
    #[serde(default)]
    pub racontee: u64,
    pub perdue: bool,
    /// Ce qui bouge sans attendre le joueur.
    #[serde(default)]
    pub destin: Destin,
    /// Numéro de la dernière entrée du journal.
    pub derniere: u64,
    /// Entrées créées depuis le dernier enregistrement.
    #[serde(skip)]
    pub nouvelles: Vec<Entree>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Moyen {
    Crocheter,
    Forcer,
}

/// Une action du joueur. `personnage` est la place dans le groupe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Voyager { route: usize },
    /// Vers un lieu connu de la région, d'étape en étape.
    Itineraire { lieu: usize },
    /// De la pleine nature à un lieu connu.
    Rallier { lieu: usize },
    PasserFrontiere,
    /// Quitter la région vers une autre, connue de nom ou pas du tout.
    Expedition { vers: Cle },
    /// Grimper pour voir loin.
    Sommet { personnage: usize },
    /// Chasser, pêcher ou cueillir.
    Cueillir { personnage: usize },
    /// Boire et remplir les gourdes, ou chercher de l'eau.
    Puiser { personnage: usize },
    /// Deux heures de sommeil, n'importe où.
    Somme,
    AcheterVivres { nombre: i32 },
    /// D'une contrée où tout est fini, partir droit vers la suivante.
    GagnerContree { lieu: usize },
    Explorer { personnage: usize },
    Auberge,
    Camper { personnage: usize },
    AcheterRemede,
    AcheterArme { objet: String, personnage: usize },
    AcheterArmure { objet: String, personnage: usize },
    Discuter { habitant: usize, competence: Competence, personnage: usize },
    AccepterQuete { quete: usize },
    RendreQuete { quete: usize },
    EntrerDonjon,
    SortirDonjon,
    Avancer { passage: usize },
    Ouvrir { passage: usize, moyen: Moyen, personnage: usize },
    Fouiller { personnage: usize },
    Soigner { cible: usize, personnage: usize },
    BoireRemede { personnage: usize },
    /// Face à une menace repérée.
    Surprendre,
    Contourner { personnage: usize },
    Rebrousser,
    Combat { geste: Geste },
    CombatAutomatique,
    /// Proposer à un habitant de devenir un personnage du groupe.
    Recruter { habitant: usize, personnage: usize },
    /// Laisser partir un habitant qui voyage avec le groupe.
    Congedier { habitant: usize },
    /// Laisser partir un personnage du groupe : il devient un habitant comme un autre.
    Separer { heros: usize },
    /// Ne plus montrer un mort dans la liste des personnages. Sa fiche reste.
    Retirer { heros: usize },
    /// Un nouveau personnage prend la place d'un mort.
    Rejoindre { fiche: Fiche },
    /// Laisser passer les heures jusqu'au retour de quelqu'un.
    Attendre { heure: i64 },
    /// Aider un habitant à obtenir ce qu'il veut.
    Aider { habitant: usize, personnage: usize },
    /// Il veut bien parler, mais pas pour rien.
    Payer { habitant: usize },
    /// Régler une dispute : pour l'un des deux, ou en les laissant s'expliquer.
    Trancher { pour: Option<usize> },
    Calmer { personnage: usize },
    /// Finir ici ce qu'un personnage porte en lui.
    QuetePersonnelle { heros: usize },
    /// Sorts et objets magiques.
    Magie { faire: GesteMagie },
    /// Action libre, écrite par le joueur et traduite en plan (par l'IA ou à la main).
    Libre { plan: Plan, intention: String },
}

impl Action {
    fn personnage(&mut self) -> Option<&mut usize> {
        match self {
            Action::Explorer { personnage }
            | Action::Sommet { personnage }
            | Action::Cueillir { personnage }
            | Action::Puiser { personnage }
            | Action::Camper { personnage }
            | Action::AcheterArme { personnage, .. }
            | Action::AcheterArmure { personnage, .. }
            | Action::Discuter { personnage, .. }
            | Action::Recruter { personnage, .. }
            | Action::Aider { personnage, .. }
            | Action::Calmer { personnage }
            | Action::Ouvrir { personnage, .. }
            | Action::Fouiller { personnage }
            | Action::Soigner { personnage, .. }
            | Action::BoireRemede { personnage }
            | Action::Magie { faire: GesteMagie::Mediter { personnage } }
            | Action::Contourner { personnage } => Some(personnage),
            _ => None,
        }
    }
    /// La même action, faite par un autre.
    pub(crate) fn par(mut self, qui: usize) -> Action {
        if let Some(p) = self.personnage() {
            *p = qui;
        }
        self
    }
    /// Sépare l'action de celui qui la fait.
    fn separer(&self) -> (Action, Option<usize>) {
        let mut a = self.clone();
        let p = a.personnage().map(std::mem::take);
        (a, p)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Acteur {
    pub personnage: usize,
    pub nom: String,
    pub chance: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Categorie {
    Quete,
    Combat,
    Avancer,
    Agir,
    Parler,
    Acheter,
    Soigner,
    Voyager,
    /// Dans la fiche d'un personnage plutôt que parmi les actions.
    Groupe,
}

/// Une action possible maintenant, prête à afficher.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choix {
    pub categorie: Categorie,
    pub libelle: String,
    pub detail: String,
    pub chance: Option<i32>,
    /// Personnages qui peuvent le faire, le meilleur en premier. Vide : tout le groupe.
    pub acteurs: Vec<Acteur>,
    pub action: Action,
}

impl Partie {
    pub fn nouvelle(o: Options, graine: u64) -> Resultat<Partie> {
        let mut theme = Theme::trouver(&o.theme)?;
        o.regles.appliquer(o.difficulte, None);
        o.regles.appliquer_au_theme(&mut theme);
        if !(1..=GROUPE_MAX).contains(&o.groupe.len()) {
            return Err(Erreur::Regle("Le groupe compte de un à quatre personnages.".into()));
        }
        let titre = o.titre.trim();
        if titre.is_empty() {
            return Err(Erreur::Regle("Donnez un titre à la partie.".into()));
        }
        let mut races = theme.races.clone();
        o.groupe.iter().for_each(|f| ajouter_race(&mut races, f));
        let groupe = o.groupe.iter().map(|f| Personnage::creer_parmi(&theme, &races, f)).collect::<Resultat<Vec<_>>>()?;
        let mut noms: Vec<String> = groupe.iter().map(|p| p.nom.to_lowercase()).collect();
        noms.sort();
        if noms.windows(2).any(|w| w[0] == w[1]) {
            return Err(Erreur::Regle("Deux personnages portent le même nom.".into()));
        }
        let graine = o.graine.unwrap_or(graine);
        let alea = Alea::new(graine);
        let mut monde = Monde::default();
        let recette = Recette::nouvelle(graine, o.type_monde);
        let planete = Planete::de(recette);
        let lieu = monde.ajouter_region(&sans_homonymes(&theme, &groupe), &races_sans_homonymes(&races, &groupe), &planete, planete.region_de_depart());
        let livres = vec![monde.contrees[0].nom.clone()];
        monde.lieux[lieu].visite = true;
        monde.quetes[0].etat = EtatQuete::Proposee;
        let donneur = monde.quetes[0].donneur;
        monde.habitants[donneur].rencontre = true;
        monde.habitants[donneur].attitude = monde.habitants[donneur].attitude.max(0);
        let mut p = Partie {
            version: VERSION,
            titre: titre.into(),
            theme: theme.id.clone(),
            tonalite: o.tonalite,
            difficulte: o.difficulte,
            regles: o.regles,
            mort_definitive: o.mort_definitive && o.tonalite != Tonalite::Cosy,
            debut: o.debut.trim().into(),
            graine,
            alea,
            minutes: 8 * 60,
            meteo: String::new(),
            planete: Some(recette),
            vu: vec![],
            reperes: vec![],
            vivres: 6 * groupe.len() as i32,
            eau: regle(R::EauMax) * groupe.len() as i32,
            en_route: false,
            marche: None,
            or: regle(R::OrDepart) * groupe.len() as i32,
            remedes: regle(R::RemedesDepart),
            soignes: vec![None; groupe.len()],
            objets: vec![],
            sac: vec![],
            prochain_objet: 0,
            achats_magiques: vec![],
            grimoire: vec![],
            dernier_sort: None,
            vent: false,
            ciel_clair: 0,
            souvenirs: vec![],
            informations: vec![],
            races,
            univers: String::new(),
            invitation: false,
            avantage: false,
            desavantage: false,
            suites: vec![],
            or_libre: (0, 0),
            combat_habitant: None,
            agresse: false,
            finies: vec![],
            type_monde: o.type_monde,
            livres,
            chapitres: vec![Chapitre { livre: 0, titre: "Chapitre 1".into() }],
            chapitre_fini: false,
            livre_suivant: None,
            racontee: 0,
            groupe,
            monde,
            lieu,
            donjon: None,
            menace: None,
            combat: None,
            perdue: false,
            destin: Destin::default(),
            derniere: 0,
            nouvelles: vec![],
        };
        p.regarder_le_ciel();
        p.voir(lieu, 34);
        if !p.debut.is_empty() {
            p.dire(p.debut.clone());
        }
        let l = &p.monde.lieux[lieu];
        let h = &p.monde.habitants[donneur];
        let texte = format!(
            "{} : {}. {} {}, {} plutôt {}, vous fait signe : « {} Accepteriez-vous d'y aller ? »",
            p.monde.contrees[0].nom, l.nom, l.description, h.nom, h.metier, h.temperament, p.monde.quetes[0].texte
        );
        p.dire(texte);
        p.preparer_le_destin();
        p.monde.quetes[0].depuis = Some(1);
        Ok(p)
    }

    pub fn theme(&self) -> Theme {
        let mut t = Theme::trouver(&self.theme).expect("thème vérifié à l'ouverture");
        self.regles.appliquer_au_theme(&mut t);
        t.sorts.extend(self.grimoire.iter().cloned());
        t
    }
    /// Les règles de cette aventure, là où se trouve le groupe. À appeler avant de lire ou de
    /// jouer quoi que ce soit : une autre aventure a pu passer entre-temps.
    pub fn appliquer_regles(&self) {
        let zone = self.monde.lieux.get(self.lieu).and_then(|l| self.monde.contrees.get(l.contree)).map(|c| &c.reglages);
        self.regles.appliquer(self.difficulte, zone);
    }
    pub fn jour(&self) -> i64 {
        self.minutes / JOUR + 1
    }

    // ------------------------------------------------------------- journal

    pub(crate) fn noter(&mut self, genre: GenreEntree, texte: String, tirage: Option<Tirage>) {
        self.ajouter(Entree { n: 0, minutes: 0, genre, texte, tirage, depuis: None, lieu: None, image: None, chapitre: 0 });
    }
    fn ajouter(&mut self, e: Entree) {
        self.derniere += 1;
        self.nouvelles.push(Entree { n: self.derniere, minutes: self.minutes, lieu: Some(self.lieu), chapitre: self.chapitres.len() - 1, ..e });
    }

    /// Ouvre le chapitre ou le livre suivant. Seulement quand le joueur agit : le récit de
    /// l'IA sur la fin d'une quête appartient encore au chapitre de cette quête.
    pub(crate) fn tourner_la_page(&mut self) {
        let livre = self.livre_suivant.take();
        if !std::mem::take(&mut self.chapitre_fini) && livre.is_none() {
            return;
        }
        self.livres.extend(livre);
        let livre = self.livres.len() - 1;
        let numero = self.chapitres.iter().filter(|c| c.livre == livre).count() + 1;
        self.chapitres.push(Chapitre { livre, titre: format!("Chapitre {numero}") });
    }
    pub(crate) fn dire(&mut self, t: impl Into<String>) {
        self.noter(GenreEntree::Recit, t.into(), None);
    }
    pub(crate) fn informer(&mut self, t: impl Into<String>) {
        self.noter(GenreEntree::Info, t.into(), None);
    }

    /// Un personnage tente quelque chose que le joueur a voulu. Un exploit ou un désastre aura des suites.
    pub(crate) fn essayer(&mut self, qui: usize, c: Competence, modificateur: i32, recit: impl Fn(&str, Issue) -> String) -> Issue {
        let elan = self.prendre_elan();
        let issue = self.subir(qui, c, modificateur + elan, recit);
        if matches!(issue, Issue::Exceptionnelle | Issue::EchecCritique) {
            self.suites.push((qui, c, issue));
        }
        issue
    }
    /// Une épreuve que personne n'a demandée : tirage, marque de progression, récit.
    pub(crate) fn subir(&mut self, qui: usize, c: Competence, modificateur: i32, recit: impl Fn(&str, Issue) -> String) -> Issue {
        let t = self.theme();
        let chance = self.groupe[qui].chance(c, modificateur + regle(R::BonusActions) + self.don_du_lieu(&self.groupe[qui], c));
        let nom = self.groupe[qui].nom.clone();
        let tirage = tirer(&mut self.alea, &nom, t.competence(c), chance);
        let issue = tirage.issue;
        self.groupe[qui].marquer(c, issue);
        self.noter(GenreEntree::Recit, recit(&nom, issue), Some(tirage));
        issue
    }

    // ------------------------------------------------------------- choix

    /// Certaines races voient et se cachent mieux dans l'obscurité d'un donjon.
    fn don_du_lieu(&self, p: &Personnage, c: Competence) -> i32 {
        if self.donjon.is_some() && matches!(c, Competence::Perception | Competence::Discretion) { p.dons.penombre } else { 0 }
    }

    /// « naine » ; vide si la race n'est pas précisée.
    pub fn race_de(&self, race: &str, genre: crate::personnage::Genre) -> String {
        trouver_race(&self.races, race).map_or_else(|| race.to_string(), |r| r.accorder(genre)).to_lowercase()
    }

    pub fn vivants(&self) -> usize {
        self.groupe.iter().filter(|p| p.vivant()).count()
    }

    fn debout(&self) -> impl Iterator<Item = (usize, &Personnage)> {
        self.groupe.iter().enumerate().filter(|(_, p)| p.debout())
    }

    fn acteurs(&self, c: Competence, modificateur: i32) -> Vec<Acteur> {
        let m = modificateur + regle(R::BonusActions) + self.elan();
        let mut v: Vec<Acteur> = self
            .debout()
            .map(|(i, p)| Acteur { personnage: i, nom: p.nom.clone(), chance: Some(p.chance(c, m + self.don_du_lieu(p, c))) })
            .collect();
        v.sort_by_key(|a| -a.chance.unwrap_or(0));
        v
    }
    fn meilleur(&self, c: Competence) -> usize {
        self.acteurs(c, 0).first().map_or(0, |a| a.personnage)
    }

    pub(crate) fn offre(&self, categorie: Categorie, libelle: impl Into<String>, detail: impl Into<String>, acteurs: Vec<Acteur>, mut action: Action) -> Choix {
        if let (Some(p), Some(a)) = (action.personnage(), acteurs.first()) {
            *p = a.personnage;
        }
        Choix {
            categorie,
            libelle: libelle.into(),
            detail: detail.into(),
            chance: acteurs.first().and_then(|a| a.chance),
            acteurs,
            action,
        }
    }

    pub fn choix(&self) -> Vec<Choix> {
        self.appliquer_regles();
        if self.perdue {
            return vec![];
        }
        if let Some(c) = &self.combat {
            return self.choix_combat(c);
        }
        if let Some(m) = &self.menace {
            return self.choix_menace(m);
        }
        let mut v = if self.donjon.is_some() { self.choix_donjon() } else { self.choix_lieu() };
        v.extend(self.choix_destin());
        v.extend(self.choix_soins());
        let tetes: Vec<Acteur> = self.debout().filter(|(i, _)| self.peut_mediter(*i)).map(|(i, p)| Acteur { personnage: i, nom: format!("{} ({}/{})", p.nom, p.energie, p.energie_max()), chance: None }).collect();
        if !tetes.is_empty() {
            v.push(self.offre(Categorie::Agir, "Méditer", "Une heure, une fois par jour. Rend un tiers de l'énergie.", tetes, Action::Magie { faire: GesteMagie::Mediter { personnage: 0 } }));
        }
        v.extend(self.choix_groupe());
        v
    }

    /// Se séparer de n'importe qui, partout sauf dans un donjon, tant qu'il reste quelqu'un.
    fn choix_groupe(&self) -> Vec<Choix> {
        if self.donjon.is_some() {
            return vec![];
        }
        let compagnons = self.presents().filter(|(_, h)| h.suit).map(|(i, h)| (h.nom.as_str(), "Ne voyage plus avec vous.", Action::Congedier { habitant: i }));
        let seul = self.debout().count() < 2;
        let heros = self.debout().filter(|_| !seul).map(|(i, p)| (p.nom.as_str(), "Quitte le groupe et devient un habitant du monde.", Action::Separer { heros: i }));
        compagnons.chain(heros).map(|(nom, detail, a)| self.offre(Categorie::Groupe, format!("Se séparer de {nom}"), detail, vec![], a)).collect()
    }

    /// Les compagnons, leurs disputes et leurs quêtes ; les habitants et leurs heures.
    fn choix_destin(&self) -> Vec<Choix> {
        let mut v = vec![];
        for (i, m) in self.quetes_personnelles_ici() {
            let p = &self.groupe[i];
            let chance = p.chance(m.competence, 10 + regle(R::BonusActions) + self.elan());
            let mut c = self.offre(Categorie::Quete, format!("Quête de {} : {}", p.nom, m.titre), "Deux heures. C'est à cette personne seule de le faire.", vec![], Action::QuetePersonnelle { heros: i });
            c.chance = Some(chance);
            v.push(c);
        }
        if let Some(d) = &self.destin.dispute {
            let nom = |i: usize| &self.groupe[i].nom;
            let titre = format!("Dispute entre {} et {}", nom(d.a), nom(d.b));
            v.push(self.offre(Categorie::Parler, format!("Calmer {} et {}", nom(d.a), nom(d.b)), format!("{titre}. Peut les rapprocher."), self.acteurs(Competence::Commandement, 10), Action::Calmer { personnage: 0 }));
            for i in [d.a, d.b] {
                v.push(self.offre(Categorie::Parler, format!("Donner raison à {}", nom(i)), format!("{titre}. L'autre s'en souviendra."), vec![], Action::Trancher { pour: Some(i) }));
            }
            v.push(self.offre(Categorie::Parler, "Les laisser s'expliquer", format!("{titre}. Cela peut finir bien, ou mal."), vec![], Action::Trancher { pour: None }));
        }
        if self.donjon.is_some() {
            return v;
        }
        for (i, h) in self.presents() {
            if h.offre == Some(self.jour()) && self.or >= PRIX_PAROLE {
                v.push(self.offre(Categorie::Parler, format!("Payer {} pour le faire parler", h.nom), format!("{PRIX_PAROLE} {}", self.theme().monnaie), vec![], Action::Payer { habitant: i }));
            }
            if let Some(c) = self.aide_possible(i) {
                v.push(self.offre(Categorie::Parler, format!("Aider {}", h.nom), format!("{}. Quatre heures.", h.but), self.acteurs(c, 10), Action::Aider { habitant: i, personnage: 0 }));
            }
        }
        let occupes = self.occupes();
        if let Some(h) = occupes.iter().map(|(_, o)| o.jusque).min_by_key(|j| (j * 60 - self.minutes % JOUR).rem_euclid(JOUR)) {
            let noms: Vec<&str> = occupes.iter().filter(|(_, o)| o.jusque == h).map(|(i, _)| self.monde.habitants[*i].nom.as_str()).collect();
            v.push(self.offre(Categorie::Agir, format!("Attendre jusqu'à {h} h"), format!("Vous pourrez alors voir : {}.", recit::liste(&noms)), vec![], Action::Attendre { heure: h }));
        }
        v
    }

    /// Un mort peut quitter la liste à tout moment, sauf en plein combat.
    pub fn peut_retirer(&self, heros: usize) -> bool {
        self.combat.is_none() && !self.perdue && self.groupe.get(heros).is_some_and(|p| p.etat == Etat::Mort && !p.retire)
    }

    fn choix_combat(&self, c: &Combat) -> Vec<Choix> {
        let t = self.theme();
        let moi = c.actif();
        let h = &c.combattants[moi];
        let geste = |libelle: String, detail: &str, chance: Option<i32>, geste: Geste| Choix {
            categorie: Categorie::Combat,
            libelle,
            detail: detail.into(),
            chance,
            acteurs: vec![],
            action: Action::Combat { geste },
        };
        let mut v = vec![];
        let ennemis: Vec<usize> = c.camp(false).collect();
        for &e in &ennemis {
            v.push(geste(format!("Attaquer {}", c.combattants[e].nom), "", Some(c.chance_attaque(moi, e, false)), Geste::Attaquer { cible: e }));
        }
        v.push(geste("Se protéger".into(), "Plus difficile à toucher jusqu'à son prochain tour.", None, Geste::Proteger));
        if c.peut_parlementer() {
            v.push(geste("Parlementer".into(), "Une seule tentative par combat, plus facile quand l'ennemi faiblit.", Some(c.chance_parole(moi)), Geste::Parlementer));
        }
        v.push(geste("Fuir".into(), "Tout le groupe se replie.", Some(borner(h.fuite)), Geste::Fuir));
        for (i, a) in c.combattants.iter().enumerate().filter(|(_, a)| a.heros.is_some() && a.pv < a.pv_max) {
            let etat = if a.pv == 0 { "à terre".to_string() } else { format!("{}/{} PV", a.pv, a.pv_max) };
            v.push(geste(format!("Soigner {}", a.nom), &etat, Some(borner(h.soins)), Geste::Soigner { cible: i }));
            if c.remedes > 0 {
                v.push(geste(format!("{} pour {}", t.remede, a.nom), &format!("{etat}. Reste {}.", c.remedes), None, Geste::Remede { cible: i }));
            }
        }
        for i in c.camp(true).filter(|i| *i != moi) {
            v.push(geste(format!("Aider {}", c.combattants[i].nom), "Sa prochaine attaque gagne 20 %.", None, Geste::Aider { cible: i }));
        }
        v.push(Choix {
            categorie: Categorie::Combat,
            libelle: "Finir le combat automatiquement".into(),
            detail: "Le programme joue pour vos personnages jusqu'au bout.".into(),
            chance: None,
            acteurs: vec![],
            action: Action::CombatAutomatique,
        });
        v
    }

    fn choix_menace(&self, m: &Menace) -> Vec<Choix> {
        let noms = recit::liste(&m.adversaires.iter().map(|a| a.nom.as_str()).collect::<Vec<_>>());
        let mut v = vec![self.offre(Categorie::Agir, "Attaquer par surprise", format!("{noms} : ils perdent leur premier tour."), vec![], Action::Surprendre)];
        if !self.salle_du_gardien() {
            v.push(self.offre(
                Categorie::Agir,
                "Contourner sans bruit",
                "En cas d'échec, le combat commence.",
                self.acteurs(Competence::Discretion, 0),
                Action::Contourner { personnage: 0 },
            ));
        }
        v.push(self.offre(Categorie::Agir, "Rebrousser chemin", "", vec![], Action::Rebrousser));
        v
    }

    fn choix_donjon(&self) -> Vec<Choix> {
        let dd = self.donjon.as_ref().unwrap();
        let d = &self.monde.donjons[dd.donjon];
        let porte = Epreuve::Difficile.modificateur() + self.malus_du_lointain();
        let mut v = vec![];
        for (i, s, p) in d.voisins(dd.salle) {
            let cible = &d.salles[s];
            let nom = if cible.visitee { format!("Retourner salle {}", s + 1) } else { format!("Avancer vers la salle {}", s + 1) };
            let sens = direction(d.salles[dd.salle].centre, cible.centre);
            match p.etat {
                EtatPassage::Ouvert => v.push(self.offre(Categorie::Avancer, nom, sens, vec![], Action::Avancer { passage: i })),
                EtatPassage::Verrouille if d.cle_trouvee => {
                    v.push(self.offre(Categorie::Avancer, format!("Ouvrir la porte de la salle {} avec la clé", s + 1), sens, vec![], Action::Avancer { passage: i }))
                }
                EtatPassage::Verrouille => {
                    if !p.bloque {
                        v.push(self.offre(
                            Categorie::Avancer,
                            format!("Crocheter la porte de la salle {}", s + 1),
                            format!("{sens}. Un échec critique bloque la serrure."),
                            self.acteurs(Competence::Artisanat, porte),
                            Action::Ouvrir { passage: i, moyen: Moyen::Crocheter, personnage: 0 },
                        ));
                    }
                    v.push(self.offre(
                        Categorie::Avancer,
                        format!("Enfoncer la porte de la salle {}", s + 1),
                        format!("{sens}. En cas d'échec, elle cède, mais quelque chose tourne mal."),
                        self.acteurs(Competence::Athletisme, porte),
                        Action::Ouvrir { passage: i, moyen: Moyen::Forcer, personnage: 0 },
                    ));
                }
                EtatPassage::Secret => {}
            }
        }
        if !d.salles[dd.salle].fouillee {
            v.push(self.offre(Categorie::Agir, "Fouiller la salle", "", self.acteurs(Competence::Perception, 0), Action::Fouiller { personnage: 0 }));
        }
        let vaincu = d.salles.iter().any(|s| s.contenu == Contenu::Gardien && s.reglee);
        if dd.salle == 0 || vaincu {
            v.push(self.offre(Categorie::Avancer, "Ressortir à l'air libre", "", vec![], Action::SortirDonjon));
        }
        v
    }

    fn choix_lieu(&self) -> Vec<Choix> {
        let t = self.theme();
        let l = &self.monde.lieux[self.lieu];
        let (habite, dehors) = (self.habite(), self.marche.is_some());
        let mut v = vec![];

        for (i, q) in self.monde.quetes.iter().enumerate() {
            let h = &self.monde.habitants[q.donneur];
            if h.lieu != self.lieu || h.mort || dehors || h.absent == Some(self.jour()) {
                continue;
            }
            match q.etat {
                EtatQuete::Proposee => v.push(self.offre(
                    Categorie::Quete,
                    format!("Accepter : {}", q.titre),
                    format!("{} promet {} {}.", h.nom, q.recompense, t.monnaie),
                    vec![],
                    Action::AccepterQuete { quete: i },
                )),
                EtatQuete::Accomplie => v.push(self.offre(
                    Categorie::Quete,
                    format!("Annoncer votre succès : {}", q.titre),
                    format!("{} vous doit {} {}.", h.nom, q.recompense, t.monnaie),
                    vec![],
                    Action::RendreQuete { quete: i },
                )),
                _ => {}
            }
        }
        if l.donjon.is_some() {
            v.push(self.offre(Categorie::Avancer, format!("Entrer : {}", l.nom), "", vec![], Action::EntrerDonjon));
        }
        let place = self.vivants() < GROUPE_MAX;
        for (i, h) in self.presents() {
            if place && (habite || h.suit) && h.attitude >= 0 && h.refus != Some(self.jour()) && h.a_terre != Some(self.jour()) {
                let libelle = match self.a_remplacer() {
                    Some(m) => format!("Recruter {} à la place de {}", h.nom, self.groupe[m].nom),
                    None => format!("Recruter {}", h.nom),
                };
                // Celui qui voyage déjà avec le groupe accepte toujours.
                let acteurs = if h.suit { vec![] } else { self.acteurs(Competence::Persuasion, self.modificateur_discussion(i)) };
                v.push(self.offre(Categorie::Parler, libelle, format!("{}, {}. Devient un personnage du groupe, que vous dirigez.", h.metier, h.temperament), acteurs, Action::Recruter { habitant: i, personnage: 0 }));
            }
            if h.discute == Some(self.jour()) || h.a_terre == Some(self.jour()) {
                continue;
            }
            for c in [Competence::Persuasion, Competence::Intimidation, Competence::Tromperie] {
                let (verbe, detail) = match c {
                    Competence::Persuasion => ("Discuter avec", "Peut en faire un ami."),
                    Competence::Intimidation => ("Faire pression sur", "Il parlera peut-être, mais il s'en souviendra."),
                    _ => ("Baratiner", "Risqué si le mensonge se voit."),
                };
                v.push(self.offre(
                    Categorie::Parler,
                    format!("{verbe} {}", h.nom),
                    format!("{}, {}, {}. {detail}", h.metier, h.temperament, recit::attitude(h.attitude, h.genre)),
                    self.acteurs(c, self.modificateur_discussion(i)),
                    Action::Discuter { habitant: i, competence: c, personnage: 0 },
                ));
            }
        }
        if habite {
            let prix = self.prix_auberge();
            if self.or >= prix {
                v.push(self.offre(Categorie::Agir, "Dormir à l'auberge", format!("{prix} {}. Tout le monde récupère entièrement.", t.monnaie), vec![], Action::Auberge));
            }
            if self.or >= self.prix(t.prix_remede) {
                v.push(self.offre(Categorie::Acheter, &t.remede, format!("{} {}", self.prix(t.prix_remede), t.monnaie), vec![], Action::AcheterRemede));
            }
            let accessible = |prix: i32| l.genre == GenreLieu::Ville || prix <= 45;
            for a in t.armes.iter().filter(|a| accessible(a.prix)) {
                let ac = self.acheteurs(a.prix, |p| {
                    let actuelle = t.arme(&p.arme);
                    (actuelle.is_none_or(|x| x.distance == a.distance && x.de < a.de)).then(|| actuelle.map_or(0, |x| x.prix / 2))
                });
                if !ac.is_empty() {
                    v.push(self.offre(Categorie::Acheter, &a.nom, format!("{} {}, ancienne arme reprise à moitié prix. Dégâts : dé à {} faces.", a.prix, t.monnaie, a.de), ac, Action::AcheterArme { objet: a.id.clone(), personnage: 0 }));
                }
            }
            for a in t.armures.iter().filter(|a| accessible(a.prix)) {
                let ac = self.acheteurs(a.prix, |p| {
                    let actuelle = t.armure(&p.armure);
                    (actuelle.is_none_or(|x| x.protection < a.protection)).then(|| actuelle.map_or(0, |x| x.prix / 2))
                });
                if !ac.is_empty() {
                    v.push(self.offre(Categorie::Acheter, &a.nom, format!("{} {}, ancienne armure reprise à moitié prix. Protection : {}.", a.prix, t.monnaie, a.protection), ac, Action::AcheterArmure { objet: a.id.clone(), personnage: 0 }));
                }
            }
        }
        if habite && regle(R::Vivres) > 0 {
            let (prix, place) = (self.prix(regle(R::PrixVivres)), self.vivres_max() - self.vivres);
            let mut lots = vec![5, place];
            lots.sort();
            lots.dedup();
            for n in lots.into_iter().filter(|n| *n > 0 && *n <= place && n * prix <= self.or) {
                v.push(self.offre(Categorie::Acheter, format!("Vivres : {n} rations"), format!("{} {}. Vous en avez {} sur {}.", n * prix, t.monnaie, self.vivres, self.vivres_max()), vec![], Action::AcheterVivres { nombre: n }));
            }
        }
        if l.genre == GenreLieu::Sauvage && !dehors {
            let reputation = if self.mal_frequente(self.lieu) { "L'endroit est mal fréquenté." } else { "L'endroit a l'air paisible." };
            if l.explore != Some(self.jour()) {
                v.push(self.offre(Categorie::Agir, "Explorer les environs", format!("Trois heures. {reputation}"), self.acteurs(Competence::Survie, 0), Action::Explorer { personnage: 0 }));
            }
            if l.milieu == "montagne" && !l.sommet && self.planete.is_some() {
                v.push(self.offre(Categorie::Agir, "Monter au sommet", "Quatre heures. De là-haut, on voit très loin.", self.acteurs(Competence::Athletisme, self.modificateur_ascension()), Action::Sommet { personnage: 0 }));
            }
        }
        if l.genre == GenreLieu::Sauvage || dehors {
            if regle(R::Vivres) > 0 && self.vivres < self.vivres_max() {
                let (m, quoi) = self.garde_manger();
                v.push(self.offre(Categorie::Agir, "Chercher de quoi manger", format!("Trois heures. {quoi}"), self.acteurs(Competence::Survie, m), Action::Cueillir { personnage: 0 }));
            }
        }
        if crate::besoins::actifs() {
            if self.eau < self.eau_max() || self.vivants_ont_soif() {
                let (m, quoi) = self.chercher_eau();
                let proche = self.temps().eau;
                let (nom, detail) = if proche { ("Remplir les gourdes", "Un quart d'heure. L'eau est toute proche.".to_string()) } else { ("Chercher de l'eau", format!("Deux heures. {quoi}")) };
                if !habite {
                    let qui = if proche { vec![] } else { self.acteurs(Competence::Survie, m) };
                    v.push(self.offre(Categorie::Agir, nom, detail, qui, Action::Puiser { personnage: 0 }));
                }
            }
            if self.groupe.iter().any(|h| h.vivant() && h.besoins.niveaux()[2] >= 25) {
                v.push(self.offre(Categorie::Agir, "Dormir deux heures", "Un somme enlève une partie de la fatigue, sans rendre de points de vie.", vec![], Action::Somme));
            }
        }
        v.push(self.offre(
            Categorie::Agir,
            "Camper pour la nuit",
            format!("Rend {} % des points de vie.", regle(R::ReposDehors)),
            self.acteurs(Competence::Survie, 10),
            Action::Camper { personnage: 0 },
        ));
        if dehors {
            v.extend(self.choix_marche());
            return v;
        }
        for (i, vers, r) in self.monde.routes_de(self.lieu) {
            let x = &self.monde.lieux[vers];
            if x.contree != l.contree {
                continue; // proposé plus bas, avec les autres contrées
            }
            let nom = if x.connu { format!("Aller à : {}", x.nom) } else { format!("Suivre une piste ({})", direction_carte(l.x, l.y, x.x, x.y)) };
            let sorte = if x.connu { format!("{}, ", x.sorte) } else { String::new() };
            v.push(self.offre(Categorie::Voyager, nom, format!("{sorte}{} de marche", recit::duree(self.duree(r.heures))), vec![], Action::Voyager { route: i }));
        }
        // Tous les autres lieux connus que l'on sait atteindre, le plus proche d'abord.
        let directs: Vec<usize> = self.monde.routes_de(self.lieu).map(|(_, v, _)| v).collect();
        let mut loin: Vec<(i64, usize, usize)> = self
            .etapes_vers(self.lieu)
            .into_iter()
            .enumerate()
            .filter(|(i, _)| *i != self.lieu && !directs.contains(i) && self.monde.lieux[*i].contree == l.contree)
            .filter_map(|(i, e)| e.map(|(_, _, total)| (total, i, self.premiere_etape(i))))
            .collect();
        loin.sort();
        for (_, i, par) in loin {
            let x = &self.monde.lieux[i];
            let heures = self.duree_des_etapes(i);
            v.push(self.offre(Categorie::Voyager, format!("Aller à : {}", x.nom), format!("{}, {} de marche, en passant par : {}", x.sorte, recit::duree(heures), self.monde.lieux[par].nom), vec![], Action::Itineraire { lieu: i }));
        }
        for d in self.expeditions() {
            let nom = self.monde.region_ouverte(d.vers).filter(|c| self.contree_connue(*c)).map(|c| &self.monde.contrees[c].nom);
            let ou = ["l'ouest", "l'est", "le nord", "le sud"][d.cote as usize & 3];
            let libelle = match (nom, d.passage) {
                (Some(n), _) => format!("Rejoindre une contrée connue : {n}"),
                (_, Passage::Mer) => format!("Embarquer vers {ou}"),
                (_, Passage::Desert) => format!("Traverser le désert, vers {ou}"),
                (_, Passage::Lac) => format!("Traverser le grand lac, vers {ou}"),
                (_, Passage::Montagne) => format!("Franchir les montagnes, vers {ou}"),
                (_, Passage::Plaine) => format!("Partir vers {ou}"),
            };
            let heures = self.duree(d.heures);
            let besoin = self.rations(heures);
            let vivres = if besoin == 0 { String::new() } else { format!(" Il faut {besoin} rations, vous en avez {}.", self.vivres) };
            let terres = if nom.is_some() { "" } else { "Terres inconnues, " };
            v.push(self.offre(Categorie::Voyager, libelle, format!("{terres}{} de voyage.{vivres} {}", recit::duree(heures), Partie::mot_du_danger(self.force_dans(d.vers))), vec![], Action::Expedition { vers: d.vers }));
        }
        let sortie = self.monde.sortie(self.lieu);
        if let Some(p) = sortie.filter(|p| l.departs.is_empty() && self.inconnu_au_dela(*p)) {
            let (libelle, detail) = match p {
                Passage::Mer => ("Embarquer vers une terre inconnue", "Plusieurs heures de mer, peut-être plus d'un jour"),
                Passage::Desert => ("Traverser le désert", "Terres inconnues, au moins seize heures de sable"),
                Passage::Lac => ("Traverser le grand lac", "Terres inconnues, au moins dix heures de barque"),
                Passage::Montagne => ("Franchir les hautes montagnes", "Terres inconnues, au moins quatorze heures de marche"),
                Passage::Plaine => ("Partir droit devant", "Terres inconnues, au moins huit heures de marche"),
            };
            v.push(self.offre(Categorie::Voyager, libelle, detail, vec![], Action::PasserFrontiere));
        }
        // D'un port, d'un passage, du lieu où l'on est arrivé, ou quand tout est fini ici, on rejoint
        // les contrées connues. On arrive parfois dans un village : il n'est pas un passage, mais on
        // en repart par où l'on est venu.
        if sortie.is_some() || self.monde.frontiere_ouverte(self.lieu) || self.finies.contains(&l.contree) {
            for (vers, heures) in self.accessibles() {
                let x = &self.monde.lieux[vers];
                if !x.connu {
                    continue;
                }
                let c = &self.monde.contrees[x.contree];
                let connue = self.monde.lieux.iter().any(|l| l.contree == x.contree && l.visite);
                let libelle = if connue { format!("Retourner dans une contrée connue : {}", c.nom) } else { format!("Partir pour une autre contrée : {}", c.nom) };
                v.push(self.offre(Categorie::Voyager, libelle, format!("{}, {} de voyage", x.nom, recit::duree(self.duree(heures))), vec![], Action::GagnerContree { lieu: vers }));
            }
        }
        v
    }

    /// D'ici, peut-on partir vers une contrée qui n'existe pas encore ? Un passage ne mène qu'à
    /// un endroit ; d'un port, on découvre une nouvelle terre quand on a vu toutes les autres.
    fn inconnu_au_dela(&self, p: Passage) -> bool {
        if p != Passage::Mer {
            return !self.monde.frontiere_ouverte(self.lieu);
        }
        (0..self.monde.contrees.len()).all(|c| self.monde.lieux.iter().any(|l| l.contree == c && l.visite))
    }

    /// Le thème et les races, sans les prénoms déjà pris par le groupe.
    pub(crate) fn sans_homonymes(&self) -> (Theme, Vec<Race>) {
        (sans_homonymes(&self.theme(), &self.groupe), races_sans_homonymes(&self.races, &self.groupe))
    }

    fn prix_auberge(&self) -> i32 {
        self.prix(regle(R::PrixAuberge) * self.groupe.iter().filter(|p| p.vivant()).count() as i32)
    }

    fn acheteurs(&self, prix: i32, reprise: impl Fn(&Personnage) -> Option<i32>) -> Vec<Acteur> {
        self.debout()
            .filter(|(_, p)| reprise(p).is_some_and(|r| self.or + r >= prix))
            .map(|(i, p)| Acteur { personnage: i, nom: p.nom.clone(), chance: None })
            .collect()
    }

    fn choix_soins(&self) -> Vec<Choix> {
        let mut v = vec![];
        let blesses: Vec<(usize, &Personnage)> = self.groupe.iter().enumerate().filter(|(_, p)| p.vivant() && p.pv < p.pv_max()).collect();
        for &(i, p) in &blesses {
            if self.soignes[i] != Some(self.jour()) {
                v.push(self.offre(
                    Categorie::Soigner,
                    format!("Panser {}", p.nom),
                    format!("{}/{} PV, une fois par jour", p.pv, p.pv_max()),
                    self.acteurs(Competence::Soins, 10),
                    Action::Soigner { cible: i, personnage: 0 },
                ));
            }
        }
        if self.remedes > 0 && !blesses.is_empty() {
            let ac = blesses.iter().map(|(i, p)| Acteur { personnage: *i, nom: p.nom.clone(), chance: None }).collect();
            v.push(self.offre(Categorie::Soigner, format!("Boire : {}", self.theme().remede), format!("Reste {}.", self.remedes), ac, Action::BoireRemede { personnage: 0 }));
        }
        v
    }

    // ------------------------------------------------------------- actions

    /// Exécute une action. En cas d'erreur, la partie ne change pas.
    pub fn agir(&mut self, action: Action) -> Resultat<()> {
        self.appliquer_regles();
        let mut suite = self.clone();
        suite.invitation = false;
        suite.tourner_la_page();
        if let Action::Libre { plan, intention } = action {
            suite.invitation = invite(&intention);
            suite.libre(plan, &intention)?;
        } else if let Action::Magie { faire } = action {
            suite.magie(faire)?;
        } else if let Action::Rejoindre { fiche } = action {
            suite.rejoindre(&fiche)?;
        } else if let Action::Retirer { heros } = action {
            if !self.peut_retirer(heros) {
                return Err(Erreur::Regle("Ce personnage ne peut pas être retiré maintenant.".into()));
            }
            suite.groupe[heros].retire = true;
        } else {
            let (forme, qui) = action.separer();
            let permis = self.choix().iter().any(|c| {
                c.action.separer().0 == forme && (c.acteurs.is_empty() || qui.is_some_and(|q| c.acteurs.iter().any(|a| a.personnage == q)))
            });
            if !permis {
                return Err(Erreur::Regle("Cette action n'est pas possible maintenant.".into()));
            }
            if let Some(texte) = recit::geste(self, &action) {
                suite.noter(GenreEntree::Geste, texte, None);
            }
            suite.executer(action);
        }
        suite.appliquer_suites();
        suite.suivre_le_destin();
        suite.montrer_la_suite();
        *self = suite;
        Ok(())
    }

    /// Ce que le joueur a écrit, quand cela revient à une action ordinaire.
    pub fn agir_en_disant(&mut self, action: Action, paroles: &str) -> Resultat<()> {
        let avant = self.clone();
        if !paroles.trim().is_empty() && !matches!(action, Action::Libre { .. }) {
            self.tourner_la_page();
            self.noter(GenreEntree::Action, paroles.trim().to_string(), None);
        }
        self.agir(action).inspect_err(|_| *self = avant)?;
        self.invitation |= invite(paroles);
        Ok(())
    }

    /// Ajoute le texte de l'IA au journal. Un même `depuis` remplace le récit précédent.
    /// Sans texte, les phrases du jeu restent telles quelles.
    pub fn raconter(&mut self, texte: &str, depuis: u64) {
        if texte.trim().is_empty() {
            self.racontee = self.derniere;
            return;
        }
        self.ajouter(Entree { n: 0, minutes: 0, genre: GenreEntree::Conte, texte: texte.trim().into(), tirage: None, depuis: Some(depuis), lieu: None, image: None, chapitre: 0 });
        self.racontee = self.derniere;
    }

    /// Range une image dessinée par l'IA à sa place : portrait, vue d'un lieu, ou scène du récit.
    pub fn illustrer(&mut self, sujet: Sujet, legende: &str, chemin: &str) {
        match sujet {
            Sujet::Heros { numero } if numero < self.groupe.len() => self.groupe[numero].portrait = chemin.into(),
            Sujet::Habitant { numero } if numero < self.monde.habitants.len() => self.monde.habitants[numero].portrait = chemin.into(),
            Sujet::Lieu { numero } if numero < self.monde.lieux.len() => self.monde.lieux[numero].image = chemin.into(),
            Sujet::Scene => self.ajouter(Entree { n: 0, minutes: 0, genre: GenreEntree::Image, texte: legende.trim().into(), tirage: None, depuis: None, lieu: None, image: Some(chemin.into()), chapitre: 0 }),
            _ => {}
        }
    }

    /// `action` fait partie des choix offerts : elle est permise.
    fn executer(&mut self, action: Action) {
        let t = self.theme();
        match action {
            Action::Voyager { route } => {
                let r = self.monde.routes[route].clone();
                let vers = if r.a == self.lieu { r.b } else { r.a };
                self.voyager(vers, r.heures);
            }
            Action::Itineraire { lieu } => self.aller_par_etapes(lieu),
            Action::Rallier { lieu } => {
                let heures = self.heures_vers(lieu);
                self.voyager(lieu, heures);
            }
            Action::PasserFrontiere => {
                let (vers, heures) = self.ouvrir_contree(self.lieu);
                self.dire("Vous laissez derrière vous tout ce que vous connaissiez.");
                self.voyager(vers, heures);
            }
            Action::Expedition { vers } => {
                let d = self.expeditions().into_iter().find(|d| d.vers == vers).expect("choix offert, donc possible");
                let depart = self.lieu;
                let neuve = self.monde.region_ouverte(vers).is_none_or(|c| !self.contree_connue(c));
                let arrivee = self.rejoindre_region(depart, &d);
                if neuve {
                    self.dire("Vous laissez derrière vous tout ce que vous connaissiez.");
                }
                self.voyager(arrivee, d.heures);
            }
            Action::Sommet { personnage } => self.gravir(personnage),
            Action::Cueillir { personnage } => self.cueillir(personnage),
            Action::Puiser { personnage } => self.puiser(personnage),
            Action::Somme => {
                self.reposer(2);
                self.passer_endormi(120);
            }
            Action::AcheterVivres { nombre } => {
                self.or -= nombre * self.prix(regle(R::PrixVivres));
                self.vivres += nombre;
                self.informer(format!("Vivres : vous avez {} rations.", self.vivres));
            }
            Action::GagnerContree { lieu } => {
                let (vers, heures) = self.accessibles().into_iter().find(|(v, _)| *v == lieu).expect("choix offert, donc possible");
                self.voyager(vers, heures);
            }
            Action::Explorer { personnage } => self.explorer(personnage),
            Action::Auberge => {
                self.or -= self.prix_auberge();
                self.dire("Une soupe chaude, des draps presque propres, une porte qui ferme. La nuit passe.");
                (0..self.groupe.len()).for_each(|i| self.guerir(i, 1, self.minutes / JOUR + 1));
                self.dormir(100);
                self.veillee();
            }
            Action::Camper { personnage } => {
                let i = self.essayer(personnage, Competence::Survie, 10, recit::campement);
                let sauvage = !matches!(self.monde.lieux[self.lieu].genre, GenreLieu::Ville | GenreLieu::Village);
                self.dormir(regle(R::ReposDehors));
                self.veillee();
                let danger = if !sauvage { 0 } else if self.mal_frequente(self.lieu) { regle(R::DangerMauvais) } else { regle(R::DangerPaisible) };
                if i == Issue::EchecCritique && sauvage {
                    // Une nuit gâchée, ou pire : voilà déjà une suite.
                    self.suite_deja_vue();
                }
                if i == Issue::EchecCritique && sauvage && !self.mal_frequente(self.lieu) && !self.alea.pourcent(danger * 3) {
                    self.dire("Au petit matin, tout est trempé et personne n'a vraiment dormi. Mais personne n'est venu non plus.");
                    if regle(R::Suites) == 1 {
                        self.desavantage = true;
                        self.informer(format!("Désastre : tout le monde est engourdi. La prochaine action risquée sera plus difficile ({} %).", self.elan()).replace('-', "−"));
                    }
                } else if i == Issue::EchecCritique || (sauvage && i == Issue::Echec && self.alea.pourcent(danger)) {
                    let milieu = self.monde.lieux[self.lieu].milieu.clone();
                    self.dire("Au petit matin, un bruit vous tire du sommeil. Trop tard pour se cacher.");
                    let a = self.rencontrer(&milieu, false);
                    self.engager(a, false);
                }
            }
            Action::AcheterRemede => {
                self.or -= self.prix(t.prix_remede);
                self.remedes += 1;
                self.informer(format!("Achat : {}. Vous en avez {}.", t.remede, self.remedes));
            }
            Action::AcheterArme { objet, personnage } => {
                let reprise = t.arme(&self.groupe[personnage].arme).map_or(0, |a| a.prix / 2);
                let a = t.arme(&objet).unwrap();
                self.or += reprise - a.prix;
                self.groupe[personnage].arme = objet;
                self.informer(format!("{} s'équipe : {}.", self.groupe[personnage].nom, a.nom));
            }
            Action::AcheterArmure { objet, personnage } => {
                let reprise = t.armure(&self.groupe[personnage].armure).map_or(0, |a| a.prix / 2);
                let a = t.armure(&objet).unwrap();
                self.or += reprise - a.prix;
                self.groupe[personnage].armure = objet;
                self.informer(format!("{} s'équipe : {}.", self.groupe[personnage].nom, a.nom));
            }
            Action::Discuter { habitant, competence, personnage } => self.discuter(habitant, competence, personnage),
            Action::AccepterQuete { quete } => {
                self.monde.quetes[quete].etat = EtatQuete::Acceptee;
                let q = self.monde.quetes[quete].clone();
                let l = self.monde.lieu_du_donjon(q.donjon);
                self.monde.lieux[l].connu = true;
                self.dire(format!("{} vous indique le chemin sur la carte : {}.", self.monde.habitants[q.donneur].nom, self.monde.lieux[l].nom));
                self.informer(format!("Nouvelle quête : {}.", q.titre));
            }
            Action::RendreQuete { quete } => {
                let q = self.monde.quetes[quete].clone();
                self.monde.quetes[quete].etat = EtatQuete::Rendue;
                self.chapitres.last_mut().unwrap().titre = q.titre.clone();
                self.chapitre_fini = true;
                self.or += q.recompense;
                let h = &mut self.monde.habitants[q.donneur];
                h.attitude = 2;
                let texte = format!("{} écoute votre récit jusqu'au bout, puis vous serre la main longuement.", h.nom);
                self.dire(texte);
                self.informer(format!("Quête terminée : {}. Vous recevez {} {}.", q.titre, q.recompense, t.monnaie));
                self.quete_rendue(quete);
                self.trouver_un_objet(30, "En plus de la récompense, on vous offre ceci");
            }
            Action::EntrerDonjon => {
                let d = self.monde.lieux[self.lieu].donjon.unwrap();
                self.donjon = Some(DansDonjon { donjon: d, salle: 0, precedente: 0 });
                self.dire(format!("Vous entrez. {}", self.monde.lieux[self.lieu].description));
                self.entrer_salle(0);
            }
            Action::SortirDonjon => {
                self.passer(20);
                self.donjon = None;
                self.dire("L'air libre, enfin. Vous clignez des yeux.");
            }
            Action::Avancer { passage } => {
                let dd = self.donjon.clone().unwrap();
                let p = &mut self.monde.donjons[dd.donjon].passages[passage];
                let vers = p.autre(dd.salle).unwrap();
                if p.etat == EtatPassage::Verrouille {
                    p.etat = EtatPassage::Ouvert;
                    self.dire("La clé tourne en grinçant. La porte cède.");
                }
                self.aller_salle(vers);
            }
            Action::Ouvrir { passage, moyen, personnage } => self.ouvrir(passage, moyen, personnage),
            Action::Fouiller { personnage } => self.fouiller(personnage),
            Action::Soigner { cible, personnage } => {
                self.passer(30);
                self.soignes[cible] = Some(self.jour());
                let nom = self.groupe[cible].nom.clone();
                let i = self.essayer(personnage, Competence::Soins, 10, |qui, i| recit::soin(qui, &nom, i));
                let base = self.alea.d(8) + 3 * i32::from(self.groupe[personnage].niveau(Competence::Soins)) + 2;
                let pv = match i {
                    Issue::Exceptionnelle => base * 2,
                    Issue::Reussite => base,
                    _ => 0,
                };
                if i == Issue::EchecCritique && regle(R::Suites) == 1 {
                    self.suite_deja_vue();
                    self.informer(format!("Désastre : la plaie se rouvre ({nom})."));
                    let d = self.alea.d(4) + 1;
                    self.blesser_hors_combat(cible, d);
                }
                let rendus = self.groupe[cible].soigner(pv);
                if rendus > 0 {
                    self.informer(format!("{nom} récupère {rendus} PV."));
                }
                if i.reussie() {
                    self.guerir(cible, 1, self.jour());
                    let n = i32::from(i == Issue::Exceptionnelle) + i32::from(self.alea.pourcent(30));
                    self.lier(cible, personnage, n);
                }
            }
            Action::BoireRemede { personnage } => {
                self.remedes -= 1;
                let pv = points_remede(&mut self.alea);
                let r = self.groupe[personnage].soigner(pv);
                self.informer(format!("{} boit : {}. {r} PV récupérés.", self.groupe[personnage].nom, t.remede));
            }
            Action::Surprendre => {
                let m = self.menace.take().unwrap();
                self.engager(m.adversaires, true);
            }
            Action::Contourner { personnage } => {
                let mut m = self.menace.take().unwrap();
                let i = self.essayer(personnage, Competence::Discretion, 0, recit::contourner);
                if i == Issue::EchecCritique {
                    self.suite_deja_vue();
                    self.prendre_au_depourvu(&mut m.adversaires);
                }
                if !i.reussie() {
                    self.engager(m.adversaires, false);
                }
            }
            Action::Rebrousser => {
                let m = self.menace.take().unwrap();
                self.dire("Vous reculez pas à pas, sans quitter le danger des yeux.");
                if let Some(dd) = &mut self.donjon {
                    dd.salle = dd.precedente;
                } else if let Some(o) = m.origine {
                    self.deplacer(o);
                    self.passer(60);
                }
            }
            Action::Combat { geste } => {
                let mut c = self.combat.take().unwrap();
                let parole = t.competence(c.combattants[c.actif()].competence_parole.unwrap_or(Competence::Persuasion)).to_string();
                let mut ev = c.agir(geste, &parole, &mut self.alea).expect("geste offert, donc permis");
                ev.extend(c.derouler(&mut self.alea));
                self.suite_combat(c, ev, true);
            }
            Action::CombatAutomatique => {
                let mut c = self.combat.take().unwrap();
                let ev = c.jouer_seul(&mut self.alea);
                self.suite_combat(c, ev, false);
            }
            Action::Recruter { habitant, personnage } => self.recruter(habitant, personnage),
            Action::Congedier { habitant } => {
                let nom = self.monde.habitants[habitant].nom.clone();
                self.dire(format!("Vous vous séparez de {nom}."));
                self.rentrer(habitant);
            }
            Action::Separer { heros } => self.separer(heros),
            Action::Attendre { heure } => self.attendre(heure),
            Action::Aider { habitant, personnage } => self.aider(habitant, personnage),
            Action::Payer { habitant } => {
                self.or -= PRIX_PAROLE;
                self.monde.habitants[habitant].offre = None;
                self.dire(format!("{} compte les pièces une à une, puis se penche vers vous.", self.monde.habitants[habitant].nom));
                self.confidence(habitant);
            }
            Action::Trancher { pour } => self.trancher(pour),
            Action::Calmer { personnage } => self.calmer(personnage),
            Action::QuetePersonnelle { heros } => self.finir_quete_personnelle(heros),
            Action::Rejoindre { .. } | Action::Retirer { .. } | Action::Magie { .. } | Action::Libre { .. } => unreachable!("traitée à part"),
        }
    }

    pub(crate) fn passer(&mut self, minutes: i64) {
        self.laisser_passer(minutes, false);
    }
    pub(crate) fn passer_endormi(&mut self, minutes: i64) {
        self.laisser_passer(minutes, true);
    }
    fn laisser_passer(&mut self, minutes: i64, endormi: bool) {
        let avant = self.jour();
        self.endurer(minutes, endormi);
        self.minutes += minutes;
        self.dissiper_les_charmes();
        for j in avant + 1..=self.jour() {
            self.nouveau_jour(j);
            self.manger();
        }
        self.regarder_le_ciel();
    }

    /// La nuit, jusqu'à huit heures : points de vie, énergie et progression.
    pub(crate) fn dormir(&mut self, part: i32) {
        let depuis_minuit = self.minutes % JOUR;
        let reveil = if depuis_minuit < 4 * 60 { 8 * 60 } else { JOUR + 8 * 60 };
        self.passer_endormi(reveil - depuis_minuit);
        self.reposer(24);
        let t = self.theme();
        let mut infos = vec![];
        for p in self.groupe.iter_mut().filter(|p| p.vivant()) {
            let part = if part < 100 { (part + p.dons.repos).clamp(5, 100) } else { part };
            p.soigner((p.pv_max() * part + 99) / 100);
            for (c, n) in p.progresser() {
                infos.push(format!("{} progresse : {}, {}.", p.nom, t.competence(c), nom_niveau(n)));
                if c == Competence::Pouvoir {
                    infos.push(format!("{} peut apprendre de nouveaux sorts : choisissez-les dans sa fiche.", p.nom));
                }
            }
        }
        self.recharger_la_nuit();
        infos.push(format!("Jour {}, {}.", self.jour(), self.meteo));
        infos.into_iter().for_each(|i| self.informer(i));
    }

    /// Le groupe change de lieu, avec ceux qui l'accompagnent.
    pub(crate) fn deplacer(&mut self, vers: usize) {
        self.marche = None;
        let ici = std::mem::replace(&mut self.lieu, vers);
        for h in self.monde.habitants.iter_mut().filter(|h| (h.suit || h.recrute.is_some()) && !h.mort) {
            h.foyer.get_or_insert(ici);
            h.lieu = vers;
        }
    }

    pub(crate) fn voyager(&mut self, vers: usize, heures: i64) {
        let heures = self.duree(heures);
        self.en_route = true;
        self.passer(heures * 60);
        self.en_route = false;
        self.vent = false;
        self.arriver(vers, heures, false);
    }

    /// Au bout du chemin. `a_pied` : le joueur a marché lui-même jusqu'ici.
    pub(crate) fn arriver(&mut self, vers: usize, heures: i64, a_pied: bool) {
        let origine = self.lieu;
        let revenu = vers == origine;
        self.deplacer(vers);
        self.regarder_le_ciel();
        self.voir_le_chemin(origine, vers);
        // Entrer dans une région, c'est en suivre les règles.
        self.appliquer_regles();
        let ailleurs = self.monde.lieux[origine].contree != self.monde.lieux[vers].contree;
        let passage = self.passage_entre(origine, vers);
        let premiere = !self.monde.lieux[vers].visite;
        self.monde.lieux[vers].connu = true;
        self.monde.lieux[vers].visite = true;
        let l = self.monde.lieux[vers].clone();
        if let Some(p) = passage {
            let c = &self.monde.contrees[l.contree];
            let chemin = match p {
                Passage::Mer => "La côte s'efface derrière vous, puis il n'y a plus que la houle et le cri des mouettes. Enfin, une terre se dessine à l'horizon",
                Passage::Desert => "Le désert n'en finit pas : des dunes, de la soif, et des nuits glacées. Puis l'herbe revient",
                Passage::Lac => "La rive disparaît dans la brume, et l'on n'entend plus que les rames. Puis l'autre bord du grand lac apparaît",
                Passage::Montagne => "Le sentier grimpe jusqu'aux neiges, et l'air se fait rare. De l'autre côté, une vallée s'ouvre enfin",
                Passage::Plaine => "Les dernières maisons disparaissent derrière vous. Puis ce sont des terres sans route ni borne, et un jour, au loin, une fumée",
            };
            let embarque = if c.ile && p != Passage::Mer { ", et un dernier bateau vous y dépose" } else { "" };
            let t = format!("{chemin}{embarque} : {}.", c.nom);
            self.dire(t);
        }
        if heures >= 20 || (premiere && l.genre == GenreLieu::Sauvage) {
            self.croiser_des_betes(heures >= 20);
        }
        let heures = recit::duree(heures);
        self.dire(if ailleurs {
            format!("{} {heures} de voyage. {} : {}. {}", if premiere { "Après" } else { "Encore" }, if premiere { "Vous arrivez" } else { "Vous revoici" }, l.nom, if premiere { l.description.as_str() } else { "" }).trim().into()
        } else if premiere {
            format!("Après {heures} de marche {}, vous arrivez : {}. {}", crate::meteo::sous(&self.meteo), l.nom, l.description)
        } else {
            format!("{heures} de marche. Vous revoici : {}.", l.nom)
        });
        if premiere && matches!(l.genre, GenreLieu::Ville | GenreLieu::Village) {
            let jour = self.jour();
            for h in self.monde.habitants.iter_mut().filter(|h| h.lieu == vers && h.absent != Some(jour)) {
                h.rencontre = true;
            }
            self.preparer_le_destin();
        }
        let habite = matches!(l.genre, GenreLieu::Ville | GenreLieu::Village);
        // Plus le plan du grand adversaire avance, moins les routes sont sûres.
        let danger = regle(R::DangerRoute) + regle(R::DangerAdversaire) * self.destin.adversaire.as_ref().map_or(0, |a| a.avance.min(5));
        // Personne n'attaque en pleine mer, ni au milieu du lac.
        if !a_pied && !matches!(passage, Some(Passage::Mer | Passage::Lac)) && (self.destin.traque || self.alea.pourcent(danger)) {
            let traque = std::mem::take(&mut self.destin.traque);
            if traque {
                self.dire("On vous attendait. Ceux qui barrent la route portent tous la même marque, celle que vous avez vue sur votre porte.");
            }
            let milieu = match passage {
                Some(Passage::Montagne) => "montagne".into(),
                Some(Passage::Desert) => if self.planete.is_some() { "desert" } else { "landes" }.into(),
                _ if l.genre == GenreLieu::Sauvage => l.milieu,
                _ => "route".into(),
            };
            let a = self.rencontrer(&milieu, false);
            self.menacer(a, Some(origine).filter(|_| !revenu), "En chemin");
        }
        if habite && self.lieu == vers && !self.perdue {
            if premiere { self.la_reputation_precede() } else if self.menace.is_none() && self.combat.is_none() { self.retrouvailles() }
        }
    }

    /// Le meilleur guetteur voit-il le danger à temps ?
    pub(crate) fn menacer(&mut self, mut adversaires: Vec<Combattant>, origine: Option<usize>, ou: &str) {
        let q = self.meilleur(Competence::Perception);
        let noms = recit::liste(&adversaires.iter().map(|a| a.nom.as_str()).collect::<Vec<_>>());
        let i = self.subir(q, Competence::Perception, 10, |qui, i| recit::guet(qui, ou, &noms, i));
        if i.reussie() {
            if i == Issue::Exceptionnelle && regle(R::Suites) == 1 {
                self.avantage = true;
                self.informer(format!("Exploit : vous avez tout le temps de choisir. La prochaine action risquée sera plus facile (+{} %).", self.elan()));
            }
            self.menace = Some(Menace { adversaires, origine });
        } else {
            if i == Issue::EchecCritique {
                self.prendre_au_depourvu(&mut adversaires);
            }
            self.engager(adversaires, false);
        }
    }

    /// Un désastre juste avant le combat : ils frappent les premiers, et mieux.
    fn prendre_au_depourvu(&mut self, adversaires: &mut [Combattant]) {
        if regle(R::Suites) == 1 {
            adversaires.iter_mut().for_each(|a| (a.aide, a.initiative) = (true, a.initiative + 20));
            self.informer("Désastre : vous êtes pris au dépourvu. Ils frapperont les premiers, et leur première attaque sera plus sûre.");
        }
    }

    fn explorer(&mut self, qui: usize) {
        self.monde.lieux[self.lieu].explore = Some(self.jour());
        self.passer(180);
        let t = self.theme();
        let l = self.monde.lieux[self.lieu].clone();
        let i = self.essayer(qui, Competence::Survie, 0, recit::exploration);
        self.voir(self.lieu, 46);
        let mauvais = self.mal_frequente(self.lieu);
        let risque = regle(if mauvais { R::DangerMauvais } else { R::DangerPaisible });
        if !mauvais && i.reussie() {
            self.croiser_des_betes(false);
        }
        let danger = match i {
            Issue::Exceptionnelle => {
                self.suite_deja_vue();
                if !self.decouvrir_lieu(l.contree) {
                    self.gagner_or(25, 40);
                }
                self.remedes += 1;
                self.informer(format!("Des plantes rares : {} (vous en avez {}).", t.remede, self.remedes));
                0
            }
            Issue::Reussite => {
                if self.alea.pourcent(40) {
                    self.remedes += 1;
                    self.informer(format!("De bonnes herbes : {} (vous en avez {}).", t.remede, self.remedes));
                } else if self.alea.pourcent(50) || !self.decouvrir_lieu(l.contree) {
                    self.gagner_or(8, 20);
                }
                risque / 3
            }
            Issue::Echec => {
                // Perdus, mais pas pour rien.
                if self.alea.pourcent(40) && self.decouvrir_lieu(l.contree) {
                    self.passer(120);
                    self.dire("En cherchant à retrouver votre route, vous tombez sur des traces que vous ne cherchiez pas.");
                }
                risque
            }
            Issue::EchecCritique if mauvais => 100.min(3 * risque),
            Issue::EchecCritique => (4 * risque).min(60),
        };
        if self.alea.pourcent(danger) {
            let a = self.rencontrer(&l.milieu, false);
            self.menacer(a, None, "Entre les ombres");
        }
    }

    pub(crate) fn gagner_or(&mut self, min: i32, max: i32) {
        let n = part(self.alea.entre(min, max), R::Gains);
        if n == 0 {
            return;
        }
        self.or += n;
        self.informer(format!("Vous trouvez {n} {}.", self.theme().monnaie));
    }

    pub(crate) fn decouvrir_lieu(&mut self, contree: usize) -> bool {
        self.lieu_decouvert(contree).is_some()
    }

    fn lieu_decouvert(&mut self, contree: usize) -> Option<usize> {
        let inconnus: Vec<usize> = (0..self.monde.lieux.len()).filter(|&i| self.monde.lieux[i].contree == contree && !self.monde.lieux[i].connu).collect();
        if inconnus.is_empty() {
            return None;
        }
        let i = *self.alea.choisir(&inconnus);
        self.monde.lieux[i].connu = true;
        self.informer(format!("Nouveau lieu sur la carte : {} ({}).", self.monde.lieux[i].nom, self.monde.lieux[i].sorte.to_lowercase()));
        Some(i)
    }

    fn discuter(&mut self, habitant: usize, c: Competence, qui: usize) {
        self.passer(45);
        let jour = self.jour();
        let h = self.monde.habitants[habitant].clone();
        let i = self.essayer(qui, c, self.modificateur_discussion(habitant), |q, i| recit::discussion(q, &h.nom, c, i));
        let change = match (c, i) {
            (Competence::Persuasion, Issue::Exceptionnelle) => 2,
            (Competence::Persuasion, Issue::Reussite) => 1,
            (Competence::Intimidation, Issue::EchecCritique) | (Competence::Tromperie, Issue::EchecCritique) => -2,
            (Competence::Intimidation, _) => -1,
            (_, Issue::EchecCritique) => -1,
            _ => 0,
        };
        let m = &mut self.monde.habitants[habitant];
        m.attitude = (h.attitude + change).clamp(-2, 2);
        m.discute = Some(jour);
        m.rencontre = true;
        match c {
            Competence::Intimidation => m.retenir("Le groupe m'a fait peur pour me faire parler."),
            Competence::Tromperie if !i.reussie() => m.retenir("Le groupe a essayé de me mentir."),
            _ if i == Issue::Exceptionnelle => m.retenir("Nous avons ri ensemble comme de vieux amis."),
            _ => {}
        }
        if i == Issue::Echec && c == Competence::Persuasion {
            m.offre = Some(jour);
            self.informer(format!("{} parlerait peut-être contre {PRIX_PAROLE} {}.", h.nom, self.theme().monnaie));
        }
        if i == Issue::Exceptionnelle {
            self.suite_deja_vue(); // deux confidences au lieu d'une
        }
        for _ in 0..match i {
            Issue::Exceptionnelle => 2,
            Issue::Reussite => 1,
            _ => 0,
        } {
            self.confidence(habitant);
        }
    }

    /// Retient ce que le groupe vient d'apprendre. Faux si c'était déjà su.
    pub(crate) fn apprendre(&mut self, habitant: Option<usize>, texte: &str) -> bool {
        let texte: String = texte.trim().trim_matches(['«', '»', '"', '\u{a0}', ' ']).chars().take(300).collect();
        if texte.is_empty() || self.informations.iter().any(|i| i.texte == texte) {
            return false;
        }
        let source = habitant.map_or_else(|| self.monde.lieux[self.lieu].nom.clone(), |h| self.monde.habitants[h].nom.clone());
        self.informations.push(Information { jour: self.jour(), source, habitant, texte });
        if self.informations.len() > INFORMATIONS_MAX {
            self.informations.remove(0);
        }
        true
    }

    /// Ce que l'habitant a de plus utile à dire : sa quête, sinon un lieu, sinon une rumeur.
    /// Toujours quelque chose de précis, que le groupe retient.
    pub(crate) fn confidence(&mut self, habitant: usize) {
        let h = self.monde.habitants[habitant].clone();
        if let Some(q) = self.monde.quetes.iter_mut().find(|q| q.donneur == habitant && q.etat == EtatQuete::Cachee) {
            q.etat = EtatQuete::Proposee;
            q.depuis = None;
            let q = q.texte.clone();
            self.dire(format!("{} baisse la voix : « {q} »", h.nom));
            self.apprendre(Some(habitant), &q);
            return;
        }
        let ici = self.monde.lieux[self.lieu].clone();
        if let Some(l) = self.lieu_decouvert(ici.contree) {
            let l = &self.monde.lieux[l];
            let texte = format!("{} ({}) se trouve {} de : {}.", l.nom, l.sorte.to_lowercase(), vers_le(&direction_carte(ici.x, ici.y, l.x, l.y)), ici.nom);
            self.dire(format!("{} montre un endroit sur votre carte : « {texte} »", h.nom));
            self.apprendre(Some(habitant), &texte);
            return;
        }
        if !h.but_su && !h.but.is_empty() {
            self.monde.habitants[habitant].but_su = true;
            let texte = format!("{} a quelque chose en tête : {}.", h.nom, crate::destin::minuscule(&h.but));
            self.dire(format!("{texte} Vous pourriez l'y aider."));
            self.apprendre(Some(habitant), &texte);
            return;
        }
        if h.attitude == 2 && !h.secret.is_empty() {
            let secret = std::mem::take(&mut self.monde.habitants[habitant].secret);
            self.monde.habitants[habitant].retenir(&format!("J'ai avoué au groupe : {}.", crate::destin::minuscule(&secret)));
            let texte = format!("Le secret de {} : {}.", h.nom, crate::destin::minuscule(&secret));
            self.dire(format!("{} jette un regard alentour, puis vous confie ce que personne ne sait. {texte}", h.nom));
            self.apprendre(Some(habitant), &texte);
            return;
        }
        let rumeur = self.rumeurs(habitant).into_iter().find(|r| self.informations.iter().all(|i| i.texte != *r));
        match rumeur {
            Some(r) => {
                self.dire(format!("{} vous apprend ceci : « {r} »", h.nom));
                self.apprendre(Some(habitant), &r);
            }
            None => self.dire(format!("{} : « Je vous ai dit tout ce que je savais. Au-delà de la frontière, en revanche… »", h.nom)),
        }
    }

    /// Ce qui se dit dans la contrée, du plus utile au moins utile.
    fn rumeurs(&self, de: usize) -> Vec<String> {
        let t = self.theme();
        let contree = self.monde.lieux[self.lieu].contree;
        let mut v = vec![];
        for q in self.monde.quetes.iter().filter(|q| q.etat == EtatQuete::Cachee && q.donneur != de) {
            let d = &self.monde.habitants[q.donneur];
            let l = &self.monde.lieux[d.lieu];
            if l.contree == contree && !d.mort && d.recrute.is_none() {
                v.push(format!("Allez voir {}, {} ({}) : quelque chose l'inquiète, et il y a sans doute une récompense.", d.nom, d.metier, l.nom));
            }
        }
        let croise = |milieu: &str| t.adversaires.iter().filter(|a| !a.chef && a.milieux.iter().any(|m| m == milieu)).take(3).map(|a| a.nom.to_lowercase()).collect::<Vec<_>>().join(", ");
        for l in self.monde.lieux.iter().filter(|l| l.contree == contree && l.connu && !l.visite) {
            match l.donjon.map(|d| &self.monde.donjons[d]) {
                Some(d) => {
                    let porte = if d.passages.iter().any(|p| p.etat == EtatPassage::Verrouille) && !d.cle_trouvee { " Une porte y est fermée à clé, et la clé est cachée à l'intérieur." } else { "" };
                    v.push(format!("{} compte {} salles, et on y a vu rôder : {}.{porte}", l.nom, d.salles.len(), croise(d.forme.milieu())));
                }
                None if l.genre == GenreLieu::Sauvage => v.push(format!("Prenez garde près de ce lieu : {}. On y croise : {}. Mais les bonnes herbes n'y manquent pas.", l.nom, croise(&l.milieu))),
                None => {}
            }
        }
        for (_, h) in self.monde.habitants.iter().enumerate().filter(|(i, h)| *i != de && !h.rencontre && !h.mort && h.recrute.is_none()) {
            let l = &self.monde.lieux[h.lieu];
            if l.contree == contree && l.connu {
                let don = Competence::TOUTES.into_iter().max_by_key(|c| h.niveau(*c)).map_or("", |c| t.competence(c)).to_lowercase();
                v.push(format!("À voir ({}) : {}, {}, plutôt {}. Son talent : {don}.", l.nom, h.nom, h.metier, h.temperament));
            }
        }
        v
    }

    // ------------------------------------------------------------- le groupe change

    /// Un mort dont personne n'a encore pris la place.
    pub fn a_remplacer(&self) -> Option<usize> {
        self.groupe.iter().position(|p| p.etat == Etat::Mort && !p.remplace)
    }

    fn entrer(&mut self, p: Personnage) -> usize {
        if let Some(m) = self.a_remplacer() {
            self.groupe[m].remplace = true;
        }
        // Quelqu'un qui revient reprend sa place et ses affaires.
        if let Some(i) = self.groupe.iter().position(|x| x.etat == Etat::Parti && x.habitant.is_some() && x.habitant == p.habitant) {
            let avant = std::mem::replace(&mut self.groupe[i], p);
            let h = &mut self.groupe[i];
            (h.archetype, h.arme, h.armure, h.marques, h.sorts, h.sorts_en_plus) = (avant.archetype, avant.arme, avant.armure, avant.marques, avant.sorts, avant.sorts_en_plus);
            if h.description.is_empty() {
                h.description = avant.description;
            }
            return i;
        }
        self.groupe.push(p);
        self.soignes.push(None);
        self.groupe.len() - 1
    }

    fn recruter(&mut self, habitant: usize, qui: usize) {
        let h = self.monde.habitants[habitant].clone();
        let jour = self.jour();
        self.monde.habitants[habitant].rencontre = true;
        if h.suit {
            self.dire(format!("{} partage déjà votre route, et accepte sans hésiter.", h.nom));
        } else {
            self.passer(30);
            let i = self.essayer(qui, Competence::Persuasion, self.modificateur_discussion(habitant), |q, i| recit::recrutement(q, &h.nom, i));
            if !i.reussie() {
                let m = &mut self.monde.habitants[habitant];
                m.refus = Some(jour);
                if i == Issue::EchecCritique {
                    m.attitude = (m.attitude - 1).max(-2);
                }
                self.informer(format!("{} ne rejoint pas le groupe aujourd'hui.", h.nom));
                return;
            }
        }
        let place = self.entrer(Personnage::recruter(&self.theme(), habitant, &h));
        let m = &mut self.monde.habitants[habitant];
        m.recrute = Some(place);
        m.suit = false;
        m.foyer.get_or_insert(h.lieu);
        m.attitude = m.attitude.max(1);
        self.informer(format!("{} rejoint le groupe : c'est maintenant un de vos personnages.", h.nom));
        self.retenir(&format!("{}, {}, a rejoint le groupe.", h.nom, h.metier));
    }

    /// Celui qui quitte le groupe rentre chez lui.
    pub(crate) fn rentrer(&mut self, habitant: usize) {
        let ici = self.lieu;
        let h = &mut self.monde.habitants[habitant];
        h.suit = false;
        let foyer = h.foyer.take().unwrap_or(h.lieu);
        h.lieu = foyer;
        let texte = if foyer == ici { format!("{} reste ici : {}.", h.nom, self.monde.lieux[foyer].nom) } else { format!("{} rentre : {}.", h.nom, self.monde.lieux[foyer].nom) };
        self.informer(texte);
    }

    fn separer(&mut self, heros: usize) {
        self.reprendre_ses_objets(heros);
        let p = &mut self.groupe[heros];
        p.etat = Etat::Parti;
        let p = p.clone();
        // Un personnage créé par le joueur commence sa vie d'habitant : là, ou au village le plus proche.
        let i = p.habitant.unwrap_or_else(|| {
            let habite = matches!(self.monde.lieux[self.lieu].genre, GenreLieu::Ville | GenreLieu::Village);
            let foyer = if habite { self.lieu } else { self.refuge() };
            let temperament = self.alea.choisir(&self.theme().temperaments).clone();
            self.monde.habitants.push(Habitant {
                nom: p.nom.clone(),
                metier: p.archetype.to_lowercase(),
                temperament,
                lieu: self.lieu,
                foyer: Some(foyer),
                attitude: 2,
                genre: p.genre,
                race: p.race.clone(),
                dons: p.dons,
                ..Habitant::default()
            });
            self.monde.habitants.len() - 1
        });
        self.groupe[heros].habitant = Some(i);
        let h = &mut self.monde.habitants[i];
        h.recrute = None;
        h.rencontre = true;
        if !p.description.is_empty() {
            h.apparence = p.description;
            (h.traits, h.traits_ia) = (p.traits, p.traits_ia);
        }
        h.caracs = p.caracs;
        h.competences = p.competences;
        h.vie_bonus = p.vie_bonus;
        h.portrait = p.portrait;
        h.memoire.push("J'ai fait partie du groupe, et nous nous sommes séparés.".into());
        self.dire(format!("{} vous salue et quitte le groupe.", p.nom));
        self.rentrer(i);
    }

    /// Peut-on faire venir un nouveau personnage, ici et maintenant ? Sinon, pourquoi.
    pub fn peut_accueillir(&self) -> Result<(), &'static str> {
        if self.perdue {
            return Ok(());
        }
        if self.a_remplacer().is_none() || self.vivants() >= GROUPE_MAX {
            return Err("Personne n'est à remplacer dans le groupe.");
        }
        let habite = matches!(self.monde.lieux[self.lieu].genre, GenreLieu::Ville | GenreLieu::Village);
        if !habite || self.combat.is_some() || self.menace.is_some() || self.donjon.is_some() {
            return Err("Il faut être dans une ville ou un village pour accueillir quelqu'un.");
        }
        Ok(())
    }

    /// Un personnage tout neuf prend la suite d'un mort. Si tout le groupe est tombé, c'est lui
    /// qui reprend l'histoire, au village le plus proche.
    fn rejoindre(&mut self, fiche: &Fiche) -> Resultat<()> {
        self.peut_accueillir().map_err(|m| Erreur::Regle(m.into()))?;
        ajouter_race(&mut self.races, fiche);
        let p = Personnage::creer_parmi(&self.theme(), &self.races, fiche)?;
        let nom = p.nom.to_lowercase();
        if self.groupe.iter().any(|x| x.nom.to_lowercase() == nom) || self.monde.habitants.iter().any(|h| h.rencontre && h.nom.to_lowercase() == nom) {
            return Err(Erreur::Regle(format!("Quelqu'un s'appelle déjà {} dans cette histoire.", p.nom)));
        }
        let mort = self.a_remplacer().map(|i| self.groupe[i].nom.clone()).unwrap_or_default();
        let nom = p.nom.clone();
        if self.perdue {
            self.perdue = false;
            self.combat = None;
            self.menace = None;
            self.donjon = None;
            let refuge = self.refuge();
            self.deplacer(refuge);
            self.monde.lieux[refuge].connu = true;
            self.monde.lieux[refuge].visite = true;
            self.or -= self.or / 2;
            self.groupe.iter_mut().filter(|x| x.etat == Etat::Mort).for_each(|x| x.remplace = true);
            self.entrer(p);
            self.dormir(100);
            self.dire(format!("La nouvelle est arrivée jusqu'ici : {}. Personne n'est revenu. {nom} ramasse ce qui reste des affaires du groupe et décide de reprendre leur route.", self.monde.lieux[refuge].nom));
        } else {
            self.passer(60);
            self.entrer(p);
            self.dire(format!("On parle encore de {mort} à voix basse quand {nom} s'approche, son sac déjà sur l'épaule, et demande à prendre la place vide."));
        }
        self.informer(format!("{nom} rejoint le groupe."));
        self.retenir(&format!("{nom} a rejoint le groupe après la mort de {mort}."));
        Ok(())
    }

    /// Dons d'une race, pour ceux qui en sont : après une correction de sa fiche.
    pub(crate) fn appliquer_dons(&mut self) {
        let dons = |id: &str| -> Option<Dons> { trouver_race(&self.races, id).map(|r| r.dons) };
        for p in &mut self.groupe {
            p.dons = dons(&p.race).unwrap_or_default();
            p.pv = p.pv.min(p.pv_max());
            p.energie = p.energie.min(p.energie_max());
        }
        for h in &mut self.monde.habitants {
            h.dons = dons(&h.race).unwrap_or_default();
        }
    }

    // ------------------------------------------------------------- et ensuite ?

    /// Le premier lieu que l'on atteint dans chacune des autres contrées, et à combien d'heures
    /// d'ici ; la contrée la plus récente d'abord.
    fn accessibles(&self) -> Vec<(usize, i64)> {
        let mut heures = vec![i64::MAX; self.monde.lieux.len()];
        heures[self.lieu] = 0;
        let mut a_voir = vec![self.lieu];
        let mut entrees: Vec<Option<(usize, i64)>> = vec![None; self.monde.contrees.len()];
        while let Some(k) = (0..a_voir.len()).min_by_key(|k| heures[a_voir[*k]]) {
            let l = a_voir.swap_remove(k);
            entrees[self.monde.lieux[l].contree].get_or_insert((l, heures[l]));
            for (_, v, r) in self.monde.routes_de(l) {
                let h = heures[l] + r.heures;
                if h < heures[v] {
                    heures[v] = h;
                    if !a_voir.contains(&v) {
                        a_voir.push(v);
                    }
                }
            }
        }
        entrees[self.monde.lieux[self.lieu].contree] = None;
        entrees.into_iter().rev().flatten().collect()
    }

    /// Crée la contrée qui commence après ce lieu.
    fn ouvrir_contree(&mut self, sortie: usize) -> (usize, i64) {
        let departs = &self.monde.lieux[sortie].departs;
        if let Some(d) = departs.iter().find(|d| self.monde.region_ouverte(d.vers).is_none()).or(departs.first()).cloned() {
            return (self.rejoindre_region(sortie, &d), d.heures);
        }
        let passage = self.monde.sortie(sortie).unwrap_or(Passage::Montagne);
        let heures = passage.heures(&mut self.alea);
        let vers = self.monde.ajouter_contree(&sans_homonymes(&self.theme(), &self.groupe), &races_sans_homonymes(&self.races, &self.groupe), self.type_monde, Some(passage), &mut self.alea);
        self.monde.routes.push(Route { a: sortie, b: vers, heures });
        (vers, heures)
    }

    /// Quand il n'y a plus de quête en vue : d'abord quelqu'un d'ici qui a besoin d'aide, puis,
    /// quand tout est fini, des nouvelles d'une autre contrée. L'aventure ne s'arrête jamais là.
    pub fn montrer_la_suite(&mut self) {
        let contree = self.monde.lieux[self.lieu].contree;
        if self.perdue || self.combat.is_some() || self.menace.is_some() || self.donjon.is_some() || self.finies.contains(&contree) {
            return;
        }
        let ici = |p: &Partie, q: &Quete| p.monde.lieux[p.monde.lieu_du_donjon(q.donjon)].contree == contree;
        if self.monde.quetes.iter().any(|q| ici(self, q) && matches!(q.etat, EtatQuete::Proposee | EtatQuete::Acceptee | EtatQuete::Accomplie)) {
            return;
        }
        let vivant = |p: &Partie, q: &Quete| !p.monde.habitants[q.donneur].mort;
        if let Some(q) = self.monde.quetes.iter().find(|q| ici(self, q) && q.etat == EtatQuete::Cachee && vivant(self, q)) {
            let h = &self.monde.habitants[q.donneur];
            if h.recrute.is_some() {
                return self.confidence(q.donneur);
            }
            let lieu = h.lieu;
            let texte = format!("{}, {}, cherche de l'aide : {}.", h.nom, h.metier, self.monde.lieux[lieu].nom);
            if self.apprendre(None, &texte) {
                self.monde.lieux[lieu].connu = true;
                self.dire(format!("Un colporteur vous arrête pour vous donner des nouvelles. {texte} Parlez-lui, vous en saurez plus."));
            }
            return;
        }
        self.finies.push(contree);
        // Une contrée où l'on a encore à faire, sinon une nouvelle.
        let suivante = |p: &Partie| p.accessibles().into_iter().find(|(v, _)| !p.finies.contains(&p.monde.lieux[*v].contree));
        let vers = match suivante(self) {
            Some((v, _)) => v,
            None => {
                let sorties: Vec<usize> = (0..self.monde.lieux.len()).filter(|&i| self.monde.lieux[i].contree == contree && self.monde.sortie(i).is_some()).collect();
                let inconnue = |i: &usize| self.monde.lieux[*i].departs.iter().any(|d| self.monde.region_ouverte(d.vers).is_none());
                // D'ici, sinon d'une autre région déjà vue : la planète a toujours un coin de plus.
                let ailleurs = || (0..self.monde.lieux.len()).find(|i| inconnue(i));
                let sortie = if self.planete.is_some() { sorties.iter().copied().find(|i| inconnue(i)).or_else(ailleurs) } else { sorties.iter().copied().find(|i| !self.monde.frontiere_ouverte(*i)).or(sorties.first().copied()) };
                let Some(sortie) = sortie else {
                    return self.dire("Il n'y a plus rien ici qui réclame votre aide. Le monde entier connaît votre nom, et vous connaissez le monde entier.");
                };
                self.ouvrir_contree(sortie).0
            }
        };
        // Le chemin : le dernier lieu d'ici, puis celui où l'on arrive.
        let bout = self.monde.routes_de(vers).map(|(_, v, _)| v).find(|v| self.monde.lieux[*v].contree == contree);
        if let Some(b) = bout {
            self.monde.lieux[b].connu = true;
        }
        self.monde.lieux[vers].connu = true;
        let nom = self.monde.contrees[self.monde.lieux[vers].contree].nom.clone();
        self.livre_suivant = Some(nom.clone());
        // Celui qui appelle vit là où l'on arrive, sinon ailleurs dans sa contrée.
        let demande = |q: &Quete, l: &dyn Fn(usize) -> bool| q.etat == EtatQuete::Cachee && !self.monde.habitants[q.donneur].mort && l(self.monde.habitants[q.donneur].lieu);
        let la = self.monde.lieux[vers].contree;
        let appel = self.monde.quetes.iter().position(|q| demande(q, &|l| l == vers)).or_else(|| self.monde.quetes.iter().position(|q| demande(q, &|l| self.monde.lieux[l].contree == la)));
        let mut texte = format!("Il n'y a plus rien ici qui réclame votre aide, et l'on parle de vous bien au-delà de cette contrée. Un messager épuisé par le voyage finit par vous trouver : il vient de loin. Sa contrée s'appelle {nom}.");
        if let Some(k) = appel {
            self.monde.quetes[k].etat = EtatQuete::Proposee;
            let q = &self.monde.quetes[k];
            let h = &self.monde.habitants[q.donneur];
            self.monde.lieux[h.lieu].connu = true;
            let village = &self.monde.lieux[h.lieu].nom;
            texte += &format!(" {}, {} ({village}), vous fait dire : « {} »", h.nom, h.metier, q.texte);
        }
        self.dire(texte);
        let passage = bout.map_or(String::new(), |b| format!(" Le passage : {}.", self.monde.lieux[b].nom));
        self.informer(format!("L'aventure continue dans une autre contrée : {nom}. Vous pouvez partir d'ici.{passage} La carte de cette contrée reste, et vous pourrez y revenir."));
        self.retenir(&format!("La contrée {} n'a plus besoin du groupe. On l'attend ailleurs : {nom}.", self.monde.contrees[contree].nom));
    }

    // ------------------------------------------------------------- donjon

    fn salle_du_gardien(&self) -> bool {
        self.donjon.as_ref().is_some_and(|d| self.monde.donjons[d.donjon].salles[d.salle].contenu == Contenu::Gardien)
    }

    fn aller_salle(&mut self, vers: usize) {
        let dd = self.donjon.as_mut().unwrap();
        dd.precedente = dd.salle;
        dd.salle = vers;
        self.passer(10);
        self.entrer_salle(vers);
    }

    fn entrer_salle(&mut self, s: usize) {
        let di = self.donjon.as_ref().unwrap().donjon;
        let salle = &mut self.monde.donjons[di].salles[s];
        let premiere = !salle.visitee;
        salle.visitee = true;
        let (contenu, reglee, description) = (salle.contenu, salle.reglee, salle.description.clone());
        self.dire(if premiere { format!("Salle {}. {description}", s + 1) } else { format!("Vous revenez dans la salle {}.", s + 1) });
        if reglee {
            return;
        }
        let milieu = self.monde.donjons[di].forme.milieu();
        match contenu {
            Contenu::Rencontre => {
                let a = self.rencontrer(milieu, false);
                self.menacer(a, None, "Dans la pénombre");
            }
            Contenu::Gardien => {
                let mut a = self.rencontrer(milieu, true);
                match self.adversaire_connu().filter(|_| self.est_le_repaire(di)) {
                    Some(m) => {
                        self.dire(format!("{}, {}, vous attendait. « Vous avez mis du temps. J'espérais mieux, ou plus tard. »", m.nom, m.titre));
                        let x = &mut a[0];
                        (x.nom, x.sorte, x.parle) = (m.nom, "grand-adversaire".into(), true);
                        x.pv_max = part(x.pv_max, R::AdversaireForce).max(1);
                        x.pv = x.pv_max;
                    }
                    None => self.dire("Le maître des lieux est là."),
                }
                self.menacer(a, None, "Au fond de la salle");
            }
            Contenu::Piege => {
                self.monde.donjons[di].salles[s].reglee = true;
                self.piege();
            }
            Contenu::Cle => {
                self.monde.donjons[di].salles[s].reglee = true;
                self.monde.donjons[di].cle_trouvee = true;
                self.dire("Une lourde clé pend à un clou, couverte de poussière. Vous la prenez.");
            }
            Contenu::Entree | Contenu::Vide | Contenu::Tresor => {}
        }
    }

    fn piege(&mut self) {
        let q = self.meilleur(Competence::Perception);
        let vu = self.subir(q, Competence::Perception, self.malus_du_lointain(), recit::piege_vu);
        if vu == Issue::Exceptionnelle && regle(R::Suites) == 1 {
            self.informer("Exploit : les pièces du mécanisme valent quelque chose.");
            self.gagner_or(5, 15);
        }
        if vu.reussie() {
            return;
        }
        let debout: Vec<usize> = self.debout().map(|x| x.0).collect();
        let v = *self.alea.choisir(&debout);
        let i = self.subir(v, Competence::Esquive, self.malus_du_lointain(), recit::piege_subi);
        let d = (self.alea.d(10) + 2) * (100 + self.force_des_adversaires()) / 100;
        let degats = match i {
            Issue::Exceptionnelle => 0,
            Issue::Reussite => d / 2,
            Issue::Echec => d,
            Issue::EchecCritique => d + 4,
        };
        self.blesser_hors_combat(v, degats);
        if i == Issue::EchecCritique {
            self.se_blesser(v, false, Some(Carac::Agilite));
        }
    }

    /// Hors combat, une blessure ne met jamais à terre.
    pub(crate) fn blesser_hors_combat(&mut self, qui: usize, degats: i32) {
        let d = degats.min(self.groupe[qui].pv - 1).max(0);
        if d > 0 {
            self.groupe[qui].blesser(d);
            self.informer(format!("{} perd {d} PV.", self.groupe[qui].nom));
        }
    }

    fn ouvrir(&mut self, passage: usize, moyen: Moyen, qui: usize) {
        let dd = self.donjon.clone().unwrap();
        self.passer(20);
        let c = if moyen == Moyen::Crocheter { Competence::Artisanat } else { Competence::Athletisme };
        let i = self.essayer(qui, c, Epreuve::Difficile.modificateur() + self.malus_du_lointain(), |q, i| recit::porte(q, moyen, i));
        let p = &mut self.monde.donjons[dd.donjon].passages[passage];
        if i.reussie() {
            p.etat = EtatPassage::Ouvert;
        } else if i == Issue::Echec {
            // Un échec complique l'histoire, il ne l'arrête pas.
            p.etat = EtatPassage::Ouvert;
            self.dire("La porte finit par céder, mais pas comme prévu.");
            self.complication(qui);
        } else if moyen == Moyen::Crocheter {
            p.bloque = true;
            self.suite_deja_vue();
            self.informer("Désastre : la serrure est bloquée. Il faudra la clé, ou enfoncer la porte.");
        } else {
            self.suite_deja_vue();
            self.blesser_hors_combat(qui, 5);
            self.se_blesser(qui, false, Some(Carac::Force));
        }
    }

    fn fouiller(&mut self, qui: usize) {
        let dd = self.donjon.clone().unwrap();
        self.passer(20);
        let i = self.essayer(qui, Competence::Perception, 0, recit::fouille);
        let d = &mut self.monde.donjons[dd.donjon];
        d.salles[dd.salle].fouillee = true;
        let tresor = d.salles[dd.salle].contenu == Contenu::Tresor;
        if tresor {
            d.salles[dd.salle].reglee = true;
        }
        if i != Issue::EchecCritique {
            let mut secret = None;
            for p in d.passages.iter_mut().filter(|p| p.autre(dd.salle).is_some() && p.etat == EtatPassage::Secret) {
                p.etat = EtatPassage::Ouvert;
                secret = p.autre(dd.salle);
            }
            if let Some(s) = secret {
                self.dire(format!("Une pierre s'enfonce sous la main. Un passage secret mène à la salle {}.", s + 1));
                if !i.reussie() {
                    self.dire("Mais elle est retombée trop vite.");
                    let d = self.alea.d(4) + 1;
                    self.blesser_hors_combat(qui, d);
                }
            }
        }
        match (tresor, i) {
            (true, Issue::Exceptionnelle) => {
                self.suite_deja_vue();
                self.gagner_or(45, 75);
                self.remedes += 1;
                self.informer(format!("Vous trouvez aussi : {}.", self.theme().remede));
                self.trouver_un_objet(75, "Au fond du coffre");
            }
            (true, Issue::Reussite) => {
                self.gagner_or(25, 45);
                self.trouver_un_objet(45, "Au fond du coffre");
            }
            (true, _) => {
                self.dire("Il devait y avoir plus que cela, mais où ?");
                self.gagner_or(6, 12);
                self.trouver_un_objet(15, "Presque oublié sous le coffre");
            }
            (false, Issue::Exceptionnelle) => {
                self.gagner_or(10, 20);
                self.trouver_un_objet(20, "Derrière une pierre");
            }
            (false, Issue::Reussite) if self.alea.pourcent(35) => self.gagner_or(3, 10),
            _ => {}
        }
    }

    // ------------------------------------------------------------- combat

    pub(crate) fn engager(&mut self, adversaires: Vec<Combattant>, surprise: bool) {
        let t = self.theme();
        let mut tous: Vec<Combattant> = self
            .debout()
            .map(|(i, p)| {
                let mut c = Combattant::heros(&t, i, p);
                c.attaque += self.appui(i);
                c
            })
            .collect();
        let noms = recit::liste(&adversaires.iter().map(|a| a.nom.as_str()).collect::<Vec<_>>());
        tous.extend(adversaires);
        self.noter(GenreEntree::Combat, if surprise { format!("Vous frappez les premiers, par surprise. Face à vous : {noms}.") } else { format!("Le combat commence ! Face à vous : {noms}.") }, None);
        let mut c = Combat::nouveau(tous, self.remedes, surprise, &mut self.alea);
        let ev = c.derouler(&mut self.alea);
        self.suite_combat(c, ev, true);
    }

    pub(crate) fn suite_combat(&mut self, c: Combat, ev: Vec<Evenement>, detaille: bool) {
        let t = self.theme();
        for e in &ev {
            let (qui, comp, issue) = match e {
                Evenement::Attaque { par, pouvoir, tirage, .. } => {
                    (*par, if *pouvoir { Some(Competence::Pouvoir) } else { c.combattants[*par].competence }, Some(tirage.issue))
                }
                Evenement::Soin { par, tirage, .. } => (*par, Some(Competence::Soins), Some(tirage.issue)),
                Evenement::Parole { par, tirage } => (*par, c.combattants[*par].competence_parole, Some(tirage.issue)),
                _ => (0, None, None),
            };
            if let (Some(h), Some(comp), Some(i)) = (c.combattants[qui].heros, comp, issue) {
                self.groupe[h].marquer(comp, i);
            }
            if let Some((texte, tirage)) = recit::evenement(&c, e, &t, detaille, &mut self.alea) {
                self.noter(GenreEntree::Combat, texte, tirage);
            }
            match e {
                _ if regle(R::Suites) == 0 => {}
                Evenement::Parole { tirage, .. } if tirage.issue == Issue::Exceptionnelle => {
                    self.informer("Exploit : pour s'excuser, ils vous laissent une partie de leur bourse.");
                    self.gagner_or(10, 25);
                }
                Evenement::Fuite { tirage, .. } if tirage.issue == Issue::Exceptionnelle => {
                    self.avantage = true;
                    self.informer(format!("Exploit : pas une trace derrière vous. La prochaine action risquée sera plus facile (+{} %).", self.elan().max(0)));
                }
                _ => {}
            }
        }
        for x in &c.combattants {
            if let Some(h) = x.heros {
                let p = &mut self.groupe[h];
                p.pv = x.pv;
                p.energie = x.energie;
                if let Some(o) = p.porte.iter_mut().find(|o| o.genre == crate::charme::GenreObjet::Arme && x.charge < i32::MAX && !x.frappe.is_empty()) {
                    if o.reserve_max > 0 { o.reserve = x.charge } else if o.usages_max > 0 { o.usages = x.charge }
                }
                p.etat = if x.pv > 0 { Etat::Debout } else { Etat::HorsDeCombat };
            }
        }
        self.remedes = c.remedes;
        match c.fin {
            None => self.combat = Some(c),
            Some(f) => self.finir_combat(&c, f),
        }
    }

    fn finir_combat(&mut self, c: &Combat, fin: Fin) {
        self.passer(10);
        let t = self.theme();
        let contre_habitant = self.combat_habitant.is_some();
        self.suites_habitant(c, fin == Fin::Victoire);
        match fin {
            Fin::Victoire | Fin::Accord => {
                self.relever(regle(R::SurvieVictoire), false);
                if fin == Fin::Victoire {
                    let butin: i32 = c.combattants.iter().filter(|x| x.heros.is_none() && !x.parti).map(|x| x.pv_max / 6 + 1).sum();
                    let butin = part(butin, R::Gains);
                    self.or += butin;
                    self.informer(format!("Butin : {butin} {}.", t.monnaie));
                    if self.alea.pourcent(regle(R::PotionButin)) {
                        self.remedes += 1;
                        self.informer(format!("Dans les affaires des vaincus : {}.", t.remede));
                    }
                }
                if !contre_habitant {
                    self.regler_salle();
                }
            }
            Fin::Fuite => {
                self.relever(regle(R::SurvieFuite), false);
                if let Some(dd) = &mut self.donjon {
                    dd.salle = dd.precedente;
                }
            }
            Fin::Defaite => {
                self.relever(regle(R::SurvieDefaite), true);
                // Une défaite laisse aussi des traces dans les esprits.
                let debout: Vec<usize> = self.debout().map(|x| x.0).collect();
                if !debout.is_empty() && self.alea.pourcent(regle(R::PeurDefaite)) {
                    let i = *self.alea.choisir(&debout);
                    self.se_blesser(i, true, None);
                }
                if self.groupe.iter().all(|p| !p.vivant()) {
                    self.perdue = true;
                    self.dire("Plus personne ne se relève. L'histoire du groupe s'achève ici.");
                    return;
                }
                self.donjon = None;
                self.reveil();
            }
        }
        if self.groupe.iter().all(|p| !p.vivant()) {
            self.perdue = true;
        }
    }

    /// Ceux qui sont tombés : se relèvent-ils ? Sans mort définitive, toujours.
    fn relever(&mut self, bonus: i32, severe: bool) {
        for i in 0..self.groupe.len() {
            if self.groupe[i].etat != Etat::HorsDeCombat {
                continue;
            }
            let nom = self.groupe[i].nom.clone();
            let mut survit = true;
            if self.mort_definitive {
                let (m, tout_echec) = (regle(R::SurvieBonus), regle(R::EchecMortel) == 1);
                let ch = chance(self.groupe[i].carac(Carac::Constitution), 0, bonus + m);
                let tirage = tirer(&mut self.alea, &nom, "Survivre", ch);
                // Dans les parties faciles, après une victoire, seul un échec critique est fatal.
                survit = if severe || tout_echec { tirage.issue.reussie() } else { tirage.issue != Issue::EchecCritique };
                self.noter(GenreEntree::Recit, recit::survie(&nom, survit), Some(tirage));
            }
            if survit {
                self.groupe[i].etat = Etat::Debout;
                self.groupe[i].pv = 1;
                self.se_blesser(i, false, None);
            } else {
                self.groupe[i].etat = Etat::Mort;
                self.reprendre_ses_objets(i);
                if let Some(h) = self.groupe[i].habitant {
                    self.monde.habitants[h].mort = true;
                    self.perdre_quetes(h);
                }
            }
        }
    }

    /// Après une défaite, les survivants se réveillent au village le plus proche.
    fn reveil(&mut self) {
        let refuge = self.refuge();
        self.deplacer(refuge);
        self.monde.lieux[refuge].connu = true;
        self.monde.lieux[refuge].visite = true;
        let perte = part(self.or, R::PerteDefaite);
        self.or -= perte;
        self.dire(format!("Vous rouvrez les yeux dans un lit étroit : {}. Quelqu'un vous a ramenés, et votre bourse est plus légère.", self.monde.lieux[refuge].nom));
        self.informer(format!("Vous perdez {perte} {}.", self.theme().monnaie));
        self.dormir(50);
    }

    /// Le village le plus proche.
    fn refuge(&self) -> usize {
        let (x, y, c) = (self.monde.lieux[self.lieu].x, self.monde.lieux[self.lieu].y, self.monde.lieux[self.lieu].contree);
        (0..self.monde.lieux.len())
            .filter(|&i| self.monde.lieux[i].contree == c && self.monde.lieux[i].genre == GenreLieu::Village)
            .min_by_key(|&i| (self.monde.lieux[i].x - x).pow(2) + (self.monde.lieux[i].y - y).pow(2))
            .unwrap()
    }

    pub(crate) fn regler_salle(&mut self) {
        let Some(dd) = self.donjon.clone() else { return };
        let salle = &mut self.monde.donjons[dd.donjon].salles[dd.salle];
        if !matches!(salle.contenu, Contenu::Rencontre | Contenu::Gardien) {
            return;
        }
        salle.reglee = true;
        if salle.contenu != Contenu::Gardien {
            return;
        }
        self.gardien_vaincu(dd.donjon);
        let prime = 20 + 20 * self.monde.ecart(self.planete().as_deref(), self.monde.lieux[self.lieu].contree).min(10) as i32;
        self.gagner_or(prime, prime + 25);
        self.trouver_un_objet(60, "Parmi ses trésors");
        for k in 0..self.monde.quetes.len() {
            let q = &mut self.monde.quetes[k];
            if q.donjon == dd.donjon && !matches!(q.etat, EtatQuete::Accomplie | EtatQuete::Rendue) {
                q.etat = EtatQuete::Accomplie;
                let q = q.clone();
                if q.but == But::Objet {
                    self.dire(format!("Dans une niche, sous un linge gris : {}.", q.objet));
                }
                let h = &self.monde.habitants[q.donneur];
                let texte = format!("Quête accomplie : {}. Il reste à prévenir {} ({}).", q.titre, h.nom, self.monde.lieux[h.lieu].nom);
                self.informer(texte);
            }
        }
    }
}

/// Un nom de race inconnu, à la création, devient une race de l'aventure.
fn ajouter_race(races: &mut Vec<Race>, f: &Fiche) {
    let nom: String = f.race.trim().chars().take(40).collect();
    if nom.is_empty() || trouver_race(races, &nom).is_some() {
        return;
    }
    races.push(Race { id: crate::libre::simplifier(&nom).replace(' ', "-"), nom, description: f.race_description.trim().chars().take(2000).collect(), ..Race::default() });
}

/// Le joueur propose-t-il à quelqu'un de le suivre ? Sinon, personne ne s'invite.
fn invite(texte: &str) -> bool {
    let t = crate::libre::simplifier(texte);
    ["accompagn", "rejoin", "recrut", "engage", "embauch", "suis-moi", "suis-nous", "suivez", "suivre", "viens avec", "venir avec", "venez", "viennent avec", "vienne avec", "avec nous", "avec moi", "escort", "voyager ensemble", "emmen"].iter().any(|m| t.contains(m))
}

fn races_sans_homonymes(races: &[Race], groupe: &[Personnage]) -> Vec<Race> {
    let mut v = races.to_vec();
    let pris = |n: &String| groupe.iter().any(|p| p.nom.to_lowercase() == n.to_lowercase());
    for r in &mut v {
        r.prenoms.retain(|n| !pris(n));
        r.prenoms_feminins.retain(|n| !pris(n));
    }
    v
}

/// Aucun habitant ne porte le nom d'un personnage du groupe.
fn sans_homonymes(theme: &Theme, groupe: &[Personnage]) -> Theme {
    let mut t = theme.clone();
    t.prenoms.retain(|n| !groupe.iter().any(|p| p.nom.to_lowercase() == n.to_lowercase()));
    if t.prenoms.is_empty() { theme.clone() } else { t }
}

fn direction((ax, ay): (u8, u8), (bx, by): (u8, u8)) -> String {
    // La grille est environ deux fois plus large que haute à l'œil.
    direction_carte(i32::from(ax), i32::from(ay), i32::from(bx), i32::from(by))
}

/// « au nord », mais « à l'est ».
fn vers_le(d: &str) -> String {
    if d == "est" || d == "ouest" { format!("à l'{d}") } else { format!("au {d}") }
}

/// Points cardinaux ; y augmente vers le sud.
pub fn direction_carte(ax: i32, ay: i32, bx: i32, by: i32) -> String {
    let (dx, dy) = (bx - ax, by - ay);
    let ns = if dy < 0 { "nord" } else { "sud" };
    let eo = if dx < 0 { "ouest" } else { "est" };
    if dy.abs() > 2 * dx.abs() {
        ns.into()
    } else if dx.abs() > 2 * dy.abs() {
        eo.into()
    } else {
        format!("{ns}-{eo}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Après une victoire : une chute sur cinq est mortelle en Normal, et les survivants gardent une blessure.
    #[test]
    fn tomber_est_dangereux() {
        let fiche = Fiche { nom: "Maëlle".into(), archetype: "guerrier".into(), ..Fiche::default() };
        let taux = Difficulte::TOUTES.map(|d| {
            let o = Options { titre: "Essai".into(), theme: "medieval-fantastique".into(), tonalite: Tonalite::Serieuse, difficulte: d, mort_definitive: true, debut: String::new(), groupe: vec![fiche.clone()], type_monde: TypeMonde::Iles, graine: Some(1), regles: Default::default() };
            let mut p = Partie::nouvelle(o, 0).unwrap();
            p.groupe[0].caracs.insert(Carac::Constitution, 5);
            let morts = (0..1000).filter(|_| {
                let h = &mut p.groupe[0];
                (h.etat, h.pv, h.blessures) = (Etat::HorsDeCombat, 0, vec![]);
                p.relever(40, false);
                let h = &p.groupe[0];
                assert!(h.etat == Etat::Mort || (h.pv == 1 && h.blessures.len() == 1));
                h.etat == Etat::Mort
            });
            morts.count()
        });
        println!("morts sur 1000 chutes : {taux:?}");
        assert!(taux[0] < 50 && taux[1] < 60 && (150..250).contains(&taux[2]) && (350..450).contains(&taux[3]) && (550..650).contains(&taux[4]));
    }
}
