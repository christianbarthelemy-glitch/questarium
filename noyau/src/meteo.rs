//! Le temps qu'il fait. Il dépend de la saison, de l'heure et de l'endroit ; il ne se tire pas aux
//! dés : revenir au même instant au même endroit donnerait le même ciel.
use crate::partie::Partie;
use crate::planete::{Nature, Saison, hacher, lisse, meler};
use crate::reglementation::{R, regle};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Temps {
    pub ciel: &'static str,
    pub degres: i32,
    pub saison: Saison,
    /// Lever et coucher du soleil, en minutes. Égaux à 0 et 1440 quand il ne se couche pas.
    pub lever: i64,
    pub coucher: i64,
    pub nature: Nature,
    /// Une rivière, un lac ou un marais est à portée.
    pub eau: bool,
}

/// Ce que l'endroit a de particulier.
#[derive(Clone, Copy, Debug)]
pub struct Climat {
    /// Température à cette heure et en cette saison.
    pub degres: f32,
    /// Pluies de l'année, de 0 à 1.
    pub pluies: f32,
    pub latitude: f32,
    pub saison: Saison,
    pub nature: Nature,
    /// Près d'un fleuve, d'un lac ou de la mer.
    pub eau: bool,
    pub graine: u32,
}

/// Lever et coucher : l'été rallonge les jours, d'autant plus que l'on est loin de l'équateur.
pub fn soleil(latitude: f32, saison: Saison) -> (i64, i64) {
    let inclinaison = [0.0f32, 23.4, 0.0, -23.4][saison as usize].to_radians();
    let x = -(latitude.abs().min(89.0).to_radians().tan() * inclinaison.tan());
    let demi = (x.clamp(-1.0, 1.0).acos() / std::f32::consts::PI * 720.0) as i64;
    (720 - demi, 720 + demi)
}

/// Un bruit qui varie doucement avec le temps.
fn cours(t: f32, pas: f32, g: u32) -> f32 {
    let v = t / pas;
    let i = v.floor();
    meler(hacher(i as i32, 11, g), hacher(i as i32 + 1, 11, g), lisse(v - i))
}

pub fn ciel(c: Climat, minutes: i64) -> (&'static str, i32) {
    let t = minutes as f32 / 60.0;
    // Une perturbation dure un jour ou deux ; à l'intérieur, le ciel change toutes les quelques heures.
    let w = 0.62 * cours(t, 31.0, c.graine) + 0.38 * cours(t, 5.0, c.graine ^ 7);
    let souffle = 0.5 * cours(t, 17.0, c.graine ^ 21) + 0.5 * cours(t, 4.0, c.graine ^ 23);
    let degres = c.degres + 9.0 * (cours(t, 40.0, c.graine ^ 33) - 0.5);
    let heure = minutes / 60 % 24;
    let (lever, coucher) = soleil(c.latitude, c.saison);
    let jour = (lever..coucher).contains(&(minutes % 1440));
    let tropical = c.latitude.abs() < 24.0;
    // Sous les tropiques, les pluies viennent en été ; ailleurs, l'automne est le plus mouillé.
    let k = match (tropical, c.saison) {
        (true, Saison::Ete) => 1.5,
        (true, Saison::Hiver) => 0.45,
        (false, Saison::Automne) => 1.15,
        (false, Saison::Ete) => 0.85,
        _ => 1.0,
    };
    let p = (c.pluies * k * if c.nature == Nature::Desert { 0.35 } else { 1.0 }).min(0.95);
    // La part du temps où il pleut : d'un jour sur vingt au désert à plus d'un sur deux sous l'équateur.
    let seuil = 0.20 + 0.36 * p;
    let forte = w < 0.20 + 0.20 * p;
    let chaud = degres > 19.0 && (13..22).contains(&heure);
    let nom = if p > 0.03 && w < seuil {
        if degres < 0.5 {
            if forte && souffle > 0.5 { "tempête de neige" } else { "neige" }
        } else if forte && chaud {
            "orage"
        } else if tropical && degres > 20.0 {
            "pluie battante"
        } else if forte {
            "averses"
        } else {
            "pluie fine"
        }
    } else if matches!(c.nature, Nature::Desert) && souffle > 0.66 && jour {
        "vent de sable"
    } else if degres > -4.0 && !matches!(c.nature, Nature::Desert | Nature::Savane) && souffle < 0.45 && w < 0.52 && (lever - 90..lever + 150).contains(&(minutes % 1440)) && (c.eau || c.saison == Saison::Automne) {
        "brouillard"
    } else if w < seuil + 0.10 && p > 0.1 {
        "nuages bas"
    } else if degres < -12.0 {
        "froid mordant"
    } else if souffle > 0.62 && degres < 10.0 {
        "vent froid"
    } else if degres > 32.0 && jour {
        "chaleur écrasante"
    } else if jour {
        "ciel clair"
    } else {
        "ciel étoilé"
    };
    (nom, degres.round() as i32)
}

