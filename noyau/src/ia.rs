//! Ce qu'on demande à l'IA, et comment on lit ses réponses.
//!
//! L'IA a deux métiers. L'interprète traduit ce que le joueur écrit en une action
//! ou un plan ; le conteur met en mots ce que le programme a décidé. Aucun des deux
//! ne modifie la partie : une réponse illisible ne peut rien casser.
use crate::charme::{Charme, Cible, GenreCharme, Sort, Sur};
use crate::consignes::{self, consigne};
use crate::donjon::Contenu;
use crate::libre::{Effet, Force, GenreEffet, Plan, simplifier, trouver};
use crate::magie::{GesteMagie, Vise};
use crate::monde::EtatQuete;
use crate::partie::*;
use crate::personnage::{Etat, Fiche, Genre, TOTAL_CARACS, TOTAL_COMPETENCES};
use crate::race::trouver_race;
use crate::recit;
use crate::regles::*;
use crate::theme::Theme;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub contenu: String,
}

pub(crate) fn demande(systeme: String, texte: String) -> Vec<Message> {
    vec![Message { role: "system".into(), contenu: systeme }, Message { role: "user".into(), contenu: texte }]
}

/// Un récit à demander, et la première entrée du journal qu'il raconte.
#[derive(Clone, Debug, Serialize)]
pub struct DemandeRecit {
    pub depuis: u64,
    pub messages: Vec<Message>,
}

impl Tonalite {
    fn consigne(self) -> &'static str {
        match self {
            Tonalite::Serieuse => "Ton sérieux et sobre : des faits, des sensations justes, aucune blague qui casse la scène.",
            Tonalite::Humoristique => "Ton humoristique : ironie légère, situations cocasses, personnages hauts en couleur. Le danger reste réel, mais on sourit.",
            Tonalite::Dramatique => "Ton dramatique : émotions fortes, choix lourds, silences qui pèsent.",
            Tonalite::Cosy => "Ton cosy : chaleureux, doux, attentif aux petites choses. Personne ne meurt, rien n'est cruel ; un adversaire battu détale ou boude.",
            Tonalite::Epique => "Ton épique : du souffle, de grands paysages, des gestes qui deviendront des chansons.",
            Tonalite::Horreur => "Ton d'horreur : malaise, suggestion, sons et odeurs. Montre peu, laisse deviner. Pas de surenchère sanglante.",
            Tonalite::Mystere => "Ton de mystère : détails troublants, questions sans réponse, indices discrets, sans jamais expliquer trop vite.",
        }
    }
    fn nom(self) -> &'static str {
        match self {
            Tonalite::Serieuse => "sérieuse",
            Tonalite::Humoristique => "humoristique",
            Tonalite::Dramatique => "dramatique",
            Tonalite::Cosy => "cosy",
            Tonalite::Epique => "épique",
            Tonalite::Horreur => "horreur",
            Tonalite::Mystere => "mystère",
        }
    }
}

pub(crate) fn couper(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect::<String>() + "…" }
}

// ---------------------------------------------------------------- situation

/// Ce que l'IA doit savoir, du plus stable au plus changeant. Une IA locale garde en mémoire
/// le début de la consigne s'il est le même, lettre pour lettre, que la fois d'avant : tout ce
/// qui bouge à chaque action doit donc rester dans `ici`, et `ici` venir en dernier.
pub struct Situation {
    /// L'univers, le groupe, les quêtes, ce que le monde retient.
    pub monde: String,
    /// Ce qui s'est passé juste avant.
    pub passe: String,
    /// Le moment, le lieu, l'état de chacun, les présents.
    pub ici: String,
}

impl Situation {
    /// La valeur de {situation} : tout à la fois, si le joueur a écrit sa consigne sans {monde}.
    pub fn valeur(&self, c: &consignes::Consigne) -> String {
        if c.demande.contains("{monde}") || c.systeme.contains("{monde}") { self.ici.clone() } else { format!("{}\n{}", self.monde, self.ici) }
    }
}

/// Entrées du journal (ou souvenirs) oubliées ensemble : le passé envoyé à l'IA garde ainsi le
/// même début pendant quelques actions.
const BLOC: u64 = 6;

/// Les textes les plus récents (donnés du plus récent au plus ancien, avec leur numéro) qui
/// tiennent dans `budget` caractères, remis dans l'ordre.
fn recents(lignes: impl Iterator<Item = (u64, String)>, mut budget: usize) -> Vec<String> {
    let (mut garde, mut oublie): (Vec<(u64, String)>, _) = (vec![], None);
    for (n, l) in lignes {
        let long = l.chars().count() + 1;
        if long > budget {
            oublie = Some(n);
            break;
        }
        budget -= long;
        garde.push((n, l));
    }
    if let Some(n) = oublie {
        let reste = garde.iter().take_while(|(m, _)| m / BLOC != n / BLOC).count();
        // Jamais au prix de la moitié du passé.
        if reste * 2 >= garde.len() {
            garde.truncate(reste);
        }
    }
    garde.into_iter().rev().map(|(_, l)| l).collect()
}

