//! Les consignes envoyées à l'IA, que le joueur peut lire et réécrire, comme dans Graphiarium.
//!
//! Chacune est faite de deux textes : le rôle donné à l'IA et la demande. Les mots entre
//! accolades, comme {situation}, sont remplacés au moment de l'envoi. `[[ … ]]` disparaît si une
//! variable qu'il contient est vide ; `[[ A || B ]]` donne A si toutes ses variables ont une
//! valeur, sinon B.
use crate::ia::{Message, demande};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::RwLock;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Consigne {
    pub systeme: String,
    pub demande: String,
}

#[derive(Serialize)]
pub struct Variable {
    pub nom: &'static str,
    pub description: &'static str,
    /// Pour l'aperçu.
    pub exemple: &'static str,
}

#[derive(Serialize)]
pub struct ActionConsigne {
    pub id: &'static str,
    pub nom: &'static str,
    pub description: &'static str,
    pub systeme: &'static str,
    pub demande: &'static str,
    pub variables: &'static [Variable],
    /// Sans elles, l'IA ne reçoit pas ce qu'elle doit traiter.
    pub obligatoires: &'static [&'static str],
    /// Ce que Questarium attend de la réponse.
    pub avertissement: &'static str,
}

const fn v(nom: &'static str, description: &'static str, exemple: &'static str) -> Variable {
    Variable { nom, description, exemple }
}

const MONDE: Variable = v(
    "monde",
    "Ce qui change peu : univers, personnages du groupe, quêtes, souvenirs. À placer au début : une IA locale ne relit pas ce qui n'a pas changé. Sans elle, {situation} contient tout",
    "Univers : Médiéval fantastique.\nGroupe du joueur :\n- Maëlle, une femme, humaine, rôdeuse. Arme : arc.\nQuête en cours : Retrouver la clé, pour Bor (Aubépine).",
);
const SITUATION: Variable = v(
    "situation",
    "Ce qui se passe maintenant : moment, lieu, état du groupe, habitants présents",
    "Moment : jour 3, 10 h 20, pluie fine.\nLieu : Aubépine (village), contrée des Marches grises.\nÉtat du groupe :\n- Maëlle : en forme.\nHabitant présent : Bor, un homme, nain, forgeron, caractère bourru, amical.",
);
const TONALITE: Variable = v("tonalite", "Tonalité de l'aventure, en un mot", "sérieuse");
const CONSIGNE_TONALITE: Variable = v("consigne_tonalite", "Ce que cette tonalité demande à l'IA", "Ton sérieux et sobre : des faits, des sensations justes, aucune blague qui casse la scène.");
const UNIVERS: Variable = v("univers", "Le monde de l'aventure, en une ou deux phrases", "Médiéval fantastique. Des villages, des forêts profondes et des ruines que personne n'ose nommer.");
const IDEE: Variable = v("idee", "Ce que vous avez écrit dans la fenêtre ; peut être vide", "Une ancienne contrebandière qui cherche son frère.");

const JSON: &str = "Questarium lit la réponse automatiquement : gardez la forme demandée (accolades, guillemets, noms des champs), sinon elle sera ignorée.";