/// Comment on voyage par ce temps : « dans le brouillard », « sous un ciel clair ».
pub fn sous(ciel: &str) -> String {
    match ciel {
        "ciel clair" => "sous un ciel clair",
        "ciel étoilé" => "sous les étoiles",
        "neige" => "sous la neige",
        "tempête de neige" => "dans une tempête de neige",
        "orage" => "sous l'orage",
        "pluie battante" => "sous une pluie battante",
        "averses" => "entre deux averses",
        "pluie fine" => "sous une pluie fine",
        "vent de sable" => "dans le vent de sable",
        "brouillard" => "dans le brouillard",
        "nuages bas" => "sous des nuages bas",
        "froid mordant" => "dans un froid mordant",
        "vent froid" => "dans le vent froid",
        "chaleur écrasante" => "sous une chaleur écrasante",
        x if x.starts_with("ciel") => return format!("sous un {x}"),
        x => return format!("par ce temps : {x}"),
    }
    .into()
}

impl Partie {
    /// La température qu'il fait ici en ce moment, le ciel, et l'heure du soleil.
    pub fn temps(&self) -> Temps {
        let jour = self.jour();
        let heure = self.minutes / 60 % 24;
        let l = &self.monde.lieux[self.lieu];
        let c = match self.planete() {
            Some(p) => {
                let (x, y) = self.sur_la_planete();
                let (x, y) = (x as f32, y as f32);
                let saison = p.saison(y, jour);
                // Il fait plus froid en haut.
                let haut = (p.hauteur(x, y, 1.0) - 0.5).max(0.0) * 26.0;
                Climat {
                    degres: p.degres(x, y, saison, heure) - haut,
                    pluies: p.pluies(x, y),
                    latitude: p.latitude(y),
                    saison,
                    nature: l.nature.filter(|_| self.marche.is_none()).unwrap_or_else(|| p.nature(x, y)),
                    eau: (self.marche.is_none() && matches!(l.milieu.as_str(), "port" | "cote" | "marais" | "lac")) || p.distance_fleuve(x, y) < 12.0,
                    graine: self.graine as u32 ^ (x as i32 / 400 * 7919 + y as i32 / 400 * 104_729) as u32,
                }
            }
            // Un monde d'avant la 0.9 : un climat tempéré, avec ses saisons.
            None => {
                let saison = Saison::TOUTES[(((jour - 1) / i64::from(regle(R::Saisons).max(1))) % 4) as usize];
                let nature = match l.milieu.as_str() {
                    "montagne" => Nature::Montagne,
                    "marais" => Nature::Marais,
                    "foret" => Nature::Foret,
                    "desert" => Nature::Desert,
                    _ => Nature::Prairie,
                };
                let an = [11.0, 20.0, 11.0, 2.0][saison as usize];
                let t = an + 5.0 * ((heure as f32 - 9.0) / 24.0 * std::f32::consts::TAU).sin() - if nature == Nature::Montagne { 7.0 } else { 0.0 } + if nature == Nature::Desert { 9.0 } else { 0.0 };
                Climat { degres: t, pluies: if nature == Nature::Desert { 0.08 } else { 0.5 }, latitude: 46.0, saison, nature, eau: l.milieu == "port" || l.milieu == "marais", graine: self.graine as u32 ^ l.contree as u32 * 7919 }
            }
        };
        let (mut ciel, degres) = ciel(c, self.minutes);
        let (lever, coucher) = soleil(c.latitude, c.saison);
        if self.minutes < self.ciel_clair {
            let m = self.minutes % 1440;
            ciel = if m < i64::from(lever) || m > i64::from(coucher) { "ciel étoilé" } else { "ciel clair" };
        }
        Temps { ciel, degres, saison: c.saison, lever, coucher, nature: c.nature, eau: c.eau }
    }

