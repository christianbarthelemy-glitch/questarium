//! Regarder la planète : le globe, les morceaux de carte à toutes les échelles, et la brume sur ce
//! que personne n'a encore vu. Et les exemples que montre l'écran des règles.
use crate::donjon::{Contenu, Donjon, EtatPassage, Forme};
use crate::hasard::Alea;
use crate::monde::{Monde, TypeMonde};
use crate::partie::Partie;
use crate::planete::{Image, Planete, Recette, Saison, lisse, par_lignes};
use crate::reglementation::{R, Regles, regle};
use crate::regles::Difficulte;
use crate::terrain::{Terrain, terrain_planete};
use crate::theme::Theme;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// Ce qu'il faut pour dessiner, sans garder la partie.
#[derive(Clone)]
pub struct Regard {
    pub recette: Recette,
    pub vu: Vec<(i32, i32, i32)>,
    /// Saison de l'hémisphère nord.
    pub saison: Option<Saison>,
}

impl Regard {
    pub fn de(p: &Partie) -> Option<Regard> {
        let pl = p.planete()?;
        Some(Regard { recette: p.planete?, vu: p.vu.clone(), saison: Some(pl.saison(1.0, p.jour())) })
    }

    /// De 0 dans la brume à 1 en pleine lumière.
    fn clarte(&self, proches: &[(f32, f32, f32)], x: f32, y: f32) -> f32 {
        proches.iter().map(|v| lisse((v.2 - (v.0 - x).hypot(v.1 - y)) / (0.35 * v.2) + 0.3)).fold(0.0, f32::max)
    }

    /// Un carré de la planète. `brume` : ce qui n'a pas été vu reste un vieux parchemin.
    pub fn tuile(&self, x0: f32, y0: f32, cote: f32, taille: usize, brume: bool) -> Image {
        let p = Planete::de(self.recette);
        let mut im = p.peindre(x0, y0, cote, taille, self.saison);
        if brume {
            self.voiler(&p, &mut im, x0, y0, cote / taille as f32);
        }
        im
    }

    fn voiler(&self, p: &Planete, im: &mut Image, x0: f32, y0: f32, pas: f32) {
        let tour = p.largeur() as f32;
        let (l, h) = (im.large as f32 * pas, im.haut as f32 * pas);
        // De très loin, un village découvert doit encore se voir.
        let proches: Vec<(f32, f32, f32)> = self
            .vu
            .iter()
            .flat_map(|v| {
                let r = (v.2 as f32).max(3.5 * pas);
                [-tour, 0.0, tour].map(|d| (v.0 as f32 + d, v.1 as f32, r))
            })
            .filter(|v| v.0 + v.2 > x0 && v.0 - v.2 < x0 + l && v.1 + v.2 > y0 && v.1 - v.2 < y0 + h)
            .collect();
        let large = im.large;
        let source = std::mem::take(&mut im.pixels);
        im.pixels = par_lignes(im.haut, |j| {
            let y = y0 + (j as f32 + 0.5) * pas;
            let mut v = Vec::with_capacity(large * 4);
            for i in 0..large {
                let x = x0 + (i as f32 + 0.5) * pas;
                let q = &source[(j * large + i) * 4..(j * large + i) * 4 + 4];
                // Un bord irrégulier, comme de l'encre qui gagne.
                let trouble = 1.0 + 0.5 * (p.relief(x, y, 9.0 + 14.0 * pas, 3, 77, pas) - 0.5);
                let c = self.clarte(&proches, x, y) * trouble;
                let c = c.clamp(0.0, 1.0);
                // On devine seulement la mer et la terre, comme sur une carte ancienne.
                let gris = (q[0] as f32 * 0.3 + q[1] as f32 * 0.5 + q[2] as f32 * 0.2 - 150.0) * 0.16;
                let mer = q[2] as f32 > q[0] as f32 + 12.0;
                let papier = if mer { [205.0, 199.0, 178.0] } else { [229.0, 214.0, 180.0] };
                for k in 0..3 {
                    let b = (papier[k] + gris).clamp(0.0, 255.0);
                    v.push((b + (q[k] as f32 - b) * c) as u8);
                }
                v.push(255);
            }
            v
        });
    }

