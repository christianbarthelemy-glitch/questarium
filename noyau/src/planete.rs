//! La planète d'une aventure : des plaques, donc des montagnes et des fosses ; des vents et de
//! l'altitude, donc des pluies et des déserts ; des pentes, donc des fleuves et des lacs.
//!
//! Tout vient du numéro de monde et des réglages : rien n'est enregistré avec la partie. La
//! planète est calculée une fois, en gros. Le détail d'un endroit se calcule quand on le regarde,
//! et il est toujours le même.
//!
//! La carte fait le tour d'est en ouest. Une case mesure `unite` unités de distance, les mêmes que
//! sur la carte d'une région (sept unités par heure de marche).
use crate::hasard::Alea;
use crate::monde::TypeMonde;
use crate::reglementation::{R, regle};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::{Arc, Mutex};

pub const L: usize = 512;
pub const H: usize = 256;
/// Côté du carré de planète où naît au plus une région.
pub const PAS: i32 = 256;

/// Hauteurs, les mêmes que sur la carte d'une région.
pub const MER: f32 = 0.30;
/// Le bord des lacs.
pub(crate) const RIVE: f32 = 0.42;
pub const COLLINE: f32 = 0.60;
pub const MONTAGNE: f32 = 0.70;

/// La place d'une région sur la planète : sa colonne et sa ligne.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Cle {
    pub i: i32,
    pub j: i32,
}

/// Ce qui décide d'une planète.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recette {
    pub graine: u64,
    pub genre: TypeMonde,
    /// Unités de distance par case.
    pub unite: i32,
    pub mer: i32,
    pub montagnes: i32,
    pub forets: i32,
    pub deserts: i32,
    pub chaleur: i32,
}