    /// Ce que prend un trajet par ce temps : la neige, l'orage et l'hiver ralentissent.
    pub(crate) fn duree(&self, heures: i64) -> i64 {
        let t = self.temps();
        let ciel = match t.ciel {
            "tempête de neige" => 50,
            "neige" | "orage" | "vent de sable" => 25,
            "pluie battante" | "chaleur écrasante" => 10,
            _ => 0,
        };
        let hiver = if t.saison == Saison::Hiver && t.degres < 3 { 15 } else { 0 };
        // Le temps change en route : au-delà de deux jours, il compte peu.
        let ciel = if heures > 48 { 0 } else { ciel };
        let h = heures * i64::from(100 + ciel + hiver) / i64::from(regle(R::Allure).max(1));
        (if self.vent { (h + 1) / 2 } else { h }).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn annee(nature: Nature, latitude: f32, base: f32, an: f32, pluies: f32) -> Vec<(Saison, i64, &'static str)> {
        let mut v = vec![];
        for saison in Saison::TOUTES {
            for h in 0..24 * 60 {
                let t = base + [0.0, an, 0.0, -an][saison as usize] + 6.0 * ((h % 24 - 9) as f32 / 24.0 * std::f32::consts::TAU).sin();
                let c = Climat { degres: t, pluies, latitude, saison, nature, eau: true, graine: 5 };
                v.push((saison, h % 24, ciel(c, (h + 2400 * saison as i64) * 60).0));
            }
        }
        v
    }

    #[test]
    fn un_temps_de_saison() {
        let part = |v: &[(Saison, i64, &str)], f: &dyn Fn(&(Saison, i64, &str)) -> bool| v.iter().filter(|x| f(x)).count() as f32 / v.len() as f32;
        let mouille = |x: &(Saison, i64, &str)| ["pluie fine", "averses", "orage", "pluie battante", "neige", "tempête de neige"].contains(&x.2);
        let desert = annee(Nature::Desert, 25.0, 25.0, 9.0, 0.05);
        let foret = annee(Nature::Foret, 47.0, 10.0, 10.0, 0.6);
        let jungle = annee(Nature::Jungle, 3.0, 26.0, 1.5, 0.95);
        println!("pluie : désert {:.2}, forêt {:.2}, jungle {:.2}", part(&desert, &mouille), part(&foret, &mouille), part(&jungle, &mouille));
        assert!(part(&desert, &mouille) < 0.06 && part(&jungle, &mouille) > part(&foret, &mouille) && part(&foret, &mouille) > 0.12 && part(&foret, &mouille) < 0.5);
        // Pas de neige en été ni sous les tropiques, pas de soleil la nuit, pas d'orage au petit matin.
        assert!(!foret.iter().any(|x| x.0 == Saison::Ete && x.2.contains("neige")) && foret.iter().any(|x| x.0 == Saison::Hiver && x.2 == "neige"));
        assert!(!jungle.iter().chain(&desert).any(|x| x.2.contains("neige")));
        for v in [&desert, &foret, &jungle] {
            assert!(!v.iter().any(|x| (x.2 == "ciel clair" || x.2 == "chaleur écrasante") && (x.1 < 3 || x.1 > 21)));
            assert!(!v.iter().any(|x| x.2 == "orage" && x.1 < 13));
        }
        assert!(foret.iter().any(|x| x.2 == "brouillard" && x.1 < 11) && desert.iter().any(|x| x.2 == "vent de sable"));
        let (e, h) = (soleil(50.0, Saison::Ete), soleil(50.0, Saison::Hiver));
        assert!(e.1 - e.0 > 15 * 60 && h.1 - h.0 < 9 * 60);
    }
}