    /// La planète vue de l'espace, tournée vers ce point. `rayon` en points de l'image.
    pub fn globe(&self, x: f32, y: f32, rayon: f32, taille: usize, brume: bool) -> Image {
        let p = Planete::de(self.recette);
        // En tournant, ou en attendant la grande image, une planète plus floue répond tout de suite.
        let plan = match self.plan_garde(2560, brume) {
            Some(plan) => plan,
            None => self.plan(&p, if taille <= 400 { 640 } else { 2560 }, brume),
        };
        let (lon0, lat0) = (x / p.largeur() as f32 * std::f32::consts::TAU, (p.latitude(y)).to_radians());
        let (sin0, cos0) = lat0.sin_cos();
        let m = taille as f32 / 2.0;
        let pixels = par_lignes(taille, |j| {
            let b = -(j as f32 + 0.5 - m) / rayon;
            let mut v = Vec::with_capacity(taille * 4);
            for i in 0..taille {
                let a = (i as f32 + 0.5 - m) / rayon;
                let d = a * a + b * b;
                if d >= 1.0 {
                    // Un fin halo d'air autour de la planète.
                    let halo = (1.0 - (d.sqrt() - 1.0) * 14.0).clamp(0.0, 1.0);
                    // Couleurs déjà multipliées par l'opacité, comme l'écran les attend.
                    let o = halo * halo * 0.5;
                    v.extend([(150.0 * o) as u8, (190.0 * o) as u8, (220.0 * o) as u8, (255.0 * o) as u8]);
                    continue;
                }
                let c = (1.0 - d).sqrt();
                let lat = (c * sin0 + b * cos0).clamp(-1.0, 1.0).asin();
                let lon = lon0 + a.atan2(c * cos0 - b * sin0);
                let u = (lon / std::f32::consts::TAU).rem_euclid(1.0) * plan.large as f32 - 0.5;
                let w = (0.5 - lat / std::f32::consts::PI) * plan.haut as f32 - 0.5;
                let (fu, fw) = (u - u.floor(), w - w.floor());
                let point = |dx: i32, dy: i32, k: usize| {
                    let i = (u.floor() as i32 + dx).rem_euclid(plan.large as i32) as usize;
                    let j = (w.floor() as i32 + dy).clamp(0, plan.haut as i32 - 1) as usize;
                    plan.pixels[(j * plan.large + i) * 4 + k] as f32
                };
                // La lumière vient d'en haut à gauche, et l'air bleuit les bords.
                let jour = (0.62 + 0.55 * (c * 0.75 - a * 0.42 + b * 0.42)).clamp(0.35, 1.12);
                let air = (1.0 - c).powi(3) * 0.55;
                let bord = 0.5 + 0.5 * ((1.0 - d.sqrt()) * rayon).clamp(0.0, 1.0);
                for (k, teinte) in [170.0, 205.0, 232.0].iter().enumerate() {
                    let q = (point(0, 0, k) * (1.0 - fu) + point(1, 0, k) * fu) * (1.0 - fw) + (point(0, 1, k) * (1.0 - fu) + point(1, 1, k) * fu) * fw;
                    let q = q * jour;
                    v.push(((q + (teinte - q) * air) * bord).clamp(0.0, 255.0) as u8);
                }
                v.push((255.0 * bord) as u8);
            }
            v
        });
        Image { pixels, large: taille, haut: taille }
    }

    /// Toute la planète à plat. Gardée en mémoire : le globe tourne sans la refaire.
    fn plan(&self, p: &Planete, large: usize, brume: bool) -> Arc<Image> {
        if let Some(im) = self.plan_garde(large, brume) {
            return im;
        }
        let im = if brume {
            // La brume change à chaque découverte, pas la planète dessous.
            let mut im = (*self.plan(p, large, false)).clone();
            self.voiler(p, &mut im, 0.0, 0.0, p.largeur() as f32 / large as f32);
            im
        } else {
            p.plan(large, self.saison)
        };
        let im = Arc::new(im);
        let mut v = PLANS.lock().unwrap_or_else(|e| e.into_inner());
        v.insert(0, (self.recette, self.saison, if brume { self.vu.len() } else { 0 }, brume, im.clone()));
        v.truncate(4);
        im
    }

