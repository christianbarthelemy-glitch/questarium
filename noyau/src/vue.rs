//! Ce que l'écran a le droit de montrer : ni lieu inconnu, ni salle non visitée, ni secret.
use crate::apparence::{Traits, complets};
use crate::charme::GenreObjet;
use crate::donjon::{Contenu, EtatPassage};
use crate::monde::EtatQuete;
use crate::partie::Partie;
use crate::race::{Race, trouver_race};
use crate::recit;
use crate::regles::*;
use crate::theme::Theme;
use crate::reglementation::{R, regle};
use serde_json::{Value, json};

pub fn vue(p: &Partie) -> Value {
    p.appliquer_regles();
    let t = p.theme();
    let l = &p.monde.lieux[p.lieu];
    let temps = p.temps();
    json!({
        "titre": p.titre,
        "theme": t.nom,
        "tonalite": p.tonalite,
        "difficulte": p.difficulte,
        "mort_definitive": p.mort_definitive,
        "graine": p.graine.to_string(),
        "jour": p.jour(),
        "heure": format!("{:02} h {:02}", p.minutes / 60 % 24, p.minutes % 60),
        "minutes": p.minutes % 1440,
        "meteo": p.meteo,
        "degres": temps.degres,
        "saison": temps.saison.nom(),
        "lever": temps.lever,
        "coucher": temps.coucher,
        "planete": p.planete.is_some(),
        "vivres": if regle(R::Vivres) > 0 { json!({ "nombre": p.vivres, "max": p.vivres_max(), "jours": p.vivres / (regle(R::Vivres) * p.vivants().max(1) as i32) }) } else { Value::Null },
        "eau": crate::besoins::actifs().then(|| json!({ "nombre": p.eau, "max": p.eau_max() })),
        "regles_nom": p.regles.nom,
        "regles": p.regles,
        "numero_monde": p.planete.map(|_| p.graine.to_string()),
        "or": p.or,
        "monnaie": t.monnaie,
        "remedes": p.remedes,
        "nom_remede": t.remede,
        "lieu": { "nom": l.nom, "sorte": l.sorte, "genre": l.genre, "milieu": l.milieu, "description": l.description, "contree": p.monde.contrees[l.contree].nom, "numero": p.lieu, "image": l.image, "nature": temps.nature, "paisible": (l.genre == crate::theme::GenreLieu::Sauvage).then(|| !p.mal_frequente(p.lieu)) },
        "eloignement": json!({ "regions": p.eloignement(), "force": p.force_des_adversaires(), "texte": Partie::mot_du_danger(p.force_des_adversaires()) }),
        "marche": p.marche.map(|m| json!({ "x": m.x, "z": m.z, "minutes": m.minutes, "ou": p.ou_suis_je(), "milieu": p.milieu_ici() })),
        "marchable": p.peut_marcher().err().map_or(json!(true), |e| json!(e)),
        "groupe": groupe(p),
        "carte": carte(p, l.contree),
        "cartes": cartes(p),
        "type_monde": p.type_monde,
        "histoire": histoire(p),
        "donjon": donjon(p),
        "combat": combat(p),
        "quetes": quetes(p),
        "habitants": p.presents().map(|(i, h)| json!({
            "numero": i, "portrait": h.portrait, "traits": complets(&h.traits, &h.apparence, &h.traits_ia), "traits_main": h.traits, "apparence": h.apparence, "suit": h.suit, "but": if h.but_su { h.but.as_str() } else { "" }, "but_fait": h.but_fait,
            "race_id": h.race, "camp": h.faction.and_then(|f| t.trame.factions.get(p.destin.factions.get(f)?.modele)).map(|f| &f.nom), "memoire": h.memoire,
            "nom": h.nom, "genre": h.genre, "race": p.race_de(&h.race, h.genre), "metier": h.metier, "temperament": h.temperament, "attitude": if h.a_terre == Some(p.jour()) { "sans connaissance" } else { recit::attitude(h.attitude, h.genre) }
        })).collect::<Vec<_>>(),
        "occupes": p.occupes().into_iter().map(|(i, o)| {
            let h = &p.monde.habitants[i];
            json!({ "nom": h.nom, "genre": h.genre, "race_id": h.race, "metier": h.metier, "portrait": h.portrait, "traits": complets(&h.traits, &h.apparence, &h.traits_ia), "texte": format!("{} jusqu'à {} h", o.texte, o.jusque) })
        }).collect::<Vec<_>>(),
        "destin": destin(p, l.contree),
        "precedemment": p.precedemment(),
        "choix": p.choix(),
        "informations": p.informations.iter().rev().map(|i| json!({ "jour": i.jour, "source": i.source, "habitant": i.habitant, "texte": i.texte })).collect::<Vec<_>>(),
        "accueil": p.peut_accueillir().is_ok(),
        "a_remplacer": p.a_remplacer().map(|i| &p.groupe[i].nom),
        "theme_id": p.theme,
        "races": races(p),
        "objets": p.objets,
        "magie": p.vue_magie(),
        "souvenirs": p.souvenirs,
        "racontee": p.racontee,
        "menace": p.menace.is_some(),
        "perdue": p.perdue,
    })
}

