//! Ce qui bouge sans attendre le joueur : un grand adversaire, des factions, des quêtes qui
//! tournent mal, des liens entre compagnons, des blessures, des habitants qui ont leur vie.
//!
//! Le programme garde en mémoire les buts, les dettes et les complots. L'IA n'a qu'à les raconter.
use crate::donjon::Contenu;
use crate::hasard::Alea;
use crate::monde::{EtatQuete, Habitant, graine};
use crate::partie::{Partie, Tonalite};
use crate::personnage::{Blessure, Etat};
use crate::recit;
use crate::regles::*;
use crate::theme::GenreLieu;
use serde::{Deserialize, Serialize};

// ------------------------------------------------------- textes d'un thème

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Trame {
    pub buts: Vec<But>,
    pub secrets: Vec<String>,
    pub factions: Vec<ModeleFaction>,
    pub adversaires: Vec<ModeleAdversaire>,
    /// Une quête ignorée tourne mal : d'abord cela, puis un drame, puis il est trop tard.
    pub aggravations: Vec<String>,
    pub drames: Vec<String>,
    pub abandons: Vec<String>,
    pub quetes_personnelles: Vec<ModeleQuetePersonnelle>,
    pub disputes: Vec<String>,
    pub complicites: Vec<String>,
    pub blessures: Vec<ModeleBlessure>,
    pub peurs: Vec<ModeleBlessure>,
}

/// Ce que veut un habitant, et la compétence qui peut l'y aider.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct But {
    pub texte: String,
    pub competence: Competence,
    pub merci: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModeleFaction {
    pub nom: String,
    pub but: String,
    pub actes: Vec<String>,
    pub victoire: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModeleAdversaire {
    pub nom: String,
    pub titre: String,
    pub genre: crate::personnage::Genre,
    pub signe: String,
    pub but: String,
    /// Une part par contrée ; la dernière donne son nom.
    pub plan: Vec<String>,
    /// Ce que l'on apprend quand son plan avance.
    pub progres: Vec<String>,
    pub fin: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModeleQuetePersonnelle {
    pub titre: String,
    pub texte: String,
    pub competence: Competence,
    pub fin: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModeleBlessure {
    pub nom: String,
    pub carac: Carac,
    pub malus: i32,
}

// ---------------------------------------------------------------- mémoire

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Destin {
    pub adversaire: Option<Adversaire>,
    /// Modèles des grands adversaires déjà vaincus.
    pub vaincus: Vec<usize>,
    pub factions: Vec<Faction>,
    /// Réputation du groupe dans chaque contrée, de −10 à 10.
    pub renom: Vec<i32>,
    pub liens: Vec<Lien>,
    pub dispute: Option<Dispute>,
    /// Ce qui s'est passé au loin, et que le groupe apprendra au prochain endroit habité.
    pub nouvelles: Vec<String>,
    /// Le prochain voyage sera attaqué : annoncé à la fin d'un chapitre.
    pub traque: bool,
    /// Dernière contrée où la réputation du groupe s'est montrée.
    pub reputation_vue: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Adversaire {
    pub modele: usize,
    /// Contrées où le groupe a découvert une part de son plan.
    pub revelees: Vec<usize>,
    /// À quel point son plan avance.
    pub avance: i32,
    /// Le donjon où l'affronter, quand on connaît son nom.
    pub repaire: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Faction {
    pub modele: usize,
    pub contree: usize,
    /// De 0 à 10 ; à 10, elle tient la contrée.
    pub force: i32,
    /// Ce qu'elle pense du groupe, de −3 à 3.
    pub faveur: i32,
    pub tient: bool,
}
const FORCE_MAX: i32 = 10;

/// Entre deux personnages du groupe, de −5 (ils se détestent) à 5 (inséparables).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lien {
    pub a: usize,
    pub b: usize,
    pub force: i32,
}
/// À partir de là, le lien compte au combat.
const LIEN_FORT: i32 = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dispute {
    pub a: usize,
    pub b: usize,
    pub texte: String,
    pub jour: i64,
}

/// Ce qu'un personnage du groupe porte en lui depuis longtemps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuetePersonnelle {
    pub modele: usize,
    /// Où elle mène ; personne ne le sait tant qu'il n'en a pas parlé.
    pub lieu: Option<usize>,
    pub faite: bool,
    /// Dernier essai manqué : on réessaie un autre jour.
    #[serde(default)]
    pub essai: Option<i64>,
}

/// Pourquoi un habitant n'est pas visible à cette heure, et jusqu'à quand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Occupation {
    pub texte: &'static str,
    pub jusque: i64,
}

impl Habitant {
    /// Chacun dort la nuit et a son travail ; les mêmes heures tous les jours.
    pub fn occupation(&self, heure: i64) -> Option<Occupation> {
        let (coucher, lever) = match self.metier.as_str() {
            "aubergiste" => (2, 6),
            "garde" | "gardienne" => (0, 6),
            "meunier" | "meunière" => (21, 5),
            _ => (22, 6),
        };
        if if coucher < lever { (coucher..lever).contains(&heure) } else { heure >= coucher || heure < lever } {
            return Some(Occupation { texte: "dort", jusque: lever });
        }
        let (de, a, texte) = match self.metier.as_str() {
            "herboriste" => (10, 12, "à la cueillette"),
            "chasseur" | "chasseuse" => (14, 18, "à la chasse"),
            "marchand" | "marchande" => (13, 15, "en tournée"),
            "prêtre" | "prêtresse" => (12, 14, "en prière, seul"),
            "forgeron" | "forgeronne" => (11, 13, "à la mine de fer"),
            _ => return None,
        };
        (de..a).contains(&heure).then_some(Occupation { texte: if texte.ends_with("seul") { self.genre.accorder("en prière, seul", "en prière, seule") } else { texte }, jusque: a })
    }
}

fn remplir(modele: &str, mots: &[(&str, &str)]) -> String {
    mots.iter().fold(modele.to_string(), |s, (k, v)| s.replace(&format!("{{{k}}}"), v))
}

/// Au milieu d'une phrase.
pub(crate) fn minuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |x| x.to_lowercase().collect::<String>() + c.as_str()).trim_end_matches('.').into()
}

fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |x| x.to_uppercase().collect::<String>() + c.as_str())
}

impl Partie {
    // ------------------------------------------------------------ préparer

    /// Donne un adversaire à l'histoire, des factions aux contrées, un but et un secret aux
    /// habitants. Rien n'est pris au hasard de la partie : le monde reste le même.
    pub(crate) fn preparer_le_destin(&mut self) {
        let trame = self.theme().trame;
        if trame.adversaires.is_empty() {
            return;
        }
        if self.destin.adversaire.is_none() {
            let mut a = Alea::new(self.graine ^ (0xAD5E + self.destin.vaincus.len() as u64));
            let libres: Vec<usize> = (0..trame.adversaires.len()).filter(|i| !self.destin.vaincus.contains(i)).collect();
            let modele = if libres.is_empty() { a.index(trame.adversaires.len()) } else { *a.choisir(&libres) };
            self.destin.adversaire = Some(Adversaire { modele, revelees: vec![], avance: 0, repaire: None });
        }
        for c in self.destin.renom.len()..self.monde.contrees.len() {
            // La réputation précède le groupe, un peu affaiblie par la distance.
            let avant = self.destin.renom.last().copied().unwrap_or(0);
            self.destin.renom.push(avant / 2);
            let mut a = Alea::new(self.graine ^ (0xFAC7 * (c as u64 + 1)));
            let mut modeles: Vec<usize> = (0..trame.factions.len()).collect();
            a.melanger(&mut modeles);
            for m in modeles.into_iter().take(2) {
                self.destin.factions.push(Faction { modele: m, contree: c, force: a.entre(2, 4), faveur: 0, tient: false });
            }
        }
        let signe = self.signe();
        for i in 0..self.monde.habitants.len() {
            let h = &self.monde.habitants[i];
            if h.anime {
                continue;
            }
            let g = graine(&format!("{}/{}/{i}", h.nom, h.metier)) >> 8;
            let contree = self.monde.lieux[h.lieu].contree;
            let camps: Vec<usize> = (0..self.destin.factions.len()).filter(|f| self.destin.factions[*f].contree == contree).collect();
            let h = &mut self.monde.habitants[i];
            h.anime = true;
            if h.but.is_empty() && h.recrute.is_none() {
                h.but = trame.buts[g as usize % trame.buts.len()].texte.clone();
            }
            if h.secret.is_empty() && h.memoire.is_empty() {
                h.secret = remplir(&trame.secrets[(g >> 9) as usize % trame.secrets.len()], &[("signe", &signe)]);
            }
            if !camps.is_empty() && (g >> 20).is_multiple_of(2) {
                h.faction = Some(camps[(g >> 21) as usize % camps.len()]);
            }
        }
        let n = trame.quetes_personnelles.len();
        for i in 0..self.groupe.len() {
            if self.groupe[i].quete.is_none() && self.groupe[i].vivant() {
                let prises: Vec<usize> = self.groupe.iter().filter_map(|p| p.quete.as_ref()).map(|q| q.modele).collect();
                let d = graine(&self.groupe[i].nom) as usize % n;
                let modele = (0..n).map(|k| (d + k) % n).find(|m| !prises.contains(m)).unwrap_or(d);
                self.groupe[i].quete = Some(QuetePersonnelle { modele, lieu: None, faite: false, essai: None });
            }
        }
        self.placer_le_repaire();
    }

    fn signe(&self) -> String {
        let t = self.theme().trame;
        self.destin.adversaire.as_ref().map_or(String::new(), |a| t.adversaires[a.modele].signe.clone())
    }

    /// Le nom du grand adversaire, quand le groupe l'a appris.
    pub fn adversaire_connu(&self) -> Option<ModeleAdversaire> {
        let a = self.destin.adversaire.as_ref()?;
        let m = self.theme().trame.adversaires.into_iter().nth(a.modele)?;
        (a.revelees.len() >= m.plan.len()).then_some(m)
    }

    /// Son nom connu, il reste à le trouver : dans la prochaine contrée où il a encore un donjon.
    fn placer_le_repaire(&mut self) {
        let Some(m) = self.adversaire_connu() else { return };
        let a = self.destin.adversaire.clone().unwrap();
        if a.repaire.is_some() {
            return;
        }
        let contree = |d: usize| self.monde.lieux[self.monde.lieu_du_donjon(d)].contree;
        let libre = |d: &usize| {
            !a.revelees.contains(&contree(*d))
                && !self.monde.donjons[*d].salles.iter().any(|s| s.visitee)
                && self.monde.quetes.iter().any(|q| q.donjon == *d && matches!(q.etat, EtatQuete::Cachee | EtatQuete::Proposee) && !self.monde.habitants[q.donneur].mort)
        };
        let Some(d) = (0..self.monde.donjons.len()).filter(libre).max_by_key(|d| self.monde.donjons[*d].salles.len()) else { return };
        let l = self.monde.lieu_du_donjon(d);
        let lieu = self.monde.lieux[l].nom.clone();
        let q = self.monde.quetes.iter_mut().find(|q| q.donjon == d).unwrap();
        q.but = crate::monde::But::Gardien;
        q.titre = format!("Abattre {}", m.nom);
        q.texte = format!("{}, {}, se cache dans un lieu nommé “{lieu}”. Personne d'autre que vous n'en sait assez pour y aller.", m.nom, m.titre);
        q.recompense += 150;
        self.destin.adversaire.as_mut().unwrap().repaire = Some(d);
    }