    fn plan_garde(&self, large: usize, brume: bool) -> Option<Arc<Image>> {
        let vu = if brume { self.vu.len() } else { 0 };
        let mut v = PLANS.lock().unwrap_or_else(|e| e.into_inner());
        let i = v.iter().position(|x| x.0 == self.recette && x.1 == self.saison && x.2 == vu && x.3 == brume && x.4.large == large)?;
        // Le dernier utilisé en tête : c'est le plus ancien qui laisse sa place.
        let x = v.remove(i);
        let im = x.4.clone();
        v.insert(0, x);
        Some(im)
    }
}

type Plan = (Recette, Option<Saison>, usize, bool, Arc<Image>);
static PLANS: Mutex<Vec<Plan>> = Mutex::new(vec![]);

/// Ce que l'écran pose sur la planète : lieux connus, routes, repères, et le groupe.
pub fn atlas(p: &Partie) -> Value {
    let Some(pl) = p.planete() else { return Value::Null };
    let (ix, iy) = p.monde.sur_la_planete(p.lieu);
    let lieux: Vec<Value> = (0..p.monde.lieux.len())
        .filter(|i| p.monde.lieux[*i].connu)
        .map(|i| {
            let l = &p.monde.lieux[i];
            let (x, y) = p.monde.sur_la_planete(i);
            json!({ "id": i, "nom": l.nom, "genre": l.genre, "sorte": l.sorte, "x": x, "y": y, "visite": l.visite, "ici": i == p.lieu, "contree": l.contree,
                "nommable": matches!(l.genre, crate::theme::GenreLieu::Sauvage | crate::theme::GenreLieu::Frontiere) })
        })
        .collect();
    let routes: Vec<Value> = p
        .monde
        .routes
        .iter()
        .filter(|r| p.monde.lieux[r.a].connu && p.monde.lieux[r.b].connu && (p.monde.lieux[r.a].visite || p.monde.lieux[r.b].visite))
        .map(|r| {
            let (a, b) = (p.monde.sur_la_planete(r.a), p.monde.sur_la_planete(r.b));
            json!({ "ax": a.0, "ay": a.1, "bx": b.0, "by": b.1, "loin": p.monde.lieux[r.a].contree != p.monde.lieux[r.b].contree })
        })
        .collect();
    let contrees: Vec<Value> = p
        .monde
        .contrees
        .iter()
        .enumerate()
        .filter(|(i, c)| c.region.is_some() && p.monde.lieux.iter().any(|l| l.contree == *i && l.connu))
        .map(|(i, c)| json!({ "numero": i, "nom": c.nom, "x": c.origine.0 + c.etendue / 2, "y": c.origine.1 + c.etendue / 2, "etendue": c.etendue, "connue": p.contree_connue(i) }))
        .collect();
    let surface = part_vue(&pl, &p.vu);
    json!({
        "largeur": pl.largeur(), "hauteur": pl.hauteur_totale(), "x": ix, "y": iy, "numero": p.graine.to_string(), "version": p.vu.len() + p.reperes.len() + lieux.len(),
        "saison": pl.saison(iy as f32, p.jour()).nom(), "nord": pl.saison(1.0, p.jour()), "lieux": lieux, "routes": routes, "contrees": contrees, "reperes": p.reperes, "vue": surface,
    })
}

/// La part de la planète déjà vue, en dix-millièmes.
fn part_vue(pl: &Planete, vu: &[(i32, i32, i32)]) -> i64 {
    let pas = 16;
    let tour = pl.largeur() / pas;
    let mut cases = std::collections::HashSet::new();
    for (x, y, r) in vu {
        for j in (y - r) / pas..=(y + r) / pas {
            for i in (x - r) / pas..=(x + r) / pas {
                if (i * pas + pas / 2 - x).pow(2) + (j * pas + pas / 2 - y).pow(2) <= r * r {
                    cases.insert((i.rem_euclid(tour), j));
                }
            }
        }
    }
    let total = i64::from(tour) * i64::from(pl.hauteur_totale() / pas);
    (cases.len() as i64 * 10_000 + total - 1) / total
}