/// Tout ce que l'IA doit savoir, en `taille` caractères environ. Les secrets que le
/// groupe ignore (passages cachés, gardien, lieux inconnus) n'y figurent pas.
/// `fins` : seulement la fin des récits, pour que le conteur ne les recopie pas.
pub fn situation(p: &Partie, journal: &[Entree], jusque: u64, taille: usize, fins: bool) -> Situation {
    let t = p.theme();
    let l = &p.monde.lieux[p.lieu];
    let mut monde = vec![format!("Univers : {}. {} {}", t.nom, t.description, p.type_monde.phrase())];
    let mut v = vec![
        {
            let m = p.temps();
            let betes = t.nature.animaux(m.nature, m.saison).into_iter().take(3).collect::<Vec<_>>().join(", ");
            let betes = if betes.is_empty() || p.donjon.is_some() { String::new() } else { format!(" Bêtes du coin, si besoin : {betes}.") };
            format!("Moment : jour {}, {} h {:02}, {}, {}, {} °C.{betes}", p.jour(), p.minutes / 60 % 24, p.minutes % 60, m.saison.nom(), p.meteo, m.degres)
        },
        match p.ou_suis_je() {
            Some(o) => format!("Lieu : en pleine nature, sans maison ni habitant ({}). {o}, contrée {}.", p.milieu_ici(), p.monde.contrees[l.contree].nom),
            None => format!("Lieu : {} ({}), contrée {}{}. {}", l.nom, l.sorte.to_lowercase(), p.monde.contrees[l.contree].nom, if p.monde.contrees[l.contree].ile { " (une île)" } else { "" }, l.description),
        },
    ];
    if !p.univers.is_empty() {
        monde.push(format!("Ce monde, selon le joueur, à respecter : {}", couper(&p.univers, taille / 8)));
    }
    if let Some(dd) = &p.donjon {
        let d = &p.monde.donjons[dd.donjon];
        let s = &d.salles[dd.salle];
        v.push(format!(
            "Dans le donjon « {} », salle {} : {}{}",
            d.nom,
            dd.salle + 1,
            s.description,
            if s.contenu == Contenu::Gardien && s.reglee { " Le maître des lieux est vaincu." } else { "" }
        ));
    }
    if !p.debut.is_empty() {
        monde.push(format!("Début de l'histoire : {}", couper(&p.debut, 900)));
    }
    monde.push("Groupe du joueur :".into());
    let mut races = std::collections::BTreeSet::new();
    let mut etats = vec![];
    // Rang dans `monde` de chaque portrait, et sa version sans description : si la place manque,
    // mieux vaut un portrait court qu'un personnage ou une quête en moins.
    let (mut portraits, mut courts) = (vec![], vec![]);
    for h in p.groupe.iter().filter(|h| h.etat != Etat::Parti && !h.retire) {
        races.insert(h.race.as_str());
        let etat = match h.etat {
            Etat::Mort | Etat::Parti => h.genre.accorder("mort", "morte"),
            Etat::HorsDeCombat => h.genre.accorder("à terre, inconscient", "à terre, inconsciente"),
            Etat::Debout if h.pv * 3 < h.pv_max() => h.genre.accorder("gravement blessé", "gravement blessée"),
            Etat::Debout if h.pv < h.pv_max() => h.genre.accorder("légèrement blessé", "légèrement blessée"),
            Etat::Debout => "en forme",
        };
        let doues: Vec<&str> = Competence::TOUTES.into_iter().filter(|c| h.niveau(*c) >= 2).map(|c| t.competence(c)).collect();
        let arme = t.arme(&h.arme).map_or("", |a| a.nom.as_str()).to_lowercase();
        // Ce qui le gêne, et ce qui le lie aux autres : le conteur doit s'en souvenir.
        let mal = if h.blessures.is_empty() { String::new() } else { format!(" Souffre de : {}.", h.blessures.iter().map(|b| b.nom.to_lowercase()).collect::<Vec<_>>().join(", ")) };
        let besoins = h.besoins.mots(h.genre);
        let mal = if besoins.is_empty() { mal } else { format!("{mal} {} {}.", h.nom, crate::recit::enumerer(&besoins)) };
        let desc = if h.description.is_empty() { String::new() } else { format!(" {}", couper(&h.description, 200)) };
        let look = crate::apparence::en_mots(&h.traits);
        let desc = if look.is_empty() { desc } else { format!("{desc} À voir : {look}.") };
        let court = format!("- {}, {}, {}{}. Arme : {arme}. Points forts : {}.", h.nom, h.genre.mot(), race(p, &h.race, h.genre), h.archetype.to_lowercase(), doues.join(", ").to_lowercase());
        portraits.push(monde.len());
        monde.push(format!("{court}{desc}"));
        courts.push(court);
        etats.push(format!("- {} : {etat}.{mal}", h.nom));
    }
    let race_connue = |r: &crate::race::Race| format!("Race « {} » : {} {}", r.nom, couper(&r.apparence, 160), couper(&r.particularites, 120));
    let decrites = || p.races.iter().filter(|r| !r.apparence.is_empty() || !r.particularites.is_empty());
    let du_groupe = races.clone();
    monde.extend(decrites().filter(|r| du_groupe.contains(r.id.as_str())).take(4).map(race_connue));
    v.push("État du groupe :".into());
    v.append(&mut etats);
    for (a, h) in p.groupe.iter().enumerate().filter(|(_, h)| h.debout()) {
        for b in (a + 1..p.groupe.len()).filter(|b| p.groupe[*b].debout() && p.lien(a, *b).abs() >= 2) {
            v.push(format!("{} et {} : {}.", h.nom, p.groupe[b].nom, recit::lien(p.lien(a, b))));
        }
    }
    v.extend(monde_qui_bouge(p));
    v.extend(magie_du_groupe(p, &t));
    v.push(format!("Possessions : {} {}, {} × {}{}.", p.or, t.monnaie, p.remedes, t.remede.to_lowercase(), p.objets.iter().map(|o| format!(", {o}")).collect::<String>()));
    if let Some(c) = &p.combat {
        v.push(format!("COMBAT en cours, tour {}. C'est à {} d'agir.", c.tour, c.combattants[c.actif()].nom));
        for x in c.combattants.iter().filter(|x| x.heros.is_none()) {
            let etat = if x.parti {
                "a quitté le combat"
            } else if x.pv == 0 {
                "vaincu"
            } else if x.pv * 3 < x.pv_max {
                "gravement blessé"
            } else if x.pv < x.pv_max {
                "blessé"
            } else {
                "indemne"
            };
            v.push(format!("- adversaire : {}, {etat}{}{}", x.nom, if x.chef { ", chef" } else { "" }, if x.parle { "" } else { ", ne parle pas" }));
        }
    } else if let Some(m) = &p.menace {
        v.push(format!("DANGER repéré, qui n'a pas encore vu le groupe : {}.", recit::liste(&m.adversaires.iter().map(|a| a.nom.as_str()).collect::<Vec<_>>())));
    }
    let mut presents = 0;
    for (_, h) in p.presents() {
        presents += 1;
        races.insert(h.race.as_str());
        let etat = if h.a_terre == Some(p.jour()) { "à terre, sans connaissance" } else { recit::attitude(h.attitude, h.genre) };
        let mut s = format!("Habitant présent : {}, {}, {}{}, caractère {}, {etat}.", h.nom, h.genre.mot(), race(p, &h.race, h.genre), h.metier, h.temperament);
        if h.suit {
            s += " Voyage avec le groupe.";
        }
        for (nom, x) in [("Apparence", &h.apparence), ("Voix", &h.voix), ("Veut", &h.but), ("Secret, que le groupe ignore", &h.secret)] {
            if !x.is_empty() {
                s += &format!(" {nom} : {}.", x.trim_end_matches('.'));
            }
        }
        if h.but_fait {
            s += " A obtenu ce qu'il voulait, grâce au groupe.";
        }
        if let Some(m) = h.faction.and_then(|f| t.trame.factions.get(p.destin.factions.get(f)?.modele)) {
            s += &format!(" Du côté de : {}.", m.nom);
        }
        if !h.memoire.is_empty() {
            s += &format!(" Se souvient : {}", h.memoire[h.memoire.len().saturating_sub(5)..].join(" "));
        }
        v.push(s);
    }
    if presents == 0 && p.combat.is_none() {
        v.push("Aucun habitant n'est présent.".into());
    }
    // Un petit modèle oublie vite qui est resté en arrière : on le lui dit.
    let ailleurs: Vec<String> = p
        .monde
        .habitants
        .iter()
        .enumerate()
        .filter(|(i, h)| h.rencontre && !h.mort && h.recrute.is_none() && (h.lieu != p.lieu || h.absent == Some(p.jour()) || (p.donjon.is_some() && !h.suit) || p.occupation(*i).is_some()))
        .rev()
        .take(12)
        .map(|(i, h)| if let Some(o) = p.occupation(i).filter(|_| h.lieu == p.lieu && p.donjon.is_none()) { format!("{} ({} jusqu'à {} h)", h.nom, o.texte, o.jusque) } else if h.lieu == p.lieu && p.donjon.is_none() { format!("{} (parti pour la journée)", h.nom) } else { format!("{} ({})", h.nom, p.monde.lieux[h.lieu].nom) })
        .collect();
    if !ailleurs.is_empty() {
        v.push(format!("ABSENTS, restés ailleurs, qui ne peuvent ni apparaître ni parler ici : {}.", ailleurs.join(", ")));
    }
    v.extend(decrites().filter(|r| races.contains(r.id.as_str()) && !du_groupe.contains(r.id.as_str())).take(3).map(race_connue));
    for q in &p.monde.quetes {
        let etat = match q.etat {
            EtatQuete::Cachee | EtatQuete::Rendue => continue,
            EtatQuete::Proposee => "proposée, pas encore acceptée",
            EtatQuete::Acceptee => "en cours",
            EtatQuete::Accomplie => "accomplie, à annoncer",
            EtatQuete::Perdue => "perdue",
        };
        let h = &p.monde.habitants[q.donneur];
        monde.push(format!("Quête {etat} : {}, pour {} ({}).", q.titre, h.nom, p.monde.lieux[h.lieu].nom));
    }
    let connus: Vec<&str> = p.monde.lieux.iter().filter(|l| l.connu && l.contree == p.monde.lieux[p.lieu].contree).map(|l| l.nom.as_str()).collect();
    v.push(format!("Lieux connus : {}.", connus.join(", ")));

    let appris: Vec<String> = p.informations.iter().rev().take(6).map(|i| format!("{} ({})", i.texte.trim_end_matches('.'), i.source)).collect();
    if !appris.is_empty() {
        v.push(format!("Déjà appris par le groupe : {}.", couper(&appris.join(" ; "), 900)));
    }

    let ici = couper(&v.join("\n"), taille * 2 / 3);
    // Par paliers, pour que la coupe ne bouge pas à chaque action.
    let place = ((taille * 2 / 3).saturating_sub(ici.chars().count()) / 400 * 400).max(1600);
    for (i, court) in portraits.into_iter().zip(courts).rev() {
        if monde.iter().map(|l| l.chars().count() + 1).sum::<usize>() > place {
            monde[i] = court;
        }
    }
    let mut monde = couper(&monde.join("\n"), place);
    // Le passé, du plus récent au plus ancien, tant qu'il reste de la place.
    let mut place = taille.saturating_sub(ici.chars().count() + monde.chars().count());
    let souvenirs = recents(p.souvenirs.iter().enumerate().rev().map(|(i, x)| (i as u64, format!("- {x}"))), place * 35 / 100).join("\n");
    if !souvenirs.is_empty() {
        monde += &format!("\n\nCe que le monde retient :\n{souvenirs}");
        place = place.saturating_sub(souvenirs.chars().count());
    }
    let passe = recents(passe(journal, jusque, if fins { Some(taille / 20) } else { None }).into_iter(), place).join("\n");
    Situation { monde, passe, ici }
}

