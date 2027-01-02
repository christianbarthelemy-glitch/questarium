//! Parcourir la planète : ce que l'on voit, ce que l'on mange, les sommets, et les noms que l'on donne.
use crate::destin::minuscule;
use crate::combat::{Combattant, composer};
use crate::partie::{Partie, Repere};
use crate::planete::{Cle, Nature, PAS, Planete, Saison};
use crate::recit;
use crate::reglementation::{CATALOGUE, R, regle, sort};
use crate::regles::*;
use crate::regions::Depart;
use crate::theme::GenreLieu;
use crate::{Erreur, Resultat};
use std::collections::BTreeMap;
use std::sync::Arc;

impl Partie {
    pub fn planete(&self) -> Option<Arc<Planete>> {
        self.planete.map(Planete::de)
    }

    pub(crate) fn regarder_le_ciel(&mut self) {
        self.meteo = self.temps().ciel.into();
    }

    // ------------------------------------------------------------- la carte qui se dessine

    /// Le groupe voit tout autour de ce lieu, jusqu'à cette distance.
    pub(crate) fn voir(&mut self, lieu: usize, rayon: i32) {
        if self.planete.is_some() {
            let (x, y) = self.monde.sur_la_planete(lieu);
            self.decouvrir(x, y, rayon);
        }
    }
    pub(crate) fn decouvrir(&mut self, x: i32, y: i32, r: i32) {
        let dedans = |a: &(i32, i32, i32), b: (i32, i32, i32)| f64::from((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)).sqrt() + f64::from(b.2) <= f64::from(a.2) + 1.0;
        if !self.vu.iter().any(|v| dedans(v, (x, y, r))) {
            self.vu.retain(|v| !dedans(&(x, y, r), *v));
            self.vu.push((x, y, r));
        }
    }
    /// En marchant, on voit un peu de chaque côté du chemin.
    pub(crate) fn voir_le_chemin(&mut self, a: usize, b: usize) {
        let Some(p) = self.planete() else { return };
        let ((ax, ay), (bx, by)) = (self.monde.sur_la_planete(a), self.monde.sur_la_planete(b));
        let tour = p.largeur();
        let dx = { let d = (bx - ax).rem_euclid(tour); if d > tour / 2 { d - tour } else { d } };
        let dy = by - ay;
        let d = f64::from(dx * dx + dy * dy).sqrt();
        let (pas, rayon) = if d > 260.0 { (26.0, 34) } else { (11.0, 16) };
        let n = (d / pas).ceil().max(1.0) as i32;
        for k in 1..n {
            self.decouvrir((ax + dx * k / n).rem_euclid(tour), ay + dy * k / n, rayon);
        }
        self.decouvrir(bx, by, 30);
    }

    /// Le groupe est-il déjà allé dans cette contrée ?
    pub(crate) fn contree_connue(&self, c: usize) -> bool {
        self.monde.lieux.iter().any(|l| l.contree == c && l.visite)
    }

    /// Les expéditions possibles d'ici : chaque route n'a besoin d'être ouverte qu'une fois.
    pub(crate) fn expeditions(&self) -> Vec<Depart> {
        let l = &self.monde.lieux[self.lieu];
        let ouverte = |d: &Depart| self.monde.region_ouverte(d.vers).is_some_and(|c| self.monde.routes_de(self.lieu).any(|(_, v, _)| self.monde.lieux[v].contree == c && self.monde.lieux[v].connu));
        l.departs.iter().filter(|d| !ouverte(d)).cloned().collect()
    }