/// Ce que l'on sait de cet endroit. Dans la brume, rien.
pub fn expliquer(p: &Partie, x: f32, y: f32, brume: bool) -> Option<String> {
    let pl = p.planete()?;
    let tour = pl.largeur() as f32;
    let vu = p.vu.iter().any(|v| { let dx = (v.0 as f32 - x).rem_euclid(tour); dx.min(tour - dx).hypot(v.1 as f32 - y) <= v.2 as f32 });
    if brume && !vu {
        return Some("Terres inconnues. Il faut y aller, ou les voir du haut d'un sommet.".into());
    }
    let t = &p.theme().nature;
    let (n, s) = (pl.nature(x, y), pl.saison(y, p.jour()));
    // « des cerfs qui brament » dit déjà « des cerfs ».
    let mut betes: Vec<&str> = vec![];
    for b in t.animaux(n, s) {
        if !betes.iter().any(|x| x.starts_with(b) || b.starts_with(x)) {
            betes.push(b);
        }
    }
    let fleuve = if pl.distance_fleuve(x, y) < 14.0 { pl.fleuve_proche(x, y).map(|k| t.fleuve(pl.r.graine, k)) } else { None };
    let mut texte = pl.expliquer(x, y);
    if let Some(f) = fleuve {
        texte = texte.replace("Un cours d'eau passe tout près.", &format!("Le cours d'eau tout proche s'appelle {f}."));
    }
    if !betes.is_empty() {
        texte += &format!(" En cette saison ({}), on y voit {}.", s.nom(), betes.iter().take(3).copied().collect::<Vec<_>>().join(", "));
    }
    Some(texte)
}

// ------------------------------------------------------------------ exemples pour l'écran des règles

/// La planète et la première région que donneraient ces règles.
pub fn apercu_monde(theme: &str, graine: u64, genre: TypeMonde, d: Difficulte, regles: &Regles) -> crate::Resultat<(Image, Terrain, Value)> {
    regles.appliquer(d, None);
    let t = Theme::trouver(theme)?;
    let recette = Recette::nouvelle(graine, genre);
    let p = Planete::de(recette);
    let c = p.region_de_depart();
    let mut m = Monde::default();
    m.ajouter_region(&t, &t.races, &p, c);
    let regard = Regard { recette, vu: vec![], saison: None };
    let plan = (*regard.plan(&p, 1536, false)).clone();
    let compte = |g: crate::theme::GenreLieu| m.lieux.iter().filter(|l| l.genre == g).count();
    use crate::theme::GenreLieu::*;
    let details = json!({
        "nom": m.contrees[0].nom, "etendue": m.contrees[0].etendue, "x": m.contrees[0].origine.0, "y": m.contrees[0].origine.1,
        "largeur": p.largeur(), "hauteur": p.hauteur_totale(), "caractere": p.expliquer((m.contrees[0].origine.0 + m.contrees[0].etendue / 2) as f32, (m.contrees[0].origine.1 + m.contrees[0].etendue / 2) as f32),
        "lieux": m.lieux.iter().enumerate().map(|(i, l)| json!({ "id": i, "nom": l.nom, "genre": l.genre, "sorte": l.sorte, "x": l.x, "y": l.y, "visite": true, "ici": i == 0 })).collect::<Vec<_>>(),
        "routes": m.routes.iter().map(|r| json!({ "ax": m.lieux[r.a].x, "ay": m.lieux[r.a].y, "bx": m.lieux[r.b].x, "by": m.lieux[r.b].y, "sure": true })).collect::<Vec<_>>(),
        "villes": compte(Ville), "villages": compte(Village), "donjons": compte(Donjon), "sauvages": compte(Sauvage),
        "regions": p.colonnes() * p.lignes(),
    });
    Ok((plan, terrain_planete(&m, 0, &p, None), details))
}

