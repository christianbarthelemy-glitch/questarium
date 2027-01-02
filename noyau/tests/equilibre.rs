use questarium_noyau::{combat::*, hasard::Alea, personnage::*, reglementation::*, regles::*, theme::Theme};

#[test]
fn rencontres_a_la_mesure() {
    let t = Theme::trouver("medieval-fantastique").unwrap();
    let ids = ["guerrier", "rodeur", "mage", "soigneur"];
    let mut a = Alea::new(3);
    for n in [1, 2, 3, 4] {
        let g: Vec<Personnage> = ids[..n]
            .iter()
            .map(|i| Personnage::creer(&t, &Fiche { nom: i.to_string(), archetype: i.to_string(), ..Fiche::default() }).unwrap())
            .collect();
        for d in Difficulte::TOUTES {
            Regles::default().appliquer(d, None);
            let vise = f64::from(regle(R::Victoires)) / 100.0;
            for chef in [false, true] {
                let (mut total, mut tours, mut corps) = (0.0, 0, 0);
                for _ in 0..8 {
                    let r = composer(&t, &g, "forteresse", chef, &mut a);
                    corps += r.len();
                    let h: Vec<_> = g.iter().enumerate().map(|(i, p)| Combattant::heros(&t, i, p)).collect();
                    total += estimer(&h, &r, 150, &mut a);
                    let mut c = Combat::nouveau(h.iter().chain(&r).cloned().collect(), 0, false, &mut a);
                    c.jouer_seul(&mut a);
                    tours += c.tour;
                }
                let v = total / 8.0;
                println!("{n} héros {d:?} chef={chef} : visé {:.2} obtenu {v:.2}, {:.1} tours, {:.1} ennemis", vise, f64::from(tours) / 8.0, corps as f64 / 8.0);
                assert!((v - vise).abs() < 0.15, "{n} {d:?} {chef} {v}");
            }
        }
    }
}