    /// Le lieu où l'on arrive dans une région voisine, créée s'il le faut, et la route qui y mène.
    pub(crate) fn rejoindre_region(&mut self, depart: usize, d: &Depart) -> usize {
        let p = self.planete().expect("un départ n'existe que sur une planète");
        let c = self.monde.region_ouverte(d.vers).unwrap_or_else(|| {
            let (t, races) = self.sans_homonymes();
            let premier = self.monde.ajouter_region(&t, &races, &p, d.vers);
            self.monde.lieux[premier].contree
        });
        if let Some((_, v, _)) = self.monde.routes_de(depart).find(|(_, v, _)| self.monde.lieux[*v].contree == c) {
            return v;
        }
        let venue = self.monde.contrees[self.monde.lieux[depart].contree].region;
        let (ax, ay) = self.monde.sur_la_planete(depart);
        let tour = p.largeur();
        // Le passage qui regarde d'où l'on vient, sinon ce qu'il y a de plus proche.
        let arrivee = (0..self.monde.lieux.len())
            .filter(|i| self.monde.lieux[*i].contree == c)
            .min_by_key(|i| {
                let l = &self.monde.lieux[*i];
                let (x, y) = self.monde.sur_la_planete(*i);
                let dx = (x - ax).rem_euclid(tour);
                let dx = i64::from(dx.min(tour - dx));
                let proche = dx * dx + i64::from(y - ay).pow(2);
                let rang = if l.departs.iter().any(|d| Some(d.vers) == venue) { 0 } else if matches!(l.genre, GenreLieu::Village | GenreLieu::Ville) || !l.departs.is_empty() { 1 } else { 2 };
                (rang, proche)
            })
            .expect("une région a toujours des lieux");
        self.monde.routes.push(crate::monde::Route { a: depart, b: arrivee, heures: d.heures });
        arrivee
    }

    // ------------------------------------------------------------- loin de chez soi