/// Réputation, factions, grand adversaire : seulement ce que le groupe sait déjà.
fn monde_qui_bouge(p: &Partie) -> Vec<String> {
    let t = p.theme().trame;
    let c = p.monde.lieux[p.lieu].contree;
    let mut v = vec![];
    if p.renom(c).abs() >= 3 {
        v.push(format!("Dans cette contrée, le groupe est {}.", recit::renom(p.renom(c))));
    }
    if let Some(f) = p.destin.factions.iter().filter(|f| f.contree == c).max_by_key(|f| f.force) {
        let m = &t.factions[f.modele];
        v.push(if f.tient { format!("Ici, {} {}.", m.nom, m.victoire) } else { format!("Ici, {} gagne du terrain et veut {}.", m.nom, m.but) });
    }
    if let Some(a) = p.destin.adversaire.as_ref().filter(|a| !a.revelees.is_empty()) {
        v.push(match p.adversaire_connu() {
            Some(m) => format!("Le grand ennemi du groupe : {}, {}, qui veut {}. Son signe : {}.", m.nom, m.titre, m.but, m.signe),
            None => format!("Quelqu'un d'inconnu agit dans l'ombre. Son signe : {}. Le groupe ne sait pas son nom : ne le nomme pas.", t.adversaires[a.modele].signe),
        });
    }
    v
}

/// « naine, », ou rien.
fn race(p: &Partie, id: &str, genre: Genre) -> String {
    let r = p.race_de(id, genre);
    if r.is_empty() { r } else { format!("{r}, ") }
}

/// Le récit déjà lu par le joueur, du plus récent au plus ancien : les contes de
/// l'IA remplacent les phrases du programme qu'ils racontent.
fn passe(journal: &[Entree], jusque: u64, fin: Option<usize>) -> Vec<(u64, String)> {
    let mut v = vec![];
    let mut couvert: Option<(u64, u64)> = None;
    for e in journal.iter().rev().filter(|e| e.n < jusque).take(150) {
        if e.genre == GenreEntree::Conte {
            // Une version remplacée par « Raconter autrement » ne compte plus.
            if couvert.is_some_and(|(a, _)| Some(a) == e.depuis) {
                continue;
            }
            couvert = Some((e.depuis.unwrap_or(e.n), e.n));
            v.push((e.n, match fin {
                Some(n) => fin_de(&e.texte, n.max(200)),
                None => e.texte.clone(),
            }));
        } else if e.genre == GenreEntree::Image {
        } else if matches!(e.genre, GenreEntree::Action | GenreEntree::Geste) {
            v.push((e.n, format!("> {}", e.texte)));
        } else if e.genre != GenreEntree::Info && !couvert.is_some_and(|(a, b)| (a..=b).contains(&e.n)) {
            v.push((e.n, e.texte.clone()));
        }
    }
    v
}