/// Sans autre précision, on est dessiné dans l'armure que l'on porte.
fn tenue(mut t: Traits, armure: &str) -> Traits {
    if t.tenue.is_empty() {
        t.tenue = match armure {
            "robe" => "tissu",
            "cuir" | "mailles" => armure,
            "plates" => "plaques",
            _ => "",
        }
        .into();
    }
    t
}

fn groupe(p: &Partie) -> Vec<Value> {
    let t = p.theme();
    p.groupe
        .iter()
        .enumerate()
        .map(|(i, h)| {
            json!({
                "numero": i, "portrait": h.portrait, "traits": tenue(complets(&h.traits, &h.description, &h.traits_ia), h.armure_tenue()), "traits_main": h.traits, "retire": h.retire, "retirable": p.peut_retirer(i),
                "nom": h.nom, "genre": h.genre, "race": p.race_de(&h.race, h.genre),
                "particularites": trouver_race(&p.races, &h.race).map(|r| &r.particularites),
                "race_id": h.race,
                "besoins": (crate::besoins::actifs() && h.vivant()).then(|| json!({ "niveaux": h.besoins.niveaux(), "mots": h.besoins.mots(h.genre), "gene": h.besoins.gene() })),
                "blessures": h.blessures.iter().map(|b| json!({ "nom": b.nom, "carac": b.carac.nom(), "malus": b.malus, "jours": (b.fin - p.jour()).max(1) })).collect::<Vec<_>>(),
                "liens": (0..p.groupe.len()).filter(|j| *j != i && p.groupe[*j].vivant() && h.vivant()).map(|j| (j, p.lien(i, j))).filter(|x| x.1 != 0)
                    .map(|(j, f)| json!({ "nom": p.groupe[j].nom, "force": f, "texte": recit::lien(f) })).collect::<Vec<_>>(),
                "quete": h.quete.as_ref().and_then(|q| {
                    let m = t.trame.quetes_personnelles.get(q.modele)?;
                    let lieu = &p.monde.lieux[q.lieu?].nom;
                    Some(json!({ "titre": m.titre, "texte": m.texte.replace("{nom}", &h.nom).replace("{lieu}", lieu), "lieu": lieu, "faite": q.faite }))
                }),
                "recrute": h.habitant.is_some(), "archetype": h.archetype, "description": h.description, "etat": h.etat,
                "pv": h.pv, "pv_max": h.pv_max(), "energie": h.energie, "energie_max": h.energie_max(),
                "arme": t.arme(h.arme_tenue()).map(|a| format!("{} (dé {})", h.objet_porte(GenreObjet::Arme).map_or(a.nom.as_str(), |o| o.nom_vu()), a.de)),
                "armure": t.armure(h.armure_tenue()).map(|a| format!("{} ({})", h.objet_porte(GenreObjet::Armure).map_or(a.nom.as_str(), |o| o.nom_vu()), a.protection)),
                "charmes": h.charmes.iter().map(|c| json!({ "texte": format!("{} {:+}", c.sur.nom(&t), c.force), "source": c.source, "minutes": (c.fin - p.minutes).max(0) })).collect::<Vec<_>>(),
                "caracs": Carac::TOUTES.map(|c| json!({ "nom": c.nom(), "valeur": h.carac(c), "bonus": h.carac(c) - h.carac_nue(c) })),
                "competences": Competence::TOUTES.map(|c| json!({
                    "id": c, "nom": t.competence(c), "niveau": h.niveau_nu(c), "bonus": i32::from(h.niveau(c)) - i32::from(h.niveau_nu(c)), "rang": nom_niveau(h.niveau(c)),
                    "chance": h.chance(c, crate::reglementation::regle(crate::reglementation::R::BonusActions)),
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
        .map(|(i, l)| json!({ "id": i, "nom": l.nom, "genre": l.genre, "sorte": l.sorte, "x": l.x, "y": l.y, "visite": l.visite, "ici": i == p.lieu, "sommet": l.sommet, "nommable": matches!(l.genre, crate::theme::GenreLieu::Sauvage | crate::theme::GenreLieu::Frontiere), "paisible": (l.visite && l.genre == crate::theme::GenreLieu::Sauvage).then(|| !p.mal_frequente(i)) }))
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
    // Ce que le groupe a vu, ramené aux mesures de cette carte.
    let c = &p.monde.contrees[contree];
    let (mut vu, mut saison) = (vec![], None);
    if let Some(pl) = p.planete().filter(|_| c.region.is_some()) {
        let (tour, e) = (pl.largeur(), c.etendue);
        vu = p.vu.iter().map(|v| ((v.0 - c.origine.0 + tour / 2).rem_euclid(tour) - tour / 2, v.1 - c.origine.1, v.2)).filter(|(x, y, r)| (-r..e + r).contains(x) && (-r..e + r).contains(y)).collect();
        saison = Some(pl.saison((c.origine.1 + e / 2) as f32, p.jour()));
    }
    json!({ "cle": format!("{}-{contree}", p.graine), "numero": contree, "contree": p.monde.contrees[contree].nom, "ile": p.monde.contrees[contree].ile, "etendue": p.monde.contrees[contree].etendue, "finie": p.finies.contains(&contree), "ici": p.monde.lieux[p.lieu].contree == contree, "origine": p.monde.contrees[contree].origine, "region": p.monde.contrees[contree].region.is_some(), "saison": saison, "vu": vu, "caractere": p.caractere(contree), "reglages": p.monde.contrees[contree].reglages, "lieux": lieux, "routes": routes })
}

fn donjon(p: &Partie) -> Value {
    let Some(dd) = &p.donjon else { return Value::Null };
    let d = &p.monde.donjons[dd.donjon];
    let salles: Vec<Value> = d
        .salles
        .iter()
        .enumerate()
        .filter(|(_, s)| s.visitee || s.entrevue)
        .map(|(i, s)| {
            let signe = match (s.contenu, s.reglee) {
                (Contenu::Entree, _) => "entree",
                (Contenu::Rencontre | Contenu::Gardien, false) => "danger",
                (Contenu::Gardien, true) => "gardien_vaincu",
                (Contenu::Tresor, false) => "coffre",
                (Contenu::Tresor, true) => "coffre_vide",
                (Contenu::Piege, true) => "piege",
                (Contenu::Cle, _) => "cle",
                _ => "",
            };
            json!({ "numero": i + 1, "cases": s.cases, "centre": s.centre, "signe": signe, "fouillee": s.fouillee, "ici": i == dd.salle })
        })
        .collect();
    let passages: Vec<Value> = d
        .passages
        .iter()
        .filter(|x| x.etat != EtatPassage::Secret && [x.a, x.b].iter().any(|s| d.salles[*s].visitee || d.salles[*s].entrevue))
        .map(|x| {
            let inconnue = [x.a, x.b].into_iter().find(|s| !d.salles[*s].visitee && !d.salles[*s].entrevue);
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
            "nom": x.nom, "heros": x.heros.is_some(), "pv": x.pv, "pv_max": x.pv_max, "chef": x.chef, "sorte": x.sorte,
            "present": x.actif(), "protege": x.protege, "perd_tour": x.perd_tour, "actif": i == c.actif(),
        })).collect::<Vec<_>>(),
    })
}

/// Ce que le groupe sait du monde qui bouge.
fn destin(p: &Partie, contree: usize) -> Value {
    let t = p.theme().trame;
    let connu = p.adversaire_connu();
    let adversaire = p.destin.adversaire.as_ref().filter(|a| !a.revelees.is_empty()).map(|a| {
        let m = &t.adversaires[a.modele];
        json!({
            "nom": connu.as_ref().map(|m| &m.nom), "titre": connu.as_ref().map(|m| &m.titre), "but": connu.as_ref().map(|m| &m.but), "signe": m.signe,
            "parts": m.plan.iter().take(a.revelees.len()).map(|x| x.replace("{signe}", &m.signe)).collect::<Vec<_>>(), "total": m.plan.len(),
            "repaire": a.repaire.map(|d| &p.monde.lieux[p.monde.lieu_du_donjon(d)]).filter(|l| l.connu && connu.is_some()).map(|l| &l.nom),
        })
    });
    json!({
        "adversaire": adversaire,
        "renom": p.renom(contree), "renom_texte": recit::renom(p.renom(contree)),
        "factions": p.destin.factions.iter().filter(|f| f.contree == contree).map(|f| {
            let m = &t.factions[f.modele];
            json!({ "nom": m.nom, "but": m.but, "force": f.force, "faveur": f.faveur, "tient": f.tient })
        }).collect::<Vec<_>>(),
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
                "titre": q.titre, "texte": q.texte, "etat": q.etat, "recompense": q.recompense, "aggravee": q.aggravee,
                "donneur": h.nom, "lieu": p.monde.lieux[h.lieu].nom,
            })
        })
        .collect()
}
