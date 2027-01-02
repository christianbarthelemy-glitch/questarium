use questarium_noyau::{combat::*, hasard::Alea, personnage::*, reglementation::*, regles::*, theme::Theme};

fn groupe(t: &Theme, n: usize) -> Vec<Personnage> {
    ["guerrier", "rodeur", "mage", "soigneur"][..n]
        .iter()
        .map(|i| Personnage::creer(t, &Fiche { nom: i.to_string(), archetype: i.to_string(), ..Fiche::default() }).unwrap())
        .collect()
}
/// Le même groupe, après de longues aventures.
fn aguerri(mut g: Vec<Personnage>) -> Vec<Personnage> {
    for p in &mut g {
        for c in [Competence::CombatRapproche, Competence::CombatDistance, Competence::Esquive, Competence::Pouvoir] {
            p.competences.entry(c).and_modify(|n| *n = 5);
        }
        p.competences.insert(Competence::Esquive, 4);
        p.arme = match p.arme.as_str() { "arc" => "arbalete", "baton" => "baton", _ => "lame-runique" }.into();
        p.armure = if p.armure == "robe" { "cuir" } else { "plates" }.into();
    }
    g
}
fn victoires(t: &Theme, g: &[Personnage], chef: bool, force: i32, a: &mut Alea) -> f64 {
    let h: Vec<_> = g.iter().enumerate().map(|(i, p)| Combattant::heros(t, i, p)).collect();
    (0..8).map(|_| estimer(&h, &composer(t, g, "forteresse", chef, force, a), 150, a)).sum::<f64>() / 8.0
}

#[test]
fn rencontres_a_la_mesure_pres_du_depart() {
    let t = Theme::trouver("medieval-fantastique").unwrap();
    // Chaque taille de groupe à part, en même temps : c'est long.
    std::thread::scope(|s| {
        for n in 1..=4 {
            let t = &t;
            s.spawn(move || {
                let (g, mut a) = (groupe(t, n), Alea::new(3));
                for d in Difficulte::TOUTES {
                    Regles::default().appliquer(d, None);
                    let vise = f64::from(regle(R::Victoires)) / 100.0;
                    for chef in [false, true] {
                        let v = victoires(t, &g, chef, 0, &mut a);
                        println!("{n} héros {d:?} chef={chef} : visé {vise:.2} obtenu {v:.2}");
                        assert!((v - vise).abs() < 0.15, "{n} {d:?} {chef} {v}");
                    }
                }
            });
        }
    });
}

#[test]
fn la_difficulte_suit_l_eloignement_pas_l_experience() {
    let t = Theme::trouver("medieval-fantastique").unwrap();
    Regles::default().appliquer(Difficulte::Normal, None);
    let noms = |v: &[Combattant]| v.iter().map(|c| (c.nom.clone(), c.pv_max, c.attaque)).collect::<Vec<_>>();
    std::thread::scope(|s| {
        for n in [1, 2, 4] {
            let (t, noms) = (&t, &noms);
            s.spawn(move || {
                Regles::default().appliquer(Difficulte::Normal, None);
                let (jeunes, vieux) = (groupe(t, n), aguerri(groupe(t, n)));
                // Mêmes dés, mêmes adversaires, quel que soit le niveau.
                for g in 0..6 {
                    for force in [0, 50] {
                        assert_eq!(noms(&composer(t, &jeunes, "foret", false, force, &mut Alea::new(g))), noms(&composer(t, &vieux, "foret", false, force, &mut Alea::new(g))));
                    }
                }
                let a = &mut Alea::new(5);
                let (mut j, mut v) = (vec![], vec![]);
                for force in [0, 7, 21, 35, 60] {
                    j.push(victoires(t, &jeunes, false, force, a));
                    v.push(victoires(t, &vieux, false, force, a));
                }
                // Partir trop tôt se paie ; revenir plus fort, ou rester près de chez soi, non.
                assert!(j[0] > 0.85 && j[2] < j[0] && j[4] < 0.65 && v[0] > 0.97 && v[3] > 0.9 && v[4] > 0.7, "{n} {j:?} {v:?}");
                println!("{n} débutants {j:.2?}\n{n} aguerris  {v:.2?}");
            });
        }
    });
}
