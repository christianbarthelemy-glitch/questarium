//! Le pays en trois dimensions, à hauteur d'homme. Tout vient de la même planète que les cartes :
//! mêmes montagnes, mêmes fleuves, mêmes forêts, mêmes routes, avec les détails que l'on ne voit
//! qu'en y marchant.
//!
//! Les mesures sont en mètres depuis le coin nord-ouest de la région : x vers l'est, z vers le sud.
use crate::partie::Partie;
use crate::planete::{MER, Nature, Planete, RIVE, Saison, climat, hacher, lisse, meler, par_lignes, segment};
use crate::theme::GenreLieu;
use std::collections::HashMap;
use std::sync::Arc;

/// Mètres parcourus dans le paysage pour une unité de la carte. Le pays est resserré : une heure de
/// marche dans l'histoire se fait en moins d'une minute.
pub const ECHELLE: f32 = 40.0;
/// Ce que l'on parcourt en une heure, comme sur les routes (sept unités).
pub const METRES_PAR_HEURE: f32 = 7.0 * ECHELLE;
/// Autour d'un lieu, le sol est aplani et rien ne pousse.
const PLACE: f32 = 62.0;
const MAILLE: f32 = 256.0;

type P2 = (f32, f32);

struct Cours {
    a: P2,
    b: P2,
    /// Niveau de l'eau et demi-largeur à chaque bout.
    niveaux: P2,
    larges: P2,
}
struct Place {
    x: f32,
    z: f32,
    sol: f32,
    genre: GenreLieu,
    donjon: bool,
    milieu: String,
}

pub struct Paysage {
    p: Arc<Planete>,
    /// Coin nord-ouest de la région, sur la planète.
    o: P2,
    pub etendue: f32,
    g: u32,
    cours: Vec<Cours>,
    index: HashMap<(i32, i32), Vec<u32>>,
    routes: Vec<(P2, P2)>,
    index_routes: HashMap<(i32, i32), Vec<u32>>,
    places: HashMap<usize, Place>,
    lacs: HashMap<(i32, i32), f32>,
    /// Ce que la saison ajoute à la température moyenne.
    ete: f32,
    saison: Saison,
}

/// Le sol en un point.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sol {
    pub z: f32,
    /// Niveau de l'eau la plus proche : elle se voit là où elle dépasse le sol.
    pub eau: f32,
    /// De 0 à 1 sur un chemin.
    pub chemin: f32,
    /// Hauteur du noyau, pour le climat.
    h: f32,
    /// De 0 à 1 sur la place d'un lieu.
    place: f32,
    /// Distance au bord de l'eau douce, négative dedans.
    rive: f32,
}

fn metres(h: f32) -> f32 {
    let t = h - MER;
    if t < 0.0 {
        // Une plage, un haut-fond, puis le large.
        return -(-t * 130.0 + (-t * 14.0).powi(2) * 5.0).min(70.0);
    }
    340.0 * t + 1500.0 * (t - 0.15).max(0.0).powf(1.25)
}
fn cle(x: f32, z: f32) -> (i32, i32) {
    ((x / MAILLE).floor() as i32, (z / MAILLE).floor() as i32)
}
fn ranger(index: &mut HashMap<(i32, i32), Vec<u32>>, n: usize, a: P2, b: P2, marge: f32) {
    let (d, f) = (cle(a.0.min(b.0) - marge, a.1.min(b.1) - marge), cle(a.0.max(b.0) + marge, a.1.max(b.1) + marge));
    for j in d.1..=f.1 {
        for i in d.0..=f.0 {
            index.entry((i, j)).or_default().push(n as u32);
        }
    }
}
/// Où l'on tombe sur un segment (de 0 à 1), et à quelle distance.
fn projeter(p: P2, a: P2, b: P2) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(0.001)).clamp(0.0, 1.0);
    (t, (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy))
}

/// Bruit simple, de −0,5 à 0,5, en mètres.
fn grain(x: f32, z: f32, pas: f32, g: u32) -> f32 {
    let (x, z) = (x / pas, z / pas);
    let (i, j) = (x.floor(), z.floor());
    let (tx, tz) = (lisse(x - i), lisse(z - j));
    let (i, j) = (i as i32, j as i32);
    meler(meler(hacher(i, j, g), hacher(i + 1, j, g), tx), meler(hacher(i, j + 1, g), hacher(i + 1, j + 1, g), tx), tz) - 0.5
}

impl Paysage {
    /// La région où se trouve le groupe ; rien pour une aventure sans planète.
    pub fn de(partie: &Partie) -> Option<Paysage> {
        let p = partie.planete()?;
        let c = partie.monde.lieux[partie.lieu].contree;
        let k = &partie.monde.contrees[c];
        k.region?;
        let etendue = k.etendue as f32 * ECHELLE;
        let milieu = (k.origine.1 + k.etendue / 2) as f32;
        let saison = p.saison(milieu, partie.jour());
        let mut s = Paysage {
            g: p.r.graine as u32 ^ 0x3D3D,
            o: (k.origine.0 as f32, k.origine.1 as f32),
            etendue,
            cours: vec![],
            index: HashMap::new(),
            routes: vec![],
            index_routes: HashMap::new(),
            places: HashMap::new(),
            lacs: HashMap::new(),
            ete: [0.0, 1.0, 0.0, -1.0][saison as usize] * (2.0 + 16.0 * p.latitude(milieu).abs() / 90.0),
            saison,
            p,
        };
        s.remplir_les_lacs(k.etendue as f32);
        s.couler(k.etendue as f32);
        for (i, l) in partie.monde.lieux.iter().enumerate().filter(|(_, l)| l.contree == c) {
            let (x, z) = (l.x as f32 * ECHELLE, l.y as f32 * ECHELLE);
            // Sur la carte, un village peut toucher la rivière ; ici, il s'installe juste à côté.
            let bon = |x: f32, z: f32| { let q = s.sol(x, z); q.rive > 58.0 && q.z > 1.5 };
            let (x, z) = (0..120).map(|k| { let (r, a) = (k as f32 * 2.6, k as f32 * 2.4); (x + r * a.cos(), z + r * a.sin()) }).find(|q| bon(q.0, q.1)).unwrap_or((x, z));
            let (sol, rive) = { let q = s.sol(x, z); (q.z, q.eau) };
            s.places.insert(i, Place { x, z, sol: sol.max(rive + 1.6).max(1.8), genre: l.genre, donjon: l.donjon.is_some(), milieu: l.milieu.clone() });
        }
        for r in partie.monde.routes.iter().filter(|r| partie.monde.lieux[r.a].contree == c && partie.monde.lieux[r.b].contree == c) {
            s.tracer(r.a, r.b);
        }
        Some(s)
    }