/// Un donjon entier, portes et secrets compris, tel que ces règles en feraient.
pub fn apercu_donjon(graine: u64, d: Difficulte, regles: &Regles) -> Value {
    regles.appliquer(d, None);
    let mut a = Alea::new(graine ^ 0xD0);
    let forme = if a.pourcent(regle(R::Grottes)) { Forme::Grotte } else { Forme::Forteresse };
    let salles = a.entre(regle(R::SallesMin), regle(R::SallesMax)) as usize;
    let d = Donjon::creer("Exemple", forme, salles, &["".into()], a.suivant());
    let compte = |c: Contenu| d.salles.iter().filter(|s| s.contenu == c).count();
    json!({
        "nom": "Exemple", "forme": d.forme, "largeur": d.largeur, "hauteur": d.hauteur, "salle": 0, "total": d.salles.len(), "cle": false,
        "salles": d.salles.iter().enumerate().map(|(i, s)| json!({ "numero": i + 1, "cases": s.cases, "centre": s.centre, "fouillee": false, "ici": false, "signe": match s.contenu {
            Contenu::Entree => "entree", Contenu::Rencontre => "danger", Contenu::Gardien => "gardien_vaincu", Contenu::Tresor => "coffre", Contenu::Piege => "piege", Contenu::Cle => "cle", _ => "",
        } })).collect::<Vec<_>>(),
        "passages": d.passages.iter().map(|x| json!({ "cases": x.cases, "verrouille": x.etat == EtatPassage::Verrouille, "secret": x.etat == EtatPassage::Secret, "vers": null })).collect::<Vec<_>>(),
        "rencontres": compte(Contenu::Rencontre), "pieges": compte(Contenu::Piege), "tresors": compte(Contenu::Tresor), "vides": compte(Contenu::Vide),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globe_et_brume() {
        let r = Regles::default();
        let (plan, t, d) = apercu_monde("medieval-fantastique", 7, TypeMonde::Continents, Difficulte::Normal, &r).unwrap();
        assert!(plan.large == 1536 && !t.signes.is_empty() && d["villages"].as_u64().unwrap() > 0);
        let (x, y) = (d["x"].as_i64().unwrap() as i32 + 60, d["y"].as_i64().unwrap() as i32 + 60);
        let regard = Regard { recette: Recette::nouvelle(7, TypeMonde::Continents), vu: vec![(x, y, 60), (x + 300, y, 40)], saison: Some(Saison::Ete) };
        let images = [("globe", regard.globe(x as f32, y as f32, 300.0, 640, false)), ("globe-brume", regard.globe(x as f32, y as f32, 300.0, 640, true)), ("tuile", regard.tuile(x as f32 - 400.0, y as f32 - 300.0, 800.0, 640, true))];
        if let Ok(dossier) = std::env::var("QUESTARIUM_CAPTURES") {
            for (nom, im) in &images {
                let mut f = format!("P6\n{} {}\n255\n", im.large, im.haut).into_bytes();
                f.extend(im.pixels.chunks(4).flat_map(|q| { let a = q[3] as u32; [0, 1, 2].map(|k| ((q[k] as u32 * a + 20 * (255 - a)) / 255) as u8) }));
                std::fs::write(format!("{dossier}/{nom}.ppm"), f).unwrap();
            }
        }
        assert_ne!(images[0].1.pixels, images[1].1.pixels);
        for g in 0..20 {
            assert!(apercu_donjon(g, Difficulte::Normal, &r)["salles"].as_array().unwrap().len() >= 5);
        }
    }

    /// Des réglages extrêmes ne bloquent ni la planète, ni les régions, ni les donjons.
    #[test]
    fn reglages_extremes() {
        for (k, choix) in [|r: &crate::reglementation::Reglage| r.min, |r: &crate::reglementation::Reglage| r.max].iter().enumerate() {
            let mut r = Regles::default();
            crate::reglementation::CATALOGUE.iter().for_each(|x| { r.valeurs.insert(x.cle.into(), choix(x)); });
            for genre in [TypeMonde::Continents, TypeMonde::Iles] {
                let (_, _, d) = apercu_monde("medieval-fantastique", 3 + k as u64, genre, Difficulte::Normal, &r).unwrap();
                assert!(d["lieux"].as_array().unwrap().len() >= 5, "{k} {genre:?} {}", d["lieux"]);
            }
            for g in 0..12 {
                apercu_donjon(g, Difficulte::Normal, &r);
            }
        }
    }
}