    /// Ce qui sépare un point de la planète du lieu où tout a commencé, en régions. Zéro tout autour de lui.
    fn eloignement_de(&self, (x, y): (i32, i32)) -> f64 {
        let Some(p) = self.planete() else { return 0.0 };
        let (ax, ay) = self.monde.sur_la_planete(0);
        let dx = (x - ax).rem_euclid(p.largeur());
        let dx = f64::from(dx.min(p.largeur() - dx));
        (dx.hypot(f64::from(y - ay)) / f64::from(PAS) - 0.5).max(0.0)
    }
    /// De combien de régions le groupe s'est éloigné du pays de départ.
    pub fn eloignement(&self) -> f64 {
        if self.planete.is_some() { self.eloignement_de(self.sur_la_planete()) } else { self.monde.lieux[self.lieu].contree as f64 }
    }
    fn force_a(&self, regions: f64) -> i32 {
        ((regions * f64::from(regle(R::Eloignement))).round() as i32).min(regle(R::EloignementMax))
    }
    /// Ce que l'éloignement ajoute aux adversaires, en pourcentage.
    pub fn force_des_adversaires(&self) -> i32 {
        self.force_a(self.eloignement())
    }
    /// La même chose, pour une région où l'on n'est pas encore.
    pub(crate) fn force_dans(&self, c: Cle) -> i32 {
        self.force_a(self.eloignement_de((c.i * PAS + PAS / 2, c.j * PAS + PAS / 2)))
    }
    /// Dit au joueur à quoi s'attendre.
    pub fn mot_du_danger(force: i32) -> &'static str {
        match force {
            ..5 => "Pas plus dangereux que votre pays de départ.",
            5..15 => "Un peu plus dangereux que votre pays de départ.",
            15..35 => "Plus dangereux que votre pays de départ : adversaires féroces.",
            35..60 => "Bien plus dangereux que votre pays de départ : adversaires redoutables.",
            _ => "Très loin de votre pays de départ : adversaires terribles.",
        }
    }
    /// Loin de chez soi, serrures et pièges sont aussi mieux faits.
    pub(crate) fn malus_du_lointain(&self) -> i32 {
        -self.force_des_adversaires() / 10
    }
    /// Les adversaires que l'on croise ici.
    pub(crate) fn rencontrer(&mut self, milieu: &str, chef: bool) -> Vec<Combattant> {
        let (t, force) = (self.theme(), self.force_des_adversaires());
        composer(&t, &self.groupe, milieu, chef, force, &mut self.alea)
    }

    // ------------------------------------------------------------- paisible ou non

    /// Ce lieu sauvage attire-t-il de mauvaises gens ? Toujours la même réponse pour un même lieu,
    /// tant que le joueur ne change pas la règle.
    pub fn mal_frequente(&self, lieu: usize) -> bool {
        let l = &self.monde.lieux[lieu];
        if l.genre != GenreLieu::Sauvage {
            return false;
        }
        let c = &self.monde.contrees[l.contree];
        // Chaque région a son caractère ; celle du début est tranquille. Un réglage de zone décide seul.
        let caractere = if c.reglages.contains_key("mal_frequentes") || regle(R::MalFrequentes) == 100 {
            100
        } else if l.contree == 0 {
            60
        } else {
            // Plus on est loin du pays de départ, plus il y a de mauvais lieux.
            let loin = (self.monde.ecart(self.planete().as_deref(), l.contree) as i32).min(8);
            50 + 15 * loin + sort(&format!("{}/{:?}", self.graine, c.origine)) / 2
        };
        sort(&format!("{}/{}/{}", self.graine, c.origine.0 + l.x, c.origine.1 + l.y)) < regle(R::MalFrequentes) * caractere / 100
    }

    /// Une rencontre qui ne fait peur à personne.
    pub(crate) fn croiser_des_betes(&mut self, long: bool) {
        let t = self.temps();
        let nature = self.theme().nature;
        let v = nature.animaux(t.nature, t.saison);
        if v.is_empty() {
            return;
        }
        let bete = (*self.alea.choisir(&v)).to_string();
        let phrase = if long {
            [format!("Un matin, vous apercevez {bete}."), format!("Un soir, près du feu, vous entendez {bete}, tout près."), format!("En chemin, vous croisez {bete}. Personne ne parle pendant un moment.")]
        } else {
            [format!("Un peu plus loin, {bete}. Rien d'inquiétant."), format!("Vous vous arrêtez pour regarder {bete}."), format!("Au détour du sentier, vous surprenez {bete}.")]
        };
        let p = self.alea.choisir(&phrase).clone();
        self.dire(p);
    }

    // ------------------------------------------------------------- vivres

    pub fn vivres_max(&self) -> i32 {
        regle(R::VivresMax) * self.vivants().max(1) as i32
    }
    /// Ce que le groupe mangera pendant ce trajet.
    pub(crate) fn rations(&self, heures: i64) -> i32 {
        let jours = (self.minutes % 1440 + heures * 60) / 1440;
        jours as i32 * regle(R::Vivres) * self.vivants() as i32
    }
    /// À chaque nouveau jour. Dans un village, il y a toujours une table pour vous.
    pub(crate) fn manger(&mut self) {
        // Quand le joueur gère la faim, chacun mange à son heure.
        if crate::besoins::actifs() {
            return;
        }
        let l = &self.monde.lieux[self.lieu];
        if !self.dehors() && matches!(l.genre, GenreLieu::Ville | GenreLieu::Village) {
            return;
        }
        let besoin = regle(R::Vivres) * self.vivants() as i32;
        if besoin == 0 {
            return;
        }
        let avant = self.vivres;
        self.vivres = (avant - besoin).max(0);
        if avant < besoin {
            let perte = regle(R::Faim);
            let mut touche = false;
            for h in self.groupe.iter_mut().filter(|h| h.debout()) {
                let n = (h.pv_max() * perte + 99) / 100;
                // La faim affaiblit, mais elle ne tue pas.
                let pv = (h.pv - n).max(1).min(h.pv);
                touche |= pv < h.pv;
                h.pv = pv;
            }
            if touche || avant > 0 {
                self.informer("Il n'y a plus rien à manger, et la faim vous affaiblit. Un village, la chasse ou la cueillette vous tireront d'affaire.");
            }
        } else if self.vivres < 2 * besoin {
            self.informer(format!("Les vivres baissent : il reste {} rations.", self.vivres));
        }
    }

    /// Ce que la nature offre ici en cette saison : un bonus, et pourquoi.
    pub(crate) fn garde_manger(&self) -> (i32, String) {
        let t = self.temps();
        let (m, lieu) = match t.nature {
            Nature::Jungle => (15, "Il y a des fruits partout"),
            Nature::Foret | Nature::Prairie | Nature::Marais | Nature::Lac | Nature::Mer => (10, "Le gibier et l'eau ne manquent pas"),
            Nature::Savane | Nature::Taiga | Nature::Steppe => (0, "Il faut connaître les bons coins"),
            Nature::Montagne | Nature::Toundra => (-10, "Peu de chose pousse ici"),
            Nature::Desert | Nature::Glace => (-25, "Presque rien ne vit ici"),
        };
        let (s, saison) = match t.saison {
            Saison::Printemps => (0, "et le printemps commence à peine"),
            Saison::Ete => (5, "et l'été est généreux"),
            Saison::Automne => (10, "et l'automne remplit les paniers"),
            Saison::Hiver => (-15, "et l'hiver n'arrange rien"),
        };
        (m + s, format!("{lieu}, {saison}."))
    }

    pub(crate) fn cueillir(&mut self, qui: usize) {
        let (m, _) = self.garde_manger();
        self.passer(180);
        let i = self.essayer(qui, Competence::Survie, m, recit::cueillette);
        let n = match i {
            Issue::Exceptionnelle => self.alea.entre(8, 12),
            Issue::Reussite => self.alea.entre(4, 7),
            Issue::Echec => 1,
            Issue::EchecCritique => 0,
        };
        let n = n.min(self.vivres_max() - self.vivres).max(0);
        self.vivres += n;
        if n > 0 {
            self.informer(format!("Vivres : {n} de plus, {} en tout.", self.vivres));
        }
        if i == Issue::EchecCritique {
            self.blesser_hors_combat(qui, 2);
        }
    }

    // ------------------------------------------------------------- sommets

    pub(crate) fn modificateur_ascension(&self) -> i32 {
        let t = self.temps();
        (match t.ciel {
            "tempête de neige" => -30,
            "neige" | "orage" => -20,
            "brouillard" | "pluie battante" | "averses" | "froid mordant" => -10,
            _ => 10,
        }) - if t.saison == Saison::Hiver { 5 } else { 0 }
    }

    pub(crate) fn gravir(&mut self, qui: usize) {
        let m = self.modificateur_ascension();
        self.passer(240);
        let i = self.essayer(qui, Competence::Athletisme, m, recit::ascension);
        if !i.reussie() {
            if i == Issue::EchecCritique {
                let degats = self.alea.d(6);
                self.blesser_hors_combat(qui, degats);
            }
            return;
        }
        self.monde.lieux[self.lieu].sommet = true;
        let rayon = if i == Issue::Exceptionnelle { 170 } else { 125 };
        self.voir(self.lieu, rayon);
        let ici = self.monde.lieux[self.lieu].clone();
        let mut vus = vec![];
        for l in self.monde.lieux.iter_mut().filter(|l| l.contree == ici.contree && !l.connu) {
            if (l.x - ici.x).pow(2) + (l.y - ici.y).pow(2) <= rayon * rayon * 2 / 5 {
                l.connu = true;
                vus.push(format!("{} ({})", l.nom, l.sorte.to_lowercase()));
            }
        }
        self.dire("D'ici, le pays entier se déplie : les vallées, les rivières, et des terres dont vous ne savez pas encore le nom.");
        if !vus.is_empty() {
            self.informer(format!("De là-haut, vous repérez : {}.", vus.join(", ")));
        }
        // La région voisine la plus proche se laisse deviner.
        let p = self.planete().unwrap();
        let (x, y) = self.monde.sur_la_planete(self.lieu);
        let loin: Vec<String> = [(0, "À l'ouest", -1, 0), (1, "À l'est", 1, 0), (2, "Au nord", 0, -1), (3, "Au sud", 0, 1)]
            .into_iter()
            .map(|(_, ou, dx, dy)| format!("{ou} : {}", p.nature((x + dx * 150) as f32, (y + dy * 150) as f32).nom()))
            .collect();
        self.informer(format!("L'horizon. {}.", loin.join(" ; ")));
    }

    // ------------------------------------------------------------- donner des noms

    /// Le joueur donne un nom à un lieu sauvage ou à un passage qu'il connaît.
    pub fn nommer_lieu(&mut self, lieu: usize, nom: &str) -> Resultat<()> {
        let nom = propre(nom)?;
        if self.monde.lieux.iter().enumerate().any(|(i, l)| i != lieu && l.nom.to_lowercase() == nom.to_lowercase()) {
            return Err(Erreur::Regle("Un autre lieu porte déjà ce nom.".into()));
        }
        let l = self.monde.lieux.get_mut(lieu).filter(|l| l.connu && matches!(l.genre, GenreLieu::Sauvage | GenreLieu::Frontiere)).ok_or_else(|| Erreur::Regle("Seuls les lieux sauvages et les passages que vous connaissez peuvent recevoir un nom.".into()))?;
        let avant = std::mem::replace(&mut l.nom, nom.clone());
        if avant != nom {
            self.retenir(&format!("Le groupe a donné un nom à un lieu : {nom} (avant : {avant})."));
        }
        Ok(())
    }

    /// Un repère posé n'importe où sur la planète. Un nom vide retire celui qui est là.
    pub fn nommer_repere(&mut self, x: i32, y: i32, nom: &str) -> Resultat<()> {
        let Some(p) = self.planete() else { return Err(Erreur::Regle("Cette aventure n'a pas de planète.".into())) };
        let x = x.rem_euclid(p.largeur());
        self.reperes.retain(|r| (r.x - x).pow(2) + (r.y - y).pow(2) > 30);
        if !nom.trim().is_empty() {
            self.reperes.push(Repere { nom: propre(nom)?, x, y });
        }
        Ok(())
    }

    /// Ce qui change dans cette région seulement.
    pub fn regler_zone(&mut self, contree: usize, reglages: BTreeMap<String, i32>) -> Resultat<()> {
        let c = self.monde.contrees.get_mut(contree).ok_or_else(|| Erreur::Regle("Cette région n'existe pas.".into()))?;
        c.reglages = reglages.into_iter().filter_map(|(k, v)| CATALOGUE.iter().find(|r| r.zone && r.cle == k).map(|r| (k, v.clamp(r.min, r.max)))).collect();
        self.appliquer_regles();
        Ok(())
    }

    /// Les traits réglés à la main sous le portrait : « heros:0 », « habitant:3 ».
    pub fn regler_apparence(&mut self, cible: &str, traits: crate::apparence::Traits) -> Resultat<()> {
        let traits = traits.nettoyer();
        let (genre, n) = cible.split_once(':').and_then(|(g, n)| Some((g, n.parse::<usize>().ok()?))).unwrap_or_default();
        match genre {
            "heros" if n < self.groupe.len() => self.groupe[n].traits = traits,
            "habitant" if n < self.monde.habitants.len() => self.monde.habitants[n].traits = traits,
            _ => return Err(Erreur::Regle("Personnage introuvable.".into())),
        }
        Ok(())
    }

    /// Le caractère d'une région, en une phrase.
    pub fn caractere(&self, contree: usize) -> String {
        let c = &self.monde.contrees[contree];
        let (Some(n), Some(p)) = (c.nature, self.planete()) else { return String::new() };
        let (x, y) = ((c.origine.0 + c.etendue / 2) as f32, (c.origine.1 + c.etendue / 2) as f32);
        format!("Surtout : {}. {}", minuscule(n.nom()), p.expliquer(x, y))
    }
}

fn propre(nom: &str) -> Resultat<String> {
    let n: String = nom.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(60).collect();
    if n.is_empty() { Err(Erreur::Regle("Écrivez un nom.".into())) } else { Ok(n) }
}
