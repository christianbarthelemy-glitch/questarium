//! Écrit les cartes d'une aventure en images PPM : `cargo run --release --example carte 5 iles dossier`.
use questarium_noyau::{hasard::Alea, monde::{Monde, Passage, TypeMonde}, terrain::terrain, theme::Theme};
use std::io::Write;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let g: u64 = args.get(1).and_then(|x| x.parse().ok()).unwrap_or(1);
    let iles = args.get(2).is_some_and(|x| x == "iles");
    let dossier = args.get(3).map_or(".", String::as_str);
    let (mut m, mut a) = (Monde::default(), Alea::new(g));
    for c in 0..4 {
        let venue = (c > 0).then(|| if iles { Passage::Mer } else { [Passage::Desert, Passage::Lac, Passage::Montagne][c % 3] });
        m.ajouter_contree(&Theme::trouver("medieval-fantastique").unwrap(), &[], if iles { TypeMonde::Iles } else { TypeMonde::Continents }, venue, &mut a);
        let debut = std::time::Instant::now();
        let t = terrain(&m, c, g);
        eprintln!("{} : {}, {} dessins, {} rivières, {:?}, bords {:?}", m.contrees[c].nom, t.etendue, t.signes.len(), t.rivieres.len(), debut.elapsed(), m.contrees[c].bords);
        let mut f = std::fs::File::create(format!("{dossier}/carte-{c}.ppm")).unwrap();
        write!(f, "P6 {0} {0} 255\n", t.taille).unwrap();
        f.write_all(&t.pixels.chunks(4).flat_map(|p| p[..3].to_vec()).collect::<Vec<u8>>()).unwrap();
    }
}
