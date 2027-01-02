//! Marcher librement dans le paysage en trois dimensions. Le programme 3D dit où est le groupe et
//! combien de temps a passé ; ici, le temps s'écoule, le pays se découvre, et il arrive des choses.
use crate::combat::composer;
use crate::monde::Passage;
use crate::partie::{Action, Categorie, Choix, Partie, direction_carte};
use crate::paysage::ECHELLE;
use crate::planete::{MONTAGNE, Nature};
use crate::recit;
use crate::reglementation::{R, regle};
use crate::theme::GenreLieu;
use crate::{Erreur, Resultat};
use serde::{Deserialize, Serialize};

/// Le groupe est en pleine nature, entre deux lieux.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marche {
    /// En mètres du paysage, depuis le coin nord-ouest de la région.
    pub x: f32,
    pub z: f32,
    /// Temps de marche depuis le dernier lieu.
    pub minutes: i64,
}

impl Partie {
    /// Peut-on sortir marcher dans le paysage ?
    pub fn peut_marcher(&self) -> Result<(), &'static str> {
        let c = &self.monde.contrees[self.monde.lieux[self.lieu].contree];
        if self.planete.is_none() || c.region.is_none() {
            Err("Cette aventure a commencé avant la planète : son pays n'existe pas en trois dimensions.")
        } else if self.perdue {
            Err("Cette aventure est finie.")
        } else if self.combat.is_some() || self.menace.is_some() {
            Err("Pas maintenant : le danger est là.")
        } else if self.donjon.is_some() {
            Err("Il faut d'abord sortir d'ici.")
        } else {
            Ok(())
        }
    }

    /// Loin des maisons, même si le dernier lieu traversé était un village.
    pub(crate) fn dehors(&self) -> bool {
        self.en_route || self.marche.is_some()
    }
    pub(crate) fn habite(&self) -> bool {
        self.marche.is_none() && matches!(self.monde.lieux[self.lieu].genre, GenreLieu::Ville | GenreLieu::Village)
    }
    /// Où est le groupe sur la carte de la région.
    pub(crate) fn position(&self) -> (i32, i32) {
        let l = &self.monde.lieux[self.lieu];
        self.marche.map_or((l.x, l.y), |m| ((m.x / ECHELLE).round() as i32, (m.z / ECHELLE).round() as i32))
    }
    pub fn ici_sur_la_planete(&self) -> (i32, i32) {
        self.sur_la_planete()
    }
    pub(crate) fn sur_la_planete(&self) -> (i32, i32) {
        let o = self.monde.contrees[self.monde.lieux[self.lieu].contree].origine;
        let (x, y) = self.position();
        (o.0 + x, o.1 + y)
    }
    fn distance(&self, lieu: usize) -> f64 {
        let (l, p) = (&self.monde.lieux[lieu], self.position());
        f64::from((l.x - p.0).pow(2) + (l.y - p.1).pow(2)).sqrt()
    }

    /// « À deux heures de Maupas, vers le nord-est. »
    pub fn ou_suis_je(&self) -> Option<String> {
        self.marche?;
        let l = &self.monde.lieux[self.lieu];
        let (x, y) = self.position();
        let d = self.distance(self.lieu);
        let heures = (d / 7.0).round() as i64;
        let loin = if heures < 1 { "Tout près".to_string() } else { format!("À {} de marche", recit::duree(heures)) };
        Some(format!("{loin} de {}, vers {}", l.nom, match direction_carte(l.x, l.y, x, y).as_str() { "est" => "l'est".into(), "ouest" => "l'ouest".into(), q => format!("le {q}") }))
    }
    /// Le milieu où l'on est, tel que le connaissent les rencontres.
    pub(crate) fn milieu_ici(&self) -> String {
        let Some(p) = self.planete().filter(|_| self.marche.is_some()) else { return self.monde.lieux[self.lieu].milieu.clone() };
        let (x, y) = self.sur_la_planete();
        let (x, y) = (x as f32, y as f32);
        match p.nature(x, y) {
            _ if p.hauteur(x, y, 1.0) > MONTAGNE - 0.04 => "montagne",
            Nature::Montagne => "montagne",
            Nature::Foret | Nature::Jungle | Nature::Taiga => "foret",
            Nature::Marais => "marais",
            Nature::Desert => "desert",
            _ => "route",
        }
        .into()
    }

    /// Le groupe est ici, et `minutes` ont passé depuis la dernière fois. `lieu` : il y entre.
    pub fn marcher(&mut self, x: f32, z: f32, minutes: i64, lieu: Option<usize>) -> Resultat<()> {
        self.peut_marcher().map_err(|e| Erreur::Regle(e.into()))?;
        let contree = self.monde.lieux[self.lieu].contree;
        let bord = self.monde.contrees[contree].etendue as f32 * ECHELLE;
        if !x.is_finite() || !z.is_finite() || lieu.is_some_and(|l| self.monde.lieux.get(l).is_none_or(|l| l.contree != contree)) {
            return Err(Erreur::Regle("Cet endroit n'existe pas.".into()));
        }
        self.appliquer_regles();
        let minutes = minutes.clamp(0, 240);
        let avant = self.marche.map_or(0, |m| m.minutes);
        self.marche = Some(Marche { x: x.clamp(-1000.0, bord + 1000.0), z: z.clamp(-1000.0, bord + 1000.0), minutes: avant + minutes });
        if minutes > 0 {
            self.passer(minutes);
        }
        self.regarder_le_ciel();
        let (px, py) = self.sur_la_planete();
        self.decouvrir(px, py, 14);
        if let Some(l) = lieu {
            self.tourner_la_page();
            if l == self.lieu {
                self.marche = None;
                self.regarder_le_ciel();
                let t = format!("Après {} dehors, vous revoici : {}.", recit::duree(((avant + minutes + 30) / 60).max(1)), self.monde.lieux[l].nom);
                self.dire(t);
            } else {
                // Les dangers de la route ont déjà eu leur chance, pas à pas.
                self.arriver(l, ((avant + minutes + 30) / 60).max(1), true);
            }
        } else if minutes > 0 {
            // Autant de mauvaises rencontres à l'heure que sur les routes du jeu, où un trajet moyen en dure cinq.
            let danger = regle(R::DangerRoute) + regle(R::DangerAdversaire) * self.destin.adversaire.as_ref().map_or(0, |a| a.avance.min(5));
            if avant > 20 && self.alea.entre(1, 30_000) <= danger * minutes as i32 {
                self.tourner_la_page();
                let (t, milieu) = (self.theme(), self.milieu_ici());
                let a = composer(&t, &self.groupe, &milieu, false, &mut self.alea);
                self.menacer(a, None, "En chemin");
            }
        }
        self.suivre_le_destin();
        self.montrer_la_suite();
        Ok(())
    }

    /// En pleine nature, on peut encore rejoindre les lieux connus sans marcher soi-même.
    pub(crate) fn choix_marche(&self) -> Vec<Choix> {
        let contree = self.monde.lieux[self.lieu].contree;
        let mut l: Vec<usize> = (0..self.monde.lieux.len()).filter(|i| self.monde.lieux[*i].contree == contree && self.monde.lieux[*i].connu).collect();
        l.sort_by(|a, b| self.distance(*a).total_cmp(&self.distance(*b)));
        l.truncate(4);
        if !l.contains(&self.lieu) {
            l.push(self.lieu);
        }
        l.into_iter()
            .map(|i| {
                let x = &self.monde.lieux[i];
                let nom = if i == self.lieu { format!("Revenir à : {}", x.nom) } else { format!("Aller à : {}", x.nom) };
                self.offre(Categorie::Voyager, nom, format!("{}, {} de marche", x.sorte, recit::duree(self.duree(self.heures_vers(i)))), vec![], Action::Rallier { lieu: i })
            })
            .collect()
    }
    pub(crate) fn heures_vers(&self, lieu: usize) -> i64 {
        ((self.distance(lieu) / 7.0 * f64::from(regle(R::Distances)) / 100.0).round() as i64).max(1)
    }
    /// Ce qui sépare ces deux lieux, s'ils ne sont pas dans la même contrée.
    pub(crate) fn passage_entre(&self, origine: usize, vers: usize) -> Option<Passage> {
        if self.monde.lieux[origine].contree == self.monde.lieux[vers].contree {
            return None;
        }
        self.monde.routes_de(vers).filter(|(_, v, _)| self.monde.lieux[*v].contree != self.monde.lieux[vers].contree).find_map(|(.., r)| self.monde.sortie(r.a))
    }
}

