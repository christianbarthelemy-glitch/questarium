use questarium_noyau::{monde::*, planete::*, theme::Theme};
use std::time::Instant;
fn main(){
  let t=Theme::trouver("medieval-fantastique").unwrap();
  for g in 0..3 { 
    let a=Instant::now(); let p=Planete::de(Recette::nouvelle(g, TypeMonde::Continents)); let b=Instant::now();
    let c=p.region_de_depart(); let d=Instant::now(); let mut m=Monde::default(); m.ajouter_region(&t,&t.races,&p,c); let e=Instant::now();
    println!("planète {:?} départ {:?} région {:?} lieux {}", b-a, d-b, e-d, m.lieux.len()); }
}
