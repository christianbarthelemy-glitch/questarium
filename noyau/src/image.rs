//! Les images de la partie : ce qu'on demande à dessiner. Le dessin lui-même est fait
//! par un service ou un modèle d'images ; le programme ne range que le résultat.
use crate::ia::{Message, couper, demande};
use crate::race::trouver_race;
use crate::partie::{Entree, GenreEntree, Partie};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Sujet {
    Heros { numero: usize },
    Habitant { numero: usize },
    Lieu { numero: usize },
    Scene,
}

#[derive(Clone, Debug, Serialize)]
pub struct DemandeImage {
    /// Pour l'IA de texte : décrire l'image en anglais, la langue des modèles d'images.
    pub messages: Vec<Message>,
    /// Description à utiliser telle quelle si aucune IA de texte n'est prête.
    pub repli: String,
    pub legende: String,
    /// Largeur sur hauteur.
    pub format: &'static str,
    /// Portraits déjà dessinés de ceux qu'on doit reconnaître.
    pub references: Vec<String>,
}

pub fn demande_image(p: &Partie, journal: &[Entree], sujet: Sujet) -> Option<DemandeImage> {
    let t = p.theme();
    let l = p.monde.lieux.get(match sujet {
        Sujet::Lieu { numero } => numero,
        _ => p.lieu,
    })?;
    let race = |id: &str| trouver_race(&p.races, id).map_or(String::new(), |r| format!("{} [{}], ", r.nom.to_lowercase(), couper(&r.apparence, 200)));
    let heros = |i: usize| {
        let h = &p.groupe[i];
        let arme = t.arme(&h.arme).map_or(String::new(), |a| a.nom.to_lowercase());
        let armure = t.armure(&h.armure).map_or(String::new(), |a| a.nom.to_lowercase());
        format!("{}, {}, {}{} ({arme}, {armure}). {}", h.nom, h.genre.mot(), race(&h.race), h.archetype.to_lowercase(), couper(&h.description, 300))
    };
    let mut references = vec![];
    let (faits, legende, format) = match sujet {
        Sujet::Heros { numero } => {
            let h = p.groupe.get(numero)?;
            (format!("Portrait en buste d'un personnage : {}", heros(numero)), h.nom.clone(), "1:1")
        }
        Sujet::Habitant { numero } => {
            let h = p.monde.habitants.get(numero)?;
            (format!("Portrait en buste d'un personnage : {}, {}, {}{}, caractère {}. {} Lieu de vie : {} ({}).", h.nom, h.genre.mot(), race(&h.race), h.metier, h.temperament, h.apparence, l.nom, l.sorte.to_lowercase()), h.nom.clone(), "1:1")
        }
        Sujet::Lieu { .. } => (format!("Paysage, vue d'ensemble sans personnage au premier plan : {} ({}). {}", l.nom, l.sorte.to_lowercase(), l.description), l.nom.clone(), "3:2"),
        Sujet::Scene => {
            let conte = journal.iter().rev().find(|e| e.genre == GenreEntree::Conte).or_else(|| journal.iter().rev().find(|e| e.genre == GenreEntree::Recit))?;
            let mut s = format!("Le moment le plus fort de cette scène : {}\nLieu : {} ({}).", couper(&conte.texte, 1200), l.nom, l.sorte.to_lowercase());
            if let Some(dd) = &p.donjon {
                s += &format!(" Dans une salle : {}", p.monde.donjons[dd.donjon].salles[dd.salle].description);
            }
            for (i, h) in p.groupe.iter().enumerate().filter(|(_, h)| h.vivant()) {
                s += &format!("\nPersonnage du joueur : {}", heros(i));
                if !h.portrait.is_empty() {
                    references.push(h.portrait.clone());
                }
            }
            for (_, h) in p.presents().filter(|(_, h)| conte.texte.contains(&h.nom)) {
                s += &format!("\nAutre personnage : {}, {}, {}{}. {}", h.nom, h.genre.mot(), race(&h.race), h.metier, h.apparence);
                if !h.portrait.is_empty() {
                    references.push(h.portrait.clone());
                }
            }
            references.truncate(4);
            (s, format!("{}, jour {}", l.nom, p.jour()), "3:2")
        }
    };
    Some(rediger(format!("{faits}\nUnivers : {}. {} Temps : {}.", t.nom.to_lowercase(), couper(&p.univers, 300), p.meteo), legende, format, references))
}

/// L'image d'une fiche quelconque, d'après ce qui y est écrit.
pub fn demande_fiche(p: &Partie, type_fiche: &str, sorte: &str, nom: &str, description: &str) -> DemandeImage {
    let (cadre, format) = match type_fiche {
        "personnages" => ("Portrait en buste d'un personnage".to_string(), "1:1"),
        "lieux" => ("Paysage, vue d'ensemble sans personnage au premier plan".into(), "3:2"),
        "races" => ("Un représentant typique de ce peuple, en pied, sur un fond simple".into(), "1:1"),
        "objets" => ("Un objet seul, au centre de l'image, sur un fond simple".into(), "1:1"),
        _ => (format!("Illustration, {}", sorte.to_lowercase()), "3:2"),
    };
    rediger(format!("{cadre} : {nom}.\n{}\nUnivers : {}. {}", couper(description, 1200), p.theme().nom.to_lowercase(), couper(&p.univers, 300)), nom.into(), format, vec![])
}

fn rediger(faits: String, legende: String, format: &'static str, references: Vec<String>) -> DemandeImage {
    let systeme = "You write prompts for an image generator. From the French notes, write ONE paragraph in English, at most 45 words, \
describing only what is visible: subject first (say woman or man when the notes give it, and show the traits of the race), then clothes, place, light. Replace character names with what they look like. \
No text or letters in the picture, no gore, no style words. Answer with the paragraph only.";
    DemandeImage { messages: demande(systeme.into(), format!("{faits}\n\nPrompt:")), repli: faits, legende, format, references }
}

/// Une description utilisable : une seule ligne, sans guillemets ni bavardage.
pub fn nettoyer_description(reponse: &str) -> Option<String> {
    let s = reponse.rsplit("</think>").next().unwrap_or_default();
    let l = s.lines().map(|l| l.trim().trim_matches(['"', '*', '`', '«', '»']).trim()).max_by_key(|l| l.len())?;
    let l = l.strip_prefix("Prompt:").unwrap_or(l).trim();
    (l.len() > 20).then(|| couper(l, 600))
}