/// Les dernières phrases d'un texte, en `n` caractères au plus ; toujours au moins la dernière.
fn fin_de(texte: &str, n: usize) -> String {
    let l = phrases(texte);
    let mut garde = l.len().saturating_sub(1);
    let mut place = l.last().map_or(0, |x| x.chars().count());
    while garde > 0 && place + l[garde - 1].chars().count() < n {
        garde -= 1;
        place += l[garde].chars().count() + 1;
    }
    let s = l[garde..].join(" ");
    if garde == 0 { s } else { format!("… {s}") }
}

fn phrases(texte: &str) -> Vec<&str> {
    let mut v = vec![];
    for ligne in texte.lines() {
        let mut debut = 0;
        let mut avant = ' ';
        for (i, c) in ligne.char_indices() {
            if c == ' ' && ".!?…»".contains(avant) && ligne[i..].trim_start().chars().next().is_some_and(|x| x.is_uppercase() || "«—–".contains(x)) {
                v.push(ligne[debut..i].trim());
                debut = i;
            }
            avant = c;
        }
        v.push(ligne[debut..].trim());
    }
    v.retain(|p| !p.is_empty());
    v
}

// --------------------------------------------------------------- interprète

/// Demande à l'IA ce que veut faire le joueur.
pub fn demande_action(p: &Partie, journal: &[Entree], intention: &str, taille: usize) -> Vec<Message> {
    let t = p.theme();
    let en_combat = p.combat.is_some();
    let effets: &[(GenreEffet, &str)] = if en_combat { &GenreEffet::COMBAT } else { &GenreEffet::MONDE };
    let lignes = |v: Vec<String>| v.join("\n");
    let effets = lignes(effets.iter().map(|(g, d)| format!("- {} : {d}", id(g))).collect());
    let competences = lignes(Competence::TOUTES.iter().map(|c| format!("- {} : {}", id(c), t.competence(*c))).collect());
    // Les lieux lointains passent par l'effet « aller » : leur liste serait longue, et n'apprendrait rien.
    let actions = lignes(p.choix().iter().enumerate().filter(|(_, c)| !matches!(c.action, Action::Itineraire { .. })).map(|(i, c)| format!("{}. {}{}", i + 1, if c.categorie == Categorie::Acheter { "Acheter : " } else { "" }, c.libelle)).collect());
    let magie = magie_possible(p);
    let actions = if magie.is_empty() { actions } else { format!("{actions}\n{}", sorts_numerotes(p)) };
    let moment = if en_combat {
        "Un combat est en cours : attaquer, se protéger, parlementer et fuir sont toujours possibles."
    } else {
        "Poser une question, discuter ou se renseigner auprès d'un habitant présent : ajoute dans reussite l'effet « information », avec son nom pour cible.\n\
Proposer à un habitant de rejoindre le groupe pour de bon : c'est l'action « Recruter » de la liste, si elle y est.\n\
Attaquer quelqu'un, ou riposter dans une bagarre racontée juste avant : l'effet « combattre »."
    };
    let moment = &format!("{moment}{magie}");
    let c = consigne("comprendre");
    let prise = c.systeme.len() + c.demande.len() + effets.len() + competences.len() + moment.len() + actions.len() + intention.len();
    let s = situation(p, journal, u64::MAX, taille.saturating_sub(prise).max(2500), false);
    consignes::messages(&c, &[
        ("competences", &competences), ("effets", &effets), ("moment", moment), ("monde", &s.monde), ("situation", &s.valeur(&c)), ("deja_lu", &s.passe), ("actions", &actions), ("texte", intention.trim()),
    ])
}

/// Ce que le conteur doit savoir de la magie : ce qui brille, ce qui agit, ce que chacun sait faire.
fn magie_du_groupe(p: &Partie, t: &Theme) -> Vec<String> {
    let noms = |v: &mut dyn Iterator<Item = &str>| v.take(8).collect::<Vec<_>>().join(", ");
    let mut v = vec![];
    for h in p.groupe.iter().filter(|h| h.debout()) {
        let mut l = vec![];
        if !h.sorts.is_empty() && h.niveau(Competence::Pouvoir) > 0 {
            l.push(format!("connaît les sorts {}", noms(&mut h.sorts.iter().filter_map(|s| t.sort(s)).map(|s| s.nom.as_str()))));
        }
        if !h.porte.is_empty() {
            l.push(format!("porte sur soi {}", noms(&mut h.porte.iter().map(|o| o.nom_vu()))));
        }
        if !h.charmes.is_empty() {
            l.push(format!("est sous l'effet de {}", noms(&mut h.charmes.iter().map(|c| c.source.as_str()))));
        }
        if !l.is_empty() {
            v.push(format!("{} {}.", h.nom, l.join(" ; ")));
        }
    }
    if !p.sac.is_empty() {
        v.push(format!("Objets magiques dans le sac : {}.", noms(&mut p.sac.iter().map(|o| o.nom_vu()))));
    }
    v
}

pub(crate) fn id<T: Serialize>(x: &T) -> String {
    serde_json::to_value(x).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}
fn depuis_id<T: DeserializeOwned>(v: &Value) -> Option<T> {
    let s = simplifier(v.as_str()?).replace([' ', '-'], "_");
    serde_json::from_value(Value::String(s)).ok()
}
pub(crate) fn mot(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_string()
}

/// L'objet JSON contenu dans une réponse, même entourée de texte.
fn objet_json(reponse: &str) -> Option<Value> {
    let (a, b) = (reponse.find('{')?, reponse.rfind('}')?);
    serde_json::from_str::<Value>(reponse.get(a..=b)?).ok().filter(Value::is_object)
}

fn lire_competence(t: &Theme, v: &Value) -> Option<Competence> {
    depuis_id(v).or_else(|| trouver(Competence::TOUTES.iter().enumerate().map(|(i, c)| (i, t.competence(*c))), v.as_str()?).map(|i| Competence::TOUTES[i]))
}

