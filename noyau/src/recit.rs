//! Textes simples, sans IA. Plus tard, l'IA racontera les mêmes faits avec ses mots.
use crate::monde::Passage;
use crate::combat::{Combat, Evenement, Fin};
use crate::hasard::Alea;
use crate::partie::Moyen;
use crate::personnage::Genre;
use crate::regles::{Competence, Issue, Tirage};
use crate::theme::Theme;
use Issue::*;

pub fn liste(noms: &[&str]) -> String {
    match noms {
        [] => String::new(),
        [n] => (*n).into(),
        [debut @ .., fin] => format!("{} et {fin}", debut.join(", ")),
    }
}

pub fn attitude(a: i32, genre: Genre) -> &'static str {
    match a {
        ..=-2 => "hostile",
        -1 => "sur ses gardes",
        0 => "neutre",
        1 => genre.accorder("bien disposé envers vous", "bien disposée envers vous"),
        _ => "en confiance",
    }
}

pub fn ascension(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} trouve un passage que personne n'avait vu, et vous voilà tout en haut."),
        Reussite => format!("{q} choisit bien ses prises. Essoufflés, vous atteignez le sommet."),
        Echec => format!("{q} cherche une voie, mais la paroi ne cède pas. Il faudra revenir."),
        EchecCritique => format!("Une pierre roule sous le pied de {q}, et la chute est rude."),
    }
}
pub fn cueillette(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} revient les bras chargés."),
        Reussite => format!("{q} rapporte de quoi tenir un peu."),
        Echec => format!("{q} marche longtemps pour presque rien."),
        EchecCritique => format!("{q} revient les mains vides, et malade d'avoir goûté une baie."),
    }
}
pub fn recherche_eau(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} trouve une source claire et froide."),
        Reussite => format!("{q} finit par trouver de l'eau, un peu trouble mais bonne."),
        Echec => format!("{q} ne rapporte que de quoi mouiller les lèvres."),
        EchecCritique => format!("{q} tourne en rond jusqu'à l'épuisement, sans trouver une goutte."),
    }
}
/// « a soif, a faim et est fatigué ».
pub fn enumerer<T: AsRef<str>>(mots: &[T]) -> String {
    match mots {
        [] => String::new(),
        [m] => m.as_ref().into(),
        [debut @ .., fin] => format!("{} et {}", debut.iter().map(|m| m.as_ref()).collect::<Vec<_>>().join(", "), fin.as_ref()),
    }
}
/// « 7 h », ou « 3 jours et 4 h ».
pub fn duree(heures: i64) -> String {
    let (j, h) = (heures / 24, heures % 24);
    match (j, h) {
        (0..=1, _) => format!("{heures} h"),
        (j, 0) => format!("{j} jours"),
        (j, h) => format!("{j} jours et {h} h"),
    }
}

pub fn action_libre(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} réussit au-delà de toute attente."),
        Reussite => format!("{q} y parvient."),
        Echec => format!("{q} n'y arrive pas."),
        EchecCritique => format!("{q} échoue, et cela tourne vraiment mal."),
    }
}

pub fn campement(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} trouve un abri parfait, sec et invisible de la route."),
        Reussite => format!("{q} choisit un bon endroit et organise les tours de garde."),
        Echec => format!("{q} n'a rien trouvé de mieux que ce creux humide."),
        EchecCritique => format!("{q} allume un feu bien trop visible."),
    }
}

pub fn exploration(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} lit le terrain comme un livre ouvert."),
        Reussite => format!("{q} ouvre la marche et trouve ce que d'autres auraient manqué."),
        Echec => format!("{q} vous fait tourner en rond pendant trois heures."),
        EchecCritique => format!("{q} vous mène droit dans un mauvais pas."),
    }
}

