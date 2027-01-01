//! Ce que l'écran a le droit de montrer : ni lieu inconnu, ni salle non visitée, ni secret.
use crate::donjon::{Contenu, EtatPassage};
use crate::monde::EtatQuete;
use crate::partie::Partie;
use crate::race::{Race, trouver_race};
use crate::recit;
use crate::regles::*;
use crate::theme::Theme;
use serde_json::{Value, json};

pub fn vue(p: &Partie) -> Value {
    let t = p.theme();
    let l = &p.monde.lieux[p.lieu];
    json!({
        "titre": p.titre,
        "theme": t.nom,
        "tonalite": p.tonalite,
        "difficulte": p.difficulte,
        "mort_definitive": p.mort_definitive,
        "graine": p.graine.to_string(),
        "jour": p.jour(),
        "heure": format!("{:02} h {:02}", p.minutes / 60 % 24, p.minutes % 60),
        "meteo": p.meteo,
        "or": p.or,
        "monnaie": t.monnaie,
        "remedes": p.remedes,
        "nom_remede": t.remede,
        "lieu": { "nom": l.nom, "sorte": l.sorte, "description": l.description, "contree": p.monde.contrees[l.contree].nom, "numero": p.lieu, "image": l.image },
        "groupe": groupe(p),
        "carte": carte(p, l.contree),
        "cartes": cartes(p),
        "type_monde": p.type_monde,
        "histoire": histoire(p),
        "donjon": donjon(p),
        "combat": combat(p),
        "quetes": quetes(p),
        "habitants": p.presents().map(|(i, h)| json!({
            "numero": i, "portrait": h.portrait, "apparence": h.apparence, "suit": h.suit, "but": h.but,
            "nom": h.nom, "genre": h.genre, "race": p.race_de(&h.race, h.genre), "metier": h.metier, "temperament": h.temperament, "attitude": if h.a_terre == Some(p.jour()) { "sans connaissance" } else { recit::attitude(h.attitude, h.genre) }
        })).collect::<Vec<_>>(),
        "choix": p.choix(),
        "informations": p.informations.iter().rev().map(|i| json!({ "jour": i.jour, "source": i.source, "habitant": i.habitant, "texte": i.texte })).collect::<Vec<_>>(),
        "accueil": p.peut_accueillir().is_ok(),
        "a_remplacer": p.a_remplacer().map(|i| &p.groupe[i].nom),
        "theme_id": p.theme,
        "races": races(p),
        "objets": p.objets,
        "souvenirs": p.souvenirs,
        "racontee": p.racontee,
        "menace": p.menace.is_some(),
        "perdue": p.perdue,
    })
}

fn groupe(p: &Partie) -> Vec<Value> {
    let t = p.theme();
    p.groupe
        .iter()
        .enumerate()
        .map(|(i, h)| {
            json!({
                "numero": i, "portrait": h.portrait, "retire": h.retire, "retirable": p.peut_retirer(i),
                "nom": h.nom, "genre": h.genre, "race": p.race_de(&h.race, h.genre),
                "particularites": trouver_race(&p.races, &h.race).map(|r| &r.particularites),
                "recrute": h.habitant.is_some(), "archetype": h.archetype, "description": h.description, "etat": h.etat,
                "pv": h.pv, "pv_max": h.pv_max(), "energie": h.energie, "energie_max": h.energie_max(),
                "arme": t.arme(&h.arme).map(|a| format!("{} (dé {})", a.nom, a.de)),
                "armure": t.armure(&h.armure).map(|a| format!("{} ({})", a.nom, a.protection)),
                "caracs": Carac::TOUTES.map(|c| json!({ "nom": c.nom(), "valeur": h.carac(c) })),
                "competences": Competence::TOUTES.map(|c| json!({
                    "id": c, "nom": t.competence(c), "niveau": h.niveau(c), "rang": nom_niveau(h.niveau(c)),
                    "chance": h.chance(c, p.difficulte.modificateur()),
                    "marques": h.marques.get(&c).copied().unwrap_or(0), "besoin": h.marques_necessaires(c),
                })),
            })
        })
        .collect()
}

/// Les races, avec leurs effets en clair : pour choisir celle d'un personnage.
pub fn decrire_races(races: &[Race], t: &Theme) -> Vec<Value> {
    races
        .iter()
        .map(|r| {
            json!({
                "id": r.id, "nom": r.nom, "feminin": r.feminin, "description": r.description, "apparence": r.apparence,
                "particularites": r.particularites, "effets": r.effets(|c| t.competence(c).to_string()),
            })
        })
        .collect()
}
fn races(p: &Partie) -> Vec<Value> {
    decrire_races(&p.races, &p.theme())
}

/// Le roman : livre et chapitre en cours, et tous les chapitres.
fn histoire(p: &Partie) -> Value {
    let c = p.chapitres.last().expect("toute partie a un chapitre");
    let numero = p.chapitres.iter().filter(|x| x.livre == c.livre).count();
    let chapitres: Vec<Value> = (0..p.chapitres.len())
        .map(|i| {
            let x = &p.chapitres[i];
            json!({ "livre": x.livre + 1, "titre_livre": p.livres[x.livre], "numero": p.chapitres[..=i].iter().filter(|y| y.livre == x.livre).count(), "titre": x.titre })
        })
        .collect();
    json!({ "livre": c.livre + 1, "titre_livre": p.livres[c.livre], "chapitre": numero, "chapitres": chapitres })
}