impl Recette {
    /// D'après les règles en vigueur.
    pub fn nouvelle(graine: u64, genre: TypeMonde) -> Recette {
        let mer = regle(R::Mer);
        Recette {
            graine,
            genre,
            unite: regle(R::TaillePlanete),
            mer: if genre == TypeMonde::Iles { (mer + 20).min(90) } else { mer },
            montagnes: regle(R::Montagnes),
            forets: regle(R::Forets),
            deserts: regle(R::Deserts),
            chaleur: regle(R::Chaleur),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nature {
    Mer,
    Lac,
    Glace,
    Toundra,
    Taiga,
    Foret,
    Prairie,
    Steppe,
    Desert,
    Savane,
    Jungle,
    Marais,
    Montagne,
}

impl Nature {
    pub fn nom(self) -> &'static str {
        match self {
            Nature::Mer => "mer",
            Nature::Lac => "lac",
            Nature::Glace => "glaces",
            Nature::Toundra => "toundra",
            Nature::Taiga => "forêt de conifères",
            Nature::Foret => "forêt",
            Nature::Prairie => "prairies",
            Nature::Steppe => "steppe",
            Nature::Desert => "désert",
            Nature::Savane => "savane",
            Nature::Jungle => "forêt tropicale",
            Nature::Marais => "marais",
            Nature::Montagne => "montagne",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Saison {
    Printemps,
    Ete,
    Automne,
    Hiver,
}
impl Saison {
    pub const TOUTES: [Saison; 4] = [Saison::Printemps, Saison::Ete, Saison::Automne, Saison::Hiver];
    pub fn nom(self) -> &'static str {
        ["printemps", "été", "automne", "hiver"][self as usize]
    }
}

/// Un fleuve : des points de la source à l'embouchure, avec la force du courant.
#[derive(Clone, Debug)]
pub struct Fleuve {
    pub points: Vec<(f32, f32, f32)>,
}

pub struct Planete {
    pub r: Recette,
    g: u32,
    /// Altitude : 0 au niveau de la mer, 1 au plus haut sommet, négative sous l'eau.
    alt: Vec<f32>,
    /// Température moyenne de l'année, en degrés.
    temp: Vec<f32>,
    /// Pluies, de 0 à 1.
    pluie: Vec<f32>,
    /// 1 dans un lac, 0 ailleurs.
    lac: Vec<f32>,
    pub volcans: Vec<(f32, f32)>,
    pub fleuves: Vec<Fleuve>,
    /// Fleuves qui passent dans chaque carré de `PAS` unités, pour les retrouver vite.
    index: std::collections::HashMap<(i32, i32), Vec<(u32, u32)>>,
}

// ------------------------------------------------------------------ bruit

fn melange(mut h: u32) -> f32 {
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFF_FFFF) as f32 / 16_777_215.0
}
pub fn hacher(x: i32, y: i32, g: u32) -> f32 {
    melange((x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ g.wrapping_mul(0xC2B2_AE3D))
}
fn hacher3(x: i32, y: i32, z: i32, g: u32) -> f32 {
    melange((x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (z as u32).wrapping_mul(0x27D4_EB2F) ^ g.wrapping_mul(0xC2B2_AE3D))
}
pub fn lisse(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn meler(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Bruit à deux dimensions qui se referme après `tour` mailles en largeur.
fn bruit(x: f32, y: f32, tour: i32, g: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (tx, ty) = (lisse(x - ix), lisse(y - iy));
    let (ix, iy) = (ix as i32, iy as i32);
    let (a, b) = (ix.rem_euclid(tour), (ix + 1).rem_euclid(tour));
    meler(meler(hacher(a, iy, g), hacher(b, iy, g), tx), meler(hacher(a, iy + 1, g), hacher(b, iy + 1, g), tx), ty)
}
type V3 = [f32; 3];
fn bruit3(p: V3, g: u32) -> f32 {
    let i = p.map(|v| v.floor());
    let t: V3 = std::array::from_fn(|k| lisse(p[k] - i[k]));
    let i = i.map(|v| v as i32);
    let c = |dx: i32, dy: i32, dz: i32| hacher3(i[0] + dx, i[1] + dy, i[2] + dz, g);
    let plan = |dz: i32| meler(meler(c(0, 0, dz), c(1, 0, dz), t[0]), meler(c(0, 1, dz), c(1, 1, dz), t[0]), t[1]);
    meler(plan(0), plan(1), t[2])
}
fn fractal3(p: V3, f: f32, octaves: u32, g: u32) -> f32 {
    let (mut s, mut a, mut total, mut f) = (0.0, 1.0, 0.0, f);
    for o in 0..octaves {
        s += a * bruit3(p.map(|v| v * f + 11.3 * o as f32), g.wrapping_add(o * 77));
        total += a;
        a *= 0.5;
        f *= 2.02;
    }
    s / total
}
fn sphere(x: f32, y: f32) -> V3 {
    let (lon, lat) = (x / L as f32 * std::f32::consts::TAU, (0.5 - y / H as f32) * std::f32::consts::PI);
    [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()]
}
fn scalaire(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn vectoriel(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn au_hasard(a: &mut Alea) -> V3 {
    loop {
        let v: V3 = std::array::from_fn(|_| a.entre(-1000, 1000) as f32 / 1000.0);
        let n = scalaire(v, v).sqrt();
        if (0.1..1.0).contains(&n) {
            return v.map(|x| x / n);
        }
    }
}
/// Chaque ligne à part, en se partageant les cœurs de l'appareil.
pub fn par_lignes<T: Send>(n: usize, ligne: impl Fn(usize) -> Vec<T> + Sync) -> Vec<T> {
    let fils = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 6);
    let part = n.div_ceil(fils);
    std::thread::scope(|s| {
        let f: Vec<_> = (0..fils).map(|k| { let ligne = &ligne; s.spawn(move || (k * part..((k + 1) * part).min(n)).flat_map(ligne).collect::<Vec<T>>()) }).collect();
        f.into_iter().flat_map(|f| f.join().unwrap()).collect()
    })
}

struct Plaque {
    centre: V3,
    /// Axe et vitesse de rotation.
    derive: V3,
    terre: bool,
    niveau: f32,
}

/// La dernière planète calculée : passer d'un écran à l'autre ne la refait pas.
static DERNIERES: Mutex<Vec<Arc<Planete>>> = Mutex::new(vec![]);

impl Planete {
    pub fn de(r: Recette) -> Arc<Planete> {
        let dernieres = || DERNIERES.lock().unwrap_or_else(|e| e.into_inner());
        let mut v = dernieres();
        if let Some(k) = v.iter().position(|p| p.r == r) {
            let p = v.remove(k);
            v.insert(0, p.clone());
            return p;
        }
        drop(v);
        let p = Arc::new(Planete::calculer(r));
        let mut v = dernieres();
        v.insert(0, p.clone());
        v.truncate(6);
        p
    }

    pub fn largeur(&self) -> i32 {
        L as i32 * self.r.unite
    }
    pub fn hauteur_totale(&self) -> i32 {
        H as i32 * self.r.unite
    }
    pub fn colonnes(&self) -> i32 {
        self.largeur() / PAS
    }
    pub fn lignes(&self) -> i32 {
        self.hauteur_totale() / PAS
    }

    fn calculer(r: Recette) -> Planete {
        let g = (r.graine ^ (r.graine >> 32)) as u32 ^ 0x51AB_77;
        let mut a = Alea::new(r.graine ^ 0x91A2_E7E5);
        let iles = r.genre == TypeMonde::Iles;
        // 1. Des plaques qui glissent les unes contre les autres.
        let n = if iles { 30 } else { 18 };
        let plaques: Vec<Plaque> = (0..n)
            .map(|k| {
                let terre = if iles { k % 10 == 0 } else { k % 5 < 2 };
                Plaque { centre: au_hasard(&mut a), derive: au_hasard(&mut a), terre, niveau: if terre { if iles { 0.05 } else { 0.16 } } else { -0.34 } + a.entre(-8, 8) as f32 / 100.0 }
            })
            .collect();
        let force = r.montagnes as f32 / 100.0;
        let brut: Vec<(f32, f32)> = par_lignes(H, |j| {
            (0..L)
                .map(|i| {
                    let p = sphere(i as f32 + 0.5, j as f32 + 0.5);
                    // Des bords de plaques tortueux.
                    let w: V3 = std::array::from_fn(|k| p[k] + 0.95 * (fractal3(p, 2.2, 6, g ^ (31 + k as u32)) - 0.5));
                    let (mut un, mut deux) = ((9.0f32, 0), (9.0f32, 0));
                    for (k, q) in plaques.iter().enumerate() {
                        let d = (0..3).map(|c| (w[c] - q.centre[c]).powi(2)).sum::<f32>();
                        if d < un.0 {
                            deux = un;
                            un = (d, k);
                        } else if d < deux.0 {
                            deux = (d, k);
                        }
                    }
                    let (pa, pb) = (&plaques[un.1], &plaques[deux.1]);
                    let bord = deux.0.sqrt() - un.0.sqrt();
                    // Elles se rapprochent (plus) ou s'écartent (moins).
                    let v: V3 = { let (x, y) = (vectoriel(pa.derive, p), vectoriel(pb.derive, p)); std::array::from_fn(|k| x[k] - y[k]) };
                    let vers: V3 = std::array::from_fn(|k| pb.centre[k] - pa.centre[k]);
                    let choc = (scalaire(v, vers) / scalaire(vers, vers).sqrt().max(0.01)).clamp(-1.0, 1.0);
                    let pres = |large: f32| (-(bord / large).powi(2)).exp();
                    let mut h = meler(pa.niveau, pb.niveau, 0.5 * pres(0.16));
                    let mut feu = 0.0;
                    if choc > 0.05 {
                        let c = choc.sqrt() * force;
                        match (pa.terre, pb.terre) {
                            (true, true) => h += 0.80 * c * pres(0.11),
                            (true, false) => { h += 0.62 * c * pres(0.10); feu = c * pres(0.07); }
                            (false, true) => h -= 0.35 * c * pres(0.06),
                            (false, false) => { h += (if iles { 0.72 } else { 0.55 }) * c.max(0.3) * pres(0.06); feu = c * pres(0.05); }
                        }
                    } else if choc < -0.05 {
                        h += if pa.terre { -0.20 * pres(0.05) } else { 0.12 * pres(0.08) };
                    }
                    // Des reliefs plus anciens, et des côtes découpées.
                    h += 1.05 * (fractal3(p, if iles { 5.5 } else { 2.3 }, 7, g ^ 3) - 0.5);
                    if iles {
                        h += 1.9 * (fractal3(p, 12.0, 4, g ^ 5) - 0.50).max(0.0);
                    }
                    let crete = 1.0 - (2.0 * fractal3(p, 9.0, 4, g ^ 7) - 1.0).abs() * 2.2;
                    h += 0.16 * force * crete.max(0.0) * lisse((h - 0.15) * 3.0);
                    // La banquise des pôles reste de la mer : on y va peu.
                    h -= 0.25 * lisse((p[2].abs() - 0.93) * 20.0);
                    (h, feu)
                })
                .collect()
        });
        // 2. Le niveau de la mer, pour couvrir la part voulue de la sphère.
        let poids = |j: usize| ((0.5 - (j as f32 + 0.5) / H as f32) * std::f32::consts::PI).cos();
        let mut tri: Vec<(f32, f32)> = (0..L * H).map(|i| (brut[i].0, poids(i / L))).collect();
        tri.sort_by(|a, b| a.0.total_cmp(&b.0));
        let total: f32 = tri.iter().map(|x| x.1).sum();
        let (mut cumul, mut niveau) = (0.0, 0.0);
        for (h, p) in &tri {
            cumul += p;
            if cumul >= total * r.mer as f32 / 100.0 {
                niveau = *h;
                break;
            }
        }
        let haut = tri[tri.len() * 9985 / 10000].0 - niveau;
        let bas = niveau - tri[tri.len() / 200].0;
        let plafond = 0.55 + 0.35 * force.min(1.6);
        let mut alt: Vec<f32> = brut.iter().map(|(h, _)| if *h > niveau { (((h - niveau) / haut).min(1.1).powf(1.25) * plafond).clamp(0.004, 1.0) } else { ((h - niveau) / bas).clamp(-1.0, -0.004) }).collect();
        // Quelques volcans, là où une plaque plonge sous l'autre.
        let mut volcans: Vec<usize> = vec![];
        let mut feux: Vec<usize> = (0..L * H).filter(|i| brut[*i].1 > 0.25 && alt[*i] > 0.02).collect();
        feux.sort_by(|x, y| brut[*y].1.total_cmp(&brut[*x].1));
        for i in feux {
            if volcans.len() < 24 && volcans.iter().all(|v| (i % L).abs_diff(v % L) + (i / L).abs_diff(v / L) > 9) {
                volcans.push(i);
                alt[i] = (alt[i] + 0.28).min(1.0);
            }
        }

        // 3. Le climat : la latitude, l'altitude, puis l'air humide que le vent pousse.
        let latitude = |j: usize| 90.0 - (j as f32 + 0.5) / H as f32 * 180.0;
        let temp: Vec<f32> = (0..L * H).map(|i| {
            let p = sphere((i % L) as f32, (i / L) as f32);
            let la = latitude(i / L).abs() / 90.0;
            29.0 - 52.0 * la.powf(1.55) - 34.0 * alt[i].max(0.0) + 7.0 * (fractal3(p, 3.0, 3, g ^ 51) - 0.5) + r.chaleur as f32
        }).collect();
        let mut pluie: Vec<f32> = par_lignes(H, |j| {
            let la = latitude(j).abs();
            let sens: i32 = vent(latitude(j));
            let mut air = 0.5f32;
            let mut ligne = vec![0.0f32; L];
            // Deux tours : le premier donne l'humidité de départ.
            for k in 0..2 * L {
                let i = if sens > 0 { k % L } else { L - 1 - k % L };
                let avant = (i as i32 - sens).rem_euclid(L as i32) as usize;
                let (h, h0) = (alt[j * L + i], alt[j * L + avant]);
                let chaud = lisse((temp[j * L + i] + 12.0) / 40.0);
                if h <= 0.0 {
                    air += (0.25 + 0.75 * chaud) * 0.085 * (1.0 - air);
                    ligne[i] = air * 0.5;
                } else {
                    let monte = (h - h0).max(0.0);
                    let tombe = (air * (0.030 + 3.4 * monte + 0.05 * h)).min(air);
                    air -= tombe;
                    // La terre rend une partie de ce qu'elle boit.
                    air += tombe * 0.72;
                    ligne[i] = air * 0.62 + tombe * 5.0;
                }
            }
            // L'air monte à l'équateur, où il pleut, et retombe, sec, vers trente degrés.
            let bande = 0.62 + 0.75 * (-(la / 11.0).powi(2)).exp() - 0.40 * (-((la - 25.0) / 9.0).powi(2)).exp() + 0.22 * (-((la - 50.0) / 14.0).powi(2)).exp();
            ligne.iter().map(|p| p * bande).collect()
        });
        for _ in 0..3 {
            let avant = pluie.clone();
            pluie = (0..L * H).map(|i| {
                let (x, y) = (i % L, i / L);
                let v = |dx: i32, dy: i32| avant[(y as i32 + dy).clamp(0, H as i32 - 1) as usize * L + (x as i32 + dx).rem_euclid(L as i32) as usize];
                0.3 * v(0, 0) + 0.1 * (v(1, 0) + v(-1, 0)) + 0.15 * (v(0, 1) + v(0, -1)) + 0.05 * (v(1, 1) + v(-1, 1) + v(1, -1) + v(-1, -1))
            }).collect();
        }
        // Ramenées à une échelle fixe, puis aux réglages du joueur.
        let mut t: Vec<f32> = (0..L * H).filter(|i| alt[*i] > 0.0).map(|i| pluie[i]).collect();
        t.sort_by(f32::total_cmp);
        let (bas_p, haut_p) = (t[t.len() / 50], t[t.len() * 97 / 100]);
        let (forets, secs) = (r.forets as f32 / 100.0, r.deserts as f32 / 100.0);
        for (i, p) in pluie.iter_mut().enumerate() {
            let q = sphere((i % L) as f32, (i / L) as f32);
            let v = ((*p - bas_p) / (haut_p - bas_p)).clamp(0.0, 1.0) + 0.16 * (fractal3(q, 6.0, 3, g ^ 61) - 0.5);
            let v = v.clamp(0.0, 1.0).powf(0.28 + 0.34 * secs) * (0.35 + 0.65 * forets).min(1.6);
            *p = v.clamp(0.0, 1.0);
        }

        const SEUIL: f32 = 3.2;
        // 4. L'eau : on remonte depuis la mer ; chaque case sait ainsi vers où elle coule.
        let mut vers = vec![usize::MAX; L * H];
        let mut plein = vec![f32::MAX; L * H];
        let mut ordre: Vec<usize> = Vec::with_capacity(L * H);
        let mut tas: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::new();
        let cran = |h: f32| ((h + 2.0) * 1e6) as u32;
        for i in 0..L * H {
            if alt[i] <= 0.0 {
                plein[i] = alt[i];
                tas.push(Reverse((cran(0.0), i)));
            }
        }
        let voisins = |i: usize| {
            let (x, y) = ((i % L) as i32, (i / L) as i32);
            [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)].into_iter().filter(move |(_, dy)| (0..H as i32).contains(&(y + dy))).map(move |(dx, dy)| (y + dy) as usize * L + (x + dx).rem_euclid(L as i32) as usize)
        };
        let mut lac = vec![0.0f32; L * H];
        while let Some(Reverse((_, i))) = tas.pop() {
            if alt[i] > 0.0 {
                ordre.push(i);
            }
            for v in voisins(i) {
                if plein[v] == f32::MAX {
                    let h = alt[v] + 0.006 * hacher((v % L) as i32, (v / L) as i32, g ^ 71);
                    plein[v] = h.max(plein[i].max(0.0) + 1e-5 + 0.003 * hacher(v as i32, 3, g));
                    vers[v] = i;
                    if plein[v] - h > 0.016 && pluie[v] > 0.18 {
                        lac[v] = 1.0;
                    }
                    tas.push(Reverse((cran(plein[v]), v)));
                }
            }
        }
        let mut debit: Vec<f32> = (0..L * H).map(|i| if alt[i] > 0.0 { pluie[i].powi(2) * (0.4 + lisse((temp[i] + 8.0) / 20.0)) } else { 0.0 }).collect();
        for &i in ordre.iter().rev() {
            if vers[i] != usize::MAX {
                let d = debit[i];
                debit[vers[i]] += d;
            }
        }
        // Un fleuve creuse sa vallée : il ne remonte jamais.
        for &i in ordre.iter().rev() {
            if debit[i] > SEUIL && vers[i] != usize::MAX && alt[vers[i]] > alt[i] {
                alt[vers[i]] = alt[i];
            }
        }
        // Les fleuves rendent leurs rives plus fertiles.
        for &i in &ordre {
            if debit[i] > 6.0 {
                pluie[i] = (pluie[i] + 0.10).min(1.0);
            }
        }
        let u = r.unite as f32;
        // Un creux d'une seule case n'est qu'un étang.
        let seuls: Vec<usize> = (0..L * H).filter(|i| lac[*i] > 0.0 && voisins(*i).filter(|v| lac[*v] > 0.0).count() < 3).collect();
        seuls.into_iter().for_each(|i| lac[i] = 0.0);
        let centre = |i: usize| ((i % L) as f32 + 0.25 + 0.5 * hacher(i as i32, 5, g), (i / L) as f32 + 0.25 + 0.5 * hacher(i as i32, 9, g));
        let coule = |i: usize| alt[i] > 0.0 && debit[i] > SEUIL;
        let mut amont = vec![0u8; L * H];
        for i in (0..L * H).filter(|i| coule(*i)) {
            if vers[i] != usize::MAX {
                amont[vers[i]] = amont[vers[i]].saturating_add(1);
            }
        }
        let mut fleuves = vec![];
        let mut pris = vec![false; L * H];
        let mut sources: Vec<usize> = (0..L * H).filter(|i| coule(*i) && amont[*i] == 0).collect();
        sources.sort_by(|a, b| alt[*b].total_cmp(&alt[*a]));
        for s in sources {
            let mut pts: Vec<(f32, f32, f32)> = vec![];
            let mut i = s;
            loop {
                let (x, y) = centre(i);
                // D'un bord de la carte à l'autre, la ligne continue tout droit.
                let x = pts.last().map_or(x, |d| { let t = L as f32; let k = ((d.0 / u - x) / t).round(); x + k * t });
                pts.push((x * u, y * u, debit[i].max(0.5)));
                if pris[i] || alt[i] <= 0.0 || vers[i] == usize::MAX {
                    break;
                }
                pris[i] = true;
                i = vers[i];
            }
            if pts.len() >= 3 {
                fleuves.push(Fleuve { points: meandres(pts, g) });
            }
        }
        let volcans = volcans.into_iter().map(|i| (((i % L) as f32 + 0.5) * u, ((i / L) as f32 + 0.5) * u)).collect();
        let mut p = Planete { r, g, alt, temp, pluie, lac, volcans, fleuves, index: Default::default() };
        let cols = p.colonnes();
        for (k, f) in p.fleuves.iter().enumerate() {
            for (n, q) in f.points.iter().enumerate().skip(1) {
                let c = ((q.0 / PAS as f32).floor() as i32, (q.1 / PAS as f32).floor() as i32);
                let v = p.index.entry((c.0.rem_euclid(cols), c.1)).or_default();
                if v.last().is_none_or(|(a, b)| *a != k as u32 || *b != n as u32) {
                    v.push((k as u32, n as u32));
                }
            }
        }
        p
    }

    // -------------------------------------------------------------- lire

    fn case(&self, x: i32, y: i32) -> usize {
        y.clamp(0, H as i32 - 1) as usize * L + x.rem_euclid(L as i32) as usize
    }
    /// Une valeur entre les cases, sans angle.
    fn entre(&self, champ: &[f32], x: f32, y: f32) -> f32 {
        let (x, y) = (x / self.r.unite as f32 - 0.5, y / self.r.unite as f32 - 0.5);
        let (ix, iy) = (x.floor(), y.floor());
        let (tx, ty) = (x - ix, y - iy);
        let (ix, iy) = (ix as i32, iy as i32);
        // Courbe lisse, qui ne dépasse jamais les valeurs voisines.
        let c = |t: f32| { let u = 1.0 - t; [u * u * u / 6.0, (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0, (3.0 * u * u * u - 6.0 * u * u + 4.0) / 6.0, t * t * t / 6.0] };
        let (wx, wy) = (c(tx), c(ty));
        (0..4).map(|b| wy[b] * (0..4).map(|a| wx[a] * champ[self.case(ix + a as i32 - 1, iy + b as i32 - 1)]).sum::<f32>()).sum()
    }
    pub fn altitude(&self, x: f32, y: f32) -> f32 {
        self.entre(&self.alt, x, y)
    }
    pub fn temperature(&self, x: f32, y: f32) -> f32 {
        self.entre(&self.temp, x, y)
    }
    pub fn pluies(&self, x: f32, y: f32) -> f32 {
        self.entre(&self.pluie, x, y)
    }
    pub fn latitude(&self, y: f32) -> f32 {
        90.0 - y / self.hauteur_totale() as f32 * 180.0
    }
    pub fn longitude(&self, x: f32) -> f32 {
        (x / self.largeur() as f32 * 360.0).rem_euclid(360.0) - 180.0
    }

    /// Bruit de la planète, de 0 à 1, sans couture d'un bord à l'autre. `fin` : taille du plus
    /// petit détail utile.
    pub fn relief(&self, x: f32, y: f32, pas: f32, octaves: u32, sel: u32, fin: f32) -> f32 {
        let tour0 = (self.largeur() as f32 / pas).round().max(1.0);
        let mut f = tour0 / self.largeur() as f32;
        let (mut s, mut a, mut total, mut tour) = (0.0, 1.0, 0.0, tour0 as i32);
        for o in 0..octaves {
            // Un détail plus petit qu'un point de l'image ne ferait que scintiller.
            let v = if 1.0 / f < fin * 1.5 { 0.5 } else { bruit(x * f + 5.3 * o as f32, y * f + 9.7 * o as f32, tour, self.g ^ sel.wrapping_add(o * 101)) };
            s += a * v;
            total += a;
            a *= 0.5;
            f *= 2.0;
            tour *= 2;
        }
        s / total
    }

    /// Hauteur d'un point : sous `MER`, l'eau ; au-dessus de `MONTAGNE`, les sommets.
    pub fn hauteur(&self, x: f32, y: f32, fin: f32) -> f32 {
        let pli = self.r.unite as f32;
        let (dx, dy) = (x + 0.9 * pli * (self.relief(x, y, 2.2 * pli, 5, 5, fin) - 0.5), y + 0.9 * pli * (self.relief(x, y, 2.2 * pli, 5, 9, fin) - 0.5));
        let a = self.altitude(dx, dy);
        let grain = self.relief(x, y, 44.0, 5, 21, fin) - 0.5;
        let h = if a > 0.0 { 0.325 + 0.92 * a.powf(0.92) } else { 0.325 + 0.55 * a };
        let bosses = (self.relief(x, y, 120.0, 4, 41, fin) - 0.52).max(0.0) * lisse(a * 14.0) * 0.55;
        let raide = lisse((a - 0.10) * 3.2);
        let crete = 1.0 - (2.0 * self.relief(dx, dy, 22.0, 4, 33, fin) - 1.0).abs() * 1.6;
        (h + bosses + grain * (0.10 + 0.12 * raide) + raide * 0.13 * (crete.max(0.0) - 0.35)).clamp(0.0, 1.0)
    }

    /// De 0, loin de tout lac, à 1 en son milieu. Le rivage est à `RIVE`.
    pub(crate) fn lac_ici(&self, x: f32, y: f32) -> f32 {
        let u = self.r.unite as f32;
        let (x, y) = (x + 0.8 * u * (self.relief(x, y, u, 3, 13, 1.0) - 0.5), y + 0.8 * u * (self.relief(x, y, u, 3, 17, 1.0) - 0.5));
        self.entre(&self.lac, x, y)
    }
    /// Un grand lac est-il ici ?
    pub fn dans_un_lac(&self, x: f32, y: f32) -> bool {
        self.lac_ici(x, y) > RIVE
    }
    pub(crate) fn case_de_lac(&self, i: i32, j: i32) -> bool {
        self.lac[self.case(i, j)] > 0.0
    }
    /// Les fleuves qui passent près de ce carré, et pour un point, ceux d'un rang plus petit que `avant`.
    pub(crate) fn fleuves_de(&self, x0: f32, y0: f32, cote: f32) -> Vec<(usize, usize)> {
        let c = |v: f32| (v / PAS as f32).floor() as i32;
        let mut v = vec![];
        for j in c(y0)..=c(y0 + cote) {
            for i in c(x0)..=c(x0 + cote) {
                v.extend(self.index.get(&(i.rem_euclid(self.colonnes()), j)).into_iter().flatten().map(|(f, n)| (*f as usize, *n as usize)));
            }
        }
        v
    }

    pub fn nature(&self, x: f32, y: f32) -> Nature {
        let h = self.hauteur(x, y, 1.0);
        if h < MER {
            return Nature::Mer;
        }
        if self.dans_un_lac(x, y) {
            return Nature::Lac;
        }
        let (t, p) = (self.temperature(x, y), self.pluies(x, y));
        climat(t, p, h)
    }

    /// Température à cette heure et en cette saison.
    pub fn degres(&self, x: f32, y: f32, saison: Saison, heure: i64) -> f32 {
        let t = self.temperature(x, y);
        let la = (self.latitude(y).abs() / 90.0).min(1.0);
        let sec = 1.0 - self.pluies(x, y);
        let loin = lisse(self.altitude(x, y) * 4.0);
        let an = [0.0, 1.0, 0.0, -1.0][saison as usize] * (3.0 + 22.0 * la) * (0.75 + 0.35 * loin);
        // Le plus chaud vers quinze heures, le plus froid avant l'aube ; un air sec garde mal la chaleur.
        let jour = ((heure as f32 - 9.0) / 24.0 * std::f32::consts::TAU).sin() * (3.5 + 9.0 * sec);
        t + an + jour
    }

    /// Le printemps de l'un est l'automne de l'autre : tout dépend de l'hémisphère.
    pub fn saison(&self, y: f32, jour: i64) -> Saison {
        let k = (jour - 1) / i64::from(regle(R::Saisons).max(1));
        Saison::TOUTES[((k + if self.latitude(y) < 0.0 { 2 } else { 0 }) % 4) as usize]
    }

    /// Les morceaux de fleuves qui passent dans ce carré, avec leur force.
    pub fn troncons(&self, x0: f32, y0: f32, cote: f32, debit: f32) -> Vec<[(f32, f32, f32); 2]> {
        let (cols, large) = (self.colonnes(), self.largeur() as f32);
        let c = |v: f32| (v / PAS as f32).floor() as i32;
        let mut v = vec![];
        for j in c(y0 - 20.0)..=c(y0 + cote + 20.0) {
            for i in c(x0 - 20.0)..=c(x0 + cote + 20.0) {
                for (f, n) in self.index.get(&(i.rem_euclid(cols), j)).into_iter().flatten() {
                    let pts = &self.fleuves[*f as usize].points;
                    let (a, b) = (pts[*n as usize - 1], pts[*n as usize]);
                    if b.2 >= debit {
                        // Ramené près du carré demandé.
                        let k = ((i as f32 * PAS as f32 + PAS as f32 / 2.0 - b.0) / large).round() * large;
                        v.push([(a.0 + k, a.1, a.2), (b.0 + k, b.1, b.2)]);
                    }
                }
            }
        }
        v
    }
    /// Distance au fleuve le plus proche, jusqu'à une centaine d'unités.
    pub fn distance_fleuve(&self, x: f32, y: f32) -> f32 {
        self.troncons(x - 40.0, y - 40.0, 80.0, 0.0).iter().map(|[a, b]| segment((x, y), (a.0, a.1), (b.0, b.1))).fold(999.0, f32::min)
    }

    // ------------------------------------------------------------- régions

    /// Le coin nord-ouest d'une région, si elle existe : là où il y a assez de terre, sans sortir
    /// de son carré.
    pub fn region(&self, c: Cle, etendue: i32) -> Option<(i32, i32)> {
        if !(0..self.lignes()).contains(&c.j) {
            return None;
        }
        let i = c.i.rem_euclid(self.colonnes());
        let jeu = PAS - etendue;
        let mut mieux = (0.0f32, (0, 0));
        for k in 0..9 {
            let (a, b) = ((k % 3) * jeu / 2, (k / 3) * jeu / 2);
            let (x, y) = (i * PAS + a, c.j * PAS + b);
            let terre = self.part(x as f32, y as f32, etendue as f32, 9, |h, _| h >= MER);
            let froid = self.temperature(x as f32 + etendue as f32 / 2.0, y as f32 + etendue as f32 / 2.0) < -14.0;
            // À égalité, près du centre de la terre ferme.
            let note = terre - if froid { 0.5 } else { 0.0 } - 0.01 * hacher(a, b, self.g ^ (i as u32 * 97 + c.j as u32));
            if note > mieux.0 {
                mieux = (note, (x, y));
            }
        }
        (mieux.0 > 0.30).then_some(mieux.1)
    }
    /// Part d'un carré où cette condition est vraie, d'après quelques points.
    pub fn part(&self, x: f32, y: f32, cote: f32, n: usize, f: impl Fn(f32, (f32, f32)) -> bool) -> f32 {
        let q = |k: usize| (k as f32 + 0.5) / n as f32 * cote;
        let vrais = (0..n * n).filter(|k| { let (a, b) = (x + q(k % n), y + q(k / n)); f(self.hauteur(a, b, 4.0), (a, b)) }).count();
        vrais as f32 / (n * n) as f32
    }

    // ---------------------------------------------------------- expliquer

    /// Pourquoi ce coin de planète est comme il est.
    pub fn expliquer(&self, x: f32, y: f32) -> String {
        let n = self.nature(x, y);
        let (t, p, a) = (self.temperature(x, y), self.pluies(x, y), self.altitude(x, y).max(0.0));
        let la = self.latitude(y);
        let u = self.r.unite as f32;
        let sens = vent(la);
        let venu = if sens > 0 { "de l'ouest" } else { "de l'est" };
        // Une chaîne de montagnes entre ici et la mer d'où vient le vent ?
        let (mut barriere, mut mer) = (None, 60);
        for k in 1..60 {
            let b = self.altitude(x - (sens * k) as f32 * u, y);
            if b < 0.0 {
                mer = k;
                break;
            }
            if b > a + 0.18 && barriere.is_none() {
                barriere = Some(k);
            }
        }
        let volcan = self.volcans.iter().any(|v| (v.0 - x).hypot(v.1 - y) < 1.5 * u);
        let pourquoi = match n {
            Nature::Mer if self.altitude(x, y) < -0.65 => "Une fosse profonde : ici, une plaque plonge sous sa voisine.".into(),
            Nature::Mer => "La mer. Ses eaux chargent le vent d'humidité, qui retombera en pluie sur les terres.".into(),
            Nature::Lac => "Un creux que les rivières ont rempli avant de trouver une sortie vers la mer.".into(),
            Nature::Montagne if volcan => "Un volcan : une plaque s'enfonce sous une autre, et la roche fondue remonte.".into(),
            Nature::Montagne => "Deux plaques se poussent depuis des millions d'années, et le sol s'est plissé.".into(),
            Nature::Glace => "Trop près du pôle, ou trop haut : la neige ne fond jamais tout à fait.".into(),
            Nature::Toundra => "Le sol reste gelé une grande partie de l'année. Seules les mousses et les herbes basses y poussent.".into(),
            Nature::Desert => match barriere {
                Some(_) => format!("Le vent vient {venu}, et des montagnes arrêtent ses pluies avant qu'elles n'arrivent ici."),
                None if la.abs() < 38.0 => "Sous cette latitude, l'air redescend, chaud et sec : les nuages se défont.".into(),
                None => format!("La mer est trop loin : le vent, venu {venu}, a perdu toute son eau en chemin."),
            },
            Nature::Steppe | Nature::Savane if barriere.is_some() => format!("Des montagnes retiennent une partie des pluies que le vent apporte {venu}. L'herbe pousse, les arbres rarement."),
            Nature::Steppe => "Assez de pluie pour l'herbe, pas assez pour une forêt.".into(),
            Nature::Savane => "Une saison de pluies, une longue saison sèche : de l'herbe haute et quelques arbres.".into(),
            Nature::Jungle => "Près de l'équateur, l'air chaud monte et il pleut presque tous les jours.".into(),
            Nature::Marais => "Une terre basse, où l'eau arrive plus vite qu'elle ne repart.".into(),
            Nature::Taiga => "Des hivers longs et des étés courts : les conifères y résistent mieux que les autres arbres.".into(),
            Nature::Foret if mer < 12 => format!("La mer n'est pas loin, et le vent {venu} apporte des pluies régulières."),
            Nature::Foret => "Il pleut toute l'année et les hivers restent supportables.".into(),
            Nature::Prairie => "Des pluies modérées et un sol profond : c'est là que les gens s'installent.".into(),
        };
        let fleuve = if !matches!(n, Nature::Mer | Nature::Lac) && self.distance_fleuve(x, y) < 14.0 { " Un cours d'eau passe tout près." } else { "" };
        let m = (a * 6500.0 / 50.0).round() * 50.0;
        let pluies = match p { v if v < 0.16 => "presque pas de pluie", v if v < 0.35 => "peu de pluie", v if v < 0.6 => "des pluies modérées", _ => "beaucoup de pluie" };
        let titre = { let s = n.nom(); let mut c = s.chars(); c.next().map_or(String::new(), |x| x.to_uppercase().collect::<String>() + c.as_str()) };
        if n == Nature::Mer { format!("{titre}. {pourquoi}") } else { format!("{titre}, vers {m:.0} m d'altitude, {t:.0} degrés en moyenne, {pluies}. {pourquoi}{fleuve}") }
    }
}

/// Le sens du vent dominant : 1 vers l'est, −1 vers l'ouest.
pub fn vent(latitude: f32) -> i32 {
    if (30.0..62.0).contains(&latitude.abs()) { 1 } else { -1 }
}

pub fn climat(t: f32, p: f32, h: f32) -> Nature {
    if t < -9.0 {
        Nature::Glace
    } else if h > MONTAGNE - 0.02 {
        Nature::Montagne
    } else if t < -1.5 {
        Nature::Toundra
    } else if p < 0.15 {
        Nature::Desert
    } else if h < 0.345 && p > 0.60 {
        Nature::Marais
    } else if t < 6.0 {
        if p > 0.28 { Nature::Taiga } else { Nature::Steppe }
    } else if t > 20.5 {
        if p > 0.58 { Nature::Jungle } else { Nature::Savane }
    } else if p < 0.28 {
        Nature::Steppe
    } else if p < 0.46 {
        Nature::Prairie
    } else {
        Nature::Foret
    }
}

/// Un cours souple, qui serpente.
fn meandres(mut p: Vec<(f32, f32, f32)>, g: u32) -> Vec<(f32, f32, f32)> {
    for tour in 0..3 {
        let mut q = vec![p[0]];
        for w in p.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let n = (hacher((a.0 * 3.0) as i32, (a.1 * 3.0) as i32, g ^ tour) - 0.5) * 0.42;
            q.push(((a.0 + b.0) / 2.0 - dy * n, (a.1 + b.1) / 2.0 + dx * n, (a.2 + b.2) / 2.0));
            q.push(b);
        }
        p = q;
    }
    // On adoucit les angles, sans bouger la source ni l'embouchure.
    for _ in 0..2 {
        let q = p.clone();
        for k in 1..p.len() - 1 {
            p[k].0 = (q[k - 1].0 + 2.0 * q[k].0 + q[k + 1].0) / 4.0;
            p[k].1 = (q[k - 1].1 + 2.0 * q[k].1 + q[k + 1].1) / 4.0;
        }
    }
    p
}

pub fn segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(0.001)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

// ---------------------------------------------------------------------- peindre

type Teinte = [f32; 3];
fn teinte(a: Teinte, b: Teinte, t: f32) -> Teinte {
    let t = lisse(t);
    std::array::from_fn(|i| meler(a[i], b[i], t))
}

/// Couleur de la terre : elle passe d'un climat à l'autre sans frontière nette.
pub fn couleur_terre(t: f32, p: f32, h: f32, ete: f32) -> Teinte {
    const SABLE: Teinte = [231.0, 207.0, 150.0];
    const HERBE_SECHE: Teinte = [212.0, 200.0, 138.0];
    const HERBE: Teinte = [178.0, 194.0, 126.0];
    const BOIS: Teinte = [124.0, 156.0, 96.0];
    const JUNGLE: Teinte = [84.0, 138.0, 84.0];
    const SAPINS: Teinte = [116.0, 142.0, 112.0];
    const MOUSSE: Teinte = [186.0, 186.0, 156.0];
    const ROCHE: Teinte = [166.0, 150.0, 132.0];
    const NEIGE: Teinte = [244.0, 246.0, 246.0];
    let mut c = teinte(SABLE, HERBE_SECHE, (p - 0.10) / 0.14);
    c = teinte(c, HERBE, (p - 0.26) / 0.16);
    c = teinte(c, teinte(BOIS, JUNGLE, (t - 17.0) / 7.0), (p - 0.42) / 0.20);
    c = teinte(c, teinte(MOUSSE, SAPINS, (p - 0.2) / 0.2), (8.0 - t) / 7.0);
    c = teinte(c, MOUSSE, (1.5 - t) / 4.0);
    c = teinte(c, ROCHE, (h - 0.58) / 0.14);
    // La neige descend en hiver et remonte en été.
    teinte(c, NEIGE, (-1.5 - (t + ete)) / 7.0)
}

#[derive(Clone)]
pub struct Image {
    pub pixels: Vec<u8>,
    pub large: usize,
    pub haut: usize,
}

impl Planete {
    /// Un carré de planète, de `cote` unités, dessiné sur `taille` points.
    pub fn peindre(&self, x0: f32, y0: f32, cote: f32, taille: usize, saison: Option<Saison>) -> Image {
        let pas = cote / taille as f32;
        let n = taille + 2;
        let ici = |k: usize, o: f32| o + (k as f32 - 0.5) * pas;
        let h: Vec<f32> = par_lignes(n, |j| (0..n).map(|i| self.hauteur(ici(i, x0), ici(j, y0), pas)).collect());
        // Les fleuves : d'autant plus fins qu'on regarde de haut, et les petits disparaissent.
        let debit = (pas / 2.2).powf(1.25).max(0.0) * 2.2;
        let mut eau = vec![0.0f32; taille * taille];
        for [a, b] in self.troncons(x0, y0, cote, debit) {
            let large = (0.55 * b.2.powf(0.36) / pas).clamp(0.55, 7.0);
            let q = |p: (f32, f32, f32)| ((p.0 - x0) / pas, (p.1 - y0) / pas);
            let (a, b) = (q(a), q(b));
            let borne = |v: f32| v.clamp(0.0, taille as f32) as usize;
            for j in borne(a.1.min(b.1) - large - 1.0)..borne(a.1.max(b.1) + large + 2.0) {
                for i in borne(a.0.min(b.0) - large - 1.0)..borne(a.0.max(b.0) + large + 2.0) {
                    let d = segment((i as f32 + 0.5, j as f32 + 0.5), a, b);
                    let k = &mut eau[j * taille + i];
                    *k = k.max((large + 0.5 - d).clamp(0.0, 1.0));
                }
            }
        }
        // Sur la sphère et pas à plat : la banquise fait une tache, pas une étoile autour du pôle.
        let unite = self.r.unite as f32;
        let frequence = self.largeur() as f32 / (std::f32::consts::TAU * 420.0);
        let pixels = par_lignes(taille, |j| {
            let y = y0 + (j as f32 + 0.5) * pas;
            let la = self.latitude(y);
            let ete = saison.map_or(0.0, |s| {
                // La saison donnée est celle du nord.
                let k = [0.0, 1.0, 0.0, -1.0][s as usize] * if la < 0.0 { -1.0 } else { 1.0 };
                k * (2.0 + 16.0 * la.abs() / 90.0)
            });
            let mut v = Vec::with_capacity(taille * 4);
            for i in 0..taille {
                let x = x0 + (i as f32 + 0.5) * pas;
                let m = (j + 1) * n + i + 1;
                let z = h[m];
                let lac = z >= MER && self.dans_un_lac(x, y);
                let c = if z < MER || lac {
                    let d = if lac { 0.06 } else { MER - z };
                    let mut c = teinte([138.0, 186.0, 194.0], [58.0, 108.0, 142.0], d / 0.28);
                    let gel = self.temperature(x, y) + ete + 9.0 * (fractal3(sphere(x / unite, y / unite), frequence, 4, self.g ^ 97) - 0.5);
                    c = teinte(c, [232.0, 240.0, 244.0], (-9.0 - gel) / 7.0);
                    c
                } else {
                    let mut c = couleur_terre(self.temperature(x, y) + 3.0 * (self.relief(x, y, 60.0, 3, 91, pas) - 0.5), self.pluies(x, y) + 0.16 * (self.relief(x, y, 38.0, 4, 93, pas) - 0.5), z, ete);
                    c = teinte([226.0, 212.0, 166.0], c, (z - MER) / 0.018);
                    let pente = (h[m + 1].max(MER) - h[m - 1].max(MER)) + (h[m + n].max(MER) - h[m - n].max(MER));
                    let fort = (2.0 + 7.0 / pas.max(0.25)).min(16.0);
                    let o = (1.0 + fort * pente).clamp(0.60, 1.24);
                    c = c.map(|q| q * o);
                    teinte(c, [92.0, 146.0, 172.0], eau[j * taille + i])
                };
                let grain = 0.975 + 0.05 * hacher(i as i32, j as i32, self.g);
                v.extend(c.map(|q| (q * grain).clamp(0.0, 255.0) as u8));
                v.push(255);
            }
            v
        });
        Image { pixels, large: taille, haut: taille }
    }

    /// Toute la planète à plat, pour le globe.
    pub fn plan(&self, large: usize, saison: Option<Saison>) -> Image {
        let haut = large / 2;
        let cote = self.hauteur_totale() as f32;
        let (a, b) = (self.peindre(0.0, 0.0, cote, haut, saison), self.peindre(cote, 0.0, cote, haut, saison));
        let mut pixels = Vec::with_capacity(large * haut * 4);
        for j in 0..haut {
            for i in [&a, &b] {
                pixels.extend_from_slice(&i.pixels[j * haut * 4..(j + 1) * haut * 4]);
            }
        }
        Image { pixels, large, haut }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recette(graine: u64, genre: TypeMonde) -> Recette {
        crate::reglementation::Regles::default().appliquer(crate::regles::Difficulte::Normal, None);
        Recette::nouvelle(graine, genre)
    }

    /// Les images, pour les regarder : QUESTARIUM_CAPTURES=/tmp/cap cargo test --release planches
    #[test]
    fn planches() {
        let Ok(d) = std::env::var("QUESTARIUM_CAPTURES") else { return };
        for (nom, g, genre) in [("continents", 7, TypeMonde::Continents), ("iles", 3, TypeMonde::Iles), ("continents2", 21, TypeMonde::Continents)] {
            let t = std::time::Instant::now();
            let p = Planete::calculer(recette(g, genre));
            println!("{nom} : {:?}, {} fleuves, {} régions", t.elapsed(), p.fleuves.len(), (0..p.colonnes() * p.lignes()).filter(|k| p.region(Cle { i: k % p.colonnes(), j: k / p.colonnes() }, 180).is_some()).count());
            let ecrire = |n: String, i: Image| {
                let mut v = format!("P6 {} {} 255\n", i.large, i.haut).into_bytes();
                v.extend(i.pixels.chunks(4).flat_map(|c| [c[0], c[1], c[2]]));
                std::fs::write(format!("{d}/{n}.ppm"), v).unwrap();
            };
            let t = std::time::Instant::now();
            ecrire(format!("planete-{nom}"), p.plan(1400, None));
            println!("plan : {:?}", t.elapsed());
            let c = (0..p.colonnes() * p.lignes()).map(|k| Cle { i: k % p.colonnes(), j: k / p.colonnes() }).filter(|c| c.j > p.lignes() / 4).find_map(|c| p.region(c, 180)).unwrap();
            for (k, cote) in [(1, 2048.0), (2, 512.0), (3, 128.0)] {
                let t = std::time::Instant::now();
                ecrire(format!("planete-{nom}-{k}"), p.peindre(c.0 as f32, c.1 as f32, cote, 600, None));
                println!("zoom {cote} : {:?}", t.elapsed());
            }
        }
    }

    #[test]
    fn une_geographie_qui_se_tient() {
        for (g, genre) in [(1, TypeMonde::Continents), (2, TypeMonde::Iles), (3, TypeMonde::Continents)] {
            let p = Planete::calculer(recette(g, genre));
            let mer = (0..L * H).filter(|i| p.alt[*i] <= 0.0).count() as f32 / (L * H) as f32;
            assert!((p.r.mer as f32 / 100.0 - mer).abs() < 0.15, "{mer}");
            // Un fleuve descend, et finit dans l'eau ou dans un autre fleuve.
            assert!(p.fleuves.len() > 20, "{}", p.fleuves.len());
            let mut montent = 0;
            for f in &p.fleuves {
                let (s, e) = (f.points[0], f.points[f.points.len() - 1]);
                montent += usize::from(p.altitude(s.0, s.1) < p.altitude(e.0, e.1) - 0.04);
                assert!(e.2 >= s.2 || p.altitude(e.0, e.1) < 0.12);
            }
            // Les altitudes lues entre deux cases sont adoucies : on tolère quelques exceptions.
            assert!(montent * 20 <= p.fleuves.len(), "{montent} sur {}", p.fleuves.len());
            // Il fait plus chaud à l'équateur qu'aux pôles.
            let t = |j: usize| (0..L).map(|i| p.temp[j * L + i]).sum::<f32>() / L as f32;
            assert!(t(H / 2) > t(H / 5) + 10.0 && t(H / 5) > t(4) + 8.0);
            // La carte se referme sans couture.
            let u = p.largeur() as f32;
            assert!((p.hauteur(0.5, 3000.0, 1.0) - p.hauteur(u + 0.5, 3000.0, 1.0)).abs() < 0.01);
            assert!((p.hauteur(u - 0.1, 3000.0, 1.0) - p.hauteur(0.1, 3000.0, 1.0)).abs() < 0.02);
            let n = (0..p.colonnes() * p.lignes()).filter(|k| p.region(Cle { i: k % p.colonnes(), j: k / p.colonnes() }, 180).is_some()).count();
            assert!(n > 150, "{n} régions");
            assert_eq!(p.alt, Planete::calculer(p.r).alt);
        }
    }

    #[test]
    fn le_temps_qu_il_fait() {
        let p = Planete::calculer(recette(5, TypeMonde::Continents));
        let (x, y) = (1000.0, 2200.0);
        assert!(p.degres(x, y, Saison::Ete, 15) > p.degres(x, y, Saison::Hiver, 15) + 8.0);
        assert!(p.degres(x, y, Saison::Ete, 15) > p.degres(x, y, Saison::Ete, 4) + 4.0);
        assert_eq!(p.saison(1000.0, 1), Saison::Printemps);
        assert_eq!(p.saison(7000.0, 1), Saison::Automne);
    }
}