    pub(crate) fn est_le_repaire(&self, donjon: usize) -> bool {
        self.destin.adversaire.as_ref().is_some_and(|a| a.repaire == Some(donjon))
    }

    // ---------------------------------------------------- le temps qui passe

    /// Les délais d'une quête, en jours : plus la partie est difficile, moins le monde attend.
    fn patience(&self, jours: i64) -> i64 {
        let p = match self.difficulte {
            _ if self.tonalite == Tonalite::Cosy => 25,
            Difficulte::Tranquille => 20,
            Difficulte::Facile => 15,
            Difficulte::Normal => 10,
            Difficulte::Difficile => 9,
            Difficulte::Surhumain => 7,
        };
        jours * p / 10
    }

    /// Minuit passe.
    pub(crate) fn nouveau_jour(&mut self, jour: i64) {
        for i in 0..self.groupe.len() {
            self.guerir(i, 0, jour);
        }
        let trame = self.theme().trame;
        if trame.adversaires.is_empty() {
            return;
        }
        if jour % 12 == 0 {
            self.complot_avance(&trame);
        }
        if jour % 4 == 0 {
            self.factions_avancent(&trame);
        }
        for k in 0..self.monde.quetes.len() {
            self.vieillir_quete(k, jour, &trame);
        }
    }

    fn annoncer(&mut self, texte: String) {
        self.destin.nouvelles.retain(|n| *n != texte);
        self.destin.nouvelles.push(texte);
        // Après un long voyage, seules les plus récentes comptent encore.
        if self.destin.nouvelles.len() > 4 {
            self.destin.nouvelles.remove(0);
        }
    }

    fn complot_avance(&mut self, trame: &Trame) {
        let Some(a) = &mut self.destin.adversaire else { return };
        a.avance += 1;
        let m = &trame.adversaires[a.modele];
        let mut texte = m.progres[(a.avance - 1) as usize % m.progres.len()].clone();
        if !a.revelees.is_empty() {
            texte += &format!(". Sur place, on a trouvé ce signe : {}", m.signe);
        }
        self.annoncer(texte);
    }

    fn factions_avancent(&mut self, trame: &Trame) {
        let contree = self.monde.lieux[self.lieu].contree;
        let camps: Vec<usize> = (0..self.destin.factions.len()).filter(|f| self.destin.factions[*f].contree == contree).collect();
        if camps.len() < 2 || camps.iter().any(|f| self.destin.factions[*f].tient) {
            return;
        }
        let f = *self.alea.choisir(&camps);
        let m = &trame.factions[self.destin.factions[f].modele];
        let acte = m.actes[(self.jour() / 4) as usize % m.actes.len()].clone();
        let n = self.alea.entre(1, 2);
        let texte = format!("{} {acte}", majuscule(&m.nom));
        self.annoncer(texte);
        self.renforcer(f, n);
    }

    pub(crate) fn renforcer(&mut self, f: usize, n: i32) {
        let x = &mut self.destin.factions[f];
        x.force = (x.force + n).clamp(0, FORCE_MAX);
        let contree = x.contree;
        if x.force == FORCE_MAX && !self.destin.factions.iter().any(|y| y.contree == contree && y.tient) {
            self.destin.factions[f].tient = true;
            let m = self.theme().trame.factions[self.destin.factions[f].modele].clone();
            let texte = format!("{} {} ({})", majuscule(&m.nom), m.victoire, self.monde.contrees[contree].nom);
            self.retenir(&format!("{texte}."));
            self.annoncer(texte);
        }
    }

    /// Ce que le groupe a fait pour quelqu'un, ou contre lui, se sait dans son camp.
    pub(crate) fn faveur(&mut self, habitant: usize, n: i32) {
        if let Some(f) = self.monde.habitants[habitant].faction {
            let x = &mut self.destin.factions[f];
            x.faveur = (x.faveur + n).clamp(-3, 3);
            self.renforcer(f, n);
        }
    }

    pub fn renom(&self, contree: usize) -> i32 {
        self.destin.renom.get(contree).copied().unwrap_or(0)
    }

    pub(crate) fn changer_renom(&mut self, n: i32) {
        let c = self.monde.lieux[self.lieu].contree;
        if let Some(r) = self.destin.renom.get_mut(c) {
            *r = (*r + n).clamp(-10, 10);
        }
    }