    pub fn place(&self, lieu: usize) -> Option<(f32, f32)> {
        self.places.get(&lieu).map(|p| (p.x, p.z))
    }
    fn sur_planete(&self, x: f32, z: f32) -> P2 {
        (self.o.0 + x / ECHELLE, self.o.1 + z / ECHELLE)
    }

    /// Chaque lac a un seul niveau, celui de ses rives les plus basses.
    fn remplir_les_lacs(&mut self, etendue: f32) {
        let u = self.p.r.unite as f32;
        let c = |v: f32| (v / u).floor() as i32;
        let (i0, j0, i1, j1) = (c(self.o.0) - 3, c(self.o.1) - 3, c(self.o.0 + etendue) + 3, c(self.o.1 + etendue) + 3);
        for j in j0..=j1 {
            for i in i0..=i1 {
                if !self.p.case_de_lac(i, j) || self.lacs.contains_key(&(i, j)) {
                    continue;
                }
                let (mut tas, mut vues) = (vec![(i, j)], vec![(i, j)]);
                while let Some((a, b)) = tas.pop() {
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                        let q = (a + dx, b + dy);
                        if vues.len() < 400 && self.p.case_de_lac(q.0, q.1) && !vues.contains(&q) {
                            vues.push(q);
                            tas.push(q);
                        }
                    }
                }
                let mut rives: Vec<f32> = vec![];
                for q in &vues {
                    for k in 0..25 {
                        let (x, y) = ((q.0 as f32 + (k % 5) as f32 / 2.5 - 0.3) * u, (q.1 as f32 + (k / 5) as f32 / 2.5 - 0.3) * u);
                        if (RIVE - 0.06..RIVE + 0.10).contains(&self.p.lac_ici(x, y)) {
                            rives.push(metres(self.p.hauteur(x, y, 0.1)));
                        }
                    }
                }
                rives.sort_by(f32::total_cmp);
                let niveau = rives.get(rives.len() / 5).copied().unwrap_or(4.0).max(1.0);
                vues.into_iter().for_each(|q| { self.lacs.insert(q, niveau); });
            }
        }
    }
    /// Force du lac ici, et son niveau.
    fn lac(&self, u: P2) -> Option<(f32, f32)> {
        if self.lacs.is_empty() {
            return None;
        }
        let f = self.p.lac_ici(u.0, u.1);
        if f < 0.12 {
            return None;
        }
        let q = self.p.r.unite as f32;
        let (x, y) = (u.0 / q - 0.5, u.1 / q - 0.5);
        let (i, j) = (x.round() as i32, y.round() as i32);
        let mut mieux = (f32::MAX, None);
        for b in -2..=2 {
            for a in -2..=2 {
                if let Some(n) = self.lacs.get(&(i + a, j + b)) {
                    let d = ((i + a) as f32 - x).hypot((j + b) as f32 - y);
                    if d < mieux.0 {
                        mieux = (d, Some(*n));
                    }
                }
            }
        }
        mieux.1.map(|n| (f, n))
    }

    /// Les vraies montagnes : des crêtes et des vallées là où la carte monte.
    fn cretes(&self, x: f32, z: f32, h: f32) -> f32 {
        let mont = lisse((h - MER - 0.15) / 0.24);
        if mont <= 0.0 {
            return 0.0;
        }
        let arete = |pas: f32, g: u32| { let v = 1.0 - (2.0 * grain(x + 0.31 * z, z - 0.31 * x, pas, self.g ^ g)).abs(); v * v };
        let (a, b) = (arete(1650.0, 61), arete(610.0, 62));
        mont * (a * (430.0 + 190.0 * b) + 90.0 * b + 46.0 * arete(210.0, 63) * a)
    }

    /// Le sol avant que les fleuves ne le creusent : hauteur du noyau, mètres, niveau d'un lac.
    fn brut(&self, x: f32, z: f32, fin: f32) -> (f32, f32, Option<(f32, f32)>) {
        let u = self.sur_planete(x, z);
        let h = self.p.hauteur(u.0, u.1, fin);
        let mut s = metres(h);
        let raide = lisse((h - MER - 0.16) * 4.0);
        // Ce que l'on ne voit qu'en marchant : des buttes, des creux, de la rocaille.
        let doux = lisse((h - MER) * 30.0);
        // Ici une plaine, là des collines et des vallons ; la carte, elle, n'en montre que l'ombre.
        let vallonne = lisse(grain(x, z, 2300.0, self.g ^ 51) * 1.9 + 0.55 + 2.0 * (h - MER - 0.10));
        s += doux * vallonne * ((grain(x, z, 640.0, self.g ^ 52) + 0.32) * 92.0 + grain(x, z, 230.0, self.g ^ 53) * 30.0);
        s += doux * (grain(x, z, 71.0, self.g ^ 1) * (3.5 + 26.0 * raide) + grain(x, z, 23.0, self.g ^ 2) * (1.1 + 9.0 * raide) + grain(x, z, 7.3, self.g ^ 3) * (0.25 + 1.6 * raide));
        s += self.cretes(x, z, h);
        let lac = self.lac(u);
        if let Some((f, n)) = lac {
            let bord = lisse((f - 0.16) / (RIVE - 0.16));
            s = meler(s.max(n - 6.0), n + 0.9, bord);
            s -= ((f - RIVE).max(0.0) * 40.0).min(14.0) + 0.9 * lisse((f - RIVE) * 30.0);
        }
        (h, s, lac)
    }

    /// Le niveau des fleuves : il descend toujours de la source à la mer.
    fn couler(&mut self, etendue: f32) {
        let tous = self.p.fleuves_de(self.o.0 - 30.0, self.o.1 - 30.0, etendue + 60.0);
        let mut connus: HashMap<usize, Vec<f32>> = HashMap::new();
        let large = self.p.largeur() as f32;
        let mut numeros: Vec<usize> = tous.iter().map(|t| t.0).collect();
        numeros.sort();
        numeros.dedup();
        for f in &numeros {
            self.niveaux(*f, &mut connus, 0);
        }
        for (f, n) in tous {
            let p = self.p.clone();
            let (a, b) = (p.fleuves[f].points[n - 1], p.fleuves[f].points[n]);
            let k = ((self.o.0 + etendue / 2.0 - b.0) / large).round() * large;
            let ici = |q: (f32, f32, f32)| ((q.0 + k - self.o.0) * ECHELLE, (q.1 - self.o.1) * ECHELLE);
            let demi = |q: f32| (6.5 * q.powf(0.40)).min(70.0);
            let l = &connus[&f];
            let c = Cours { a: ici(a), b: ici(b), niveaux: (l[n - 1], l[n]), larges: (demi(a.2), demi(b.2)) };
            if c.b.0.hypot(c.b.1) > 1e6 {
                continue;
            }
            ranger(&mut self.index, self.cours.len(), c.a, c.b, 330.0);
            self.cours.push(c);
        }
    }
    fn niveaux(&self, f: usize, connus: &mut HashMap<usize, Vec<f32>>, tour: u32) {
        if connus.contains_key(&f) {
            return;
        }
        let pts = &self.p.fleuves[f].points;
        let fin = pts[pts.len() - 1];
        // Un affluent arrive au niveau du fleuve qu'il rejoint.
        let mut base = 0.0;
        let rejoint = self.p.fleuves_de(fin.0, fin.1, 0.0).into_iter().filter(|(g, _)| *g < f).map(|(g, n)| {
            let q = &self.p.fleuves[g].points;
            let (t, d) = projeter((fin.0, fin.1), (q[n - 1].0, q[n - 1].1), (q[n].0, q[n].1));
            (d, g, n, t)
        }).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, g, n, t)) = rejoint.filter(|r| r.0 < 30.0 && tour < 40) {
            self.niveaux(g, connus, tour + 1);
            base = meler(connus[&g][n - 1], connus[&g][n], t);
        }
        let hauteur = |x: f32, y: f32| {
            let (_, s, lac) = self.brut((x - self.o.0) * ECHELLE, (y - self.o.1) * ECHELLE, 1.0);
            lac.filter(|l| l.0 > RIVE).map_or(s, |l| l.1)
        };
        let sol: Vec<f32> = pts.iter().map(|q| hauteur(q.0, q.1)).collect();
        // Entre deux points, le fleuve passe aussi par les creux : il coule au plus bas de ce qu'il traverse.
        let creux: Vec<f32> = pts.windows(2).map(|w| (1..5).map(|k| { let t = k as f32 / 5.0; hauteur(meler(w[0].0, w[1].0, t), meler(w[0].1, w[1].1, t)) }).fold(f32::MAX, f32::min)).collect();
        let mut bas: Vec<f32> = (0..sol.len()).map(|k| sol[k].min(if k > 0 { creux[k - 1] } else { f32::MAX }).min(creux.get(k).copied().unwrap_or(f32::MAX))).collect();
        for k in 1..bas.len() {
            bas[k] = bas[k].min(bas[k - 1]);
        }
        let mut haut = sol;
        let n = haut.len();
        haut[n - 1] = base;
        for k in (0..n - 1).rev() {
            haut[k] = haut[k].max(haut[k + 1]);
        }
        let l: Vec<f32> = (0..n).map(|k| if bas[k] <= 0.0 { base } else { (0.96 * bas[k] + 0.04 * haut[k] - 0.8).max(base) }).collect();
        // La moyenne peut remonter d'un rien au bord d'une baie : on repasse.
        let mut l = l;
        for k in 1..n {
            l[k] = l[k].min(l[k - 1]);
        }
        connus.insert(f, l);
    }

    /// Un chemin serpente un peu, et passe les cours d'eau à gué.
    fn tracer(&mut self, a: usize, b: usize) {
        let (Some(p), Some(q)) = (self.place(a), self.place(b)) else { return };
        let d = (q.0 - p.0).hypot(q.1 - p.1).max(1.0);
        let n = (d / 45.0).ceil() as usize;
        let (ux, uz) = ((q.0 - p.0) / d, (q.1 - p.1) / d);
        let ecart = |k: usize| {
            let t = k as f32 / n as f32;
            let m = (t * std::f32::consts::PI).sin() * d.min(900.0) * 0.16;
            let (x, z) = (p.0 + ux * t * d, p.1 + uz * t * d);
            let v = m * (grain(x, z, 420.0, self.g ^ 7) + 0.5 * grain(x, z, 160.0, self.g ^ 8));
            (x - uz * v, z + ux * v)
        };
        let pts: Vec<P2> = (0..=n).map(ecart).collect();
        for w in pts.windows(2) {
            ranger(&mut self.index_routes, self.routes.len(), w[0], w[1], 262.0);
            self.routes.push((w[0], w[1]));
        }
    }

    pub fn sol(&self, x: f32, z: f32) -> Sol {
        self.sol_fin(x, z, 2.0)
    }
    /// `pas` : distance entre les points que l'on regarde.
    fn sol_fin(&self, x: f32, z: f32, pas: f32) -> Sol {
        let (h, mut s, lac) = self.brut(x, z, 0.05);
        let (mut eau, mut rive) = (0.0f32, 999.0f32);
        if let Some((f, n)) = lac {
            if f > RIVE - 0.14 {
                eau = n;
            }
            rive = (RIVE - f) * 400.0;
        }
        let mut place = 0.0f32;
        for p in self.places.values() {
            let d = (p.x - x).hypot(p.z - z);
            if d < PLACE * 2.6 {
                let k = 1.0 - lisse((d - PLACE * 0.8) / (PLACE * 1.8));
                s = meler(s, p.sol + grain(x, z, 19.0, self.g ^ 4) * 0.6, k);
                place = place.max(1.0 - lisse((d - PLACE * 0.55) / (PLACE * 0.4)));
            }
        }
        let chemin = self.index_routes.get(&cle(x, z)).map_or(999.0, |v| v.iter().map(|k| { let (a, b) = self.routes[*k as usize]; segment((x, z), a, b) }).fold(999.0, f32::min));
        // Un chemin passe par les cols, pas par les sommets.
        if chemin < 260.0 && lac.is_none() {
            s -= 0.72 * self.cretes(x, z, h) * (1.0 - lisse(chemin / 260.0)) * (1.0 - place);
        }
        // Le fleuve creuse sa vallée.
        let mut proche: Option<(f32, f32, f32)> = None;
        for k in self.index.get(&cle(x, z)).into_iter().flatten() {
            let c = &self.cours[*k as usize];
            let (t, d) = projeter((x, z), c.a, c.b);
            let bord = d - meler(c.larges.0, c.larges.1, t) * (1.0 + 0.5 * grain(x, z, 37.0, self.g ^ 5));
            if proche.is_none_or(|q| bord < q.0) {
                proche = Some((bord, meler(c.niveaux.0, c.niveaux.1, t), meler(c.larges.0, c.larges.1, t)));
            }
        }
        if let Some((bord, n, demi)) = proche {
            let noye = lac.is_some_and(|l| l.0 > RIVE);
            // Près d'un lac, le fleuve descend avec ses rives jusqu'à lui.
            let n = lac.map_or(n, |(f, l)| meler(n, n.min(l), lisse((f - 0.16) / (RIVE - 0.16))));
            let vallee = (42.0 + 2.3 * (s - n).abs()).min(325.0);
            if bord < vallee && !noye {
                // Un fleuve ne dresse pas de digue au milieu d'une baie.
                let voulu = if s < -0.5 { s } else { n + 1.1 };
                s = meler(voulu, s, lisse(bord / vallee));
                if bord < 0.0 {
                    let fond = (1.0 + 0.07 * demi) * (1.0 - (1.0 + bord / demi).clamp(0.0, 1.0).powi(2));
                    s -= 1.1 * lisse(-bord / 3.0) + fond;
                }
            }
            if bord < 12f32.max(1.7 * pas) && !noye {
                eau = eau.max(n);
            }
            rive = rive.min(bord);
        }
        let chemin = 1.0 - lisse((chemin - 1.3) / 1.6);
        // Le gué : des pierres juste sous la surface.
        if chemin > 0.0 && s < eau - 0.35 && eau > 0.05 {
            s = meler(s, eau - 0.3, chemin);
        }
        Sol { z: s, eau, chemin, h, place, rive }
    }

    fn climat(&self, x: f32, z: f32, s: &Sol) -> (f32, f32, Nature) {
        let u = self.sur_planete(x, z);
        let t = self.p.temperature(u.0, u.1) + 3.0 * grain(x, z, 900.0, self.g ^ 11) - (s.h - 0.5).max(0.0) * 26.0 - (s.z - metres(s.h)).max(0.0) * 0.024;
        let p = self.p.pluies(u.0, u.1) + 0.14 * grain(x, z, 640.0, self.g ^ 12) + 0.08 * grain(x, z, 210.0, self.g ^ 13);
        (t, p, climat(t, p, s.h))
    }

    /// Une couleur de peinture : franche, un peu chaude, qui passe d'un climat à l'autre.
    fn couleur(&self, x: f32, z: f32, s: &Sol, pente: f32, pas: f32) -> [f32; 3] {
        let (t, p, nature) = self.climat(x, z, s);
        type T = [f32; 3];
        let m = |a: T, b: T, k: f32| -> T { let k = lisse(k); std::array::from_fn(|i| meler(a[i], b[i], k)) };
        const SABLE: T = [0.72, 0.61, 0.43];
        const PAILLE: T = [0.76, 0.68, 0.36];
        const HERBE: T = [0.45, 0.58, 0.24];
        const SOUS_BOIS: T = [0.28, 0.42, 0.18];
        const JUNGLE: T = [0.16, 0.40, 0.16];
        const MOUSSE: T = [0.49, 0.50, 0.34];
        const ROCHE: T = [0.50, 0.46, 0.43];
        const NEIGE: T = [0.93, 0.95, 0.99];
        let mut c = m(SABLE, PAILLE, (p - 0.10) / 0.14);
        c = m(c, HERBE, (p - 0.24) / 0.14);
        c = m(c, m(SOUS_BOIS, JUNGLE, (t - 17.0) / 7.0), (p - 0.42) / 0.16);
        c = m(c, MOUSSE, (4.0 - t) / 8.0);
        // L'automne dore les herbes, l'hiver les éteint, le printemps les ravive.
        let la = (self.p.latitude(self.o.1).abs() / 45.0).min(1.0) * lisse((p - 0.2) * 5.0);
        c = match self.saison {
            Saison::Automne => m(c, [0.66, 0.49, 0.22], 0.42 * la),
            Saison::Hiver => m(c, [0.52, 0.47, 0.36], 0.55 * la),
            Saison::Printemps => m(c, [0.48, 0.68, 0.26], 0.30 * la),
            Saison::Ete => c,
        };
        // Des taches de ton, comme des coups de pinceau larges.
        let ton = 1.0 + 0.22 * grain(x, z, 46.0, self.g ^ 21) + 0.16 * grain(x, z, 13.0, self.g ^ 22);
        c = c.map(|v| v * ton);
        // De loin, une forêt est une masse sombre.
        if pas > 12.0 {
            let (d, _) = boise(nature);
            c = m(c, [0.17, 0.29, 0.15], d * 0.75 * lisse((pas - 12.0) / 20.0) + 0.0);
        }
        let roche = lisse((pente - 0.55) / 0.35).max(lisse((s.h - 0.69) / 0.08));
        c = m(c, ROCHE.map(|v| v * (1.0 + 0.3 * grain(x, z, 9.0, self.g ^ 23))), roche);
        if s.rive < 7.0 && pente < 0.6 {
            c = m(c, [0.55, 0.47, 0.34], (7.0 - s.rive) / 9.0);
        }
        if s.z < 3.2 && s.rive > 20.0 {
            c = m(c, SABLE, (3.2 - s.z) / 1.6);
        }
        c = m(c, [0.60, 0.48, 0.32], (s.chemin * 0.9).max(0.55 * s.place));
        // La neige, plus bas en hiver, et jamais sur les parois.
        let froid = -0.5 - (t + self.ete);
        m(c, NEIGE, froid / 4.0 * (1.0 - lisse((pente - 0.75) / 0.5)))
    }

    /// Un carré de pays. Une suite de nombres prête à dessiner :
    /// `n`, le nombre de sommets, puis positions (3), normales (3), couleurs (4), et la hauteur
    /// d'eau de chaque point de la grille (1). La grille a `n` + 1 points de côté ; le tour est
    /// doublé d'une jupe qui cache les raccords. Puis la surface de l'eau : nombre d'indices, et s'il
    /// y en a, la profondeur et la pente de chaque point (2), et les indices.
    pub fn carre(&self, x0: f32, z0: f32, cote: f32, n: usize) -> Vec<u8> {
        let n = n.clamp(4, 128);
        let pas = cote / n as f32;
        let t = n + 3;
        let sols: Vec<Sol> = par_lignes(t, |j| (0..t).map(|i| self.sol_fin(x0 + (i as f32 - 1.0) * pas, z0 + (j as f32 - 1.0) * pas, pas)).collect());
        let s = |i: usize, j: usize| &sols[(j + 1) * t + i + 1];
        let m = n + 1;
        let (mut pos, mut nor, mut cou, mut eau) = (vec![], vec![], vec![], vec![]);
        for j in 0..m {
            for i in 0..m {
                let q = s(i, j);
                let (x, z) = (x0 + i as f32 * pas, z0 + j as f32 * pas);
                let dx = (sols[(j + 1) * t + i + 2].z - sols[(j + 1) * t + i].z) / (2.0 * pas);
                let dz = (sols[(j + 2) * t + i + 1].z - sols[j * t + i + 1].z) / (2.0 * pas);
                let l = (dx * dx + dz * dz + 1.0).sqrt();
                pos.extend([x - x0, q.z, z - z0]);
                nor.extend([-dx / l, 1.0 / l, -dz / l]);
                cou.extend(self.couleur(x, z, q, dx.hypot(dz), pas));
                // Le dernier nombre dit au pinceau ce qu'il peint : 0 la pierre, 1 l'herbe.
                cou.push((1.0 - lisse((dx.hypot(dz) - 0.45) / 0.4)) * (1.0 - s(i, j).chemin.max(q.place * 0.6)));
                eau.push(q.eau);
            }
        }
        // La jupe : le tour, recopié plus bas.
        let tour = (0..n).map(|k| k).chain((0..n).map(|k| k * m + n)).chain((0..n).map(|k| n * m + n - k)).chain((0..n).map(|k| (n - k) * m));
        for k in tour {
            pos.extend([pos[3 * k], pos[3 * k + 1] - (pas * 1.6 + 1.0), pos[3 * k + 2]]);
            nor.extend([nor[3 * k], nor[3 * k + 1], nor[3 * k + 2]]);
            cou.extend([cou[4 * k], cou[4 * k + 1], cou[4 * k + 2], cou[4 * k + 3]]);
        }
        let mut v = Vec::with_capacity(4 + 4 * (pos.len() * 4));
        v.extend((m as u32).to_le_bytes());
        [&pos, &nor, &cou, &eau].into_iter().flatten().for_each(|f| v.extend(f.to_le_bytes()));
        let fond = |k: usize| eau[k] - pos[3 * k + 1];
        let mut ind: Vec<u32> = vec![];
        for j in 0..n {
            for i in 0..n {
                let k = j * m + i;
                let coins = [k, k + 1, k + m, k + m + 1];
                let haut = coins.iter().map(|k| eau[*k]).fold(f32::MIN, f32::max);
                // Là où un fleuve perd le contact avec ses rives, on ne tend pas une bâche jusqu'à la mer.
                if coins.iter().any(|k| fond(*k) > -0.05) && coins.iter().all(|k| eau[*k] > haut - 0.2 * pas - 1.5) {
                    ind.extend([k, k + 1, k + m, k + 1, k + m + 1, k + m].map(|k| k as u32));
                }
            }
        }
        v.extend((ind.len() as u32).to_le_bytes());
        if !ind.is_empty() {
            for j in 0..m {
                for i in 0..m {
                    let k = j * m + i;
                    let pente = (eau[j * m + (i + 1).min(n)] - eau[k]).hypot(eau[(j + 1).min(n) * m + i] - eau[k]) / pas;
                    [fond(k), pente.min(1.0)].iter().for_each(|f| v.extend(f.to_le_bytes()));
                }
            }
            ind.iter().for_each(|k| v.extend(k.to_le_bytes()));
        }
        v
    }

    /// Ce qui pousse dans un carré : des arbres (`herbes` faux) ou des herbes, des fleurs et des
    /// cailloux. Rangé au hasard : n'en dessiner que le début l'éclaircit sans le trouer.
    /// `part` : ce qu'on en garde, de 0 à 1.
    pub fn pousses(&self, x0: f32, z0: f32, cote: f32, herbes: bool, part: f32) -> Vec<u8> {
        let pas = if herbes { 1.15 } else { 8.5 };
        let (i0, j0) = ((x0 / pas).ceil() as i32, (z0 / pas).ceil() as i32);
        let n = ((x0 + cote) / pas).ceil() as i32 - i0;
        let m = ((z0 + cote) / pas).ceil() as i32 - j0;
        let sel = self.g ^ if herbes { 300 } else { 200 };
        let mut v: Vec<(f32, Pousse)> = par_lignes(m.max(0) as usize, |j| {
            (0..n).filter_map(|i| {
                let (i, j) = (i0 + i, j0 + j as i32);
                let a = |k: u32| hacher(i, j, sel ^ k);
                if a(7) > part {
                    return None;
                }
                let (x, z) = ((i as f32 + 0.1 + 0.8 * a(1)) * pas, (j as f32 + 0.1 + 0.8 * a(2)) * pas);
                let s = self.sol_fin(x, z, 2.0);
                if s.z < s.eau + 0.15 || s.chemin > 0.05 || s.place > 0.35 {
                    return None;
                }
                let e = 1.5;
                let pente = ((self.sol(x + e, z).z - s.z) / e).hypot((self.sol(x, z + e).z - s.z) / e);
                let (t, p, nature) = self.climat(x, z, &s);
                let neige = -0.5 - (t + self.ete);
                let (sorte, taille, ton) = if herbes { self.herbe(nature, a(3), a(4), &s, pente, neige)? } else { self.arbre(nature, x, z, a(3), a(4), &s, pente, t, p)? };
                let c = self.teinte(sorte, nature, a(5), a(6), ton, neige, x, z, &s);
                Some((a(7), Pousse { sorte, x, y: s.z - 0.05, z, tour: a(8) * std::f32::consts::TAU, taille: taille * (0.8 + 0.45 * a(9)), haut: 0.88 + 0.28 * a(10), c }))
            }).collect()
        });
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        emballer(v.into_iter().map(|p| p.1).collect(), x0, z0)
    }

    #[allow(clippy::too_many_arguments)]
    fn arbre(&self, nature: Nature, x: f32, z: f32, d: f32, e: f32, s: &Sol, pente: f32, t: f32, p: f32) -> Option<(Sorte, f32, f32)> {
        if s.z < 2.6 && s.rive > 60.0 {
            // Derrière la plage.
            return (d < 0.02 && t > 19.0).then_some((Sorte::Palmier, 1.0, 1.0));
        }
        if pente > 0.95 || s.h > 0.74 {
            return (d < 0.05 && pente < 1.3).then_some((Sorte::Rocher, 1.0 + 1.6 * e, 1.0));
        }
        let (dense, _) = boise(nature);
        // Des clairières et des bosquets, pas un damier.
        let bosquet = lisse((grain(x, z, 130.0, self.g ^ 31) + 0.7 * grain(x, z, 47.0, self.g ^ 32) + dense - 0.42) * 3.5);
        let bord = if s.rive < 30.0 && p > 0.12 { 0.14 } else { 0.0 };
        let chance = (dense * bosquet).max(bord) * (1.0 - lisse((pente - 0.55) / 0.4));
        if d > chance {
            return (d > 0.985).then_some((if e < 0.5 { Sorte::Rocher } else { Sorte::Buisson }, 0.5 + 0.8 * e, 1.0));
        }
        let sapin = lisse((9.0 - t) / 7.0).max(lisse((s.h - 0.48) / 0.12));
        Some(match nature {
            Nature::Jungle => (if e < 0.3 { Sorte::Palmier } else { Sorte::Feuillu }, 1.25, 0.8),
            Nature::Savane => (if e < 0.8 { Sorte::Acacia } else { Sorte::Buisson }, 1.0, 1.0),
            Nature::Desert => (if s.rive < 40.0 { Sorte::Palmier } else if e < 0.6 { Sorte::Cactus } else { Sorte::Rocher }, 0.9, 1.0),
            Nature::Marais => (if e < 0.45 { Sorte::Bouleau } else { Sorte::Buisson }, 0.8, 0.8),
            Nature::Steppe | Nature::Toundra => (if sapin > e { Sorte::Sapin } else { Sorte::Buisson }, 0.7, 1.0),
            Nature::Glace => return None,
            _ if e < sapin => (Sorte::Sapin, 1.05, 1.0),
            _ if e > 0.84 => (Sorte::Bouleau, 0.95, 1.0),
            _ => (Sorte::Feuillu, 1.0, 1.0),
        })
    }
    fn herbe(&self, nature: Nature, d: f32, e: f32, s: &Sol, pente: f32, neige: f32) -> Option<(Sorte, f32, f32)> {
        if neige > 2.0 || pente > 0.8 || (s.z < 2.4 && s.rive > 30.0) {
            return (d > 0.994).then_some((Sorte::Caillou, 0.6 + e, 1.0));
        }
        if s.rive < 5.0 {
            return if d < 0.28 { Some((Sorte::Roseau, 1.0, 1.0)) } else if d > 0.9 { Some((Sorte::Caillou, 0.7 + e, 1.0)) } else { None };
        }
        let (dense, fleurs, haut) = match nature {
            Nature::Prairie => (0.9, 0.06, 1.0),
            Nature::Foret => (0.62, 0.03, 0.9),
            Nature::Steppe => (0.6, 0.015, 0.9),
            Nature::Savane => (0.75, 0.01, 1.35),
            Nature::Jungle => (0.8, 0.03, 1.3),
            Nature::Marais => (0.85, 0.02, 1.3),
            Nature::Taiga => (0.45, 0.01, 0.8),
            Nature::Toundra => (0.4, 0.02, 0.5),
            Nature::Montagne => (0.25, 0.01, 0.6),
            _ => (0.03, 0.0, 0.8),
        };
        let dense = dense * (1.0 - lisse((s.h - 0.62) / 0.1));
        let fleurs = match self.saison { Saison::Printemps => 2.2 * fleurs, Saison::Ete => fleurs, _ => 0.1 * fleurs };
        if d < fleurs { Some((Sorte::Fleur, 1.0, 1.0)) } else if d < dense { Some((Sorte::Herbe, haut, 1.0)) } else { (d > 0.992).then_some((Sorte::Caillou, 0.5 + e, 1.0)) }
    }
    #[allow(clippy::too_many_arguments)]
    fn teinte(&self, sorte: Sorte, nature: Nature, a: f32, b: f32, ton: f32, neige: f32, x: f32, z: f32, s: &Sol) -> [f32; 4] {
        let la = self.p.latitude(self.o.1).abs() / 50.0;
        let tempere = la > 0.45 && !matches!(nature, Nature::Jungle | Nature::Savane | Nature::Desert);
        let c = match sorte {
            Sorte::Feuillu | Sorte::Bouleau if tempere && self.saison == Saison::Automne => if a < 0.32 { [0.72, 0.42, 0.18] } else if a < 0.62 { [0.76, 0.58, 0.24] } else if a < 0.74 { [0.60, 0.27, 0.17] } else { [0.48, 0.50, 0.22] },
            Sorte::Feuillu | Sorte::Bouleau if tempere && self.saison == Saison::Hiver => [0.42, 0.34, 0.28],
            Sorte::Feuillu if tempere && self.saison == Saison::Printemps => if a < 0.06 { [0.93, 0.74, 0.79] } else { [0.45 + 0.1 * a, 0.64, 0.24] },
            Sorte::Feuillu => [0.24 + 0.14 * a, 0.44 + 0.08 * b, 0.17],
            Sorte::Bouleau => [0.47 + 0.1 * a, 0.60, 0.25],
            Sorte::Sapin => [0.21 + 0.07 * a, 0.43 + 0.07 * b, 0.30],
            Sorte::Palmier => [0.30, 0.52, 0.20],
            Sorte::Acacia => [0.45, 0.52, 0.20],
            Sorte::Buisson => [0.36 + 0.12 * a, 0.46, 0.20],
            Sorte::Cactus => [0.34, 0.52, 0.30],
            Sorte::Roseau => [0.58, 0.60, 0.28],
            Sorte::Rocher | Sorte::Caillou => [0.52 + 0.08 * a, 0.49 + 0.07 * a, 0.45],
            Sorte::Fleur => [[0.95, 0.85, 0.30], [0.90, 0.40, 0.42], [0.95, 0.95, 0.98], [0.55, 0.45, 0.85]][((grain(x, z, 30.0, self.g ^ 41) + 0.5) * 3.99 * (0.7 + 0.3 * b)) as usize & 3],
            Sorte::Herbe => { let c = self.couleur(x, z, s, 0.0, 1.0); [c[0] * (1.02 + 0.25 * a), c[1] * (1.06 + 0.2 * a), c[2] * 0.95] }
            _ => [1.0; 3],
        };
        // La neige tient sur les branches ; le dernier nombre la compte.
        let c = c.map(|v| v * ton * (0.90 + 0.2 * b));
        [c[0], c[1], c[2], lisse(neige / 4.0)]
    }

    /// Les toits, les ruines et les pierres d'un lieu : on les voit de loin, on n'y entre pas encore.
    pub fn batisses(&self, lieu: usize) -> Vec<u8> {
        let Some(p) = self.places.get(&lieu) else { return emballer(vec![], 0.0, 0.0) };
        let g = self.g ^ (lieu as u32).wrapping_mul(7919);
        let a = |k: i32, n: u32| hacher(k, n as i32, g);
        let mut v = vec![];
        let mut poser = |sorte: Sorte, x: f32, z: f32, tour: f32, taille: f32, haut: f32, c: [f32; 3]| {
            let s = self.sol(x, z);
            if s.z > s.eau + 0.3 {
                v.push(Pousse { sorte, x, y: s.z - 0.25, z, tour, taille, haut, c: [c[0], c[1], c[2], 0.0] });
            }
        };
        let toit = |k: i32| [[0.70, 0.34, 0.22], [0.62, 0.40, 0.25], [0.46, 0.38, 0.34], [0.72, 0.56, 0.32]][(a(k, 5) * 3.99) as usize];
        let maisons = match p.genre {
            GenreLieu::Ville => 34,
            GenreLieu::Village => 13,
            _ => 0,
        };
        if maisons > 0 {
            for k in 0..maisons {
                // En rond autour de la place, la porte vers elle.
                let rang = if k < 9 { 24.0 } else if k < 22 { 39.0 } else { 54.0 };
                let (debut, combien) = if k < 9 { (0, 9.min(maisons)) } else if k < 22 { (9, 13.min(maisons - 9)) } else { (22, maisons - 22) };
                let angle = ((k - debut) as f32 + 0.5 * a(k, 1)) / combien as f32 * std::f32::consts::TAU + rang;
                let r = rang + 6.0 * (a(k, 2) - 0.5);
                poser(Sorte::Maison, p.x + r * angle.cos(), p.z + r * angle.sin(), std::f32::consts::FRAC_PI_2 - angle + 0.3 * (a(k, 3) - 0.5), 0.9 + 0.35 * a(k, 4), 0.85 + 0.5 * a(k, 6), toit(k));
            }
            poser(Sorte::Puits, p.x, p.z, 0.3, 1.0, 1.0, [0.6, 0.57, 0.52]);
            poser(Sorte::Clocher, p.x - 13.0, p.z - 9.0, 0.2, if maisons > 20 { 1.35 } else { 1.0 }, 1.0, [0.45, 0.40, 0.42]);
            if maisons > 20 {
                for k in 0..12 {
                    let angle = k as f32 / 12.0 * std::f32::consts::TAU;
                    poser(Sorte::Tour, p.x + 69.0 * angle.cos(), p.z + 69.0 * angle.sin(), angle, 0.7, 0.75, [0.62, 0.58, 0.52]);
                }
            }
        } else if p.donjon {
            poser(Sorte::Arche, p.x, p.z, a(0, 1) * 6.0, 1.2, 1.0, [0.42, 0.40, 0.40]);
            for k in 0..7 {
                let (angle, r) = (a(k, 2) * std::f32::consts::TAU, 12.0 + 22.0 * a(k, 3));
                poser(if k < 2 { Sorte::Tour } else { Sorte::Pierre }, p.x + r * angle.cos(), p.z + r * angle.sin(), angle, 0.6 + 0.5 * a(k, 4), 0.35 + 0.6 * a(k, 5), [0.44, 0.42, 0.41]);
            }
        } else {
            let n = if p.milieu == "montagne" { 3 } else { 7 };
            for k in 0..n {
                let angle = k as f32 / n as f32 * std::f32::consts::TAU;
                poser(Sorte::Pierre, p.x + 8.0 * angle.cos(), p.z + 8.0 * angle.sin(), angle, 0.7 + 0.4 * a(k, 4), 0.8 + 0.6 * a(k, 5), [0.56, 0.55, 0.52]);
            }
            poser(Sorte::Feu, p.x, p.z, 0.0, 1.0, 1.0, [1.0, 0.6, 0.2]);
        }
        emballer(v, 0.0, 0.0)
    }
}