#[cfg(test)]
mod tests {
    use crate::paysage::{ECHELLE, tests::pays};
    use crate::partie::Action;

    #[test]
    fn marcher_loin_et_arriver() {
        let (mut p, s) = pays(4242);
        let depart = p.lieu;
        let (x, z) = s.place(depart).unwrap();
        // Tout droit, longtemps : le temps passe, la carte se dévoile, et l'on finit par croiser du monde.
        let (avant, vu) = (p.minutes, p.vu.len());
        let mut k = 0;
        while p.menace.is_none() && p.combat.is_none() && k < 2000 {
            k += 1;
            p.marcher(x + (k % 90) as f32 * 30.0, z, 30, None).unwrap();
            assert!(p.presents().all(|(_, h)| h.suit), "les habitants ne suivent pas le groupe dans les champs");
        }
        println!("première rencontre après {} h", k / 2);
        assert!(k < 2000 && k > 1 && p.minutes >= avant + 30 * k && p.vu.len() > vu);
        assert!(p.marcher(x, z, 30, None).is_err());
        (p.menace, p.combat) = (None, None);
        // On campe, on rejoint un lieu, on y est vraiment.
        assert!(p.ou_suis_je().is_some());
        let c = p.choix();
        assert!(c.iter().any(|c| matches!(c.action, Action::Camper { .. })) && !c.iter().any(|c| matches!(c.action, Action::Auberge | Action::Voyager { .. })));
        let a = c.iter().find_map(|c| if let Action::Rallier { lieu } = c.action { Some(lieu) } else { None }).unwrap();
        p.agir(Action::Rallier { lieu: a }).unwrap();
        assert!(p.lieu == a && p.marche.is_none());
        (p.menace, p.combat) = (None, None);
        // À pied jusqu'à un lieu que personne n'a indiqué.
        let neuf = (0..p.monde.lieux.len()).find(|i| !p.monde.lieux[*i].connu && s.place(*i).is_some()).unwrap();
        let (x, z) = s.place(neuf).unwrap();
        p.marcher(x, z + 40.0, 90, Some(neuf)).unwrap();
        assert!(p.lieu == neuf && p.marche.is_none() && p.monde.lieux[neuf].visite);
        assert!((x / ECHELLE - p.monde.lieux[neuf].x as f32).abs() < 9.0);
    }
}