    /// Une quête laissée de côté tourne mal. Une quête acceptée attend plus longtemps, sans se perdre.
    fn vieillir_quete(&mut self, k: usize, jour: i64, trame: &Trame) {
        let q = &mut self.monde.quetes[k];
        let acceptee = match q.etat {
            EtatQuete::Proposee => false,
            EtatQuete::Acceptee => true,
            _ => return,
        };
        let age = jour - *q.depuis.get_or_insert(jour);
        let stade = q.aggravee;
        let delais = if acceptee { [10, 22, i64::MAX / 100] } else { [7, 15, 26] };
        if stade >= 3 || age < self.patience(delais[stade as usize]) {
            return;
        }
        let q = &mut self.monde.quetes[k];
        q.aggravee += 1;
        let q = q.clone();
        let donneur = self.monde.habitants[q.donneur].clone();
        let village = self.monde.lieux[donneur.lieu].nom.clone();
        let donjon = self.monde.lieux[self.monde.lieu_du_donjon(q.donjon)].nom.clone();
        let liste = [&trame.aggravations, &trame.drames, &trame.abandons][stade as usize];
        let texte = remplir(&liste[k % liste.len()], &[("donneur", &donneur.nom), ("village", &village), ("donjon", &donjon), ("titre", &q.titre)]);
        match stade {
            0 => {
                // Plus dangereux, et mieux payé.
                self.monde.quetes[k].recompense += 20;
                let salles = &mut self.monde.donjons[q.donjon].salles;
                if let Some(s) = salles.iter_mut().find(|s| s.contenu == Contenu::Vide && !s.visitee) {
                    s.contenu = Contenu::Rencontre;
                }
            }
            1 => {
                let h = &mut self.monde.habitants[q.donneur];
                h.attitude = (h.attitude - 1).max(-1);
                h.retenir("J'ai demandé de l'aide au groupe. Il savait, et il n'est pas venu à temps.");
                let c = self.monde.lieux[donneur.lieu].contree;
                if let Some(r) = self.destin.renom.get_mut(c) {
                    *r = (*r - 2).max(-10);
                }
                self.retenir(&format!("{texte}."));
            }
            _ => {
                self.monde.quetes[k].etat = EtatQuete::Perdue;
                self.complot_avance(trame);
                self.retenir(&format!("{texte}."));
            }
        }
        self.annoncer(texte);
    }

    /// À la fin de chaque action : ce que le groupe apprend en arrivant quelque part.
    pub(crate) fn suivre_le_destin(&mut self) {
        self.preparer_le_destin();
        let jour = self.jour();
        if self.destin.dispute.as_ref().is_some_and(|d| d.jour < jour - 1 || ![d.a, d.b].iter().all(|i| self.groupe[*i].debout())) {
            self.destin.dispute = None;
        }
        let habite = matches!(self.monde.lieux[self.lieu].genre, GenreLieu::Ville | GenreLieu::Village);
        if habite && self.donjon.is_none() && self.combat.is_none() && self.menace.is_none() && !self.perdue && !self.destin.nouvelles.is_empty() {
            let n = std::mem::take(&mut self.destin.nouvelles);
            self.dire(format!("On ne parle que de cela ici. {}.", n.join(". ")));
            for x in n {
                self.apprendre(None, &format!("{x}."));
            }
        }
    }

    // ---------------------------------------------------------- habitants

    /// Pourquoi cet habitant n'est pas là à cette heure. Qui attend le groupe pour une quête
    /// se laisse toujours réveiller.
    pub fn occupation(&self, i: usize) -> Option<Occupation> {
        let h = &self.monde.habitants[i];
        let attend = || self.monde.quetes.iter().any(|q| q.donneur == i && matches!(q.etat, EtatQuete::Proposee | EtatQuete::Accomplie));
        if h.suit || h.recrute.is_some() || self.combat_habitant == Some(i) {
            return None;
        }
        h.occupation(self.minutes / 60 % 24).filter(|_| !attend())
    }

    /// Ceux qui vivent ici mais qu'on ne peut pas voir maintenant.
    pub fn occupes(&self) -> Vec<(usize, Occupation)> {
        if self.donjon.is_some() {
            return vec![];
        }
        let jour = self.jour();
        self.monde.habitants_de(self.lieu).filter(|(_, h)| h.absent != Some(jour)).filter_map(|(i, _)| Some((i, self.occupation(i)?))).collect()
    }

    pub(crate) fn attendre(&mut self, heure: i64) {
        let avant = self.minutes % (24 * 60);
        let n = (heure * 60 - avant).rem_euclid(24 * 60);
        self.passer(n);
        self.dire(format!("Vous laissez passer les heures. Il est {heure} h."));
    }

    /// Une discussion dépend de l'habitant, de ce qu'on dit du groupe, et du camp de chacun.
    pub(crate) fn modificateur_discussion(&self, i: usize) -> i32 {
        let h = &self.monde.habitants[i];
        let camp = h.faction.map_or(0, |f| 4 * self.destin.factions[f].faveur);
        h.modificateur_discussion() + self.renom(self.monde.lieux[h.lieu].contree).clamp(-10, 10) + camp
    }

    pub(crate) fn prix(&self, prix: i32) -> i32 {
        let c = self.monde.lieux[self.lieu].contree;
        match self.destin.factions.iter().find(|f| f.contree == c && f.tient).map(|f| f.faveur.signum()) {
            Some(1) => (prix * 3 + 3) / 4,
            Some(-1) => prix * 3 / 2,
            _ => prix,
        }
    }

    /// Qui peut aider cet habitant, et comment.
    pub(crate) fn aide_possible(&self, i: usize) -> Option<Competence> {
        let h = &self.monde.habitants[i];
        if !h.but_su || h.but_fait || h.but.is_empty() || h.attitude < 0 || h.aide == Some(self.jour()) {
            return None;
        }
        Some(self.theme().trame.buts.iter().find(|b| b.texte == h.but).map_or(Competence::Persuasion, |b| b.competence))
    }