pub static ACTIONS: &[ActionConsigne] = &[
    ActionConsigne {
        id: "raconter",
        nom: "Raconter",
        description: "Met en récit ce qui vient d'arriver, après chacune de vos actions.",
        systeme: "Tu es le conteur d'un jeu de rôle. Tu racontes en français, au présent, en t'adressant au groupe par « vous ».\n\
Tonalité {tonalite} : {consigne_tonalite}\n\
\n\
Le programme a déjà décidé de ce qui arrive ; tu mets ces faits en scène, dans l'ordre, sans en changer l'issue.\n\
- Ce qui a réussi a réussi, ce qui a échoué a échoué. Un échec n'est jamais un vide : montre ce qu'il complique, d'après les faits. N'ajoute ni gain, ni perte, ni blessure, ni mort, ni nouvel adversaire, ni quête.\n\
- Le joueur est seul maître de ses personnages : ne leur prête aucune décision, parole ou pensée qu'il n'a pas écrite. Ses propres mots peuvent être repris en dialogue.\n\
- Les habitants, les adversaires et les créatures sont à toi : ils parlent, réagissent et prennent des initiatives selon leur caractère, leur attitude, ce qu'ils veulent et ce qu'ils ont vécu avec le groupe. Un secret se devine à un geste ; il ne se dit que dans les faits.\n\
- L'heure, la météo et les blessures se sentent : un bras cassé gêne, la nuit cache, la pluie trempe.\n\
- Si le joueur observe, demande ou bavarde, réponds par ce que ses personnages voient et entendent. Tu peux inventer les détails du décor, en accord avec ce qui est déjà connu.\n\
- Le joueur a déjà lu ce qui précède : n'en répète aucune phrase, ne redécris pas ce qui n'a pas changé, raconte seulement la suite.\n\
- Un fait qui commence par « Exploit » ou « Désastre » est la conséquence d'un coup exceptionnel : donne-lui une vraie place dans la scène, sans employer ce mot.\n\
- Pas de chiffres, de points, de dés ni de vocabulaire de règles. Pas de titre, de liste ni de commentaire.\n\
- Respecte le genre de chacun dans tous les accords : elle, blessée, prête, la guerrière pour une femme ; il, blessé, prêt pour un homme.[[ {accord_du_groupe}]]\n\
- Seuls sont là le groupe et les habitants dits présents. N'en fais apparaître, parler ou suivre aucun autre, même s'il était dans la scène d'avant ; quand le groupe voyage, les autres restent chez eux.\n\
- Quand quelqu'un répond ou renseigne le groupe, fais-lui dire en dialogue une information précise : d'abord celle des faits, sans en changer l'essentiel. Personne n'accepte de parler pour ne rien dire.\n\
- Garde exacts les noms, les indices et les directions utiles : le joueur en a besoin.\n\
- Ne termine pas en proposant des choix ; laisse la scène ouverte.",
        // Du plus stable au plus changeant : voir `ia::Situation`.
        demande: "{monde}[[\n\nDéjà lu par le joueur, pour mémoire seulement (ne le raconte pas à nouveau, n'en reprends aucune phrase) :\n{deja_lu}]]\n\n\
Situation maintenant :\n{situation}\n\n\
Faits à raconter maintenant, et eux seuls :\n{faits}[[\n\
Ce que les habitants ont décidé à la fin, et qui reste vrai : {suites}]][[\n\n\
Le joueur n'a pas aimé cette version ; racontes-en une nettement différente :\n{version_refusee}]][[\n\n{insistance}]]\n\n\
Pour ce récit : {moment}\nLongueur : {longueur}{decisions}\n\nTon récit :",
        variables: &[
            TONALITE,
            CONSIGNE_TONALITE,
            v("longueur", "Longueur voulue selon l'importance du moment : une à trois phrases pour un petit geste", "une à trois phrases courtes. Raconte seulement ce qui change."),
            v("moment", "Rappel sur le combat ou le danger en cours", "Le combat raconté dans les faits, s'il y en a un, est terminé."),
            v("accord_du_groupe", "Rappel d'accord quand le groupe ne compte que des femmes", ""),
            v("decisions", "La consigne « Habitants » ou « Adversaires », selon le moment", " Écris seulement le récit."),
            MONDE,
            SITUATION,
            v("deja_lu", "La fin des récits précédents", "> Vous entrez dans la forge.\nBor lève les yeux de son enclume."),
            v("faits", "Ce qui vient d'arriver, décidé par le programme", "Le joueur a écrit : « Je lui demande où est la clé »\nMaëlle trouve les mots justes. (Maëlle, persuasion : réussite)"),
            v("suites", "Pour « Raconter autrement » : ce que les habitants avaient décidé", ""),
            v("version_refusee", "Pour « Raconter autrement » : le récit à remplacer", ""),
            v("insistance", "Quand l'IA s'est répétée : ce que le programme lui rappelle au second essai", ""),
        ],
        obligatoires: &["situation", "faits", "decisions"],
        avertissement: "Sans {decisions}, les habitants et les adversaires ne décideraient plus rien. Sans {deja_lu}, l'IA oublierait ce qui précède.",
    },
    ActionConsigne {
        id: "habitants",
        nom: "Habitants",
        description: "Ajoutée à « Raconter » quand un habitant est présent : comment l'IA dit ce qu'il décide.",
        systeme: "",
        demande: "\n\nAprès le récit, si un habitant y a décidé, dit ou appris quelque chose d'important, va à la ligne et écris exactement sous cette forme :\n{exemple}\n\
decision : une seule, celle que montre ton récit, parmi :\n\
- rien\n\
- apprecier ou se_facher : son avis sur le groupe change\n\
- confier : il apprend au groupe quelque chose d'utile (une affaire, un lieu)\n\
- avouer : il révèle son secret\n\
- donner : cible = l'objet, « argent » ou « remede »\n\
- partir : il s'en va ; cible = le lieu où il va, ou rien s'il revient demain\n\
[[- accompagner : {invitation}\n]]\
- quitter : il cesse d'accompagner le groupe\n\
- attaquer : hostile, il se jette sur le groupe ; le programme lance alors le combat, ne raconte pas les coups\n\
information : ce qu'il vient d'apprendre de précis au groupe, en une phrase complète avec les noms et les lieux ; vide s'il n'a rien appris de neuf. Tout ce qu'il révèle dans ton récit doit y être.\n\
souvenir : ce qu'il retiendra de ce moment, en une phrase courte. Au plus trois habitants. Sans invitation du joueur, personne ne se joint au groupe. Le récit ne doit pas montrer un don, un départ ou une attaque que tu n'écris pas là.\
[[\nTu joues {nouveau} pour la première fois : ajoute aussi à sa ligne \"apparence\" et \"voix\", une phrase courte chacun.]]",
        variables: &[
            v("exemple", "La forme exacte de la réponse, avec le nom d'un habitant présent", "===PNJ===\n[{\"nom\":\"Bor\",\"decision\":\"rien\",\"cible\":\"\",\"information\":\"\",\"souvenir\":\"Le groupe m'a parlé avec respect.\"}]"),
            v("invitation", "Présente si vous venez d'inviter quelqu'un", "invité par le groupe, il accepte de partir avec lui"),
            v("nouveau", "Nom d'un habitant que l'IA joue pour la première fois", "Bor"),
        ],
        obligatoires: &["exemple"],
        avertissement: JSON,
    },
    ActionConsigne {
        id: "adversaires",
        nom: "Adversaires",
        description: "Ajoutée à « Raconter » pendant un combat : comment l'IA choisit leur tactique.",
        systeme: "",
        demande: "\n\nAprès le récit, dis comment les adversaires encore debout vont se battre, selon leur nature et leur intelligence. Va à la ligne et écris exactement sous cette forme :\n{exemple}\n\
Une ligne de JSON par adversaire qui change de tactique. decision : attaquer (cible : le personnage visé), proteger, aider (cible : un autre adversaire) ou fuir. \
Le programme lance les dés : ne dis pas dans le récit si leurs prochains coups portent.",
        variables: &[v("exemple", "La forme exacte de la réponse, avec le nom d'un adversaire", "===PNJ===\n[{\"nom\":\"Loup gris\",\"decision\":\"attaquer\",\"cible\":\"Maëlle\"}]")],
        obligatoires: &["exemple"],
        avertissement: JSON,
    },
    ActionConsigne {
        id: "comprendre",
        nom: "Comprendre une action libre",
        description: "Traduit ce que vous écrivez en une action de jeu ; le programme lance ensuite les dés.",
        systeme: "Tu es l'arbitre d'un jeu de rôle. Le joueur dirige un groupe et écrit librement ce que font ses personnages. \
Tu traduis son texte en une action de jeu. Tu ne racontes rien et tu ne décides pas si l'action réussit : le programme lance les dés.\n\
\n\
Règle première : le joueur est totalement libre. Aucune action n'est refusée, jugée ou remplacée par une autre plus sage. \
Trahir, voler, chanter, creuser, négocier avec un monstre, ne rien faire : tout se tente. Si c'est très improbable, l'épreuve est « extreme », c'est tout.\n\
\n\
Réponds uniquement par un objet JSON, sans aucun texte autour :\n\
{\"choix\":0,\"personnage\":\"nom\",\"competence\":\"...\",\"epreuve\":\"...\",\"duree\":10,\
\"reussite\":[{\"type\":\"...\",\"cible\":\"...\",\"force\":\"moyenne\"}],\"echec\":[],\
\"souvenir_reussite\":\"...\",\"souvenir_echec\":\"...\"}\n\
\n\
choix : le numéro d'une action de la liste seulement si le texte dit exactement la même chose, sans rien de plus. Sinon 0.\n\
personnage : le nom de celui qui agit ; s'il n'est pas dit, le plus doué pour cela.\n\
competence : une seule, parmi :\n{competences}\n\
epreuve : sans, tres_facile, facile, normale, difficile ou extreme. « sans » pour parler, observer ce qui est visible, demander, donner, se déplacer, ou tout ce que n'importe qui réussirait. \
Une bonne idée, un objet adapté ou un habitant bien disposé rendent l'épreuve plus facile ; une idée risquée la rend plus difficile.\n\
duree : en minutes ; 0 pour un geste ou une phrase.\n\
reussite et echec : de 0 à 3 effets, seulement ceux qui découlent vraiment du texte. cible : le nom exact du personnage, de l'habitant, de l'adversaire, de l'objet ou du lieu. force : petite, moyenne ou grande. Types possibles :\n{effets}\n\
souvenir_reussite et souvenir_echec : une phrase courte au passé si le monde doit s'en souvenir (promesse, mensonge, vol, amitié, objet caché), sinon une chaîne vide.",
        demande: "{monde}[[\n\nDerniers événements :\n{deja_lu}]]\n\nSituation maintenant :\n{situation}\n\n{moment}\n\nActions de la liste :\n{actions}\n\nTexte du joueur :\n« {texte} »\n\nTa réponse, en JSON :",
        variables: &[
            v("competences", "Les compétences du jeu", "- persuasion : Persuasion\n- perception : Perception"),
            v("effets", "Les effets possibles d'une action", "- information : l'habitant apprend quelque chose au groupe\n- objet : le groupe obtient un objet"),
            v("moment", "Rappel différent en combat et hors combat", "Poser une question, discuter ou se renseigner auprès d'un habitant présent : ajoute dans reussite l'effet « information », avec son nom pour cible."),
            MONDE,
            SITUATION,
            v("deja_lu", "Les derniers événements", "Bor lève les yeux de son enclume."),
            v("actions", "Les actions proposées par les boutons, numérotées", "1. Discuter avec Bor\n2. Dormir à l'auberge"),
            v("texte", "Ce que vous avez écrit", "Je demande à Bor s'il a vu passer un cavalier."),
        ],
        obligatoires: &["situation", "competences", "effets", "actions", "texte"],
        avertissement: JSON,
    },
    ActionConsigne {
        id: "debuts",
        nom: "Débuts d'aventure",
        description: "Propose trois débuts à la création d'une aventure.",
        systeme: "Tu écris des débuts d'aventure pour un jeu de rôle, en français.\nTonalité {tonalite} : {consigne_tonalite}\n\
Propose exactement trois débuts très différents (mobile, lien entre les personnages, ambiance). Chacun fait de 50 à 90 mots, s'adresse au groupe par « vous », nomme les personnages, respecte leur genre dans les accords, \
dit pourquoi ils voyagent ensemble et s'arrête juste avant leur arrivée dans un lieu habité, sans le nommer.\n\
Sépare les trois débuts par une ligne contenant seulement ---. Aucun titre, aucun numéro, aucun commentaire.",
        demande: "Univers : {univers}\nGroupe :\n{groupe}[[\n\nIdée du joueur, à respecter : {idee}]]",
        variables: &[TONALITE, CONSIGNE_TONALITE, UNIVERS, v("groupe", "Les personnages créés", "- Maëlle, une femme, humaine, rôdeuse. Elle parle peu."), IDEE],
        obligatoires: &["groupe"],
        avertissement: "Questarium sépare les débuts grâce aux lignes « --- ».",
    },
    ActionConsigne {
        id: "personnage",
        nom: "Inventer un personnage",
        description: "Crée ou complète un personnage à la création d'une aventure.",
        systeme: "Tu crées un personnage de jeu de rôle, en français. Univers : {univers}\nTonalité {tonalite}.\n\
Réponds avec un seul objet JSON, sans rien autour :\n\
{\"nom\":\"\",\"genre\":\"feminin ou masculin\",\"race\":\"\",\"archetype\":\"\",\"description\":\"\",\"peau\":\"\",\"cheveux\":\"\",\"coiffure\":\"\",\"barbe\":\"\",\"age\":\"\",\"yeux\":\"\",\"cicatrice\":\"\",\"tenue\":\"\",\"caracs\":{\"force\":5},\"competences\":{\"perception\":2}}\n\
- race, une seule de cette liste, sauf si le joueur en a voulu une autre :\n{races}\n\
- archetype, un seul de cette liste :\n{archetypes}\n\
- description : deux ou trois phrases sur l'apparence (celle de sa race), le passé et le caractère, accordées au genre.\n\
- son portrait, exactement comme dans la description : peau (pale, claire, halee, brune, noire, grise, verte, bleue, rouge ou doree), cheveux (blonds, roux, chatains, bruns, noirs, gris ou blancs), coiffure (chauve, ras, courts, longs, tresses, boucles ou attaches), barbe (aucune, moustache, courte ou longue), age (jeune, adulte ou vieux), yeux (bruns, bleus, verts, gris, noirs ou dores), cicatrice (aucune, joue, oeil ou bandeau), tenue (tissu, cuir, mailles ou plaques).\n\
- caracs : les six ({caracteristiques}), de 2 à 9, {points_caracteristiques} points au total, selon le personnage.\n\
- competences : quelques-unes, de 1 à 3, {points_competences} points au total. Au choix : {competences}.\n\
Garde tout ce que le joueur a déjà décidé et complète le reste.",
        demande: "[[{decide}||Invente un personnage original.]][[\nIdée du joueur : {idee}]]",
        variables: &[
            UNIVERS,
            TONALITE,
            v("races", "Les races de l'univers", "- humain : visages et statures de toutes sortes\n- nain : trapu, barbe tressée"),
            v("archetypes", "Les archétypes de l'univers", "- rodeur : Rôdeur. Vit dehors."),
            v("caracteristiques", "Les six caractéristiques", "force, agilite, constitution, intelligence, volonte, charisme"),
            v("points_caracteristiques", "Points à répartir", "30"),
            v("competences", "Les compétences du jeu", "perception (Perception), survie (Survie)"),
            v("points_competences", "Points à répartir", "8"),
            v("decide", "Ce que vous avez déjà rempli ; vide si rien", "Nom, à garder : Maëlle"),
            IDEE,
        ],
        obligatoires: &["races", "archetypes", "decide"],
        avertissement: JSON,
    },
    ActionConsigne {
        id: "fiche",
        nom: "Remplir une fiche",
        description: "Remplit ou complète une fiche de l'univers.",
        systeme: "Tu aides un joueur francophone à tenir les fiches de son jeu de rôle ({type_fiche}). Univers : {univers}. \
Tu réponds uniquement par un objet JSON valide, sans texte autour, sans bloc de code. Tu écris en français. \
Tu restes fidèle à ce que la partie a déjà raconté et tu inventes le reste de façon cohérente. \
Quand un genre est indiqué, tous les accords le respectent : une forgeronne rusée, un forgeron rusé.",
        demande: "Fiche : {nom_fiche}.[[\n\nCe que la fiche contient déjà :\n{contenu}]][[\n\nNotes du joueur :\n<<<\n{notes}\n>>>]][[\n\nCe que le joueur demande :\n<<<\n{demande}\n>>>]][[\n\nCe que la partie a raconté :\n<<<\n{passages}\n>>>]]\n\n\
Champs à remplir (clé, sens, valeur attendue) :\n{champs}\n\nRéponds par un objet JSON dont les clés sont celles de ces champs.",
        variables: &[
            v("type_fiche", "Catégorie de la fiche", "personnages"),
            v("nom_fiche", "Sorte de fiche, au singulier", "Personnage"),
            UNIVERS,
            v("contenu", "Les champs déjà remplis", "{\n  \"nom\": \"Bor\"\n}"),
            v("notes", "Le texte libre de la fiche", ""),
            v("demande", "Ce que vous avez demandé dans la fenêtre", "Donne-lui un passé de soldat."),
            v("passages", "Les passages de la partie où ce nom apparaît", "Bor lève les yeux de son enclume."),
            v("champs", "Les champs à remplir", "- \"apparence\" (Apparence) : texte de quelques phrases"),
        ],
        obligatoires: &["champs"],
        avertissement: JSON,
    },
    ActionConsigne {
        id: "nommer_objet",
        nom: "Nommer un objet magique",
        description: "Invente le nom et l'histoire d'un objet magique que le groupe a trouvé.",
        systeme: "Tu inventes des objets magiques pour un jeu de rôle, en français. Univers : {univers}\n\
Réponds avec un seul objet JSON, sans rien autour : {\"nom\":\"\",\"description\":\"\"}\n\
- nom : de deux à cinq mots, évocateur, qui annonce ce que fait l'objet.\n\
- description : une ou deux phrases, 35 mots au plus : ce que l'on voit et ce que l'on raconte de lui. Aucun chiffre, aucun pouvoir en plus de ceux qui sont donnés.",
        demande: "Sorte d'objet : {sorte}\nCe qu'il fait : {effet}\nNom actuel : {nom}[[\nTrouvé par : {groupe}]][[\nCe que le joueur demande : {idee}]]",
        variables: &[UNIVERS, v("sorte", "Arme, bijou, fiole…", "Bijou"), v("effet", "Ce que fait l'objet, d'après les règles", "Agilité +1, Discrétion +1."), v("nom", "Son nom pour le moment", "Anneau du renard"), v("groupe", "Les personnages du groupe", "Maëlle, Bor"), IDEE],
        obligatoires: &["sorte", "effet"],
        avertissement: JSON,
    },
    ActionConsigne {
        id: "decrire_image",
        nom: "Décrire une image",
        description: "Décrit l'image d'une fiche.",
        systeme: "Tu écris les descriptions d'un jeu de rôle, en français soigné. Univers : {univers}.",
        demande: "[[Voici ce que le joueur attend de la description : {demande}||Décris ce que montre cette image, comme un conteur qui la prend pour modèle : apparence, détails marquants, couleurs, lumière, atmosphère.]]\
[[\nCette image illustre la fiche « {sujet} ».]]\n\
Écris la description en 100 mots environ. Décris seulement ce qui se voit, sans inventer de nom ni d'histoire, et sans parler de « l'image » ou de « la photo ». Réponds par la description seule.",
        variables: &[UNIVERS, v("demande", "Ce que vous avez demandé dans la fenêtre", ""), v("sujet", "Nom de la fiche", "Bor")],
        obligatoires: &[],
        avertissement: "",
    },
    ActionConsigne {
        id: "image",
        nom: "Préparer un dessin",
        description: "Transforme une scène ou une fiche en description pour l'IA qui dessine. En anglais, la langue que ces modèles comprennent le mieux.",
        systeme: "You write prompts for an image generator. From the French notes, write ONE paragraph in English, at most 45 words, \
describing only what is visible: subject first (say woman or man when the notes give it, and show the traits of the race), then clothes, place, light. Replace character names with what they look like. \
No text or letters in the picture, no gore, no style words. Answer with the paragraph only.",
        demande: "{notes}\n\nPrompt:",
        variables: &[v("notes", "Ce qu'il faut dessiner, en français", "Portrait en buste d'un personnage : Bor, un homme, nain, forgeron, caractère bourru.")],
        obligatoires: &["notes"],
        avertissement: "Le style (aquarelle, bande dessinée…) est ajouté ensuite, d'après le réglage des images.",
    },
];

