//! Ce qu'on demande à l'IA, et comment on lit ses réponses.
//!
//! L'IA a deux métiers. L'interprète traduit ce que le joueur écrit en une action
//! ou un plan ; le conteur met en mots ce que le programme a décidé. Aucun des deux
//! ne modifie la partie : une réponse illisible ne peut rien casser.
use crate::donjon::Contenu;
use crate::libre::{Effet, Force, GenreEffet, Plan, simplifier, trouver};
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

/// Tout ce que l'IA doit savoir, en `taille` caractères environ. Les secrets que le
/// groupe ignore (passages cachés, gardien, lieux inconnus) n'y figurent pas.
pub(crate) fn situation(p: &Partie, journal: &[Entree], jusque: u64, taille: usize) -> String {
    let t = p.theme();
    let l = &p.monde.lieux[p.lieu];
    let mut v = vec![
        format!("Univers : {}. {}", t.nom, t.description),
        format!("Moment : jour {}, {} h {:02}, {}.", p.jour(), p.minutes / 60 % 24, p.minutes % 60, p.meteo),
        format!("Lieu : {} ({}), contrée {}. {}", l.nom, l.sorte.to_lowercase(), p.monde.contrees[l.contree], l.description),
    ];
    if !p.univers.is_empty() {
        v.insert(1, format!("Ce monde, selon le joueur, à respecter : {}", couper(&p.univers, taille / 8)));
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
        v.push(format!("Début de l'histoire : {}", couper(&p.debut, 900)));
    }
    v.push("Groupe du joueur :".into());
    let mut races = std::collections::BTreeSet::new();
    for h in p.groupe.iter().filter(|h| h.etat != Etat::Parti) {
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
        let desc = if h.description.is_empty() { String::new() } else { format!(" {}", couper(&h.description, 200)) };
        v.push(format!("- {}, {}, {}{}, {etat}. Arme : {arme}. Points forts : {}.{desc}", h.nom, h.genre.mot(), race(p, &h.race, h.genre), h.archetype.to_lowercase(), doues.join(", ").to_lowercase()));
    }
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
        .filter(|h| h.rencontre && !h.mort && h.recrute.is_none() && (h.lieu != p.lieu || h.absent == Some(p.jour()) || (p.donjon.is_some() && !h.suit)))
        .rev()
        .take(12)
        .map(|h| if h.lieu == p.lieu && p.donjon.is_none() { format!("{} (parti pour la journée)", h.nom) } else { format!("{} ({})", h.nom, p.monde.lieux[h.lieu].nom) })
        .collect();
    if !ailleurs.is_empty() {
        v.push(format!("ABSENTS, restés ailleurs, qui ne peuvent ni apparaître ni parler ici : {}.", ailleurs.join(", ")));
    }
    for r in p.races.iter().filter(|r| races.contains(r.id.as_str()) && (!r.apparence.is_empty() || !r.particularites.is_empty())).take(5) {
        v.push(format!("Race « {} » : {} {}", r.nom, couper(&r.apparence, 160), couper(&r.particularites, 120)));
    }
    for q in &p.monde.quetes {
        let etat = match q.etat {
            EtatQuete::Cachee | EtatQuete::Rendue => continue,
            EtatQuete::Proposee => "proposée, pas encore acceptée",
            EtatQuete::Acceptee => "en cours",
            EtatQuete::Accomplie => "accomplie, à annoncer",
            EtatQuete::Perdue => "perdue",
        };
        let h = &p.monde.habitants[q.donneur];
        v.push(format!("Quête {etat} : {}, pour {} ({}).", q.titre, h.nom, p.monde.lieux[h.lieu].nom));
    }
    let connus: Vec<&str> = p.monde.lieux.iter().filter(|l| l.connu && l.contree == p.monde.lieux[p.lieu].contree).map(|l| l.nom.as_str()).collect();
    v.push(format!("Lieux connus : {}.", connus.join(", ")));

    let appris: Vec<String> = p.informations.iter().rev().take(6).map(|i| format!("{} ({})", i.texte.trim_end_matches('.'), i.source)).collect();
    if !appris.is_empty() {
        v.push(format!("Déjà appris par le groupe : {}.", couper(&appris.join(" ; "), 900)));
    }

    let mut s = couper(&v.join("\n"), taille * 2 / 3);
    // Le passé, du plus récent au plus ancien, tant qu'il reste de la place.
    let mut place = taille.saturating_sub(s.chars().count());
    let mut garder = |lignes: Vec<String>, part: usize| {
        let mut budget = place * part / 100;
        let mut g = vec![];
        for l in lignes {
            let n = l.chars().count() + 1;
            if n > budget {
                break;
            }
            budget -= n;
            place -= n;
            g.push(l);
        }
        g.reverse();
        g.join("\n")
    };
    let souvenirs = garder(p.souvenirs.iter().rev().map(|x| format!("- {x}")).collect(), 35);
    let passe = garder(passe(journal, jusque), 100);
    if !souvenirs.is_empty() {
        s += &format!("\n\nCe que le monde retient :\n{souvenirs}");
    }
    if !passe.is_empty() {
        s += &format!("\n\nDerniers événements :\n{passe}");
    }
    s
}

