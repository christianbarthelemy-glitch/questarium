//! Le terrain d'une contrée : relief, mer, forêts, marais et rivières, calculés à partir
//! de la graine de la partie et de ses lieux. Rien n'est enregistré : la même contrée
//! donne toujours la même carte. L'écran ajoute les routes, les noms et le brouillard.
use crate::hasard::Alea;
use crate::monde::Monde;
use crate::theme::GenreLieu;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// La carte déborde un peu autour des lieux, placés de 0 à 100.
pub const BORD: f32 = 8.0;
const ETENDUE: f32 = 100.0 + 2.0 * BORD;
/// Côté de l'image, en points.
pub const TAILLE: usize = 420;
const MER: f32 = 0.30;
const COLLINE: f32 = 0.60;
const MONTAGNE: f32 = 0.70;
/// Grille de calcul des rivières.
const G: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Dessin {
    Montagne,
    Colline,
    Sapin,
    Feuillu,
    Roseaux,
    Bruyere,
    Vague,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Signe {
    pub x: f32,
    pub y: f32,
    pub dessin: Dessin,
    pub taille: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Terrain {
    /// Image carrée, quatre octets par point.
    #[serde(skip)]
    pub pixels: Vec<u8>,
    pub taille: usize,
    pub bord: f32,
    /// Du nord au sud : ce qui est devant recouvre ce qui est derrière.
    pub signes: Vec<Signe>,
    /// De la source à l'embouchure.
    pub rivieres: Vec<Vec<(f32, f32)>>,
}

struct Point {
    x: f32,
    y: f32,
    montagne: f32,
    foret: f32,
    marais: f32,
    landes: f32,
    plat: f32,
}

struct Champ {
    graine: u32,
    points: Vec<Point>,
    /// Bord occupé par la mer : 0 ouest, 1 est, 2 nord, 3 sud ; aucun pour une contrée intérieure.
    mer: Option<u8>,
}

fn hacher(x: i32, y: i32, g: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ g.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFF_FFFF) as f32 / 16_777_215.0
}
fn lisse(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn meler(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn bruit(x: f32, y: f32, g: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (tx, ty) = (lisse(x - ix), lisse(y - iy));
    let (ix, iy) = (ix as i32, iy as i32);
    meler(meler(hacher(ix, iy, g), hacher(ix + 1, iy, g), tx), meler(hacher(ix, iy + 1, g), hacher(ix + 1, iy + 1, g), tx), ty)
}
/// Bruit à plusieurs échelles, de 0 à 1.
fn relief(x: f32, y: f32, pas: f32, octaves: u32, g: u32) -> f32 {
    let (mut s, mut a, mut total, mut f) = (0.0, 1.0, 0.0, 1.0 / pas);
    for o in 0..octaves {
        s += a * bruit(x * f + 17.0 * o as f32, y * f - 9.0 * o as f32, g.wrapping_add(o * 101));
        total += a;
        a *= 0.5;
        f *= 2.03;
    }
    s / total
}

impl Champ {
    fn nouveau(m: &Monde, contree: usize, graine: u64) -> Champ {
        let mut a = Alea::new(graine ^ (contree as u64 + 1).wrapping_mul(0x51_7C_C1));
        let mut points = vec![];
        let mut frontiere_est = false;
        for l in m.lieux.iter().filter(|l| l.contree == contree) {
            let mut p = Point { x: l.x as f32, y: l.y as f32, montagne: 0.0, foret: 0.0, marais: 0.0, landes: 0.0, plat: 0.0 };
            match (l.genre, l.milieu.as_str()) {
                (GenreLieu::Frontiere, _) => frontiere_est = l.x > 50,
                (GenreLieu::Ville | GenreLieu::Village, _) => p.plat = 1.0,
                (_, "montagne") => p.montagne = 1.0,
                (_, "grotte") => p.montagne = 0.75,
                (_, "foret") => p.foret = 1.0,
                (_, "marais") => p.marais = 1.0,
                (_, "landes") => p.landes = 1.0,
                _ => p.montagne = 0.35,
            }
            points.push(p);
        }
        // Jamais de mer du côté du passage vers la contrée voisine.
        let cotes = if frontiere_est { [0, 2, 3] } else { [1, 2, 3] };
        let mer = a.pourcent(85).then(|| *a.choisir(&cotes));
        Champ { graine: a.suivant() as u32, points, mer }
    }

    /// Influence d'un lieu, de 1 sur place à 0 au loin.
    fn autour(&self, x: f32, y: f32, rayon: f32, valeur: impl Fn(&Point) -> f32) -> f32 {
        self.points.iter().map(|p| valeur(p) * (-((p.x - x).powi(2) + (p.y - y).powi(2)) / (rayon * rayon)).exp()).fold(0.0, f32::max)
    }

    fn hauteur(&self, x: f32, y: f32) -> f32 {
        let g = self.graine;
        // Des contours irréguliers, même autour des lieux.
        let (dx, dy) = (x + 9.0 * (relief(x, y, 16.0, 3, g ^ 5) - 0.5), y + 9.0 * (relief(x, y, 16.0, 3, g ^ 9) - 0.5));
        let mut h = 0.30 + 0.34 * relief(dx, dy, 34.0, 5, g);
        let massif = (self.autour(dx, dy, 13.0, |p| p.montagne)).max(lisse((relief(x, y, 45.0, 2, g ^ 77) - 0.62) * 5.0) * 0.9);
        let crete = 1.0 - (2.0 * relief(dx, dy, 13.0, 4, g ^ 33) - 1.0).abs() * 1.6;
        h += massif * (0.24 + 0.24 * crete.max(0.0));
        h = meler(h, 0.43 + 0.05 * (relief(x, y, 9.0, 3, g ^ 3) - 0.5), 0.9 * self.autour(x, y, 9.0, |p| p.plat));
        h = meler(h, 0.345 + 0.04 * (relief(x, y, 5.0, 2, g ^ 4) - 0.5), 0.9 * self.autour(dx, dy, 10.0, |p| p.marais));
        if let Some(cote) = self.mer {
            let d = match cote {
                0 => x,
                1 => 100.0 - x,
                2 => y,
                _ => 100.0 - y,
            } + BORD;
            let rivage = 13.0 + 16.0 * (relief(x, y, 26.0, 4, g ^ 21) - 0.35);
            h -= 0.42 * lisse((rivage - d) / 12.0 + 0.5);
        }
        // Aucun lieu n'a les pieds dans l'eau.
        let terre = lisse(self.autour(dx, dy, 7.0, |_| 1.0) * 1.7);
        meler(h, h.max(0.36), terre)
    }

    fn foret(&self, x: f32, y: f32) -> f32 {
        let g = self.graine ^ 0xF0;
        relief(x, y, 19.0, 4, g) + 0.55 * self.autour(x, y, 12.0, |p| p.foret) - 0.45 * self.autour(x, y, 9.0, |p| p.plat.max(p.landes).max(p.marais))
    }
}

pub fn terrain(m: &Monde, contree: usize, graine: u64) -> Terrain {
    let c = Champ::nouveau(m, contree, graine);
    let ici = |i: usize| (i as f32 + 0.5) / TAILLE as f32 * ETENDUE - BORD;
    let hauteurs: Vec<f32> = (0..TAILLE * TAILLE).map(|i| c.hauteur(ici(i % TAILLE), ici(i / TAILLE))).collect();
    let rivieres = rivieres(&c);
    Terrain { pixels: peindre(&c, &hauteurs), taille: TAILLE, bord: BORD, signes: semer(&c, m, contree, &rivieres), rivieres }
}

fn peindre(c: &Champ, h: &[f32]) -> Vec<u8> {
    let couleur = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] { std::array::from_fn(|i| meler(a[i], b[i], lisse(t))) };
    let mut pixels = Vec::with_capacity(TAILLE * TAILLE * 4);
    for j in 0..TAILLE {
        for i in 0..TAILLE {
            let (x, y) = ((i as f32 + 0.5) / TAILLE as f32 * ETENDUE - BORD, (j as f32 + 0.5) / TAILLE as f32 * ETENDUE - BORD);
            let v = h[j * TAILLE + i];
            let (fx, fy) = (x + 12.0 * (relief(x, y, 9.0, 3, c.graine ^ 5) - 0.5), y + 12.0 * (relief(x, y, 9.0, 3, c.graine ^ 9) - 0.5));
            let grain = 0.965 + 0.07 * hacher(i as i32, j as i32, c.graine);
            let mut k = if v < MER {
                let fond = couleur([122.0, 172.0, 184.0], [70.0, 124.0, 154.0], (MER - v) / 0.22);
                // Lisérés clairs le long du rivage, comme sur les cartes gravées.
                let d = (MER - v) * 60.0;
                let trait_ = if d < 4.0 { 0.16 * (1.0 - d / 4.0) * (0.5 + 0.5 * (d * 4.2).cos()) } else { 0.0 };
                couleur(fond, [240.0, 246.0, 240.0], trait_ * 2.0)
            } else {
                let mut t = couleur([226.0, 212.0, 166.0], [190.0, 199.0, 140.0], (v - MER) / 0.045);
                t = couleur(t, [205.0, 188.0, 136.0], (v - 0.50) / 0.12);
                t = couleur(t, [170.0, 152.0, 130.0], (v - 0.62) / 0.12);
                t = couleur(t, [243.0, 243.0, 240.0], (v - 0.84) / 0.08);
                let bois = ((c.foret(x, y) - 0.5) / 0.14).clamp(0.0, 1.0) * (1.0 - lisse((v - 0.62) / 0.1));
                t = couleur(t, [120.0, 146.0, 92.0], bois * 0.85);
                t = couleur(t, [137.0, 154.0, 122.0], c.autour(fx, fy, 10.0, |p| p.marais));
                couleur(t, [178.0, 158.0, 146.0], 0.75 * c.autour(fx, fy, 11.0, |p| p.landes))
            };
            // La lumière vient du nord-ouest.
            let voisin = |a: usize, b: usize| h[b.min(TAILLE - 1) * TAILLE + a.min(TAILLE - 1)].max(MER);
            let pente = (voisin(i + 1, j) - voisin(i.saturating_sub(1), j)) + (voisin(i, j + 1) - voisin(i, j.saturating_sub(1)));
            let ombre = if v < MER { 1.0 } else { (1.0 - 9.0 * -pente).clamp(0.62, 1.22) };
            for q in &mut k {
                *q = (*q * grain * ombre).clamp(0.0, 255.0);
            }
            pixels.extend([k[0] as u8, k[1] as u8, k[2] as u8, 255]);
        }
    }
    pixels
}

/// Des hauteurs jusqu'à la mer ou au bord de la carte, par le chemin qui monte le moins.
fn rivieres(c: &Champ) -> Vec<Vec<(f32, f32)>> {
    let ici = |i: usize| (i as f32 + 0.5) / G as f32 * ETENDUE - BORD;
    let h: Vec<f32> = (0..G * G).map(|i| c.hauteur(ici(i % G), ici(i / G))).collect();
    let mut sources: Vec<usize> = (0..G * G).filter(|i| (8..G - 8).contains(&(i % G)) && (8..G - 8).contains(&(i / G)) && h[*i] > COLLINE).collect();
    sources.sort_by(|a, b| h[*b].total_cmp(&h[*a]));
    let mut choisies: Vec<usize> = vec![];
    for s in sources {
        let loin = choisies.iter().all(|o| (s % G).abs_diff(o % G) + (s / G).abs_diff(o / G) > G * 2 / 5);
        if loin && c.autour(ici(s % G), ici(s / G), 5.0, |_| 1.0) < 0.4 {
            choisies.push(s);
        }
        if choisies.len() == 3 {
            break;
        }
    }
    let mut v: Vec<Vec<(f32, f32)>> = vec![];
    let mut mouille = vec![false; G * G];
    for s in choisies {
        let mut cout = vec![u32::MAX; G * G];
        let mut avant = vec![usize::MAX; G * G];
        let mut tas = BinaryHeap::from([Reverse((0u32, s))]);
        cout[s] = 0;
        let mut fin = None;
        while let Some(Reverse((k, i))) = tas.pop() {
            if k > cout[i] {
                continue;
            }
            let (x, y) = (i % G, i / G);
            if h[i] < MER || mouille[i] || x == 0 || y == 0 || x == G - 1 || y == G - 1 {
                fin = Some(i);
                break;
            }
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let j = (y as i32 + dy) as usize * G + (x as i32 + dx) as usize;
                let pas = if dx != 0 && dy != 0 { 1.4 } else { 1.0 };
                let monte = (h[j] - h[i]).max(0.0) * 900.0;
                let pres = 40.0 * c.autour(ici(j % G), ici(j / G), 4.0, |_| 1.0);
                let k2 = k + ((4.0 + 14.0 * hacher(j as i32, 7, c.graine) + 26.0 * h[j]) * pas + monte + pres) as u32;
                if k2 < cout[j] {
                    cout[j] = k2;
                    avant[j] = i;
                    tas.push(Reverse((k2, j)));
                }
            }
        }
        let Some(mut i) = fin else { continue };
        let mut chemin = vec![];
        while i != usize::MAX {
            mouille[i] = true;
            chemin.push((ici(i % G), ici(i / G)));
            i = avant[i];
        }
        chemin.reverse();
        if chemin.len() < 12 {
            continue;
        }
        // Un tracé souple : on coupe deux fois les angles.
        for _ in 0..2 {
            let mut doux = vec![chemin[0]];
            for w in chemin.windows(2) {
                let (a, b) = (w[0], w[1]);
                doux.push((a.0 * 0.75 + b.0 * 0.25, a.1 * 0.75 + b.1 * 0.25));
                doux.push((a.0 * 0.25 + b.0 * 0.75, a.1 * 0.25 + b.1 * 0.75));
            }
            doux.push(*chemin.last().unwrap());
            chemin = doux.into_iter().step_by(2).collect();
        }
        v.push(chemin);
    }
    v
}

fn distance_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(0.001)).clamp(0.0, 1.0);
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}