/// Les consignes réécrites par le joueur.
static MODIFIEES: RwLock<BTreeMap<String, Consigne>> = RwLock::new(BTreeMap::new());

/// Remplace toutes les consignes réécrites ; celles qui manquent redeviennent celles du jeu.
pub fn poser(consignes: BTreeMap<String, Consigne>) {
    *MODIFIEES.write().unwrap_or_else(|e| e.into_inner()) = consignes;
}

pub fn action(id: &str) -> Option<&'static ActionConsigne> {
    ACTIONS.iter().find(|a| a.id == id)
}

/// La consigne en vigueur.
pub fn consigne(id: &str) -> Consigne {
    if let Some(c) = MODIFIEES.read().unwrap_or_else(|e| e.into_inner()).get(id) {
        return c.clone();
    }
    let a = action(id).expect("consigne connue");
    Consigne { systeme: a.systeme.into(), demande: a.demande.into() }
}

pub type Valeurs<'a> = [(&'a str, &'a str)];

/// Remplace les variables. Une valeur n'est jamais relue : ses accolades restent telles quelles.
pub fn remplir(modele: &str, valeurs: &Valeurs) -> String {
    let mut s = String::new();
    let mut reste = modele;
    while let Some(a) = reste.find("[[") {
        let Some(b) = reste[a..].find("]]").map(|b| a + b) else { break };
        s += &remplacer(&reste[..a], valeurs).0;
        let (oui, non) = reste[a + 2..b].split_once("||").unwrap_or((&reste[a + 2..b], ""));
        let (texte, complet) = remplacer(oui, valeurs);
        s += &if complet { texte } else { remplacer(non, valeurs).0 };
        reste = &reste[b + 2..];
    }
    s + &remplacer(reste, valeurs).0
}