/// Celui qui agit : le personnage nommé, sinon le plus doué pour cette compétence.
fn lire_acteur(p: &Partie, nom: &str, c: Competence) -> usize {
    let debout = || p.groupe.iter().enumerate().filter(|(_, h)| h.debout());
    trouver(debout().map(|(i, h)| (i, h.nom.as_str())), nom).or_else(|| debout().max_by_key(|(_, h)| h.chance_brute(c)).map(|x| x.0)).unwrap_or(0)
}

/// Les sorts connus, à la suite des actions de la liste.
fn sorts_numerotes(p: &Partie) -> String {
    let (t, n) = (p.theme(), p.choix().len());
    p.sorts_offerts().iter().enumerate().map(|(i, (q, s))| format!("{}. Lancer le sort « {} » ({}) : {}", n + i + 1, s.nom, p.groupe[*q].nom, s.en_mots(&t))).collect::<Vec<_>>().join("\n")
}

/// Comment dire un sort, quand quelqu'un peut en lancer. Vide sinon.
fn magie_possible(p: &Partie) -> String {
    let noms: Vec<&str> = p.lanceurs().into_iter().map(|q| p.groupe[q].nom.as_str()).collect();
    if noms.is_empty() {
        return String::new();
    }
    let familles = GenreCharme::TOUS.iter().map(|f| format!("- {} (force 1{}) : {}", id(&f.genre), if f.force_max > 1 { format!(" à {}", f.force_max) } else { String::new() }, f.aide)).collect::<Vec<_>>().join("\n");
    let sur = Sur::tous().map(|s| id(&s)).collect::<Vec<_>>().join(", ");
    let cibles = Cible::TOUTES.iter().map(|(c, n)| format!("{} ({n})", id(c))).collect::<Vec<_>>().join(", ");
    format!(
        "\nMagie : {} {} lancer des sorts.\n\
Un sort de la liste : choix = son numéro, et ajoute \"cible\":\"nom de celui, celle ou ce qu'il vise\".\n\
Un sort que le joueur décrit lui-même et qui n'est pas dans la liste : choix 0, et ajoute \"cible\" et \
\"sort\":{{\"nom\":\"...\",\"effets\":[{{\"type\":\"blesser\",\"force\":2,\"cible\":\"adversaire\"}}]}}. \
De 1 à 3 effets, à la mesure de ce que dit le texte : le programme en calcule le coût et la difficulté. N'ajoute jamais « sort » si le texte ne parle pas de magie.\n\
Types d'effets magiques :\n{familles}\n\
Pour ameliorer seulement, ajoute \"sur\", un seul parmi {sur} (de 1 à 3, mais de 1 à 20 pour defense et vie), et \"minutes\".\n\
Cibles d'un effet : {cibles}.",
        recit::enumerer(&noms),
        if noms.len() > 1 { "peuvent" } else { "peut" },
    )
}

/// Ce que vise un sort, d'après le nom écrit par l'IA.
fn lire_vise(p: &Partie, qui: usize, s: &Sort, nom: &str) -> Vise {
    let v = p.visees(qui, s, crate::magie::Source::Energie { manque: 0 }).unwrap_or_default();
    trouver(v.iter().enumerate().map(|(i, x)| (i, x.nom.as_str())), nom).or((v.len() == 1).then_some(0)).map_or(Vise::Rien, |i| v[i].vise)
}

/// Le sort que l'IA a compris, connu ou inventé.
fn lire_sort(p: &Partie, v: &Value, choix: usize) -> Option<GesteMagie> {
    let lanceurs = p.lanceurs();
    let voulu = trouver(lanceurs.iter().map(|q| (*q, p.groupe[*q].nom.as_str())), &mot(&v["personnage"]));
    let w = &v["sort"];
    let cible = [&v["cible"], &w["cible"], &v["reussite"][0]["cible"]].into_iter().map(mot).find(|c| !c.is_empty()).unwrap_or_default();
    let offerts = p.sorts_offerts();
    let lancer = |q: usize, s: &Sort| GesteMagie::Lancer { personnage: q, sort: s.id.clone(), vise: lire_vise(p, q, s, &cible) };
    if let Some((q, s)) = choix.checked_sub(p.choix().len() + 1).and_then(|i| offerts.get(i)) {
        // Le même sort, par celui que le joueur a nommé.
        let q = offerts.iter().find(|(x, y)| Some(*x) == voulu && y.id == s.id).map_or(*q, |x| x.0);
        return Some(lancer(q, s));
    }
    let nom = mot(if w.is_string() { w } else { &w["nom"] });
    let connu = |q: &usize| {
        let t = p.theme();
        p.groupe[*q].sorts.iter().filter_map(|s| t.sort(s)).find(|s| simplifier(&s.nom) == simplifier(&nom)).cloned()
    };
    if let Some((q, s)) = voulu.iter().chain(&lanceurs).find_map(|q| Some((*q, connu(q)?))) {
        return Some(lancer(q, &s));
    }
    let effets: Vec<Charme> = w["effets"]
        .as_array()?
        .iter()
        .filter_map(|e| {
            let genre = depuis_id(&e["type"]).or_else(|| trouver(GenreCharme::TOUS.iter().enumerate().map(|(i, f)| (i, f.nom)), e["type"].as_str()?).map(|i| GenreCharme::TOUS[i].genre))?;
            let force = e["force"].as_i64().or_else(|| e["force"].as_str()?.trim().parse().ok()).unwrap_or(match depuis_id::<Force>(&e["force"]) {
                Some(Force::Petite) => 1,
                Some(Force::Grande) => 3,
                _ => 2,
            });
            Some(Charme { genre, sur: depuis_id(&e["sur"]), force: force.clamp(1, 20) as i32, cible: depuis_id(&e["cible"]).unwrap_or_default(), minutes: e["minutes"].as_i64().unwrap_or(0) })
        })
        .collect();
    if effets.is_empty() {
        return None;
    }
    let mut sort = Sort { nom, effets, niveau: 1, ..Default::default() };
    sort.borner();
    let qui = voulu.or_else(|| lanceurs.iter().copied().max_by_key(|q| p.groupe[*q].niveau(Competence::Pouvoir)))?;
    let vise = lire_vise(p, qui, &sort, &cible);
    Some(GesteMagie::Inventer { personnage: qui, sort, vise })
}