    pub(crate) fn aider(&mut self, i: usize, qui: usize) {
        let Some(c) = self.aide_possible(i) else { return };
        let jour = self.jour();
        self.passer(4 * 60);
        let h = self.monde.habitants[i].clone();
        let issue = self.essayer(qui, c, 10, |q, x| recit::aide(q, &h.nom, x));
        let m = &mut self.monde.habitants[i];
        m.aide = Some(jour);
        if !issue.reussie() {
            m.retenir("Le groupe a essayé de m'aider, sans y arriver. C'est déjà quelque chose.");
            self.informer(format!("{} n'a pas encore ce qu'il faut. Vous pourrez réessayer demain.", h.nom));
            return;
        }
        m.but_fait = true;
        m.attitude = 2;
        m.retenir(&format!("Le groupe m'a aidé, et je ne l'oublierai pas : {}.", h.but));
        let merci = self.theme().trame.buts.iter().find(|b| b.texte == h.but).map_or(format!("{} n'en revient pas.", h.nom), |b| b.merci.clone());
        self.dire(merci);
        if self.renom(self.monde.lieux[self.lieu].contree) < 5 {
            self.changer_renom(1);
        }
        self.faveur(i, 1);
        if self.alea.pourcent(50) {
            self.remedes += 1;
            self.informer(format!("{} vous offre : {} (vous en avez {}).", h.nom, self.theme().remede, self.remedes));
        } else {
            self.gagner_or(10, 25);
        }
        self.retenir(&format!("Le groupe a aidé {}, {} : {}.", h.nom, h.metier, h.but));
    }

    /// Une ancienne rencontre se rappelle le groupe quand il revient.
    pub(crate) fn retrouvailles(&mut self) {
        let jour = self.jour();
        let Some((i, nom, genre, attitude, souvenir)) = self.presents().filter(|(_, h)| !h.suit && (h.salue == 0 || jour - h.salue >= 10)).find_map(|(i, h)| Some((i, h.nom.clone(), h.genre, h.attitude, h.memoire.iter().rfind(|m| !m.starts_with("J'ai avoué"))?.clone()))) else { return };
        self.monde.habitants[i].salue = jour;
        let geste = match attitude {
            ..=-1 => "détourne les yeux en vous voyant",
            0 => "vous reconnaît et hoche la tête",
            _ => "vous reconnaît de loin et vient à vous",
        };
        let pense = genre.accorder("Il n'a pas oublié", "Elle n'a pas oublié");
        self.dire(format!("{nom} {geste}. {pense} : « {souvenir} »"));
    }

    /// Première arrivée dans un endroit habité : on a déjà entendu parler du groupe.
    pub(crate) fn la_reputation_precede(&mut self) {
        let lieu = self.lieu;
        let r = self.renom(self.monde.lieux[lieu].contree);
        if r.abs() < 3 {
            return;
        }
        for h in self.monde.habitants.iter_mut().filter(|h| h.lieu == lieu && !h.suit && h.recrute.is_none()) {
            h.attitude = (h.attitude + r.signum()).clamp(-2, 2);
        }
        let contree = self.monde.lieux[lieu].contree;
        if self.destin.reputation_vue.replace(contree) == Some(contree) || self.menace.is_some() || self.combat.is_some() {
            return;
        }
        self.dire(if r > 0 { "Votre réputation vous précède : on se retourne sur vous, et quelqu'un vous offre à boire avant même de demander vos noms." } else { "Votre réputation vous précède : les conversations s'arrêtent, et une porte se ferme sur votre passage." });
    }

    // ------------------------------------------------------- grands moments

    /// Une part du plan, une fois par contrée ; ou la fin de celui qui le menait.
    pub(crate) fn gardien_vaincu(&mut self, donjon: usize) {
        let Some(mut a) = self.destin.adversaire.clone() else { return };
        let m = self.theme().trame.adversaires[a.modele].clone();
        if a.repaire == Some(donjon) {
            self.dire(m.fin.clone());
            self.retenir(&format!("Le groupe a abattu {}, {}.", m.nom, m.titre));
            self.changer_renom(6);
            self.destin.vaincus.push(a.modele);
            self.destin.adversaire = None;
            self.destin.traque = false;
            return;
        }
        let contree = self.monde.lieux[self.lieu].contree;
        if a.revelees.contains(&contree) || a.revelees.len() >= m.plan.len() {
            return;
        }
        let part = remplir(&m.plan[a.revelees.len()], &[("signe", &m.signe)]);
        a.revelees.push(contree);
        let connu = a.revelees.len() == m.plan.len();
        self.destin.adversaire = Some(a);
        self.dire(format!("Le maître des lieux n'agissait pas seul. Parmi ses affaires, ceci. {part}"));
        self.apprendre(None, &part);
        self.retenir(&if connu { format!("Le groupe connaît son ennemi : {}, {}, qui veut {}.", m.nom, m.titre, m.but) } else { format!("Quelqu'un tire les fils dans l'ombre. Son signe : {}.", m.signe) });
    }

    /// Une quête rendue finit un chapitre : on s'en souvient, et la suite inquiète déjà.
    pub(crate) fn quete_rendue(&mut self, k: usize) {
        let q = self.monde.quetes[k].clone();
        let h = &mut self.monde.habitants[q.donneur];
        h.retenir(&if q.aggravee >= 2 { format!("Le groupe a fini par venir, tard, mais il est venu : {}.", q.titre) } else { format!("Le groupe a tenu parole : {}.", q.titre) });
        self.faveur(q.donneur, 2);
        self.changer_renom(if q.aggravee >= 2 { 1 } else { 2 });
        self.suspense();
    }