/// « naine, », ou rien.
fn race(p: &Partie, id: &str, genre: Genre) -> String {
    let r = p.race_de(id, genre);
    if r.is_empty() { r } else { format!("{r}, ") }
}

/// Le récit déjà lu par le joueur, du plus récent au plus ancien : les contes de
/// l'IA remplacent les phrases du programme qu'ils racontent.
fn passe(journal: &[Entree], jusque: u64) -> Vec<String> {
    let mut v = vec![];
    let mut couvert: Option<(u64, u64)> = None;
    for e in journal.iter().rev().filter(|e| e.n < jusque).take(150) {
        if e.genre == GenreEntree::Conte {
            // Une version remplacée par « Raconter autrement » ne compte plus.
            if couvert.is_some_and(|(a, _)| Some(a) == e.depuis) {
                continue;
            }
            couvert = Some((e.depuis.unwrap_or(e.n), e.n));
            v.push(e.texte.clone());
        } else if e.genre == GenreEntree::Image {
        } else if e.genre == GenreEntree::Action {
            v.push(format!("> {}", e.texte));
        } else if e.genre != GenreEntree::Info && !couvert.is_some_and(|(a, b)| (a..=b).contains(&e.n)) {
            v.push(e.texte.clone());
        }
    }
    v
}

// --------------------------------------------------------------- interprète