pub fn discussion(q: &str, h: &str, c: Competence, i: Issue) -> String {
    match (c, i) {
        (Competence::Persuasion, Exceptionnelle) => format!("{q} et {h} parlent comme de vieux amis."),
        (Competence::Persuasion, Reussite) => format!("{h} se détend et répond volontiers aux questions. {q} écoute."),
        (Competence::Persuasion, Echec) => format!("{h} répond par politesse, sans rien dire d'utile."),
        (Competence::Persuasion, EchecCritique) => format!("{q} touche un sujet douloureux. {h} coupe court."),
        (Competence::Intimidation, Exceptionnelle | Reussite) => format!("{q} fait un pas de trop. {h} pâlit et parle."),
        (Competence::Intimidation, Echec) => format!("{h} soutient le regard et se tait."),
        (Competence::Intimidation, EchecCritique) => format!("{h} appelle à l'aide. Tout le monde a vu {q}."),
        (_, Exceptionnelle | Reussite) => format!("{q} invente une histoire. {h} y croit."),
        (_, Echec) => format!("{h} plisse les yeux : l'histoire ne tient pas."),
        (_, EchecCritique) => format!("{q} s'embrouille dans son mensonge. {h} n'oubliera pas."),
    }
}

pub fn recrutement(q: &str, h: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} n'a pas fini sa phrase que {h} prépare déjà son sac."),
        Reussite => format!("{q} explique où vous allez et pourquoi. {h} réfléchit, puis hoche la tête."),
        Echec => format!("{h} écoute {q} jusqu'au bout, puis refuse : pas maintenant."),
        EchecCritique => format!("{h} prend mal la proposition de {q} et tourne le dos."),
    }
}

pub fn sort(q: &str, nom: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} lance « {nom} », et la magie répond plus fort que jamais."),
        Reussite => format!("{q} lance « {nom} », et la magie répond."),
        Echec => format!("{q} cherche « {nom} » au bout de ses doigts. Rien ne vient."),
        EchecCritique => format!("{q} se trompe d'un mot en lançant « {nom} ». L'air se déchire du mauvais côté."),
    }
}

pub fn etude(q: &str, objet: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} reconnaît l'objet au premier regard ({objet})."),
        Reussite => format!("{q} tourne et retourne l'objet ({objet}), puis hoche la tête."),
        Echec => format!("{q} étudie longuement l'objet ({objet}), sans rien comprendre."),
        EchecCritique => format!("{q} croit avoir compris l'objet ({objet}), et se trompe du tout au tout."),
    }
}

pub fn soin(q: &str, cible: &str, i: Issue) -> String {
    let qui = if q == cible { "ses propres blessures".to_string() } else { format!("les blessures ({cible})") };
    match i {
        Exceptionnelle => format!("{q} soigne {qui} avec une adresse remarquable."),
        Reussite => format!("{q} nettoie et bande {qui}."),
        Echec => format!("{q} fait de son mieux avec {qui}, sans grand effet."),
        EchecCritique => format!("{q} aggrave presque {qui}, et doit s'arrêter là."),
    }
}

pub fn contourner(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} vous guide si bien que personne ne lève la tête."),
        Reussite => format!("{q} trouve un détour. Vous retenez votre souffle, et vous passez."),
        Echec => format!("Une pierre roule sous le pied : {q} se fige, trop tard."),
        EchecCritique => format!("{q} trébuche en plein milieu. Tous les regards se tournent vers vous."),
    }
}

pub fn guet(q: &str, ou: &str, noms: &str, i: Issue) -> String {
    match i {
        Exceptionnelle | Reussite => format!("{ou}, {q} lève la main. Droit devant, sans vous avoir vus : {noms}."),
        Echec => format!("{ou}, {q} n'a rien vu venir."),
        EchecCritique => format!("{ou}, {q} regardait ailleurs au pire moment."),
    }
}

pub fn piege_vu(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} repère un piège et le rend inoffensif d'un geste."),
        Reussite => format!("{q} repère un fil tendu au ras du sol. Vous l'enjambez."),
        _ => format!("{q} ne remarque rien. Un déclic résonne."),
    }
}

pub fn piege_subi(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} bondit en arrière. Le piège claque dans le vide."),
        Reussite => format!("{q} se jette de côté et évite le pire."),
        Echec => format!("{q} n'a pas le temps de réagir."),
        EchecCritique => format!("{q} plonge exactement du mauvais côté."),
    }
}

pub fn porte(q: &str, m: Moyen, i: Issue) -> String {
    match (m, i) {
        (Moyen::Crocheter, Exceptionnelle | Reussite) => format!("{q} écoute, tourne, appuie. La serrure s'ouvre."),
        (Moyen::Crocheter, Echec) => format!("{q} s'acharne en vain sur la serrure."),
        (Moyen::Crocheter, EchecCritique) => format!("Un crochet casse net. Cette fois, {q} ne pourra plus rien en faire."),
        (Moyen::Forcer, Exceptionnelle | Reussite) => format!("{q} prend son élan, et la porte vole en éclats."),
        (Moyen::Forcer, _) => format!("{q} heurte la porte de toutes ses forces. Elle ne bouge pas."),
    }
}