    /// La dernière image d'un chapitre. Chaque fois, quelque chose de vrai, qui aura une suite.
    fn suspense(&mut self) {
        let trame = self.theme().trame;
        if trame.adversaires.is_empty() {
            return;
        }
        let contree = self.monde.lieux[self.lieu].contree;
        let n = self.chapitres.len();
        for essai in 0..4 {
            match (n + essai) % 4 {
                // Quelqu'un a donné l'ordre de les suivre : le prochain voyage sera attaqué.
                1 if !self.destin.traque && self.destin.adversaire.as_ref().is_some_and(|a| !a.revelees.is_empty()) => {
                    self.destin.traque = true;
                    let signe = self.signe();
                    self.dire(format!("Ce soir-là, en repoussant la porte, vous voyez une marque fraîche sur le bois : {signe}. Quelqu'un sait où vous dormez."));
                    return;
                }
                2 => {
                    let quete = self.monde.quetes.iter().position(|q| {
                        let d = &self.monde.habitants[q.donneur];
                        q.etat == EtatQuete::Cachee && !d.mort && d.recrute.is_none() && self.monde.lieux[d.lieu].contree == contree && d.lieu != self.lieu
                    });
                    if let Some(q) = quete {
                        let d = self.monde.habitants[self.monde.quetes[q].donneur].clone();
                        let lieu = self.monde.lieux[d.lieu].nom.clone();
                        self.monde.lieux[d.lieu].connu = true;
                        self.dire(format!("La nuit tombe quand un enfant arrive en courant, sans souffle, un mot froissé dans le poing. Trois lignes seulement : « Venez vite. {lieu}. Demandez {}. » L'encre n'est pas sèche, ou ce n'est pas de l'encre.", d.nom));
                        self.apprendre(None, &format!("{} ({lieu}) appelle au secours.", d.nom));
                        return;
                    }
                }
                3 => {
                    if self.confier_quete(true).is_some() {
                        return;
                    }
                }
                0 => {
                    let camp = (0..self.destin.factions.len()).filter(|f| self.destin.factions[*f].contree == contree).max_by_key(|f| self.destin.factions[*f].force);
                    if let Some(f) = camp.filter(|_| !self.destin.factions.iter().any(|f| f.contree == contree && f.tient)) {
                        let m = trame.factions[self.destin.factions[f].modele].clone();
                        self.dire(format!("Au loin, une cloche se met à sonner, puis une autre. Des torches descendent la colline en file. Quelqu'un souffle : « C'est {}. Ils ont choisi cette nuit. »", m.nom));
                        self.renforcer(f, 2);
                        return;
                    }
                }
                _ => {}
            }
        }
        let signe = self.signe();
        self.dire(format!("Vous alliez fêter cela quand quelqu'un a posé un objet sur la table avant de disparaître dans la foule : {signe}. Personne n'a vu son visage."));
    }

    // ----------------------------------------------------------- compagnons

    pub fn lien(&self, a: usize, b: usize) -> i32 {
        let (a, b) = (a.min(b), a.max(b));
        self.destin.liens.iter().find(|l| (l.a, l.b) == (a, b)).map_or(0, |l| l.force)
    }

    pub(crate) fn lier(&mut self, a: usize, b: usize, n: i32) {
        if a == b {
            return;
        }
        let (a, b) = (a.min(b), a.max(b));
        let force = (self.lien(a, b) + n).clamp(-5, 5);
        self.destin.liens.retain(|l| (l.a, l.b) != (a, b));
        self.destin.liens.push(Lien { a, b, force });
    }

    /// Se battre à côté d'un ami donne du courage ; d'un ennemi, non.
    pub(crate) fn appui(&self, i: usize) -> i32 {
        let forces = (0..self.groupe.len()).filter(|j| *j != i && self.groupe[*j].debout()).map(|j| self.lien(i, j));
        let (mut bon, mut mauvais) = (0, 0);
        for f in forces {
            bon = bon.max(f);
            mauvais = mauvais.min(f);
        }
        4 * i32::from(bon >= LIEN_FORT) - 4 * i32::from(mauvais <= -LIEN_FORT)
    }

    /// Une nuit ensemble : on se confie, on se dispute, on se rapproche.
    pub(crate) fn veillee(&mut self) {
        let trame = self.theme().trame;
        let mut debout: Vec<usize> = (0..self.groupe.len()).filter(|i| self.groupe[*i].debout()).collect();
        if trame.disputes.is_empty() || debout.is_empty() {
            return;
        }
        self.groupe.iter_mut().filter(|p| p.debout()).for_each(|p| p.nuits += 1);
        if self.alea.pourcent(30) && self.confier_quete(false).is_some() {
            return;
        }
        if debout.len() < 2 || !self.alea.pourcent(35) {
            return;
        }
        self.alea.melanger(&mut debout);
        let (a, b) = (debout[0], debout[1]);
        let (na, nb) = (self.groupe[a].nom.clone(), self.groupe[b].nom.clone());
        let dispute = self.alea.pourcent(45 - 7 * self.lien(a, b));
        let texte = remplir(self.alea.choisir(if dispute { &trame.disputes } else { &trame.complicites }), &[("a", &na), ("b", &nb)]);
        self.dire(format!("{texte}."));
        if dispute {
            self.lier(a, b, -1);
            self.destin.dispute = Some(Dispute { a, b, texte, jour: self.jour() });
            self.informer(format!("{na} et {nb} sont en froid. À vous de décider comment cela finit."));
        } else {
            self.lier(a, b, 1);
        }
    }