/// Lit la réponse de l'interprète. `None` : illisible, à redemander.
pub fn lire_action(p: &Partie, reponse: &str, intention: &str) -> Option<Action> {
    let v = objet_json(reponse)?;
    let numero = v["choix"].as_u64().or_else(|| v["choix"].as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0) as usize;
    if let Some(c) = numero.checked_sub(1).and_then(|i| p.choix().into_iter().nth(i)) {
        let qui = trouver(c.acteurs.iter().map(|a| (a.personnage, a.nom.as_str())), &mot(&v["personnage"]));
        return Some(match qui {
            Some(q) => c.action.par(q),
            None => c.action,
        });
    }
    if let Some(faire) = lire_sort(p, &v, numero) {
        return Some(Action::Magie { faire });
    }
    // Ni choix ni rien d'utilisable : ce n'est pas une réponse.
    if v.get("epreuve").is_none() && v.get("reussite").is_none() {
        return None;
    }
    let t = p.theme();
    let competence = lire_competence(&t, &v["competence"]).unwrap_or(Competence::Perception);
    let epreuve = if simplifier(&mot(&v["epreuve"])).starts_with("sans") || v["epreuve"].is_null() { None } else { Some(depuis_id(&v["epreuve"]).unwrap_or(Epreuve::Normale)) };
    let effets = |v: &Value| -> Vec<Effet> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| Some(Effet { genre: depuis_id(&e["type"])?, cible: mot(&e["cible"]), force: depuis_id::<Force>(&e["force"]).unwrap_or_default() }))
            .collect()
    };
    let plan = Plan {
        personnage: lire_acteur(p, &mot(&v["personnage"]), competence),
        competence,
        epreuve,
        duree: v["duree"].as_i64().unwrap_or(0),
        reussite: effets(&v["reussite"]),
        echec: effets(&v["echec"]),
        souvenir_reussite: mot(&v["souvenir_reussite"]),
        souvenir_echec: mot(&v["souvenir_echec"]),
    };
    Some(Action::Libre { plan, intention: intention.into() })
}

/// Quand l'IA ne répond pas utilement : l'action est tentée quand même, sans effet chiffré.
pub fn action_de_repli(p: &Partie, intention: &str) -> Action {
    let noms = p.groupe.iter().enumerate().filter(|(_, h)| h.debout());
    let texte = simplifier(intention);
    let qui = noms.clone().find(|(_, h)| texte.contains(&simplifier(&h.nom))).or_else(|| noms.clone().next()).map_or(0, |x| x.0);
    let competence = Competence::TOUTES.into_iter().max_by_key(|c| p.groupe[qui].chance_brute(*c)).unwrap();
    let plan = Plan {
        personnage: qui,
        competence,
        epreuve: Some(Epreuve::Normale),
        duree: 10,
        reussite: vec![],
        echec: vec![],
        souvenir_reussite: format!("Réussi : {}", couper(intention.trim(), 200)),
        souvenir_echec: format!("Échoué : {}", couper(intention.trim(), 200)),
    };
    Action::Libre { plan, intention: intention.into() }
}

// ------------------------------------------------------------------ conteur

/// Entrées envoyées au plus en une fois au conteur.
const FAITS_MAX: usize = 60;

/// Y a-t-il quelque chose à raconter ? En combat, seuls les moments marquants le méritent.
fn merite_un_recit(p: &Partie, faits: &[&Entree]) -> bool {
    use GenreEntree::*;
    let marquant = |e: &&Entree| e.genre == Action || e.genre == Recit || e.tirage.as_ref().is_some_and(|t| matches!(t.issue, Issue::Exceptionnelle | Issue::EchecCritique));
    if p.combat.is_some() { faits.iter().any(marquant) } else { faits.iter().any(|e| !matches!(e.genre, Info | Image | Geste)) }
}

/// Longueur du récit : un petit geste dans un lieu déjà décrit ne mérite pas un paragraphe,
/// et l'IA à qui on en demande un le remplit avec ce qu'elle a déjà dit.
fn longueur(p: &Partie, faits: &[&Entree], avant: Option<&Entree>) -> &'static str {
    let ailleurs = avant.is_none_or(|a| faits.iter().any(|f| f.lieu != a.lieu));
    let marquant = faits.iter().any(|e| {
        e.genre == GenreEntree::Combat || e.texte.starts_with("Salle ") || e.tirage.as_ref().is_some_and(|t| matches!(t.issue, Issue::Exceptionnelle | Issue::EchecCritique))
    });
    let place: usize = faits.iter().filter(|e| e.genre != GenreEntree::Geste).map(|e| e.texte.chars().count()).sum();
    if ailleurs || marquant || place > 450 {
        "de 60 à 150 mots, moins si le moment est bref."
    } else if place > 220 || (p.presents().next().is_some() && faits.iter().any(|e| e.genre == GenreEntree::Action)) {
        "de 30 à 90 mots. Le joueur connaît déjà le décor : ne le redécris pas."
    } else {
        "une à trois phrases courtes. C'est un petit geste dans un décor que le joueur connaît déjà : ne redécris ni le lieu, ni l'ambiance, ni les personnages ; raconte seulement ce qui change."
    }
}