/// Les cartes des contrées où le groupe est déjà allé, dans l'ordre : elles ne se perdent jamais.
fn cartes(p: &Partie) -> Vec<Value> {
    (0..p.monde.contrees.len()).filter(|c| p.monde.lieux.iter().any(|l| l.contree == *c && l.visite)).map(|c| carte(p, c)).collect()
}

fn carte(p: &Partie, contree: usize) -> Value {
    let lieux: Vec<Value> = p
        .monde
        .lieux
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contree == contree && l.connu)
        .map(|(i, l)| json!({ "id": i, "nom": l.nom, "genre": l.genre, "sorte": l.sorte, "x": l.x, "y": l.y, "visite": l.visite, "ici": i == p.lieu }))
        .collect();
    // Une route se voit si l'on a visité l'un de ses bouts ; un bout inconnu reste une simple piste.
    let routes: Vec<Value> = p
        .monde
        .routes
        .iter()
        .filter(|r| p.monde.lieux[r.a].contree == contree && p.monde.lieux[r.b].contree == contree)
        .filter(|r| p.monde.lieux[r.a].visite || p.monde.lieux[r.b].visite)
        .map(|r| {
            let (a, b) = (&p.monde.lieux[r.a], &p.monde.lieux[r.b]);
            let (a, b) = if a.connu { (a, b) } else { (b, a) };
            let sure = b.connu;
            // On n'indique que le début d'une piste, pas sa destination.
            let (bx, by) = if sure { (b.x, b.y) } else { (a.x + (b.x - a.x) / 2, a.y + (b.y - a.y) / 2) };
            json!({ "ax": a.x, "ay": a.y, "bx": bx, "by": by, "sure": sure })
        })
        .collect();
    json!({ "cle": format!("{}-{contree}", p.graine), "numero": contree, "contree": p.monde.contrees[contree].nom, "ile": p.monde.contrees[contree].ile, "etendue": p.monde.contrees[contree].etendue, "finie": p.finies.contains(&contree), "ici": p.monde.lieux[p.lieu].contree == contree, "lieux": lieux, "routes": routes })
}

fn donjon(p: &Partie) -> Value {
    let Some(dd) = &p.donjon else { return Value::Null };
    let d = &p.monde.donjons[dd.donjon];
    let salles: Vec<Value> = d
        .salles
        .iter()
        .enumerate()
        .filter(|(_, s)| s.visitee)
        .map(|(i, s)| {
            let signe = match (s.contenu, s.reglee) {
                (Contenu::Entree, _) => "entree",
                (Contenu::Rencontre | Contenu::Gardien, false) => "danger",
                (Contenu::Gardien, true) => "gardien_vaincu",
                _ => "",
            };
            json!({ "numero": i + 1, "cases": s.cases, "centre": s.centre, "signe": signe, "ici": i == dd.salle })
        })
        .collect();
    let passages: Vec<Value> = d
        .passages
        .iter()
        .filter(|x| x.etat != EtatPassage::Secret && (d.salles[x.a].visitee || d.salles[x.b].visitee))
        .map(|x| {
            let inconnue = [x.a, x.b].into_iter().find(|s| !d.salles[*s].visitee);
            // Le couloir s'arrête à la porte ; on ne devine que le numéro de la salle suivante.
            let bout = inconnue.map(|s| {
                let c = if s == x.a { x.cases.first() } else { x.cases.last() };
                json!({ "numero": s + 1, "case": c })
            });
            json!({ "cases": x.cases, "verrouille": x.etat == EtatPassage::Verrouille, "vers": bout })
        })
        .collect();
    json!({
        "nom": d.nom, "forme": d.forme, "largeur": d.largeur, "hauteur": d.hauteur, "salle": dd.salle + 1,
        "total": d.salles.len(), "cle": d.cle_trouvee, "salles": salles, "passages": passages,
    })
}

fn combat(p: &Partie) -> Value {
    let Some(c) = &p.combat else { return Value::Null };
    json!({
        "tour": c.tour,
        "actif": c.combattants[c.actif()].nom,
        "ordre": c.ordre.iter().filter(|i| c.combattants[**i].actif()).map(|i| &c.combattants[*i].nom).collect::<Vec<_>>(),
        "combattants": c.combattants.iter().enumerate().map(|(i, x)| json!({
            "nom": x.nom, "heros": x.heros.is_some(), "pv": x.pv, "pv_max": x.pv_max, "chef": x.chef,
            "present": x.actif(), "protege": x.protege, "perd_tour": x.perd_tour, "actif": i == c.actif(),
        })).collect::<Vec<_>>(),
    })
}

fn quetes(p: &Partie) -> Vec<Value> {
    p.monde
        .quetes
        .iter()
        .filter(|q| !matches!(q.etat, EtatQuete::Cachee))
        .map(|q| {
            let h = &p.monde.habitants[q.donneur];
            json!({
                "titre": q.titre, "texte": q.texte, "etat": q.etat, "recompense": q.recompense,
                "donneur": h.nom, "lieu": p.monde.lieux[h.lieu].nom,
            })
        })
        .collect()
}