/// Demande à l'IA ce que veut faire le joueur.
pub fn demande_action(p: &Partie, journal: &[Entree], intention: &str, taille: usize) -> Vec<Message> {
    let t = p.theme();
    let en_combat = p.combat.is_some();
    let effets: &[(GenreEffet, &str)] = if en_combat { &GenreEffet::COMBAT } else { &GenreEffet::MONDE };
    let effets: String = effets.iter().map(|(g, d)| format!("- {} : {d}\n", id(g))).collect();
    let competences: String = Competence::TOUTES.iter().map(|c| format!("- {} : {}\n", id(c), t.competence(*c))).collect();
    let systeme = format!(
        "Tu es l'arbitre d'un jeu de rôle. Le joueur dirige un groupe et écrit librement ce que font ses personnages. \
Tu traduis son texte en une action de jeu. Tu ne racontes rien et tu ne décides pas si l'action réussit : le programme lance les dés.\n\
\n\
Règle première : le joueur est totalement libre. Aucune action n'est refusée, jugée ou remplacée par une autre plus sage. \
Trahir, voler, chanter, creuser, négocier avec un monstre, ne rien faire : tout se tente. Si c'est très improbable, l'épreuve est « extreme », c'est tout.\n\
\n\
Réponds uniquement par un objet JSON, sans aucun texte autour :\n\
{{\"choix\":0,\"personnage\":\"nom\",\"competence\":\"...\",\"epreuve\":\"...\",\"duree\":10,\
\"reussite\":[{{\"type\":\"...\",\"cible\":\"...\",\"force\":\"moyenne\"}}],\"echec\":[],\
\"souvenir_reussite\":\"...\",\"souvenir_echec\":\"...\"}}\n\
\n\
choix : le numéro d'une action de la liste seulement si le texte dit exactement la même chose, sans rien de plus. Sinon 0.\n\
personnage : le nom de celui qui agit ; s'il n'est pas dit, le plus doué pour cela.\n\
competence : une seule, parmi :\n{competences}\
epreuve : sans, tres_facile, facile, normale, difficile ou extreme. « sans » pour parler, observer ce qui est visible, demander, donner, se déplacer, ou tout ce que n'importe qui réussirait. \
Une bonne idée, un objet adapté ou un habitant bien disposé rendent l'épreuve plus facile ; une idée risquée la rend plus difficile.\n\
duree : en minutes ; 0 pour un geste ou une phrase.\n\
reussite et echec : de 0 à 3 effets, seulement ceux qui découlent vraiment du texte. cible : le nom exact du personnage, de l'habitant, de l'adversaire, de l'objet ou du lieu. force : petite, moyenne ou grande. Types possibles :\n{effets}\
souvenir_reussite et souvenir_echec : une phrase courte au passé si le monde doit s'en souvenir (promesse, mensonge, vol, amitié, objet caché), sinon une chaîne vide."
    );
    let choix = p.choix();
    let mut liste = String::new();
    for (i, c) in choix.iter().enumerate() {
        liste += &format!("{}. {}{}\n", i + 1, if c.categorie == Categorie::Acheter { "Acheter : " } else { "" }, c.libelle);
    }
    let systeme = systeme
        + if en_combat {
            "\nUn combat est en cours : attaquer, se protéger, parlementer et fuir sont toujours possibles."
        } else {
            "\nPoser une question, discuter ou se renseigner auprès d'un habitant présent : ajoute dans reussite l'effet « information », avec son nom pour cible.\n\
Proposer à un habitant de rejoindre le groupe pour de bon : c'est l'action « Recruter » de la liste, si elle y est.\n\
Attaquer quelqu'un, ou riposter dans une bagarre racontée juste avant : l'effet « combattre »."
        };
    let mut texte = situation(p, journal, u64::MAX, taille.saturating_sub(systeme.len() + liste.len() + intention.len()).max(2500));
    texte += &format!("\n\nActions de la liste :\n{liste}\nTexte du joueur :\n« {} »\n\nTa réponse, en JSON :", intention.trim());
    demande(systeme, texte)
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
    if p.combat.is_some() { faits.iter().any(marquant) } else { faits.iter().any(|e| !matches!(e.genre, Info | Image)) }
}