pub fn fouille(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("Rien n'échappe à {q}."),
        Reussite => format!("{q} fouille avec méthode."),
        Echec => format!("{q} retourne la salle sans rien remarquer de spécial."),
        EchecCritique => format!("{q} ne trouve que de la poussière, et beaucoup."),
    }
}

pub fn survie(q: &str, survit: bool) -> String {
    if survit { format!("{q} respire encore, à peine.") } else { format!("{q} ne se relèvera pas. Le groupe se tait.") }
}

/// Raconte un fait de combat. En combat automatique, seuls les moments marquants restent.
pub fn evenement(c: &Combat, e: &Evenement, t: &Theme, detaille: bool, alea: &mut Alea) -> Option<(String, Option<Tirage>)> {
    let nom = |i: &usize| c.combattants[*i].nom.as_str();
    let sans = |s: String| Some((s, None));
    match e {
        Evenement::Effet(s) => sans(s.clone()),
        Evenement::Tour(n) => detaille.then(|| (format!("Tour {n}"), None)),
        Evenement::Attaque { par, cible, pouvoir, tirage, degats, abattu } => {
            if !detaille && !abattu && !matches!(tirage.issue, Exceptionnelle | EchecCritique) {
                return None;
            }
            let (a, b) = (nom(par), nom(cible));
            let art = t.competence(Competence::Pouvoir).to_lowercase();
            let mut s = match (tirage.issue, pouvoir) {
                (Exceptionnelle, false) => format!("{a} trouve la faille parfaite. {b} encaisse un coup terrible : {degats} dégâts."),
                (Exceptionnelle, true) => format!("{a} déchaîne son art ({art}). {b} prend le choc de plein fouet : {degats} dégâts."),
                (Reussite, false) => alea
                    .choisir(&[
                        format!("{a} touche {b} : {degats} dégâts."),
                        format!("{a} frappe, {b} accuse le coup : {degats} dégâts."),
                        format!("{b} ne pare pas assez vite. {a} inflige {degats} dégâts."),
                    ])
                    .clone(),
                (Reussite, true) => format!("{a} atteint {b} ({art}) : {degats} dégâts."),
                (Echec, false) => alea
                    .choisir(&[
                        format!("{a} attaque {b}, sans toucher."),
                        format!("{b} esquive. {a} frappe dans le vide."),
                        format!("L'attaque glisse : {a} manque {b}."),
                    ])
                    .clone(),
                (Echec, true) => format!("{a} se concentre, mais rien ne vient ({art})."),
                (EchecCritique, _) => format!("{a} manque {b} et perd l'équilibre."),
            };
            if *abattu {
                s.push_str(&format!(" {b} s'écroule."));
            }
            Some((s, Some(tirage.clone())))
        }
        Evenement::Soin { par, cible, tirage, points } => {
            let s = if *points > 0 { format!("{} soigne {} : {points} PV rendus.", nom(par), nom(cible)) } else { format!("{} tente de soigner {}, sans effet.", nom(par), nom(cible)) };
            Some((s, Some(tirage.clone())))
        }
        Evenement::Remede { par, cible, points } => {
            let pour = if par == cible { String::new() } else { format!(" pour {}", nom(cible)) };
            sans(format!("{} : {}{pour}, {points} PV rendus.", nom(par), t.remede.to_lowercase()))
        }
        Evenement::Protection { par } => sans(format!("{} se met en garde.", nom(par))),
        Evenement::Aide { par, cible } => sans(format!("{} ouvre une brèche pour {}.", nom(par), nom(cible))),
        Evenement::Parole { par, tirage } => {
            let s = if tirage.issue.reussie() { format!("{} trouve les mots justes. Les armes s'abaissent.", nom(par)) } else { format!("{} parle, mais personne n'écoute.", nom(par)) };
            Some((s, Some(tirage.clone())))
        }
        Evenement::Fuite { par, tirage } => {
            let s = if tirage.issue.reussie() { format!("{} crie la retraite, et tout le monde suit.", nom(par)) } else { format!("{} cherche une issue, sans la trouver.", nom(par)) };
            Some((s, Some(tirage.clone())))
        }
        Evenement::Desarroi { par, surpris } => (detaille && !surpris).then(|| (format!("{} perd son tour à reprendre ses esprits.", nom(par)), None)),
        Evenement::Deserte { par } => sans(format!("{} jette un regard autour de soi et s'enfuit.", nom(par))),
        Evenement::Fin(f) => sans(
            match f {
                Fin::Victoire => "Le silence retombe. Vous avez gagné.",
                Fin::Defaite => "Votre dernier combattant tombe à son tour.",
                Fin::Fuite => "Vous courez sans vous retourner.",
                Fin::Accord => "L'affrontement s'arrête là, sans un coup de plus.",
            }
            .into(),
        ),
    }
}