    /// Un personnage parle enfin de ce qu'il porte, et montre où cela mène.
    fn confier_quete(&mut self, presse: bool) -> Option<usize> {
        let i = (0..self.groupe.len()).filter(|i| self.groupe[*i].debout()).find(|i| {
            let p = &self.groupe[*i];
            (presse || p.nuits >= 2) && p.quete.as_ref().is_some_and(|q| !q.faite && q.lieu.is_none())
        })?;
        let ici = &self.monde.lieux[self.lieu];
        let loin = |l: &crate::monde::Lieu| (l.x - ici.x).pow(2) + (l.y - ici.y).pow(2);
        let but = (0..self.monde.lieux.len())
            .filter(|k| {
                let l = &self.monde.lieux[*k];
                *k != self.lieu && l.contree == ici.contree && l.genre == GenreLieu::Sauvage && !self.groupe.iter().any(|p| p.quete.as_ref().is_some_and(|q| !q.faite && q.lieu == Some(*k)))
            })
            .min_by_key(|k| (self.monde.lieux[*k].visite, loin(&self.monde.lieux[*k])))?;
        self.monde.lieux[but].connu = true;
        let q = self.groupe[i].quete.as_mut().unwrap();
        q.lieu = Some(but);
        let modele = q.modele;
        let m = self.theme().trame.quetes_personnelles[modele].clone();
        let (nom, lieu) = (self.groupe[i].nom.clone(), self.monde.lieux[but].nom.clone());
        let texte = remplir(&m.texte, &[("nom", &nom), ("lieu", &lieu)]);
        self.dire(format!("{} {nom} ne dort pas. Les mots viennent lentement, puis tous à la fois. {texte}", if presse { "Tard dans la nuit," } else { "Le feu baisse, et" }));
        self.informer(format!("Quête de {nom} : {}. Le lieu est sur votre carte : {lieu}.", m.titre));
        Some(i)
    }

    /// Les quêtes personnelles que l'on peut finir ici, aujourd'hui.
    pub(crate) fn quetes_personnelles_ici(&self) -> Vec<(usize, ModeleQuetePersonnelle)> {
        let t = self.theme().trame;
        let jour = self.jour();
        let ici = |q: &&QuetePersonnelle| !q.faite && q.lieu == Some(self.lieu) && q.essai != Some(jour);
        (0..self.groupe.len()).filter(|i| self.groupe[*i].debout()).filter_map(|i| Some((i, t.quetes_personnelles.get(self.groupe[i].quete.as_ref().filter(ici)?.modele)?.clone()))).collect()
    }

    pub(crate) fn finir_quete_personnelle(&mut self, i: usize) {
        let Some((_, m)) = self.quetes_personnelles_ici().into_iter().find(|x| x.0 == i) else { return };
        let jour = self.jour();
        self.passer(120);
        let issue = self.essayer(i, m.competence, 10, recit::quete_personnelle);
        let nom = self.groupe[i].nom.clone();
        if !issue.reussie() {
            self.groupe[i].quete.as_mut().unwrap().essai = Some(jour);
            self.informer(format!("{nom} pourra réessayer demain."));
            return;
        }
        self.groupe[i].quete.as_mut().unwrap().faite = true;
        self.dire(remplir(&m.fin, &[("nom", &nom)]));
        self.groupe[i].vie_bonus += 3;
        self.groupe[i].pv += 3;
        let gagne = self.groupe[i].niveau(m.competence) < NIVEAU_MAX;
        if gagne {
            *self.groupe[i].competences.entry(m.competence).or_default() += 1;
        }
        let c = self.theme().competence(m.competence).to_string();
        self.informer(format!("{nom} a fini sa quête : {}. 3 PV de plus{}.", m.titre, if gagne { format!(", et un niveau en {}", c.to_lowercase()) } else { String::new() }));
        for j in (0..self.groupe.len()).filter(|j| *j != i && self.groupe[*j].debout()).collect::<Vec<_>>() {
            self.lier(i, j, 2);
        }
        self.retenir(&format!("{nom} a fini ce qui lui pesait depuis longtemps : {}.", m.titre));
    }

    /// Le joueur règle une dispute : pour l'un, pour l'autre, ou en laissant faire.
    pub(crate) fn trancher(&mut self, pour: Option<usize>) {
        let Some(d) = self.destin.dispute.take() else { return };
        let nom = |i: usize| self.groupe[i].nom.clone();
        let (a, b) = (nom(d.a), nom(d.b));
        match pour {
            Some(p) => {
                let autre = if p == d.a { d.b } else { d.a };
                let (gagne, perd) = (self.groupe[p].nom.clone(), self.groupe[autre].nom.clone());
                self.lier(d.a, d.b, -1);
                self.avantage = true;
                self.dire(format!("Le groupe donne raison à {gagne}. {perd} ramasse ses affaires sans répondre."));
                self.informer(format!("{gagne} veut prouver que c'était mérité : la prochaine action risquée sera plus facile (+20 %)."));
            }
            None => {
                let mieux = self.alea.pourcent(50);
                self.lier(d.a, d.b, if mieux { 1 } else { -1 });
                self.dire(if mieux { format!("{a} et {b} s'expliquent à l'écart, longtemps. Ils reviennent en parlant d'autre chose.") } else { format!("{a} et {b} s'expliquent à l'écart. Le silence qui suit est pire que les cris.") });
            }
        }
    }

    pub(crate) fn calmer(&mut self, qui: usize) {
        let Some(d) = self.destin.dispute.take() else { return };
        let i = self.essayer(qui, Competence::Commandement, 10, recit::apaisement);
        self.lier(d.a, d.b, if i.reussie() { 2 } else { -1 });
    }

    // ------------------------------------------------- blessures, complications