/// Sème les petits dessins : montagnes, arbres, roseaux…
fn semer(c: &Champ, m: &Monde, contree: usize, rivieres: &[Vec<(f32, f32)>]) -> Vec<Signe> {
    let pos = |i: usize| (m.lieux[i].x as f32, m.lieux[i].y as f32);
    let routes: Vec<_> = m.routes.iter().filter(|r| m.lieux[r.a].contree == contree && m.lieux[r.b].contree == contree).map(|r| (pos(r.a), pos(r.b))).collect();
    let mut v: Vec<Signe> = vec![];
    let libre = |x: f32, y: f32, marge: f32| {
        c.points.iter().all(|p| (p.x - x).abs() > 4.5 + marge || !(-4.5..9.5).contains(&(y - p.y)))
            && routes.iter().all(|(a, b)| distance_segment((x, y), *a, *b) > 1.2 + marge)
            && rivieres.iter().all(|r| r.iter().all(|q| (q.0 - x).powi(2) + (q.1 - y).powi(2) > (1.4 + marge).powi(2)))
    };
    let mut passe = |pas: f32, sel: u32, choisir: &dyn Fn(f32, f32, f32, f32) -> Option<(Dessin, f32, f32)>| {
        let n = (ETENDUE / pas) as i32;
        for j in 0..n {
            for i in 0..n {
                let (a, b, d) = (hacher(i, j, sel ^ c.graine), hacher(i, j, sel ^ c.graine ^ 0xAB), hacher(i, j, sel ^ c.graine ^ 0xCD));
                let x = (i as f32 + 0.5 * (j % 2) as f32 + 0.25 + 0.5 * a) * pas - BORD;
                let y = (j as f32 + 0.25 + 0.5 * b) * pas - BORD;
                let h = c.hauteur(x, y);
                if let Some((dessin, taille, marge)) = choisir(x, y, h, d)
                    && libre(x, y, marge)
                {
                    v.push(Signe { x, y, dessin, taille });
                }
            }
        }
    };
    passe(5.4, 1, &|_, _, h, d| {
        if h > MONTAGNE {
            Some((Dessin::Montagne, 0.85 + (h - MONTAGNE) * 2.2 + 0.25 * d, 1.6))
        } else if h > COLLINE && d < 0.75 {
            Some((Dessin::Colline, 0.8 + 0.4 * d, 1.0))
        } else {
            None
        }
    });
    passe(2.7, 2, &|x, y, h, d| {
        let f = c.foret(x, y);
        let marais = c.autour(x, y, 9.0, |p| p.marais);
        if h < MER + 0.02 {
            None
        } else if marais > 0.35 {
            (d < 0.45).then_some((Dessin::Roseaux, 0.8 + 0.4 * d, 0.0))
        } else if c.autour(x, y, 10.0, |p| p.landes) > 0.35 {
            (d < 0.4).then_some((Dessin::Bruyere, 0.8 + 0.5 * d, 0.0))
        } else if f > 0.6 && h < COLLINE + 0.03 {
            Some((if h > 0.5 || d < 0.25 { Dessin::Sapin } else { Dessin::Feuillu }, 0.8 + 0.45 * d, 0.3))
        } else {
            (f > 0.45 && h < COLLINE && d < 0.07).then_some((Dessin::Feuillu, 0.8, 0.3))
        }
    });
    passe(9.0, 3, &|_, _, h, d| (h < MER - 0.07 && d < 0.6).then_some((Dessin::Vague, 0.8 + 0.4 * d, 0.0)));
    v.sort_by(|a, b| a.y.total_cmp(&b.y));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    #[test]
    fn lieux_au_sec_et_carte_stable() {
        let t = Theme::trouver("medieval-fantastique").unwrap();
        for g in 0..25 {
            let mut m = Monde::default();
            let mut a = Alea::new(g);
            m.ajouter_contree(&t, &t.races, &mut a);
            m.ajouter_contree(&t, &t.races, &mut a);
            for contree in 0..2 {
                let c = Champ::nouveau(&m, contree, g);
                for l in m.lieux.iter().filter(|l| l.contree == contree) {
                    assert!(c.hauteur(l.x as f32, l.y as f32) > MER, "graine {g} : {}", l.nom);
                }
            }
        }
        let mut m = Monde::default();
        m.ajouter_contree(&t, &t.races, &mut Alea::new(4));
        let (a, b) = (terrain(&m, 0, 4), terrain(&m, 0, 4));
        assert_eq!(a.pixels, b.pixels);
        assert_eq!(a.pixels.len(), TAILLE * TAILLE * 4);
        assert!(!a.signes.is_empty());
    }
}