/// Part des emplacements où pousse un arbre, et si l'on doit le voir de loin.
fn boise(n: Nature) -> (f32, bool) {
    match n {
        Nature::Foret => (0.88, true),
        Nature::Jungle => (0.95, true),
        Nature::Taiga => (0.82, true),
        Nature::Marais => (0.30, true),
        Nature::Prairie => (0.16, true),
        Nature::Savane => (0.10, false),
        Nature::Montagne => (0.30, false),
        Nature::Steppe => (0.05, false),
        Nature::Toundra => (0.07, false),
        Nature::Desert => (0.035, false),
        _ => (0.0, false),
    }
}

/// Ce que l'on pose sur le sol. L'ordre est celui du programme 3D.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Sorte {
    Feuillu,
    Sapin,
    Palmier,
    Acacia,
    Bouleau,
    Buisson,
    Cactus,
    Rocher,
    Herbe,
    Fleur,
    Roseau,
    Caillou,
    Maison,
    Clocher,
    Tour,
    Puits,
    Pierre,
    Arche,
    Feu,
}
struct Pousse {
    sorte: Sorte,
    x: f32,
    y: f32,
    z: f32,
    tour: f32,
    taille: f32,
    haut: f32,
    c: [f32; 4],
}

/// Par sorte : son numéro, leur nombre, puis seize nombres chacun (trois lignes de position et la
/// couleur), dans l'ordre que Godot attend.
fn emballer(v: Vec<Pousse>, x0: f32, z0: f32) -> Vec<u8> {
    let mut par: std::collections::BTreeMap<Sorte, Vec<&Pousse>> = Default::default();
    v.iter().for_each(|p| par.entry(p.sorte).or_default().push(p));
    let mut o = vec![];
    o.extend((par.len() as u32).to_le_bytes());
    for (s, l) in par {
        o.extend((s as u32).to_le_bytes());
        o.extend((l.len() as u32).to_le_bytes());
        for p in l {
            let (si, co) = p.tour.sin_cos();
            let (k, h) = (p.taille, p.taille * p.haut);
            [co * k, 0.0, si * k, p.x - x0, 0.0, h, 0.0, p.y, -si * k, 0.0, co * k, p.z - z0, p.c[0], p.c[1], p.c[2], p.c[3]].iter().for_each(|f: &f32| o.extend(f.to_le_bytes()));
        }
    }
    o
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::monde::TypeMonde;
    use crate::partie::{Options, Tonalite};
    use crate::personnage::Fiche;
    use crate::regles::Difficulte;

    pub(crate) fn pays(graine: u64) -> (Partie, Paysage) {
        let o = Options {
            titre: "Essai".into(), theme: "medieval-fantastique".into(), tonalite: Tonalite::Serieuse, difficulte: Difficulte::Normal, mort_definitive: false, debut: String::new(),
            groupe: vec![Fiche { nom: "Mahaut".into(), archetype: "guerrier".into(), ..Fiche::default() }], type_monde: TypeMonde::Continents, graine: Some(graine), regles: Default::default(),
        };        let p = Partie::nouvelle(o, graine).unwrap();
        let s = Paysage::de(&p).expect("une planète");
        (p, s)
    }

    /// Les fleuves descendent, les lieux sont au sec, et les carrés se raccordent.
    #[test]
    fn le_pays_se_tient() {
        let graines: Vec<u64> = std::env::var("LIEUX").map_or(vec![3, 4242, 77], |v| v.split(',').map(|x| x.parse().unwrap()).collect());
        for graine in graines {
            let (p, s) = pays(graine);
            let (mut bas, mut haut, mut mer) = (f32::MAX, f32::MIN, 0);
            for k in 0..900 {
                let q = s.sol((k % 30) as f32 / 29.0 * s.etendue, (k / 30) as f32 / 29.0 * s.etendue);
                assert!(q.z.is_finite());
                bas = bas.min(q.z);
                haut = haut.max(q.z);
                mer += i32::from(q.z < 0.0);
            }
            println!("graine {graine} : {} m de côté, de {bas:.0} à {haut:.0} m, {mer} points en mer sur 900, {} tronçons, {} cases de lac, {} lieux", s.etendue, s.cours.len(), s.lacs.len(), s.places.len());
            if std::env::var("LIEUX").is_ok() {
                let (mut fleuve, mut cote, mut lac, mut mont) = ((0.0, 0.0, 0.0), None, None, (0.0, 0.0, 0.0));
                for c in &s.cours { if c.larges.1 > fleuve.0 && c.b.0 > 300.0 && c.b.1 > 300.0 && c.b.0 < s.etendue - 300.0 && c.b.1 < s.etendue - 300.0 { fleuve = (c.larges.1, c.b.0, c.b.1); } }
                for k in 0..6400 { let (x, z) = ((k % 80) as f32 / 79.0 * s.etendue, (k / 80) as f32 / 79.0 * s.etendue); let q = s.sol(x, z);
                    if q.z > mont.0 { mont = (q.z, x, z); }
                    if q.z > 1.0 && q.z < 4.0 && s.sol(x + 60.0, z).z < -1.0 { cote = Some((x, z)); }
                    if q.rive > 0.0 && q.rive < 30.0 && s.lacs.len() > 0 && s.lac(s.sur_planete(x, z)).is_some_and(|l| l.0 > RIVE - 0.1) { lac = Some((x, z)); } }
                println!("  fleuve {fleuve:?} côte {cote:?} lac {lac:?} sommet {mont:?}");
            }
            assert!(haut > 20.0, "un pays tout plat");
            // L'eau repose sur un lit : jamais une nappe suspendue au-dessus du sol.
            for k in 0..40_000 {
                let (x, z) = ((k % 200) as f32 / 199.0 * s.etendue, (k / 200) as f32 / 199.0 * s.etendue);
                let q = s.sol(x, z);
                assert!(q.eau < 0.1 || q.eau - q.z < 18.0, "une nappe d'eau suspendue en {x:.0},{z:.0} : {q:?}");
            }
            for c in &s.cours {
                assert!(c.niveaux.0 >= c.niveaux.1 - 0.01, "un fleuve remonte : {:?}", c.niveaux);
            }
            for l in s.places.values() {
                let q = s.sol(l.x, l.z);
                assert!(q.z > q.eau, "un lieu dans l'eau : {q:?}");
            }
            let l = &p.monde.lieux[p.lieu];
            let (x, z) = (l.x as f32 * ECHELLE, l.y as f32 * ECHELLE);
            let lire = |v: &[u8], k: usize| f32::from_le_bytes(v[4 + 4 * k..8 + 4 * k].try_into().unwrap());
            let (a, b) = (s.carre(x, z, 64.0, 32), s.carre(x + 64.0, z, 64.0, 32));
            for j in 0..33 {
                assert!((lire(&a, 3 * (j * 33 + 32) + 1) - lire(&b, 3 * (j * 33) + 1)).abs() < 0.02);
            }
            let t = std::time::Instant::now();
            let n: usize = (0..16).map(|k| s.carre((k % 4) as f32 * 64.0, (k / 4) as f32 * 64.0, 64.0, 32).len()).sum();
            let (c, u) = (t.elapsed(), std::time::Instant::now());
            let m: usize = (0..16).map(|k| s.pousses(x + (k % 4) as f32 * 128.0, z + (k / 4) as f32 * 128.0, 128.0, false, 1.0).len()).sum();
            println!("  16 carrés en {c:?} ({n} octets), 16 bosquets en {:?} ({} arbres)", u.elapsed(), m / 64);
        }
    }
}