    /// Une blessure qui dure : un bras cassé, une peur. Trois jours ou plus, selon la difficulté.
    pub(crate) fn se_blesser(&mut self, qui: usize, peur: bool, carac: Option<Carac>) {
        let t = self.theme().trame;
        let liste = if peur { t.peurs } else { t.blessures };
        let deja = |b: &ModeleBlessure| self.groupe[qui].blessures.iter().any(|x| x.nom == b.nom);
        let possibles: Vec<ModeleBlessure> = liste.iter().filter(|b| carac.is_none_or(|c| c == b.carac) && !deja(b)).cloned().collect();
        if possibles.is_empty() {
            return;
        }
        let b = self.alea.choisir(&possibles).clone();
        let base = match self.difficulte {
            _ if self.tonalite == Tonalite::Cosy => 1,
            Difficulte::Tranquille => 2,
            Difficulte::Facile => 3,
            Difficulte::Normal => 4,
            Difficulte::Difficile => 5,
            Difficulte::Surhumain => 6,
        };
        let jours = i64::from((base + self.alea.entre(-1, 1)).max(1));
        let nom = self.groupe[qui].nom.clone();
        let blessures = &mut self.groupe[qui].blessures;
        // Deux à la fois au plus : au-delà, personne ne tiendrait debout.
        if blessures.len() >= 2 {
            blessures.remove(0);
        }
        let x = Blessure { nom: b.nom, carac: b.carac, malus: b.malus, fin: self.minutes / 1440 + 1 + jours };
        let texte = format!("{nom} : {}, {} jour{}. {} en souffre (−{} %).", x.nom.to_lowercase(), jours, if jours > 1 { "s" } else { "" }, x.carac.nom(), x.malus);
        self.groupe[qui].blessures.push(x);
        self.informer(texte);
    }

    /// `avance` : jours gagnés grâce au repos ou à des soins.
    pub(crate) fn guerir(&mut self, qui: usize, avance: i64, jour: i64) {
        let p = &mut self.groupe[qui];
        p.blessures.iter_mut().for_each(|b| b.fin -= avance);
        let gueries: Vec<String> = p.blessures.iter().filter(|b| b.fin <= jour).map(|b| b.nom.to_lowercase()).collect();
        p.blessures.retain(|b| b.fin > jour);
        if p.vivant() && !gueries.is_empty() {
            let texte = format!("{} ne souffre plus : {}.", p.nom, gueries.join(", "));
            self.informer(texte);
        }
    }

    /// Un échec n'arrête pas l'histoire : il la complique.
    pub(crate) fn complication(&mut self, qui: usize) {
        let nom = self.groupe[qui].nom.clone();
        let habite = matches!(self.monde.lieux[self.lieu].genre, GenreLieu::Ville | GenreLieu::Village) && self.donjon.is_none();
        match self.alea.d(4) {
            1 if habite => {
                self.changer_renom(-1);
                self.dire("Quelqu'un a tout vu, et l'histoire fera le tour des maisons avant ce soir.");
                self.informer("Votre réputation en souffre un peu.");
            }
            1 => {
                self.passer(60);
                self.dire("Cela vous coûte une heure, et la lumière a changé.");
            }
            2 if self.or >= 3 => {
                let n = self.alea.entre(2, 8).min(self.or);
                self.or -= n;
                self.dire(format!("Dans la confusion, une bourse s'est ouverte : {n} {} ont roulé on ne sait où.", self.theme().monnaie));
            }
            3 if !habite => {
                self.dire("Le bruit a porté loin. Quelque chose y répond.");
                let milieu = match &self.donjon {
                    Some(d) => self.monde.donjons[d.donjon].forme.milieu().to_string(),
                    None => self.monde.lieux[self.lieu].milieu.clone(),
                };
                let t = self.theme();
                let a = crate::combat::composer(&t, &self.groupe, self.difficulte, &milieu, false, &mut self.alea);
                self.menacer(a, None, "Attiré par le bruit");
            }
            _ => {
                let d = self.alea.d(4);
                self.dire(format!("{nom} s'y blesse un peu."));
                self.blesser_hors_combat(qui, d);
            }
        }
    }

    // ---------------------------------------------------------- précédemment

    /// Ce qu'il faut se rappeler en reprenant la partie.
    pub fn precedemment(&self) -> Vec<String> {
        let mut v = vec![];
        let finis: Vec<&str> = self.chapitres.iter().rev().skip(1).take(2).map(|c| c.titre.as_str()).collect();
        if !finis.is_empty() {
            v.push(format!("Derrière vous : {}.", finis.into_iter().rev().collect::<Vec<_>>().join(", puis ")));
        }
        v.extend(self.souvenirs.iter().rev().take(4).rev().cloned());
        for h in self.groupe.iter().filter(|h| h.etat == Etat::Mort && !h.retire) {
            v.push(format!("{} n'est plus là.", h.nom));
        }
        for q in self.monde.quetes.iter().filter(|q| matches!(q.etat, EtatQuete::Acceptee | EtatQuete::Accomplie)).take(3) {
            let h = &self.monde.habitants[q.donneur];
            v.push(if q.etat == EtatQuete::Accomplie { format!("{} attend encore de vos nouvelles : {}.", h.nom, q.titre) } else { format!("Vous avez promis à {} : {}.", h.nom, q.titre) });
        }
        if let Some(a) = self.destin.adversaire.as_ref().filter(|a| !a.revelees.is_empty()) {
            v.push(match self.adversaire_connu() {
                Some(m) => format!("{}, {}, poursuit son plan : {}.", m.nom, m.titre, m.but),
                None => format!("Dans l'ombre, quelqu'un signe ses ordres ainsi : {}.", self.theme().trame.adversaires[a.modele].signe),
            });
        }
        if self.destin.traque {
            v.push("Quelqu'un vous suit.".into());
        }
        let l = &self.monde.lieux[self.lieu];
        v.push(format!("Jour {}. Vous êtes ici : {}.", self.jour(), l.nom));
        v
    }
}