/// Le texte rempli, et si toutes ses variables avaient une valeur.
fn remplacer(modele: &str, valeurs: &Valeurs) -> (String, bool) {
    let (mut s, mut complet, mut reste) = (String::new(), true, modele);
    while let Some(a) = reste.find('{') {
        s += &reste[..a];
        reste = &reste[a..];
        let fin = reste.find('}');
        match fin.and_then(|b| valeurs.iter().find(|(n, _)| *n == &reste[1..b]).map(|(_, v)| (b, *v))) {
            Some((b, valeur)) => {
                complet &= !valeur.trim().is_empty();
                s += valeur;
                reste = &reste[b + 1..];
            }
            None => {
                s.push('{');
                reste = &reste[1..];
            }
        }
    }
    (s + reste, complet)
}

pub fn messages(c: &Consigne, valeurs: &Valeurs) -> Vec<Message> {
    let mut m = demande(remplir(&c.systeme, valeurs), remplir(&c.demande, valeurs));
    m.retain(|m| m.role != "system" || !m.contenu.trim().is_empty());
    m
}

/// Ce que l'IA recevrait, avec des exemples, ou les vraies `valeurs` quand on les a.
pub fn apercu(id: &str, c: &Consigne, valeurs: &Valeurs) -> Vec<Message> {
    let mut v: Vec<(&str, &str)> = valeurs.to_vec();
    if let Some(a) = action(id) {
        v.extend(a.variables.iter().map(|x| (x.nom, x.exemple)));
    }
    messages(c, &v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_et_parties_facultatives() {
        let v = [("a", "un {b}"), ("b", ""), ("c", "trois")];
        assert_eq!(remplir("{a}[[ ({b})]] {c} {inconnue} {\"x\":[{\"y\":1}]}", &v), "un {b} trois {inconnue} {\"x\":[{\"y\":1}]}");
        assert_eq!(remplir("[[{b}||rien, {c}]][[ et {c}]]", &v), "rien, trois et trois");
        assert_eq!(remplir("[[ pas fermé {c}", &v), "[[ pas fermé trois");
    }

    #[test]
    fn toutes_les_variables_sont_connues() {
        for a in ACTIONS {
            let texte = format!("{}\n{}", a.systeme, a.demande);
            for x in a.variables {
                assert!(texte.contains(&format!("{{{}}}", x.nom)), "{} : {} ne sert pas", a.id, x.nom);
            }
            assert!(a.obligatoires.iter().all(|o| a.variables.iter().any(|x| x.nom == *o)), "{}", a.id);
            // Rien ne reste entre accolades une fois rempli.
            let motif = |s: &str| s.split('{').skip(1).any(|m| m.split_once('}').is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase() || c == '_')));
            for m in apercu(a.id, &Consigne { systeme: a.systeme.into(), demande: a.demande.into() }, &[]) {
                assert!(!motif(&m.contenu), "{} : {}", a.id, m.contenu);
            }
        }
    }
}
