//! Donjons aléatoires : un graphe de salles, dessiné sur une grille.
use crate::reglementation::{R, regle};
use crate::hasard::Alea;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Forme {
    Forteresse,
    Grotte,
}

impl Forme {
    pub fn milieu(self) -> &'static str {
        match self {
            Forme::Forteresse => "forteresse",
            Forme::Grotte => "grotte",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Contenu {
    Entree,
    Vide,
    Rencontre,
    Piege,
    Tresor,
    Cle,
    Gardien,
}

pub type Case = (u8, u8);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Salle {
    pub cases: Vec<Case>,
    pub centre: Case,
    pub contenu: Contenu,
    pub description: String,
    #[serde(default)]
    pub visitee: bool,
    /// Vue par magie, sans y être entré.
    #[serde(default)]
    pub entrevue: bool,
    /// Le contenu a été réglé : combat fini, piège passé, trésor pris.
    #[serde(default)]
    pub reglee: bool,
    #[serde(default)]
    pub fouillee: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatPassage {
    Ouvert,
    Verrouille,
    Secret,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    pub a: usize,
    pub b: usize,
    pub cases: Vec<Case>,
    pub etat: EtatPassage,
    /// Serrure déjà forcée sans succès : il faut la clé.
    #[serde(default)]
    pub bloque: bool,
}

impl Passage {
    pub fn autre(&self, salle: usize) -> Option<usize> {
        if self.a == salle {
            Some(self.b)
        } else if self.b == salle {
            Some(self.a)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Donjon {
    pub nom: String,
    pub forme: Forme,
    pub largeur: u8,
    pub hauteur: u8,
    /// Numéro de tirage : le même redonne le même donjon.
    pub graine: u64,
    pub salles: Vec<Salle>,
    pub passages: Vec<Passage>,
    #[serde(default)]
    pub cle_trouvee: bool,
}

pub const TAILLES: std::ops::RangeInclusive<usize> = 5..=28;

impl Donjon {
    pub fn creer(nom: &str, forme: Forme, salles: usize, ambiances: &[String], graine: u64) -> Donjon {
        let salles = salles.clamp(*TAILLES.start(), *TAILLES.end());
        let mut alea = Alea::new(graine);
        // Presque toujours bon du premier coup ; la grille grandit si la place manque.
        for essai in 0..400u32 {
            let marge = (essai / 40) as u8 * 6;
            let (l, h) = (44 + 2 * salles as u8 + marge, 26 + salles as u8 + marge / 2);
            if let Some(d) = essayer(nom, forme, salles, ambiances, graine, (l, h), &mut alea) {
                return d;
            }
        }
        unreachable!("la grille finit toujours par être assez grande")
    }

    pub fn voisins(&self, salle: usize) -> impl Iterator<Item = (usize, usize, &Passage)> {
        self.passages.iter().enumerate().filter_map(move |(i, p)| p.autre(salle).map(|s| (i, s, p)))
    }

    /// Salles accessibles depuis l'entrée, avec ou sans la clé. Les passages secrets ne comptent pas.
    pub fn accessibles(&self, cle: bool) -> BTreeSet<usize> {
        let mut vues = BTreeSet::from([0]);
        let mut pile = vec![0];
        while let Some(s) = pile.pop() {
            for (_, v, p) in self.voisins(s) {
                if (p.etat == EtatPassage::Ouvert || (p.etat == EtatPassage::Verrouille && cle)) && vues.insert(v) {
                    pile.push(v);
                }
            }
        }
        vues
    }

    /// La clé s'atteint sans la clé, puis tout le reste avec elle.
    pub fn soluble(&self) -> bool {
        let sans = self.accessibles(false);
        let cle_ok = self.salles.iter().enumerate().all(|(i, s)| s.contenu != Contenu::Cle || sans.contains(&i));
        let verrou = self.passages.iter().any(|p| p.etat == EtatPassage::Verrouille);
        let cle = self.salles.iter().any(|s| s.contenu == Contenu::Cle);
        cle_ok && (!verrou || cle) && self.accessibles(true).len() == self.salles.len()
    }
}

fn essayer(nom: &str, forme: Forme, n: usize, ambiances: &[String], graine: u64, (l, h): Case, alea: &mut Alea) -> Option<Donjon> {
    // 1. Des salles qui ne se touchent pas.
    let mut proprietaire = vec![usize::MAX; l as usize * h as usize];
    let idx = |(x, y): Case| y as usize * l as usize + x as usize;
    let mut formes: Vec<(Vec<Case>, Case)> = vec![];
    for _ in 0..400 {
        if formes.len() == n {
            break;
        }
        let (cases, centre) = match forme {
            Forme::Forteresse => rectangle(l, h, alea),
            Forme::Grotte => caverne(l, h, alea),
        };
        let libre = cases.iter().all(|&(x, y)| {
            (-2i32..=2).all(|dy| {
                (-2i32..=2).all(|dx| {
                    let (a, b) = (i32::from(x) + dx, i32::from(y) + dy);
                    a < 0 || b < 0 || a >= i32::from(l) || b >= i32::from(h) || proprietaire[idx((a as u8, b as u8))] == usize::MAX
                })
            })
        });
        if libre {
            cases.iter().for_each(|&c| proprietaire[idx(c)] = formes.len());
            formes.push((cases, centre));
        }
    }
    if formes.len() < n {
        return None;
    }

    // 2. Des couloirs : l'arbre le plus court, puis une ou deux boucles.
    let dist = |a: usize, b: usize| {
        let ((ax, ay), (bx, by)) = (formes[a].1, formes[b].1);
        (i32::from(ax) - i32::from(bx)).pow(2) + (i32::from(ay) - i32::from(by)).pow(2)
    };
    let mut paires: Vec<(usize, usize)> = (0..n).flat_map(|a| (a + 1..n).map(move |b| (a, b))).collect();
    paires.sort_by_key(|&(a, b)| dist(a, b));
    let mut composante: Vec<usize> = (0..n).collect();
    let mut passages: Vec<Passage> = vec![];
    let mut essais_boucle = vec![];
    for &(a, b) in &paires {
        if composante[a] == composante[b] {
            essais_boucle.push((a, b));
            continue;
        }
        if let Some(cases) = couloir(forme, &mut proprietaire, (l, h), a, b, formes[a].1, formes[b].1, alea) {
            let (ca, cb) = (composante[a], composante[b]);
            composante.iter_mut().filter(|c| **c == cb).for_each(|c| *c = ca);
            passages.push(Passage { a, b, cases, etat: EtatPassage::Ouvert, bloque: false });
        }
    }
    if passages.len() != n - 1 {
        return None;
    }
    let arbre = passages.len();
    let boucles = regle(R::Detours) as usize + usize::from(n >= 9 && regle(R::Detours) > 0);
    for (a, b) in essais_boucle {
        if passages.len() == arbre + boucles {
            break;
        }
        if let Some(cases) = couloir(forme, &mut proprietaire, (l, h), a, b, formes[a].1, formes[b].1, alea) {
            passages.push(Passage { a, b, cases, etat: EtatPassage::Ouvert, bloque: false });
        }
    }

    // 3. L'entrée est la salle la plus proche d'un bord ; elle porte le numéro 0.
    let bord = |i: usize| {
        let (x, y) = formes[i].1;
        x.min(l - 1 - x).min(y.min(h - 1 - y))
    };
    let entree = (0..n).min_by_key(|&i| bord(i)).unwrap();
    formes.swap(0, entree);
    let renum = |i: usize| if i == entree { 0 } else if i == 0 { entree } else { i };
    passages.iter_mut().for_each(|p| (p.a, p.b) = (renum(p.a), renum(p.b)));

    let mut textes: Vec<&String> = vec![];
    let mut d = Donjon {
        nom: nom.into(),
        forme,
        largeur: l,
        hauteur: h,
        graine,
        salles: formes
            .into_iter()
            .map(|(cases, centre)| {
                // On épuise les descriptions avant de les répéter.
                if textes.is_empty() {
                    textes = ambiances.iter().collect();
                    alea.melanger(&mut textes);
                }
                Salle {
                    cases,
                    centre,
                    contenu: Contenu::Vide,
                    description: textes.pop().cloned().unwrap_or_default(),
                    visitee: false, entrevue: false,
                    reglee: false,
                    fouillee: false,
                }
            })
            .collect(),
        passages,
        cle_trouvee: false,
    };

    // 4. Le gardien est au plus loin ; sa porte est verrouillée s'il n'a qu'un accès.
    let prof = profondeurs(&d);
    let gardien = (1..n).max_by_key(|&i| (prof[i], d.voisins(i).count() == 1)).unwrap();
    d.salles[0].contenu = Contenu::Entree;
    d.salles[gardien].contenu = Contenu::Gardien;
    // Les boucles, qui ne coupent rien, peuvent être secrètes.
    for p in d.passages.iter_mut().skip(arbre) {
        if alea.pourcent(regle(R::Secrets)) {
            p.etat = EtatPassage::Secret;
        }
    }
    let acces: Vec<usize> = d.voisins(gardien).filter(|(_, _, p)| p.etat == EtatPassage::Ouvert).map(|x| x.0).collect();
    let mut libres: Vec<usize> = (1..n).filter(|&i| i != gardien).collect();
    alea.melanger(&mut libres);
    if let [seul] = acces[..]
        && alea.pourcent(regle(R::PortesFermees))
    {
        d.passages[seul].etat = EtatPassage::Verrouille;
        let sans = d.accessibles(false);
        // La clé, de préférence loin de l'entrée.
        let cle = libres.iter().copied().filter(|i| sans.contains(i)).max_by_key(|&i| prof[i]);
        match cle {
            Some(c) => {
                d.salles[c].contenu = Contenu::Cle;
                libres.retain(|&i| i != c);
            }
            None => d.passages[seul].etat = EtatPassage::Ouvert,
        }
    }
    // 5. Le reste : des adversaires, des pièges, des trésors, et des salles vides pour souffler.
    // Trop, c'est trop : au-delà de cent pour cent, chacun en a moins.
    let parts = [R::Rencontres, R::Pieges, R::Tresors].map(regle);
    let somme = parts.iter().sum::<i32>().max(100);
    let r = libres.len() as i32;
    for (k, i) in libres.into_iter().enumerate() {
        let rang = k as i32 * somme / r.max(1);
        d.salles[i].contenu = if rang < parts[0] {
            Contenu::Rencontre
        } else if rang < parts[0] + parts[1] {
            Contenu::Piege
        } else if rang < parts[0] + parts[1] + parts[2] {
            Contenu::Tresor
        } else {
            Contenu::Vide
        };
    }
    d.soluble().then_some(d)
}

fn profondeurs(d: &Donjon) -> Vec<usize> {
    let mut p = vec![usize::MAX; d.salles.len()];
    p[0] = 0;
    let mut file = std::collections::VecDeque::from([0]);
    while let Some(s) = file.pop_front() {
        for (_, v, _) in d.voisins(s) {
            if p[v] == usize::MAX {
                p[v] = p[s] + 1;
                file.push_back(v);
            }
        }
    }
    p
}

fn rectangle(l: u8, h: u8, alea: &mut Alea) -> (Vec<Case>, Case) {
    let (w, t) = (alea.entre(5, 10) as u8, alea.entre(4, 6) as u8);
    let (x, y) = (alea.entre(1, i32::from(l - w) - 1) as u8, alea.entre(1, i32::from(h - t) - 1) as u8);
    ((y..y + t).flat_map(|b| (x..x + w).map(move |a| (a, b))).collect(), (x + w / 2, y + t / 2))
}

/// Une tache irrégulière, d'un seul tenant, qui pousse autour de son centre.
fn caverne(l: u8, h: u8, alea: &mut Alea) -> (Vec<Case>, Case) {
    let centre = (alea.entre(6, i32::from(l) - 7) as u8, alea.entre(4, i32::from(h) - 5) as u8);
    let taille = alea.entre(22, 48) as usize;
    let mut cases = BTreeSet::from([centre]);
    let mut essais = 0;
    while cases.len() < taille && essais < 4000 {
        essais += 1;
        let (x, y) = *cases.iter().nth(alea.index(cases.len())).unwrap();
        let (dx, dy) = *alea.choisir(&[(1i32, 0i32), (-1, 0), (0, 1), (0, -1)]);
        let (a, b) = (i32::from(x) + dx, i32::from(y) + dy);
        let (ex, ey) = ((a - i32::from(centre.0)).abs(), (b - i32::from(centre.1)).abs());
        if a > 0 && b > 0 && a < i32::from(l) - 1 && b < i32::from(h) - 1 && ex <= 5 && ey <= 3 {
            cases.insert((a as u8, b as u8));
        }
    }
    (cases.into_iter().collect(), centre)
}

/// Marque d'une case de couloir.
const COULOIR: usize = usize::MAX - 1;

/// Chemin le moins cher entre deux salles, sans traverser une autre salle ni toucher un
/// autre couloir : le plan ne montre jamais un croisement qui n'existe pas.
#[allow(clippy::too_many_arguments)]
fn couloir(forme: Forme, prop: &mut [usize], (l, h): Case, a: usize, b: usize, de: Case, vers: Case, alea: &mut Alea) -> Option<Vec<Case>> {
    let (lw, hh) = (l as usize, h as usize);
    let relief: Vec<u32> = (0..prop.len())
        .map(|_| if forme == Forme::Grotte { alea.entre(1, 6) as u32 } else { 1 })
        .collect();
    let coude = if forme == Forme::Grotte { 0 } else { 6 };
    let voisines = |i: usize| {
        let (x, y) = (i % lw, i / lw);
        [
            (x + 1 < lw).then(|| i + 1),
            (x > 0).then(|| i - 1),
            (y + 1 < hh).then(|| i + lw),
            (y > 0).then(|| i - lw),
        ]
    };
    let permis = |i: usize| {
        if prop[i] == a || prop[i] == b {
            return true;
        }
        let (x, y) = (i % lw, i / lw);
        prop[i] == usize::MAX
            && x > 0 && y > 0 && x + 1 < lw && y + 1 < hh
            && voisines(i).into_iter().flatten().all(|v| prop[v] == usize::MAX || prop[v] == a || prop[v] == b)
    };
    let (s, t) = (de.1 as usize * lw + de.0 as usize, vers.1 as usize * lw + vers.0 as usize);
    let mut cout = vec![u32::MAX; prop.len() * 4];
    let mut avant = vec![usize::MAX; prop.len() * 4];
    let mut tas = BinaryHeap::new();
    for d in 0..4 {
        cout[s * 4 + d] = 0;
        tas.push(Reverse((0u32, s * 4 + d)));
    }
    while let Some(Reverse((c, e))) = tas.pop() {
        if c > cout[e] {
            continue;
        }
        let (i, dir) = (e / 4, e % 4);
        if i == t {
            let mut cases = vec![];
            let mut k = e;
            while k != usize::MAX {
                if prop[k / 4] == usize::MAX {
                    cases.push((((k / 4) % lw) as u8, ((k / 4) / lw) as u8));
                }
                k = avant[k];
            }
            if cases.is_empty() {
                return None;
            }
            for &(x, y) in &cases {
                prop[y as usize * lw + x as usize] = COULOIR;
            }
            cases.reverse();
            return Some(cases);
        }
        for (d, v) in voisines(i).into_iter().enumerate() {
            let Some(v) = v else { continue };
            // On ne revient pas dans la salle de départ, on ne ressort pas de celle d'arrivée.
            let recule = (prop[v] == a && prop[i] != a) || (prop[i] == b && prop[v] != b);
            if recule || !permis(v) {
                continue;
            }
            let n = c + relief[v] + if d == dir { 0 } else { coude };
            if n < cout[v * 4 + d] {
                cout[v * 4 + d] = n;
                avant[v * 4 + d] = e;
                tas.push(Reverse((n, v * 4 + d)));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faire(forme: Forme, n: usize, g: u64) -> Donjon {
        Donjon::creer("Essai", forme, n, &["Une salle.".into()], g)
    }

    #[test]
    fn toujours_solubles_et_bien_formes() {
        for forme in [Forme::Forteresse, Forme::Grotte] {
            for g in 0..600 {
                let n = 5 + (g % 10) as usize;
                let d = faire(forme, n, g);
                assert!(d.soluble(), "{forme:?} {n} {g}");
                assert_eq!(d.salles.len(), n);
                assert_eq!(d.salles.iter().filter(|s| s.contenu == Contenu::Gardien).count(), 1);
                // Aucune case n'appartient à deux endroits.
                let mut vues = BTreeSet::new();
                for c in d.salles.iter().flat_map(|s| &s.cases).chain(d.passages.iter().flat_map(|p| &p.cases)) {
                    assert!(vues.insert(*c), "{forme:?} {n} {g} : {c:?} en double");
                    assert!(c.0 < d.largeur && c.1 < d.hauteur);
                }
                // Chaque couloir touche ses deux salles.
                for p in &d.passages {
                    for s in [p.a, p.b] {
                        assert!(p.cases.iter().any(|c| d.salles[s].cases.iter().any(|k| c.0.abs_diff(k.0) + c.1.abs_diff(k.1) == 1)));
                    }
                }
            }
        }
    }

    #[test]
    fn meme_graine_meme_donjon() {
        assert_eq!(faire(Forme::Grotte, 9, 7), faire(Forme::Grotte, 9, 7));
        assert_ne!(faire(Forme::Grotte, 9, 7), faire(Forme::Grotte, 9, 8));
    }

    #[test]
    fn les_portes_verrouillees_existent() {
        let n = (0..200).filter(|g| faire(Forme::Forteresse, 9, *g).passages.iter().any(|p| p.etat == EtatPassage::Verrouille)).count();
        assert!(n > 100, "{n}");
    }
}