/// Le récit à demander à l'IA. `reprise` : raconter autrement ce qui commence à cette entrée.
/// `insister` : la réponse précédente répétait un passage déjà lu ; on ne le lui montre plus.
pub fn demande_recit(p: &Partie, journal: &[Entree], reprise: Option<u64>, taille: usize, insister: bool) -> Option<DemandeRecit> {
    let ancien = reprise.and_then(|d| journal.iter().rev().find(|e| e.genre == GenreEntree::Conte && e.depuis == Some(d)));
    let fin = ancien.map_or(u64::MAX, |a| a.n);
    let debut = reprise.unwrap_or(p.racontee + 1);
    let faits: Vec<&Entree> = journal.iter().filter(|e| e.n >= debut && e.n <= fin && !matches!(e.genre, GenreEntree::Conte | GenreEntree::Image)).collect();
    let faits = &faits[faits.len().saturating_sub(FAITS_MAX)..];
    if faits.is_empty() || (reprise.is_none() && !merite_un_recit(p, faits)) {
        return None;
    }
    let depuis = reprise.unwrap_or(faits[0].n);
    let moment = if p.combat.is_some() {
        "Un combat est en cours et n'est pas fini : ne raconte ni victoire, ni fuite, ni reddition, et arrête-toi avant le prochain coup."
    } else if p.menace.is_some() {
        "Le danger repéré n'a pas encore vu le groupe : ne raconte ni assaut ni coups, laisse le joueur décider."
    } else if p.chapitre_fini && reprise.is_none() {
        "C'est la fin d'un chapitre : raconte d'abord la victoire, puis arrête-toi net sur la dernière image des faits, inquiétante, sans rien expliquer ni résoudre."
    } else {
        "Le combat raconté dans les faits, s'il y en a un, est terminé. N'ajoute ni assaut, ni coups échangés, ni adversaire qui surgit."
    };
    let c = consigne("raconter");
    let decisions = if ancien.is_some() { crate::pnj::RECIT_SEUL.into() } else { crate::pnj::consigne(p) };
    let femmes = p.groupe.iter().filter(|h| h.vivant()).all(|h| h.genre == Genre::Feminin);
    // Le groupe a changé de lieu : qui est venu, qui est resté.
    let precedente = journal.iter().rev().find(|e| e.n < depuis);
    let longueur = longueur(p, faits, precedente);
    let avant = faits[0].lieu.filter(|l| *l != p.lieu).or_else(|| precedente.and_then(|e| e.lieu).filter(|l| *l != p.lieu));
    let voyage = avant.filter(|_| p.donjon.is_none() && reprise.is_none()).map(|l| {
        let avec: Vec<&str> = p.presents().filter(|(_, h)| h.suit).map(|(_, h)| h.nom.as_str()).collect();
        let avec = if avec.is_empty() { "Aucun habitant n'est venu avec lui.".to_string() } else { format!("Seuls l'accompagnent : {}.", avec.join(", ")) };
        format!("À savoir : le groupe a quitté ce lieu : {}. {avec} Les gens rencontrés là-bas y sont restés.", p.monde.lieux[l].nom)
    });
    let mut faits: String = faits.iter().map(|e| fait(e)).chain(voyage).collect::<Vec<_>>().join("\n");
    if faits.chars().count() > 5000 {
        let n = faits.chars().count();
        faits = format!("{}\n[…]\n{}", faits.chars().take(1500).collect::<String>(), faits.chars().skip(n - 3300).collect::<String>());
    }
    let prise = c.systeme.len() + c.demande.len() + decisions.len() + faits.len();
    let s = situation(p, journal, depuis, taille.saturating_sub(prise).max(2500), true);
    let suites = ancien.map_or(String::new(), |a| journal.iter().filter(|e| e.n > a.n).take_while(|e| e.genre == GenreEntree::Info).map(|e| e.texte.as_str()).collect::<Vec<_>>().join(" "));
    let refusee = ancien.filter(|_| !insister).map_or(String::new(), |a| couper(&a.texte, 1500));
    let messages = consignes::messages(&c, &[
        ("tonalite", p.tonalite.nom()),
        ("consigne_tonalite", p.tonalite.consigne()),
        ("moment", moment),
        ("accord_du_groupe", if femmes { "« Vous » désigne ici un groupe de femmes : vous êtes arrivées." } else { "" }),
        ("longueur", longueur),
        ("decisions", &decisions),
        ("monde", &s.monde),
        ("situation", &s.valeur(&c)),
        ("deja_lu", if insister { "" } else { &s.passe }),
        ("faits", &faits),
        ("suites", &suites),
        ("version_refusee", &refusee),
        ("insistance", if insister { "Attention : ta première réponse répétait un récit que le joueur a déjà lu. Écris autre chose, avec d'autres mots, en restant bref." } else { "" }),
    ]);
    Some(DemandeRecit { depuis, messages })
}

/// Récits passés auxquels un nouveau est comparé.
const RECITS_COMPARES: usize = 8;

/// La réponse redonne-t-elle, à peu de chose près, un récit déjà lu ?
pub fn recit_repete(journal: &[Entree], reponse: &str) -> bool {
    let suites = |s: &str| -> Vec<Vec<String>> {
        let mots: Vec<String> = crate::libre::simplifier(s).split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(String::from).collect();
        if mots.len() < 4 { vec![mots] } else { mots.windows(4).map(<[String]>::to_vec).collect() }
    };
    let neuf = suites(&nettoyer_recit(crate::pnj::separer(reponse).0));
    if neuf[0].is_empty() {
        return false;
    }
    let lus: std::collections::HashSet<Vec<String>> = journal.iter().rev().filter(|e| e.genre == GenreEntree::Conte).take(RECITS_COMPARES).flat_map(|e| suites(&e.texte)).collect();
    neuf.iter().filter(|s| lus.contains(*s)).count() * 2 >= neuf.len()
}

fn fait(e: &Entree) -> String {
    let issue = match &e.tirage {
        None => String::new(),
        Some(t) => format!(
            " ({}, {} : {})",
            t.qui,
            t.quoi.to_lowercase(),
            match t.issue {
                Issue::Exceptionnelle => "réussite exceptionnelle",
                Issue::Reussite => "réussite",
                Issue::Echec => "échec",
                Issue::EchecCritique => "échec critique",
            }
        ),
    };
    match e.genre {
        GenreEntree::Action => format!("Le joueur a écrit : « {} »", e.texte),
        GenreEntree::Info => format!("À savoir : {}", e.texte),
        _ => format!("{}{issue}", e.texte),
    }
}

/// Retire ce que certains modèles ajoutent autour du récit.
pub fn nettoyer_recit(s: &str) -> String {
    let mut s = s.trim();
    // Réflexion visible de certains modèles locaux.
    if let Some(i) = s.rfind("</think>") {
        s = s[i + 8..].trim();
    }
    s.lines().filter(|l| !l.trim_start().starts_with('#')).map(|l| l.replace("**", "")).collect::<Vec<_>>().join("\n").trim().to_string()
}

// ------------------------------------------------------------------- débuts

/// Trois débuts d'aventure pour ce groupe.
pub fn demande_debuts(o: &Options, idee: &str) -> Option<Vec<Message>> {
    let t = Theme::trouver(&o.theme).ok()?;
    let groupe: String = o
        .groupe
        .iter()
        .map(|f| {
            let a = t.archetypes.iter().find(|a| a.id == f.archetype).map_or("", |a| a.nom.as_str());
            format!("- {}, {}, {}{}. {}\n", f.nom, f.genre.mot(), race_choisie(&t, f), t.accorder(a, f.genre).to_lowercase(), f.description)
        })
        .collect();
    Some(consignes::messages(&consigne("debuts"), &[
        ("tonalite", o.tonalite.nom()),
        ("consigne_tonalite", o.tonalite.consigne()),
        ("univers", &format!("{}. {} {}", t.nom, t.description, o.type_monde.phrase())),
        ("groupe", groupe.trim_end()),
        ("idee", &couper(idee.trim(), 1500)),
    ]))
}