/// Le récit à demander à l'IA. `reprise` : raconter autrement ce qui commence à cette entrée.
pub fn demande_recit(p: &Partie, journal: &[Entree], reprise: Option<u64>, taille: usize) -> Option<DemandeRecit> {
    let ancien = reprise.and_then(|d| journal.iter().rev().find(|e| e.genre == GenreEntree::Conte && e.depuis == Some(d)));
    let fin = ancien.map_or(u64::MAX, |a| a.n);
    let debut = reprise.unwrap_or(p.racontee + 1);
    let faits: Vec<&Entree> = journal.iter().filter(|e| e.n >= debut && e.n <= fin && !matches!(e.genre, GenreEntree::Conte | GenreEntree::Image)).collect();
    let faits = &faits[faits.len().saturating_sub(FAITS_MAX)..];
    if faits.is_empty() || (reprise.is_none() && !merite_un_recit(p, faits)) {
        return None;
    }
    let depuis = reprise.unwrap_or(faits[0].n);
    let combat = if p.combat.is_some() {
        "Un combat est en cours et n'est pas fini : ne raconte ni victoire, ni fuite, ni reddition, et arrête-toi avant le prochain coup."
    } else if p.menace.is_some() {
        "Le danger repéré n'a pas encore vu le groupe : ne raconte ni assaut ni coups, laisse le joueur décider."
    } else {
        "Le combat raconté dans les faits, s'il y en a un, est terminé. N'ajoute ni assaut, ni coups échangés, ni adversaire qui surgit."
    };
    let systeme = format!(
        "Tu es le conteur d'un jeu de rôle. Tu racontes en français, au présent, en t'adressant au groupe par « vous ».\n\
Tonalité {} : {}\n\
\n\
Le programme a déjà décidé de ce qui arrive ; tu mets ces faits en scène, dans l'ordre, sans en changer l'issue.\n\
- Ce qui a réussi a réussi, ce qui a échoué a échoué. N'ajoute ni gain, ni perte, ni blessure, ni mort, ni nouvel adversaire, ni quête.\n\
- Le joueur est seul maître de ses personnages : ne leur prête aucune décision, parole ou pensée qu'il n'a pas écrite. Ses propres mots peuvent être repris en dialogue.\n\
- Les habitants, les adversaires et les créatures sont à toi : ils parlent, réagissent et prennent des initiatives selon leur caractère, leur attitude, ce qu'ils veulent et ce qu'ils ont vécu avec le groupe.\n\
- Si le joueur observe, demande ou bavarde, réponds par ce que ses personnages voient et entendent. Tu peux inventer les détails du décor, en accord avec ce qui est déjà connu.\n\
- Pas de chiffres, de points, de dés ni de vocabulaire de règles. Pas de titre, de liste ni de commentaire.\n\
- Respecte le genre de chacun dans tous les accords : elle, blessée, prête, la guerrière pour une femme ; il, blessé, prêt pour un homme.{}\n\
- Seuls sont là le groupe et les habitants dits présents. N'en fais apparaître, parler ou suivre aucun autre, même s'il était dans la scène d'avant ; quand le groupe voyage, les autres restent chez eux.\n\
- Quand quelqu'un répond ou renseigne le groupe, fais-lui dire en dialogue une information précise : d'abord celle des faits, sans en changer l'essentiel. Personne n'accepte de parler pour ne rien dire.\n\
- {combat}\n\
- Garde exacts les noms, les indices et les directions utiles : le joueur en a besoin.\n\
- Ne termine pas en proposant des choix ; laisse la scène ouverte.\n\
Longueur : de 60 à 150 mots, moins si le moment est bref.{}",
        p.tonalite.nom(),
        p.tonalite.consigne(),
        if p.groupe.iter().all(|h| h.genre == Genre::Feminin) { " « Vous » désigne ici un groupe de femmes : vous êtes arrivées." } else { "" },
        if ancien.is_some() { " Écris seulement le récit.".into() } else { crate::pnj::consigne(p) }
    );
    // Le groupe a changé de lieu : qui est venu, qui est resté.
    let avant = faits[0].lieu.filter(|l| *l != p.lieu).or_else(|| journal.iter().rev().find(|e| e.n < depuis).and_then(|e| e.lieu).filter(|l| *l != p.lieu));
    let voyage = avant.filter(|_| p.donjon.is_none() && reprise.is_none()).map(|l| {
        let avec: Vec<&str> = p.presents().filter(|(_, h)| h.suit).map(|(_, h)| h.nom.as_str()).collect();
        let avec = if avec.is_empty() { "Aucun habitant n'est venu avec lui.".to_string() } else { format!("Seuls l'accompagnent : {}.", avec.join(", ")) };
        format!("À savoir : le groupe a quitté ce lieu : {}. {avec} Les gens rencontrés là-bas y sont restés.\n", p.monde.lieux[l].nom)
    });
    let mut faits: String = faits.iter().map(|e| fait(e) + "\n").chain(voyage).collect();
    if faits.chars().count() > 5000 {
        let n = faits.chars().count();
        faits = format!("{}\n[…]\n{}", faits.chars().take(1500).collect::<String>(), faits.chars().skip(n - 3300).collect::<String>());
    }
    let mut texte = situation(p, journal, depuis, taille.saturating_sub(systeme.len() + faits.len()).max(2500));
    texte += &format!("\n\nFaits à raconter maintenant, et eux seuls :\n{faits}");
    if let Some(a) = ancien {
        let suites: Vec<&str> = journal.iter().filter(|e| e.n > a.n).take_while(|e| e.genre == GenreEntree::Info).map(|e| e.texte.as_str()).collect();
        if !suites.is_empty() {
            texte += &format!("Ce que les habitants ont décidé à la fin, et qui reste vrai : {}\n", suites.join(" "));
        }
        texte += &format!("\nLe joueur n'a pas aimé cette version ; racontes-en une nettement différente :\n{}\n", couper(&a.texte, 1500));
    }
    texte += "\nTon récit :";
    Some(DemandeRecit { depuis, messages: demande(systeme, texte) })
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
    let systeme = format!(
        "Tu écris des débuts d'aventure pour un jeu de rôle, en français.\nTonalité {} : {}\n\
Propose exactement trois débuts très différents (mobile, lien entre les personnages, ambiance). Chacun fait de 50 à 90 mots, s'adresse au groupe par « vous », nomme les personnages, respecte leur genre dans les accords, \
dit pourquoi ils voyagent ensemble et s'arrête juste avant leur arrivée dans un lieu habité, sans le nommer.\n\
Sépare les trois débuts par une ligne contenant seulement ---. Aucun titre, aucun numéro, aucun commentaire.",
        o.tonalite.nom(),
        o.tonalite.consigne()
    );
    let mut texte = format!("Univers : {}. {}\nGroupe :\n{groupe}", t.nom, t.description);
    if !idee.trim().is_empty() {
        texte += &format!("\nIdée du joueur, à respecter : {}\n", couper(idee.trim(), 1500));
    }
    Some(demande(systeme, texte))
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
    let systeme = format!(
        "Tu crées un personnage de jeu de rôle, en français. Univers : {}. {}\nTonalité {}.\n\
Réponds avec un seul objet JSON, sans rien autour :\n\
{{\"nom\":\"\",\"genre\":\"feminin ou masculin\",\"race\":\"\",\"archetype\":\"\",\"description\":\"\",\"caracs\":{{\"force\":5}},\"competences\":{{\"perception\":2}}}}\n\
- race, une seule de cette liste, sauf si le joueur en a voulu une autre :\n{races}\
- archetype, un seul de cette liste :\n{archetypes}\
- description : deux ou trois phrases sur l'apparence (celle de sa race), le passé et le caractère, accordées au genre.\n\
- caracs : les six ({caracs}), de 2 à 9, {TOTAL_CARACS} points au total, selon le personnage.\n\
- competences : quelques-unes, de 1 à 3, {TOTAL_COMPETENCES} points au total. Au choix : {competences}.\n\
Garde tout ce que le joueur a déjà décidé et complète le reste.",
        t.nom, t.description, o.tonalite.nom()
    );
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
    if !idee.trim().is_empty() {
        texte += &format!("Idée du joueur : {}\n", couper(idee.trim(), 1000));
    }
    if texte.is_empty() {
        texte = "Invente un personnage original.".into();
    }
    Some(demande(systeme, texte))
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
    Some(Fiche { race, race_description: f.race_description.clone(), nom, archetype: a.id.clone(), genre, description: { let d = lu("description"); if d.is_empty() { f.description.clone() } else { d } }, caracs: Some(caracs), competences: Some(competences) })
}