/// Ce que le joueur vient de choisir, dit en quelques mots. Rien quand une autre entrée du journal le dit déjà.
pub fn geste(p: &crate::partie::Partie, action: &crate::partie::Action) -> Option<String> {
    use crate::partie::{Action::*, Moyen};
    let heros = |i: &usize| p.groupe[*i].nom.as_str();
    let habitant = |i: &usize| p.monde.habitants[*i].nom.as_str();
    let salle = |passage: &usize| {
        let dd = p.donjon.as_ref()?;
        let d = &p.monde.donjons[dd.donjon];
        let s = d.passages[*passage].autre(dd.salle)?;
        Some((s + 1, d.salles[s].visitee))
    };
    Some(match action {
        Voyager { route } => {
            let r = &p.monde.routes[*route];
            let x = &p.monde.lieux[if r.a == p.lieu { r.b } else { r.a }];
            if x.connu { format!("Vous partez pour ce lieu : {}.", x.nom) } else { "Vous suivez une piste inconnue.".into() }
        }
        PasserFrontiere => match p.monde.sortie(p.lieu) {
            Some(Passage::Mer) => "Vous embarquez vers une terre inconnue.",
            Some(Passage::Desert) => "Vous entrez dans le désert.",
            Some(Passage::Lac) => "Vous montez dans la barque du passeur.",
            _ => "Vous prenez le chemin des hautes montagnes.",
        }
        .into(),
        Expedition { vers } => match p.monde.lieux[p.lieu].departs.iter().find(|d| d.vers == *vers)?.passage {
            Passage::Mer => "Vous embarquez vers une terre inconnue.",
            Passage::Desert => "Vous entrez dans le désert.",
            Passage::Lac => "Vous montez dans la barque du passeur.",
            Passage::Montagne => "Vous prenez le chemin des hautes montagnes.",
            Passage::Plaine => "Vous quittez la route, droit devant vous.",
        }
        .into(),
        Sommet { personnage } => format!("Vous montez vers le sommet ; {} ouvre la voie.", heros(personnage)),
        Cueillir { personnage } => format!("{} part chercher de quoi manger.", heros(personnage)),
        Puiser { personnage } => format!("{} s'occupe de l'eau.", heros(personnage)),
        Somme => "Vous vous accordez deux heures de sommeil.".into(),
        GagnerContree { lieu } => format!("Vous faites route vers une autre contrée : {}.", p.monde.contrees[p.monde.lieux[*lieu].contree].nom),
        Rallier { lieu } => format!("Vous reprenez la route vers {}.", p.monde.lieux[*lieu].nom),
        Itineraire { lieu } => format!("Vous partez pour ce lieu, étape par étape : {}.", p.monde.lieux[*lieu].nom),
        Explorer { personnage } => format!("{} part explorer les environs.", heros(personnage)),
        Auberge => "Vous dormez à l'auberge.".into(),
        Camper { personnage } => format!("Vous campez pour la nuit ; {} choisit l'endroit.", heros(personnage)),
        Discuter { habitant: h, competence, personnage } => format!(
            "{} {} {}.",
            heros(personnage),
            match competence {
                Competence::Intimidation => "fait pression sur",
                Competence::Tromperie => "baratine",
                _ => "discute avec",
            },
            habitant(h)
        ),
        AccepterQuete { quete } => format!("Vous acceptez la quête : {}.", p.monde.quetes[*quete].titre),
        RendreQuete { quete } => format!("Vous annoncez votre succès : {}.", p.monde.quetes[*quete].titre),
        EntrerDonjon => format!("Vous entrez : {}.", p.monde.lieux[p.lieu].nom),
        SortirDonjon => "Vous ressortez à l'air libre.".into(),
        Avancer { passage } => match salle(passage)? {
            (n, true) => format!("Vous retournez dans la salle {n}."),
            (n, false) => format!("Vous avancez vers la salle {n}."),
        },
        Ouvrir { passage, moyen, personnage } => format!("{} {} la porte de la salle {}.", heros(personnage), if *moyen == Moyen::Crocheter { "tente de crocheter" } else { "tente d'enfoncer" }, salle(passage)?.0),
        Fouiller { personnage } => format!("{} fouille la salle.", heros(personnage)),
        Soigner { cible, personnage } if cible == personnage => format!("{} panse ses propres blessures.", heros(personnage)),
        Soigner { cible, personnage } => format!("{} panse les blessures de {}.", heros(personnage), heros(cible)),
        Surprendre => "Vous attaquez par surprise.".into(),
        Contourner { personnage } => format!("Vous contournez le danger sans bruit ; {} ouvre la marche.", heros(personnage)),
        Rebrousser => "Vous rebroussez chemin.".into(),
        Recruter { habitant: h, personnage } => format!("{} propose à {} de rejoindre le groupe.", heros(personnage), habitant(h)),
        Congedier { habitant: h } => format!("Vous vous séparez de {}.", habitant(h)),
        Separer { heros: h } => format!("Vous vous séparez de {}.", heros(h)),
        Aider { habitant: h, personnage } => format!("{} propose son aide à {}.", heros(personnage), habitant(h)),
        Payer { habitant: h } => format!("Vous posez quelques pièces devant {}.", habitant(h)),
        Trancher { pour: Some(i) } => format!("Vous donnez raison à {}.", heros(i)),
        Trancher { pour: None } => "Vous les laissez s'expliquer.".into(),
        Calmer { personnage } => format!("{} essaie de calmer tout le monde.", heros(personnage)),
        QuetePersonnelle { heros: i } => format!("{} s'avance. Les autres attendent.", heros(i)),
        // Déjà dit par une ligne du journal, ou par le joueur lui-même.
        AcheterVivres { .. } | AcheterRemede | AcheterArme { .. } | AcheterArmure { .. } | BoireRemede { .. } | Combat { .. } | CombatAutomatique | Retirer { .. } | Attendre { .. } | Rejoindre { .. } | Magie { .. } | Libre { .. } => return None,
    })
}