pub fn lire_debuts(reponse: &str) -> Vec<String> {
    let s = nettoyer_recit(reponse);
    let mut v = vec![String::new()];
    for l in s.lines() {
        if l.trim().len() >= 3 && l.trim().chars().all(|c| "-*_—".contains(c)) {
            v.push(String::new());
        } else {
            let d = v.last_mut().unwrap();
            d.push_str(l);
            d.push('\n');
        }
    }
    v.into_iter().map(|d| d.trim().to_string()).filter(|d| d.chars().count() > 30).take(3).collect()
}

// ------------------------------------------------------------ personnages

/// « naine, » : la race voulue à la création, même inventée par le joueur.
fn race_choisie(t: &Theme, f: &Fiche) -> String {
    match trouver_race(&t.races, &f.race) {
        Some(r) => r.accorder(f.genre).to_lowercase() + ", ",
        None if f.race.trim().is_empty() => String::new(),
        None => format!("{} ({}), ", f.race.trim(), couper(f.race_description.trim(), 300)),
    }
}

/// Un personnage du groupe, inventé ou complété à partir de ce que le joueur a déjà écrit.
pub fn demande_personnage(o: &Options, numero: usize, idee: &str) -> Option<Vec<Message>> {
    let t = Theme::trouver(&o.theme).ok()?;
    let f = o.groupe.get(numero)?;
    let archetypes: String = t.archetypes.iter().map(|a| format!("- {} : {} {}\n", a.id, a.nom, a.description)).collect();
    let races: String = t.races.iter().map(|r| format!("- {} : {}\n", r.id, couper(&r.apparence, 120))).collect();
    let caracs = Carac::TOUTES.iter().map(|c| c.id()).collect::<Vec<_>>().join(", ");
    let competences = Competence::TOUTES.iter().map(|c| format!("{} ({})", c.id(), t.competence(*c))).collect::<Vec<_>>().join(", ");
    let mut texte = String::new();
    if !f.nom.trim().is_empty() {
        texte += &format!("Nom, à garder : {}\n", f.nom.trim());
    }
    if f.genre != Genre::NonPrecise {
        texte += &format!("Genre, à garder : {}\n", f.genre.nom().to_lowercase());
    }
    if !f.race.trim().is_empty() {
        texte += &format!("Race, à garder : {}\n", race_choisie(&t, f).trim_end_matches(", "));
    }
    if !f.archetype.is_empty() {
        texte += &format!("Archétype, à garder : {}\n", f.archetype);
    }
    if !f.description.trim().is_empty() {
        texte += &format!("Description, à garder et à enrichir : {}\n", couper(f.description.trim(), 1500));
    }
    let autres: Vec<&str> = o.groupe.iter().enumerate().filter(|(i, x)| *i != numero && !x.nom.trim().is_empty()).map(|(_, x)| x.nom.trim()).collect();
    if !autres.is_empty() {
        texte += &format!("Compagnons, à ne pas recopier : {}\n", autres.join(", "));
    }
    Some(consignes::messages(&consigne("personnage"), &[
        ("univers", &format!("{}. {}", t.nom, t.description)),
        ("tonalite", o.tonalite.nom()),
        ("races", races.trim_end()),
        ("archetypes", archetypes.trim_end()),
        ("caracteristiques", &caracs),
        ("points_caracteristiques", &TOTAL_CARACS.to_string()),
        ("competences", &competences),
        ("points_competences", &TOTAL_COMPETENCES.to_string()),
        ("decide", texte.trim_end()),
        ("idee", &couper(idee.trim(), 1000)),
    ]))
}

/// Le personnage proposé, ramené dans les règles. Ce que le joueur avait décidé l'emporte.
pub fn lire_personnage(o: &Options, numero: usize, reponse: &str) -> Option<Fiche> {
    let t = Theme::trouver(&o.theme).ok()?;
    let f = o.groupe.get(numero)?;
    let v = objet_json(reponse)?;
    let lu = |k: &str| v[k].as_str().unwrap_or_default().trim().to_string();
    let garde = |joueur: &str, ia: String| if joueur.trim().is_empty() { ia } else { joueur.trim().to_string() };
    let nom: String = garde(&f.nom, lu("nom")).chars().take(40).collect();
    let vise = crate::libre::simplifier(&lu("archetype"));
    let a = t
        .archetypes
        .iter()
        .find(|a| a.id == f.archetype)
        .or_else(|| t.archetypes.iter().find(|a| vise == a.id || vise == crate::libre::simplifier(&a.nom) || vise == crate::libre::simplifier(&t.accorder(&a.nom, Genre::Feminin))))
        .or(t.archetypes.first())?;
    let nombre = |v: &serde_json::Value| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).map(|x| x.round() as i32);
    let mut caracs = a.caracs.clone();
    for c in Carac::TOUTES {
        if let Some(n) = nombre(&v["caracs"][c.id()]) {
            caracs.insert(c, n.clamp(2, 9));
        }
    }
    // Les points de trop sont repris aux plus fortes, ceux qui manquent vont aux plus faibles.
    while caracs.values().sum::<i32>() > TOTAL_CARACS {
        *caracs.values_mut().max().unwrap() -= 1;
    }
    while caracs.values().sum::<i32>() < TOTAL_CARACS {
        *caracs.values_mut().min().unwrap() += 1;
    }
    let mut competences: std::collections::BTreeMap<Competence, u8> =
        Competence::TOUTES.into_iter().filter_map(|c| Some((c, nombre(&v["competences"][c.id()])?.clamp(0, 3) as u8))).filter(|x| x.1 > 0).collect();
    if competences.is_empty() {
        competences = a.competences.clone();
    }
    while competences.values().map(|n| i32::from(*n)).sum::<i32>() > TOTAL_COMPETENCES {
        let c = *competences.iter().min_by_key(|(_, n)| **n).unwrap().0;
        let n = competences.get_mut(&c).unwrap();
        *n -= 1;
        if *n == 0 {
            competences.remove(&c);
        }
    }
    let nom = if nom.is_empty() { t.prenoms.first()?.clone() } else { nom };
    let genre = if f.genre == Genre::NonPrecise { Genre::lire(&lu("genre")).unwrap_or_default() } else { f.genre };
    let race = if f.race.trim().is_empty() { trouver_race(&t.races, &lu("race")).or(t.races.first()).map_or(String::new(), |r| r.id.clone()) } else { f.race.clone() };
    Some(Fiche { race, race_description: f.race_description.clone(), nom, archetype: a.id.clone(), genre, description: { let d = lu("description"); if d.is_empty() { f.description.clone() } else { d } }, caracs: Some(caracs), competences: Some(competences), sorts: f.sorts.clone(), traits: f.traits.clone(), traits_ia: crate::apparence::lire_ia(&v) })
}
