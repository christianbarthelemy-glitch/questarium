//! Écrit la carte d'une contrée en image PPM : `cargo run --release --example carte 5 > carte.ppm`.
use questarium_noyau::{hasard::Alea, monde::Monde, terrain::terrain, theme::Theme};
use std::io::Write;
fn main() {
    let g: u64 = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(1);
    let mut m = Monde::default();
    m.ajouter_contree(&Theme::trouver("medieval-fantastique").unwrap(), &[], &mut Alea::new(g));
    let debut = std::time::Instant::now();
    let t = terrain(&m, 0, g);
    eprintln!("{} dessins, {} rivières, {:?}", t.signes.len(), t.rivieres.len(), debut.elapsed());
    let mut s = std::io::stdout().lock();
    write!(s, "P6 {0} {0} 255\n", t.taille).unwrap();
    s.write_all(&t.pixels.chunks(4).flat_map(|p| p[..3].to_vec()).collect::<Vec<u8>>()).unwrap();
}