pub fn aide(q: &str, h: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} s'y met sans compter, et {h} n'en croit pas ses yeux."),
        Reussite => format!("{q} y passe des heures, et {h} respire enfin."),
        Echec => format!("{q} fait de son mieux pour {h}. Cela ne suffit pas."),
        EchecCritique => format!("{q} voulait aider {h}, et n'a fait qu'empirer les choses."),
    }
}

pub fn apaisement(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} trouve les mots, et tout le monde finit par rire."),
        Reussite => format!("{q} écoute l'un, puis l'autre. La colère retombe."),
        Echec => format!("{q} s'en mêle, et chacun se sent jugé."),
        EchecCritique => format!("{q} veut calmer tout le monde et dit exactement ce qu'il ne fallait pas dire."),
    }
}

pub fn quete_personnelle(q: &str, i: Issue) -> String {
    match i {
        Exceptionnelle => format!("{q} avance sans hésiter, comme si tout l'avait mené ici."),
        Reussite => format!("{q} cherche, s'arrête, puis comprend."),
        Echec => format!("{q} touche au but, puis tout se dérobe. Pas aujourd'hui."),
        EchecCritique => format!("{q} reste debout, sans bouger. C'est trop lourd pour aujourd'hui."),
    }
}

/// Entre deux compagnons.
pub fn lien(force: i32) -> &'static str {
    match force {
        ..=-3 => "ne se supportent plus",
        -2..=-1 => "en froid",
        0 => "compagnons de route",
        1..=2 => "s'apprécient",
        _ => "inséparables",
    }
}

/// Ce que la contrée pense du groupe.
pub fn renom(r: i32) -> &'static str {
    match r {
        ..=-6 => "craint et détesté",
        -5..=-3 => "mal vu",
        -2..=2 => "peu connu",
        3..=5 => "apprécié",
        _ => "célèbre et aimé",
    }
}
