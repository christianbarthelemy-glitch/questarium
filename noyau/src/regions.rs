//! Les régions d'une planète : créées quand le groupe s'en approche, et toujours les mêmes pour un
//! même numéro de monde. La géographie décide où vivent les gens : près de l'eau, des ports et
//! des cols.
use crate::donjon::{Donjon, Forme};
use crate::hasard::Alea;
use crate::monde::{Contree, Lieu, Monde, Passage};
use crate::planete::{COLLINE, Cle, MER, MONTAGNE, Nature, PAS, Planete, Saison};
use crate::race::Race;
use crate::reglementation::{R, part, regle};
use crate::theme::{GenreLieu, Theme};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TypeSauvage {
    pub natures: Vec<String>,
    pub milieu: String,
    pub nom: String,
    pub noms: Vec<String>,
    pub descriptions: Vec<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TypeFrontiere {
    pub nom: String,
    pub noms: Vec<String>,
    pub descriptions: Vec<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Faune {
    pub toute_annee: Vec<String>,
    pub printemps: Vec<String>,
    pub ete: Vec<String>,
    pub automne: Vec<String>,
    pub hiver: Vec<String>,
}
/// De quoi nommer et peupler une planète.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TextesNature {
    debuts: Vec<String>,
    milieux: Vec<String>,
    fins: Vec<String>,
    fins_fleuve: Vec<String>,
    ville: Vec<String>,
    village: Vec<String>,
    riverain: Vec<String>,
    port: Vec<String>,
    regions: BTreeMap<String, Vec<String>>,
    sauvages: Vec<TypeSauvage>,
    frontieres: BTreeMap<String, TypeFrontiere>,
    animaux: BTreeMap<String, Faune>,
}

fn cle_de(n: Nature) -> String {
    serde_json::to_value(n).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

impl TextesNature {
    fn racine(&self, a: &mut Alea, fins: &[String]) -> String {
        let voyelle = |c: char| "aeiouyàâéèêëîïôöùûüh".contains(c.to_ascii_lowercase());
        loop {
            let (d, m, f) = (a.choisir(&self.debuts).clone(), a.choisir(&self.milieux).clone(), a.choisir(fins).clone());
            let s = format!("{d}{m}{f}");
            // Ni trois consonnes de suite imprononçables, ni deux voyelles qui se heurtent.
            let c: Vec<char> = s.chars().collect();
            let dur = c.windows(4).any(|w| w.iter().all(|x| !voyelle(*x)));
            let mou = c.windows(3).any(|w| w.iter().all(|x| voyelle(*x))) || (m.is_empty() && d.chars().last() == f.chars().next());
            if !dur && !mou {
                return s;
            }
        }
    }
    fn composer(&self, modeles: &[String], a: &mut Alea, fleuve: Option<&str>) -> String {
        let m = a.choisir(modeles).clone();
        let x = self.racine(a, &self.fins);
        let elide = x.starts_with(['A', 'E', 'I', 'O', 'U', 'Y', 'É', 'H']) && !x.starts_with("Harn");
        m.replace("{de}", &if elide { format!("d'{x}") } else { format!("de {x}") }).replace("{x}", &x).replace("{f}", fleuve.unwrap_or("l'Eau"))
    }
    /// Le nom d'un fleuve, toujours le même.
    pub fn fleuve(&self, graine: u64, numero: usize) -> String {
        if self.debuts.is_empty() {
            return "la rivière".into();
        }
        let mut a = Alea::new(graine ^ (numero as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        a.suivant();
        let d = a.choisir(&self.debuts).clone();
        let f = a.choisir(&self.fins_fleuve).clone();
        format!("{d}{f}")
    }
    /// Des bêtes que l'on peut croiser là, en cette saison.
    pub fn animaux(&self, n: Nature, s: Saison) -> Vec<&str> {
        let Some(f) = self.animaux.get(&cle_de(n)) else { return vec![] };
        let saison = match s { Saison::Printemps => &f.printemps, Saison::Ete => &f.ete, Saison::Automne => &f.automne, Saison::Hiver => &f.hiver };
        saison.iter().chain(&f.toute_annee).map(String::as_str).collect()
    }
}

/// Où l'on va en quittant la région par ici.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Depart {
    pub vers: Cle,
    /// 0 ouest, 1 est, 2 nord, 3 sud.
    pub cote: u8,
    pub passage: Passage,
    pub heures: i64,
}

const ETENDUES: [i32; 4] = [100, 140, 190, 250];

/// La taille d'une région, de 0 à 3.
fn taille(p: &Planete, c: Cle) -> usize {
    let d = Alea::new(p.r.graine ^ cle_graine(c) ^ 0x7A11).entre(1, 100);
    [20, 55, 85].iter().filter(|s| d > **s).count()
}
fn cle_graine(c: Cle) -> u64 {
    ((c.i as u64 & 0xFFFF) << 20 | (c.j as u64 & 0xFFFF)).wrapping_mul(0xA24B_AED4_963E_E407)
}

/// Un point que l'on examine pour y mettre quelque chose.
struct Endroit {
    x: i32,
    y: i32,
    h: f32,
    nature: Nature,
    /// Le rivage de la mer ou d'un grand lac est tout près.
    cote: bool,
    mer: bool,
    fleuve: f32,
}

impl Planete {
    fn sonder(&self, o: (i32, i32), x: i32, y: i32) -> Endroit {
        let (gx, gy) = ((o.0 + x) as f32, (o.1 + y) as f32);
        let h = self.hauteur(gx, gy, 1.0);
        let pres = |d: f32| (0..12).any(|k| { let b = k as f32 * 0.5236; self.hauteur(gx + d * b.cos(), gy + d * b.sin(), 1.0) < MER });
        let mer = h < 0.48 && (pres(7.0) || pres(4.5));
        Endroit { x, y, h, nature: self.nature(gx, gy), cote: mer, mer, fleuve: self.distance_fleuve(gx, gy) }
    }

    /// De ce côté-là, la première terre habitable, et ce qui en sépare.
    fn au_dela(&self, c: Cle, o: (i32, i32), e: i32, cote: u8) -> Option<Depart> {
        let (di, dj) = [(-1, 0), (1, 0), (0, -1), (0, 1)][cote as usize];
        let depart = (o.0 as f32 + e as f32 / 2.0 + di as f32 * e as f32 / 2.0, o.1 as f32 + e as f32 / 2.0 + dj as f32 * e as f32 / 2.0);
        let large = self.largeur() as f32;
        for k in 1..=9i32 {
            // De plus en plus large, à mesure que l'on s'éloigne.
            for d in 0..=k / 2 {
                for signe in if d == 0 { vec![1] } else { vec![1, -1] } {
                    let v = Cle { i: (c.i + di * k + dj * d * signe).rem_euclid(self.colonnes()), j: c.j + dj * k + di * d * signe };
                    let ev = ETENDUES[taille(self, v)];
                    let Some(r) = self.region(v, ev) else { continue };
                    if v == c {
                        continue;
                    }
                    let mut milieu = (r.0 as f32 + ev as f32 / 2.0, r.1 as f32 + ev as f32 / 2.0);
                    milieu.0 += ((depart.0 - milieu.0) / large).round() * large;
                    let bout = (milieu.0 - di as f32 * ev as f32 / 2.0, milieu.1 - dj as f32 * ev as f32 / 2.0);
                    let d = (bout.0 - depart.0).hypot(bout.1 - depart.1).max(20.0);
                    let n = 24;
                    let (mut mer, mut mont, mut sable, mut lac) = (0, 0, 0, 0);
                    for t in 0..n {
                        let t = (t as f32 + 0.5) / n as f32;
                        match self.nature(depart.0 + (bout.0 - depart.0) * t, depart.1 + (bout.1 - depart.1) * t) {
                            Nature::Mer => mer += 1,
                            Nature::Montagne | Nature::Glace => mont += 1,
                            Nature::Desert => sable += 1,
                            Nature::Lac => lac += 1,
                            _ => {}
                        }
                    }
                    let (passage, allure) = if mer * 10 >= n * 3 { (Passage::Mer, 24.0) } else if lac * 10 >= n * 3 { (Passage::Lac, 16.0) } else if mont * 10 >= n * 3 { (Passage::Montagne, 5.0) } else if sable * 10 >= n * 4 { (Passage::Desert, 6.0) } else { (Passage::Plaine, 8.0) };
                    return Some(Depart { vers: v, cote, passage, heures: ((d / allure).round() as i64).clamp(4, 24 * 12) });
                }
            }
        }
        None
    }

    /// Une région douce pour commencer : tempérée, arrosée, ni trop petite ni perdue.
    pub fn region_de_depart(&self) -> Cle {
        let iles = self.r.genre == crate::monde::TypeMonde::Iles;
        let note = |c: Cle| -> Option<f32> {
            let e = ETENDUES[usize::from(taille(self, c) > 1)];
            let o = self.region(c, e)?;
            let (x, y, e) = (o.0 as f32, o.1 as f32, e as f32);
            let (mx, my) = (x + e / 2.0, y + e / 2.0);
            let terre = self.part(x, y, e, 7, |h, _| h >= MER);
            let haut = self.part(x, y, e, 7, |h, _| h > COLLINE);
            let (t, p) = (self.temperature(mx, my), self.pluies(mx, my));
            let voulu = if iles { 0.6 } else { 0.88 };
            Some(-(terre - voulu).abs() * 3.0 - haut * 1.5 - (t - 13.0).abs() * 0.12 - (p - 0.5).abs() * 2.5 - (self.distance_fleuve(mx, my).min(80.0)) / 120.0)
        };
        // D'abord un coup d'œil au climat, puis un examen des plus prometteuses.
        let apercu = |c: &Cle| {
            let (x, y) = ((c.i * PAS + PAS / 2) as f32, (c.j * PAS + PAS / 2) as f32);
            (self.temperature(x, y) - 13.0).abs() * 0.12 + (self.pluies(x, y) - 0.5).abs() * 2.5 + if self.altitude(x, y) < -0.06 { 9.0 } else { 0.0 }
        };
        let mut promises: Vec<(f32, Cle)> = (0..self.lignes() * self.colonnes())
            .map(|k| Cle { i: k % self.colonnes(), j: k / self.colonnes() })
            .filter(|c| (self.lignes() / 6..self.lignes() * 5 / 6).contains(&c.j))
            .map(|c| (apercu(&c), c))
            .collect();
        promises.sort_by(|a, b| a.0.total_cmp(&b.0));
        promises
            .into_iter()
            .take(90)
            .map(|x| x.1)
            .filter_map(|c| Some((c, note(c)?)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or_else(|| (0..self.lignes() * self.colonnes()).map(|k| Cle { i: k % self.colonnes(), j: k / self.colonnes() }).find(|c| self.region(*c, ETENDUES[taille(self, *c)]).is_some()).unwrap_or(Cle { i: 0, j: self.lignes() / 2 }), |x| x.0)
    }
}

impl Monde {
    /// Une région où le groupe est déjà allé, ou dont il a entendu parler.
    pub fn region_ouverte(&self, c: Cle) -> Option<usize> {
        self.contrees.iter().position(|x| x.region == Some(c))
    }

    /// Crée la région `c` et renvoie son premier lieu, un village.
    pub fn ajouter_region(&mut self, theme: &Theme, races: &[Race], p: &Planete, c: Cle) -> usize {
        let textes = &theme.nature;
        let contree = self.contrees.len();
        let mut alea = Alea::new(p.r.graine ^ cle_graine(c));
        let depart = contree == 0;
        let t = if depart { taille(p, c).min(1) } else { taille(p, c) };
        let etendue = ETENDUES[t];
        let o = p.region(c, etendue).unwrap_or((c.i * PAS, c.j * PAS));
        let e = etendue as f32;
        let bord_mer = (0..40).filter(|k| { let q = (k % 10) as f32 / 9.0 * e; let (x, y) = [(q, 0.0), (q, e), (0.0, q), (e, q)][k / 10]; p.hauteur(o.0 as f32 + x, o.1 as f32 + y, 2.0) < MER }).count();
        let ile = bord_mer >= 34;

        // Ce que l'on trouve partout dans la région.
        let mut lieux_dits: Vec<Endroit> = vec![];
        let marge = 9;
        for _ in 0..700 {
            let (x, y) = (alea.entre(marge, etendue - marge), alea.entre(marge, etendue - marge));
            let s = p.sonder(o, x, y);
            if s.h >= MER + 0.012 && s.nature != Nature::Lac {
                lieux_dits.push(s);
            }
        }
        if lieux_dits.len() < 30 {
            // Presque rien que de l'eau : on cherche plus serré, et l'on accepte tout ce qui émerge.
            for k in 0..etendue * etendue / 9 {
                let s = p.sonder(o, (k % (etendue / 3)) * 3, (k / (etendue / 3)) * 3);
                if s.h >= MER {
                    lieux_dits.push(s);
                }
            }
        }
        if lieux_dits.is_empty() {
            lieux_dits.push(Endroit { x: etendue / 2, y: etendue / 2, h: 0.4, nature: Nature::Prairie, cote: false, mer: false, fleuve: 99.0 });
        }
        let dominante = {
            let mut n: BTreeMap<String, (usize, Nature)> = BTreeMap::new();
            lieux_dits.iter().for_each(|s| n.entry(cle_de(s.nature)).or_insert((0, s.nature)).0 += 1);
            n.into_values().max_by_key(|x| x.0).map_or(Nature::Prairie, |x| x.1)
        };
        let modeles = textes.regions.get(&if ile { "mer".to_string() } else { cle_de(dominante) }).cloned().unwrap_or_else(|| vec!["Pays {de}".into()]);
        let nom = self.neuf(|a| textes.composer(&modeles, a, None), |m, n| m.contrees.iter().any(|c| c.nom == n), &mut alea);
        self.contrees.push(Contree { nom, ile, etendue, bords: vec![], reglages: BTreeMap::new(), region: Some(c), origine: o, nature: Some(dominante) });
        let premier = self.lieux.len();

        // Les départs, puis ce que la taille de la région permet.
        let departs: Vec<Depart> = {
            let mut v: Vec<Depart> = (0..4).filter_map(|cote| p.au_dela(c, o, etendue, cote)).collect();
            // Deux côtés peuvent mener au même endroit : on garde le plus court.
            v.sort_by_key(|d| d.heures);
            let mut vus = vec![];
            v.retain(|d| !vus.contains(&d.vers) && { vus.push(d.vers); true });
            v
        };
        let (lmin, lmax) = (regle(R::LieuxMin), regle(R::LieuxMax));
        let borne = |k: f32| lmin + ((lmax - lmin) as f32 * k).round() as i32;
        let total = alea.entre(borne([0.0, 0.18, 0.41, 0.76][t]), borne([0.12, 0.29, 0.59, 1.0][t])) as usize;
        let cent = |n: i32, r: R| part(n, r).max(1) as usize;
        let villes = cent([1, 1, 2, 3][t], R::Villes);
        let villages = cent([2, 4, 6, 9][t], R::Villes).max(1);
        let donjons = cent(alea.entre([2, 3, 5, 7][t], [3, 4, 6, 9][t]), R::NbDonjons);

        let mut pris: Vec<(i32, i32)> = vec![];
        let ecart = (e * 0.72 / (total as f32).sqrt()).clamp(9.0, 30.0);
        // Le meilleur endroit selon cette note, pas trop près des autres.
        let mut choisir = |note: &dyn Fn(&Endroit) -> f32, alea: &mut Alea| -> Option<usize> {
            let g = alea.suivant() as u32;
            let (k, n) = lieux_dits
                .iter()
                .enumerate()
                .map(|(k, s)| {
                    let d = pris.iter().map(|q| ((q.0 - s.x) as f32).hypot((q.1 - s.y) as f32)).fold(1e4, f32::min);
                    let serre = if d < 7.0 { 50.0 } else { (1.0 - d / ecart).max(0.0) * 4.0 };
                    (k, note(s) - serre + 0.9 * crate::planete::hacher(s.x, s.y, g))
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))?;
            pris.push((lieux_dits[k].x, lieux_dits[k].y));
            (n > -40.0 || pris.len() < 6).then_some(k)
        };
        // Les gens vivent là où l'eau est proche, le sol bas et le climat supportable.
        let habitable = |s: &Endroit| {
            let climat = match s.nature { Nature::Prairie | Nature::Foret => 1.2, Nature::Steppe | Nature::Savane | Nature::Taiga => 0.5, Nature::Jungle => 0.2, Nature::Marais => -0.4, Nature::Desert => -0.6, Nature::Glace | Nature::Montagne => -2.0, _ => -0.3 };
            climat + (1.0 - s.fleuve / 14.0).max(0.0) * 1.8 + if s.cote { 0.7 } else { 0.0 } - (s.h - 0.42).max(0.0) * 8.0
        };
        let centre = |s: &Endroit| ((s.x as f32 - e / 2.0).hypot(s.y as f32 - e / 2.0)) / e;
        let du_cote = |s: &Endroit, cote: u8| match cote { 0 => s.x as f32, 1 => e - s.x as f32, 2 => s.y as f32, _ => e - s.y as f32 } / e;

        let mut places: Vec<(usize, GenreLieu, Vec<Depart>)> = vec![];
        // 1. Le village où tout commence, près du milieu.
        if let Some(k) = choisir(&|s| habitable(s) - 2.5 * centre(s), &mut alea) {
            places.push((k, GenreLieu::Village, vec![]));
        }
        // 2. Les villes : d'abord un port, s'il faut prendre la mer.
        let (par_mer, par_terre): (Vec<Depart>, Vec<Depart>) = departs.into_iter().partition(|d| d.passage == Passage::Mer);
        let rivage = lieux_dits.iter().any(|s| s.mer);
        for v in 0..villes {
            let port = v == 0 && !par_mer.is_empty() && rivage;
            let cote = par_mer.first().map_or(0, |d| d.cote);
            let note = |s: &Endroit| if port { habitable(s) * 0.4 + if s.mer { 9.0 } else { 0.0 } - 1.2 * du_cote(s, cote) } else { habitable(s) * 1.4 - centre(s) };
            if let Some(k) = choisir(&note, &mut alea) {
                places.push((k, GenreLieu::Ville, if port { par_mer.clone() } else { vec![] }));
            }
        }
        // 3. Les passages vers les régions voisines : un col, une porte du désert, une borne.
        let sans_port = if rivage { vec![] } else { par_mer };
        for d in par_terre.into_iter().chain(sans_port) {
            if let Some(k) = choisir(&|s| -9.0 * du_cote(s, d.cote) + if d.passage == Passage::Montagne { (s.h - 0.4) * 2.0 } else { 0.0 }, &mut alea) {
                places.push((k, GenreLieu::Frontiere, vec![d]));
            }
        }
        for _ in 1..villages {
            if let Some(k) = choisir(&habitable, &mut alea) {
                places.push((k, GenreLieu::Village, vec![]));
            }
        }
        // 4. Les donjons : à l'écart, souvent sur les hauteurs.
        for _ in 0..donjons {
            if let Some(k) = choisir(&|s| (s.h - 0.35) * 4.0 - habitable(s) * 0.5, &mut alea) {
                places.push((k, GenreLieu::Donjon, vec![]));
            }
        }
        while places.len() < total {
            // La nature, sous tous ses aspects ; et au moins un sommet quand il y en a.
            let sommet = places.iter().all(|(k, g, _)| *g != GenreLieu::Sauvage || lieux_dits[*k].h < MONTAGNE);
            match choisir(&|s| if sommet && s.h > COLLINE + 0.02 { 2.0 + 6.0 * s.h } else if s.cote { 0.3 } else { 0.0 }, &mut alea) {
                Some(k) => places.push((k, GenreLieu::Sauvage, vec![])),
                None => break,
            }
        }
        for (k, g, departs) in places {
            self.poser(theme, p, contree, g, &lieux_dits[k], departs, &mut alea);
        }
        // Aucune sortie : on construit un bateau. Une région sans départ enfermerait le groupe.
        if self.lieux[premier..].iter().all(|l| l.departs.is_empty()) {
            let loin = (0..p.colonnes() * p.lignes()).map(|k| Cle { i: k % p.colonnes(), j: k / p.colonnes() }).filter(|v| *v != c && p.region(*v, ETENDUES[taille(p, *v)]).is_some()).min_by_key(|v| (v.i - c.i).abs() + (v.j - c.j).abs());
            if let Some(v) = loin {
                self.lieux[premier].departs.push(Depart { vers: v, cote: u8::from(v.i > c.i), passage: Passage::Mer, heures: 72 });
            }
        }
        self.relier(premier, &mut alea);
        self.peupler(theme, races, premier, &mut alea);
        let loin = self.ecart(Some(p), contree);
        self.proposer_quetes(theme, premier, loin, &mut alea);
        self.lieux[premier].connu = true;
        if let Some(v) = self.lieux[premier..].iter().position(|l| l.genre == GenreLieu::Ville) {
            self.lieux[premier + v].connu = true;
        }
        premier
    }

    fn neuf(&self, mut nom: impl FnMut(&mut Alea) -> String, pris: impl Fn(&Monde, &str) -> bool, alea: &mut Alea) -> String {
        loop {
            let n = nom(alea);
            if !pris(self, &n) {
                return n;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn poser(&mut self, theme: &Theme, p: &Planete, contree: usize, g: GenreLieu, s: &Endroit, departs: Vec<Depart>, alea: &mut Alea) {
        let textes = &theme.nature;
        let pris = |m: &Monde, n: &str| m.lieux.iter().any(|l| l.nom == n);
        let mut l = Lieu { nom: String::new(), genre: g, sorte: String::new(), milieu: "route".into(), description: String::new(), contree, x: s.x, y: s.y, connu: false, visite: false, donjon: None, explore: None, image: String::new(), departs, nature: Some(s.nature), sommet: false };
        let du_theme = |g: GenreLieu, milieu: &str, a: &mut Alea| {
            let v: Vec<&String> = theme.lieux.iter().filter(|t| t.genre == g && t.milieu == milieu).flat_map(|t| &t.descriptions).collect();
            if v.is_empty() { String::new() } else { (*a.choisir(&v)).clone() }
        };
        match g {
            GenreLieu::Donjon => {
                let forme = if alea.pourcent(regle(R::Grottes)) { Forme::Grotte } else { Forme::Forteresse };
                let (ambiances, sorte, modeles, description) = match forme {
                    Forme::Forteresse => (&theme.ambiances_forteresse, "Forteresse", ["Fort {de}", "Donjon {de}", "Ruines {de}", "Tour {de}"], "Des murs noircis, une herse à moitié levée. Personne n'en revient, dit-on."),
                    Forme::Grotte => (&theme.ambiances_grotte, "Grotte", ["Antre {de}", "Gouffre {de}", "Cavernes {de}", "Trou {de}"], "Une gueule de pierre d'où sort un souffle froid."),
                };
                let modeles = modeles.map(String::from);
                l.nom = self.neuf(|a| textes.composer(&modeles, a, None), pris, alea);
                (l.sorte, l.milieu, l.description) = (sorte.into(), forme.milieu().into(), description.into());
                l.donjon = Some(self.donjons.len());
                let salles = alea.entre(regle(R::SallesMin), regle(R::SallesMax)) as usize;
                self.donjons.push(Donjon::creer(&l.nom, forme, salles + self.lointain(p, contree), ambiances, alea.suivant()));
            }
            GenreLieu::Ville | GenreLieu::Village => {
                let port = !l.departs.is_empty() && g == GenreLieu::Ville;
                let pres = s.fleuve < 11.0;
                let fleuve = pres.then(|| p.fleuve_proche((self.contrees[contree].origine.0 + s.x) as f32, (self.contrees[contree].origine.1 + s.y) as f32)).flatten().map(|k| textes.fleuve(p.r.graine, k));
                let modeles = if port { &textes.port } else if fleuve.is_some() && alea.pourcent(60) { &textes.riverain } else if g == GenreLieu::Ville { &textes.ville } else { &textes.village };
                l.nom = self.neuf(|a| textes.composer(modeles, a, fleuve.as_deref()), pris, alea);
                l.sorte = if port { "Port" } else if g == GenreLieu::Ville { "Ville" } else { "Village" }.into();
                if port {
                    l.milieu = "port".into();
                }
                l.description = du_theme(g, if port { "port" } else { "" }, alea);
                let ou = match (&fleuve, s.nature) {
                    _ if port => String::new(),
                    (Some(f), _) => format!(" Une rivière coule tout près : {f}."),
                    (_, Nature::Desert) => " Un puits profond fait vivre tout le monde, au milieu du sable.".into(),
                    (_, Nature::Glace | Nature::Toundra) => " Les maisons sont basses, et la fumée monte toute l'année.".into(),
                    (_, Nature::Jungle) => " Les maisons sont sur pilotis, et la forêt pousse contre les murs.".into(),
                    _ if s.cote => " On entend la mer.".into(),
                    _ => String::new(),
                };
                l.description += &ou;
            }
            GenreLieu::Frontiere => {
                let passage = l.departs.first().map_or(Passage::Plaine, |d| d.passage);
                l.milieu = passage.milieu().into();
                if let Some(t) = textes.frontieres.get(match passage { Passage::Mer => "mer", Passage::Desert => "desert", Passage::Lac => "lac", Passage::Montagne => "montagne", Passage::Plaine => "plaine" }) {
                    l.nom = self.neuf(|a| textes.composer(&t.noms, a, None), pris, alea);
                    (l.sorte, l.description) = (t.nom.clone(), alea.choisir(&t.descriptions).clone());
                }
            }
            GenreLieu::Sauvage => {
                let cle = if s.h > COLLINE + 0.02 { "montagne".to_string() } else if s.cote { "cote".into() } else { cle_de(s.nature) };
                if let Some(t) = textes.sauvages.iter().find(|t| t.natures.contains(&cle)).or(textes.sauvages.first()) {
                    l.nom = self.neuf(|a| textes.composer(&t.noms, a, None), pris, alea);
                    (l.sorte, l.milieu, l.description) = (t.nom.clone(), t.milieu.clone(), alea.choisir(&t.descriptions).clone());
                }
            }
        }
        self.lieux.push(l);
    }

    /// Plus on s'éloigne du point de départ, plus les donjons sont grands.
    fn lointain(&self, p: &Planete, contree: usize) -> usize {
        self.ecart(Some(p), contree).min(4)
    }
    /// Nombre de régions entre celle du départ et celle-ci.
    pub(crate) fn ecart(&self, p: Option<&Planete>, contree: usize) -> usize {
        let (Some(p), Some(a), Some(b)) = (p, self.contrees[0].region, self.contrees[contree].region) else { return contree };
        let dx = (a.i - b.i).rem_euclid(p.colonnes());
        dx.min(p.colonnes() - dx).max((a.j - b.j).abs()) as usize
    }

    /// Où se trouve ce lieu sur la planète.
    pub fn sur_la_planete(&self, lieu: usize) -> (i32, i32) {
        let l = &self.lieux[lieu];
        let o = self.contrees[l.contree].origine;
        (o.0 + l.x, o.1 + l.y)
    }
}

impl Planete {
    /// Le numéro du fleuve le plus proche.
    pub fn fleuve_proche(&self, x: f32, y: f32) -> Option<usize> {
        let t = self.largeur() as f32;
        self.fleuves
            .iter()
            .enumerate()
            .map(|(k, f)| (k, f.points.iter().map(|q| { let dx = (q.0 - x).rem_euclid(t); dx.min(t - dx).hypot(q.1 - y) }).fold(1e9, f32::min)))
            .filter(|f| f.1 < 30.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|f| f.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monde::TypeMonde;
    use crate::planete::Recette;

    #[test]
    fn des_regions_completes_et_toujours_les_memes() {
        crate::reglementation::Regles::default().appliquer(crate::regles::Difficulte::Normal, None);
        let t = Theme::trouver("medieval-fantastique").unwrap();
        for g in 0..8 {
            let genre = if g % 2 == 0 { TypeMonde::Iles } else { TypeMonde::Continents };
            let p = Planete::de(Recette::nouvelle(g, genre));
            let mut m = Monde::default();
            m.ajouter_region(&t, &t.races, &p, p.region_de_depart());
            for c in 0..5 {
                let (n, premier) = (m.contrees.len() - 1, m.lieux.iter().position(|l| l.contree == c).unwrap());
                assert_eq!(n, c);
                let ici: Vec<usize> = (premier..m.lieux.len()).collect();
                assert_eq!(m.lieux[premier].genre, GenreLieu::Village);
                assert!(ici.len() >= 8, "monde {g}, région {c} : {} lieux", ici.len());
                // Tout se touche, personne n'a les pieds dans l'eau.
                let mut vus = vec![premier];
                let mut i = 0;
                while i < vus.len() {
                    for (_, v, _) in m.routes_de(vus[i]).collect::<Vec<_>>() {
                        if !vus.contains(&v) { vus.push(v) }
                    }
                    i += 1;
                }
                assert_eq!(vus.len(), ici.len());
                for l in &ici {
                    let (x, y) = m.sur_la_planete(*l);
                    assert!(p.hauteur(x as f32, y as f32, 1.0) >= MER - 0.001, "{}", m.lieux[*l].nom);
                }
                let departs: Vec<Depart> = ici.iter().flat_map(|l| m.lieux[*l].departs.clone()).collect();
                assert!(!departs.is_empty(), "monde {g}, région {c} sans issue");
                assert_eq!(m.quetes.len(), m.donjons.len());
                let suivante = departs.iter().find(|d| m.region_ouverte(d.vers).is_none()).unwrap_or(&departs[0]).vers;
                if m.region_ouverte(suivante).is_some() { break }
                m.ajouter_region(&t, &t.races, &p, suivante);
                // Le même endroit, atteint autrement, est le même.
                let mut seul = Monde::default();
                seul.contrees.push(m.contrees[0].clone());
                let a = seul.ajouter_region(&t, &t.races, &p, suivante);
                let b = m.lieux.iter().position(|l| l.contree == c + 1).unwrap();
                let noms = |m: &Monde, k: usize| m.lieux[k..].iter().map(|l| (l.nom.clone(), l.x, l.y)).collect::<Vec<_>>();
                assert_eq!(noms(&seul, a), noms(&m, b));
            }
            if g < 2 { println!("{:#?}", m.contrees.iter().map(|c| &c.nom).collect::<Vec<_>>()); println!("{:?}", m.lieux.iter().take(40).map(|l| format!("{} ({})", l.nom, l.sorte)).collect::<Vec<_>>()); }
        }
    }
}
