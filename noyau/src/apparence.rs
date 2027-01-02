//! L'apparence d'un personnage, en quelques traits que l'écran sait dessiner. Ce que le joueur
//! règle à la main passe avant tout ; viennent ensuite les mots de la description, puis ce que
//! l'IA a rempli. Le reste est tiré du nom, par l'écran.
use crate::libre::simplifier;
use serde::{Deserialize, Serialize};

macro_rules! traits {
    ($($champ:ident $nom:literal [$($cle:literal $texte:literal),*];)*) => {
        #[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct Traits { $(#[serde(skip_serializing_if = "String::is_empty")] pub $champ: String,)* }
        /// Chaque trait : sa clé, son nom, et ce qu'il peut valoir.
        pub const TRAITS: &[(&str, &str, &[(&str, &str)])] = &[$((stringify!($champ), $nom, &[$(($cle, $texte)),*])),*];
        impl Traits {
            /// Les traits de `self`, complétés par ceux de `autre`.
            pub fn ou(&self, autre: &Traits) -> Traits {
                Traits { $($champ: if self.$champ.is_empty() { autre.$champ.clone() } else { self.$champ.clone() }),* }
            }
            pub fn vide(&self) -> bool { $(self.$champ.is_empty())&&* }
            fn champ(&mut self, cle: &str) -> Option<&mut String> {
                match cle { $(stringify!($champ) => Some(&mut self.$champ),)* _ => None }
            }
            /// Ne garde que ce qui se dessine.
            pub fn nettoyer(mut self) -> Traits {
                $(if ![$($cle),*].contains(&self.$champ.as_str()) { self.$champ.clear() })*
                self
            }
        }
    };
}

traits! {
    peau "Peau" ["pale" "Très claire", "claire" "Claire", "halee" "Hâlée", "brune" "Brune", "noire" "Noire", "grise" "Grise", "verte" "Verte", "bleue" "Bleue", "rouge" "Rouge", "doree" "Dorée"];
    cheveux "Cheveux" ["blonds" "Blonds", "roux" "Roux", "chatains" "Châtains", "bruns" "Bruns", "noirs" "Noirs", "gris" "Gris", "blancs" "Blancs", "bleus" "Bleus", "verts" "Verts", "violets" "Violets"];
    coiffure "Coiffure" ["chauve" "Crâne nu", "ras" "Rasés", "courts" "Courts", "longs" "Longs", "tresses" "Tressés", "boucles" "Bouclés", "attaches" "Attachés"];
    barbe "Barbe" ["aucune" "Aucune", "moustache" "Moustache", "courte" "Courte", "longue" "Longue"];
    age "Âge" ["jeune" "Jeune", "adulte" "Adulte", "vieux" "Avancé"];
    yeux "Yeux" ["bruns" "Bruns", "bleus" "Bleus", "verts" "Verts", "gris" "Gris", "noirs" "Noirs", "dores" "Dorés", "rouges" "Rouges"];
    cicatrice "Cicatrice" ["aucune" "Aucune", "joue" "Sur la joue", "oeil" "Sur l'œil", "bandeau" "Bandeau sur l'œil"];
    tenue "Tenue" ["tissu" "Tissu", "cuir" "Cuir", "mailles" "Mailles", "plaques" "Plaques"];
    coiffe "Sur la tête" ["aucune" "Rien", "casque" "Casque", "capuche" "Capuche", "chapeau" "Chapeau"];
}

#[derive(Clone, Copy, PartialEq)]
enum Sujet {
    Cheveux,
    Peau,
    Yeux,
    Barbe,
    Tenue,
    Autre,
}

/// De quoi parle ce mot ?
fn sujet(m: &str) -> Option<Sujet> {
    Some(match m {
        "cheveux" | "chevelure" | "tignasse" | "criniere" | "meches" | "meche" | "tresse" | "tresses" | "natte" | "nattes" | "boucles" | "chignon" | "toison" | "frange" => Sujet::Cheveux,
        "peau" | "teint" | "carnation" | "pelage" | "fourrure" | "ecailles" => Sujet::Peau,
        "yeux" | "regard" | "prunelles" | "iris" | "pupilles" => Sujet::Yeux,
        "barbe" | "moustache" | "moustaches" | "bouc" | "barbiche" | "favoris" => Sujet::Barbe,
        "armure" | "harnois" | "cuirasse" | "cotte" | "haubert" | "plastron" | "robe" | "toge" | "tunique" | "manteau" | "cape" | "chemise" | "pourpoint" | "gilet" | "veste" | "habits" | "vetements" | "tenue" | "bure" | "soutane" | "brigandine" | "gambison" | "vetu" | "vetue" | "vetus" => Sujet::Tenue,
        "voix" | "mains" | "main" | "bouche" | "levres" | "nez" | "visage" | "epee" | "hache" | "bouclier" | "baton" | "arc" | "ceinture" | "bottes" | "gants" | "sourcils" | "dents" | "cheval" | "chien" | "loup" | "chat" | "corbeau" | "bijoux" | "collier" | "anneau" | "foulard" | "echarpe" | "tatouage" | "tatouages" | "mere" | "pere" | "soeur" | "frere" | "fils" | "fille" | "roi" | "reine" => Sujet::Autre,
        _ => return None,
    })
}

fn couleur_cheveux(m: &str) -> Option<&'static str> {
    Some(match m {
        "blond" | "blonde" | "blonds" | "blondes" | "dore" | "dores" | "doree" | "dorees" | "or" | "paille" | "ble" | "platine" => "blonds",
        "roux" | "rousse" | "rousses" | "cuivre" | "cuivres" | "cuivree" | "auburn" | "flamboyants" | "flamboyante" | "rouges" | "rouge" | "feu" => "roux",
        "chatain" | "chatains" | "chataine" | "chataigne" | "noisette" => "chatains",
        "brun" | "brune" | "bruns" | "brunes" | "marron" | "marrons" | "sombres" | "sombre" | "fonces" => "bruns",
        "noir" | "noirs" | "noire" | "noires" | "ebene" | "jais" | "corbeau" => "noirs",
        "gris" | "grise" | "grises" | "grisonnants" | "grisonnant" | "grisonnante" | "argente" | "argentes" | "argentee" | "poivre" | "cendres" => "gris",
        "blanc" | "blancs" | "blanche" | "blanches" | "neige" | "immacules" => "blancs",
        "bleu" | "bleus" | "bleue" | "bleues" | "azur" => "bleus",
        "vert" | "verts" | "verte" | "vertes" => "verts",
        "violet" | "violets" | "violette" | "violettes" | "mauve" | "mauves" | "pourpres" => "violets",
        _ => return None,
    })
}
fn coiffure(m: &str) -> Option<&'static str> {
    Some(match m {
        "chauve" | "degarni" | "degarnie" => "chauve",
        "ras" | "rases" | "rase" | "tondus" | "tondu" | "tondue" => "ras",
        "court" | "courts" | "courte" | "courtes" | "epis" | "ebouriffes" | "ebouriffe" => "courts",
        "long" | "longs" | "longue" | "longues" | "epaules" | "cascade" | "cascadent" | "taille" | "reins" => "longs",
        "tresse" | "tresses" | "tressee" | "tressees" | "natte" | "nattes" | "nattee" => "tresses",
        "boucle" | "boucles" | "bouclee" | "bouclees" | "frises" | "frisee" | "frise" | "crepus" | "crepue" | "ondules" | "ondulee" => "boucles",
        "attaches" | "attachee" | "noues" | "nouee" | "chignon" | "queue" | "catogan" | "tires" => "attaches",
        _ => return None,
    })
}
fn couleur_peau(m: &str) -> Option<&'static str> {
    Some(match m {
        "pale" | "pales" | "blafard" | "blafarde" | "blafardes" | "livide" | "laiteuse" | "laiteux" | "porcelaine" | "diaphane" | "albatre" | "blanche" | "blanc" => "pale",
        "claire" | "clair" | "rose" | "rosee" | "rousseur" => "claire",
        "halee" | "hale" | "mate" | "mat" | "tannee" | "tanne" | "basanee" | "basane" | "bronzee" | "bronze" | "olivatre" | "cuivree" | "cuivre" | "burinee" | "roux" | "rousse" => "halee",
        "brune" | "brun" | "caramel" | "ambree" | "foncee" | "fonce" | "sombre" | "cannelle" => "brune",
        "noire" | "noir" | "ebene" => "noire",
        "grise" | "gris" | "cendree" | "grisatre" | "argentee" | "argentees" | "grises" => "grise",
        "verte" | "vert" | "verdatre" | "emeraude" | "vertes" => "verte",
        "bleue" | "bleu" | "bleutee" | "azur" | "bleues" | "bleutees" => "bleue",
        "rouge" | "ecarlate" | "cramoisie" | "rouges" | "ecarlates" => "rouge",
        "doree" | "dore" | "dorees" | "or" => "doree",
        _ => return None,
    })
}
fn couleur_yeux(m: &str) -> Option<&'static str> {
    Some(match m {
        "brun" | "bruns" | "marron" | "marrons" | "noisette" | "chocolat" => "bruns",
        "bleu" | "bleus" | "azur" | "saphir" | "turquoise" | "bleute" => "bleus",
        "vert" | "verts" | "emeraude" | "jade" => "verts",
        "gris" | "acier" | "argent" | "argentes" | "orage" => "gris",
        "noir" | "noirs" | "jais" | "ebene" | "sombres" => "noirs",
        "dore" | "dores" | "ambre" | "or" | "jaunes" | "jaune" | "ambres" => "dores",
        "rouge" | "rouges" | "ecarlates" | "braise" => "rouges",
        _ => return None,
    })
}
fn matiere(m: &str) -> Option<&'static str> {
    Some(match m {
        "plaques" | "plaque" | "plates" | "harnois" | "acier" | "plastron" => "plaques",
        "mailles" | "maille" | "haubert" | "cotte" => "mailles",
        "cuir" | "cuirs" | "brigandine" | "peaux" => "cuir",
        "robe" | "toge" | "tunique" | "bure" | "soutane" | "soie" | "lin" | "laine" | "velours" | "coton" | "toile" | "tissu" | "chemise" | "pourpoint" | "gambison" | "haillons" | "guenilles" => "tissu",
        _ => return None,
    })
}
fn personne(m: &str) -> bool {
    matches!(m, "homme" | "femme" | "nain" | "naine" | "elfe" | "gnome" | "mage" | "magicien" | "magicienne" | "sorcier" | "sorciere" | "guerrier" | "guerriere" | "soldat" | "soldate" | "dame" | "moine" | "pretre" | "pretresse" | "barde" | "voleur" | "voleuse" | "rodeur" | "rodeuse" | "chevalier" | "chevaliere" | "veteran" | "veterane" | "garcon" | "erudit" | "erudite" | "druide" | "paysan" | "paysanne" | "marin" | "chasseur" | "chasseuse" | "personne" | "halfelin" | "halfeline" | "orque" | "orc" | "felide" | "aventurier" | "aventuriere" | "soigneur" | "soigneuse" | "noble" | "sage")
}

/// Les mots courants d'une description, traduits en traits.
pub fn lire(texte: &str) -> Traits {
    let mut t = Traits::default();
    let pose = |champ: &mut String, v: &str| {
        if champ.is_empty() {
            *champ = v.to_string();
        }
    };
    for phrase in texte.split(['.', ';', '!', '?', '\n']) {
        // Les virgules comptent : « cheveux blonds, yeux verts ».
        let espace: String = phrase.chars().flat_map(|c| if c == ',' || c == ':' || c == '(' || c == ')' { vec![' ', ',', ' '] } else if c == '\'' || c == '’' || c == '-' { vec![' '] } else { vec![c] }).collect();
        let mots: Vec<String> = espace.split_whitespace().map(|m| if m == "," { ",".into() } else { simplifier(m).replace('œ', "oe") }).collect();
        let m = |i: usize| mots.get(i).map_or("", String::as_str);
        let avant = |i: usize, n: usize| (1..=n).filter(|k| *k <= i).map(|k| m(i - k)).collect::<Vec<_>>();
        let nie = |i: usize| avant(i, 3).iter().any(|x| matches!(*x, "sans" | "pas" | "aucun" | "aucune" | "ni" | "plus"));
        let mut i = 0;
        while i < mots.len() {
            let mot = m(i);
            // Ce qui se dit d'une personne entière.
            match mot {
                "chauve" => pose(&mut t.coiffure, "chauve"),
                "blonde" | "blond" | "rousse" | "roux" if personne(m(i + 1)) || avant(i, 2).iter().any(|x| personne(x) || matches!(*x, "est" | "grand" | "grande" | "petit" | "petite")) => pose(&mut t.cheveux, couleur_cheveux(mot).unwrap()),
                "barbu" | "barbue" => pose(&mut t.barbe, "courte"),
                "imberbe" | "glabre" => pose(&mut t.barbe, "aucune"),
                "moustachu" | "moustachue" => pose(&mut t.barbe, "moustache"),
                "age" | "agee" if !avant(i, 1).iter().any(|x| matches!(*x, "d" | "l" | "bas" | "son" | "meme" | "moyen")) && !matches!(m(i + 1), "de" | "d") => pose(&mut t.age, "vieux"),
                "ride" | "ridee" | "rides" | "vieillard" | "vieillarde" | "sexagenaire" | "septuagenaire" | "octogenaire" => pose(&mut t.age, "vieux"),
                "vieux" | "vieille" | "vieil" if personne(m(i + 1)) || avant(i, 1).iter().any(|x| matches!(*x, "tres" | "est" | "assez" | "deja")) => pose(&mut t.age, "vieux"),
                "jeune" if personne(m(i + 1)) || avant(i, 1).iter().any(|x| matches!(*x, "tres" | "est" | "encore" | "assez" | "toute" | "tout")) => pose(&mut t.age, "jeune"),
                "adolescent" | "adolescente" | "juvenile" | "gamin" | "gamine" => pose(&mut t.age, "jeune"),
                "trentaine" | "quarantaine" | "quadragenaire" | "trentenaire" => pose(&mut t.age, "adulte"),
                "cinquantaine" | "soixantaine" => pose(&mut t.age, "vieux"),
                "cicatrice" | "cicatrices" | "balafre" | "balafree" | "estafilade" => {
                    let oeil = (i.saturating_sub(4)..(i + 9).min(mots.len())).any(|k| matches!(m(k), "oeil" | "paupiere" | "sourcil" | "yeux" | "arcade"));
                    let ailleurs = (i..(i + 9).min(mots.len())).any(|k| matches!(m(k), "bras" | "main" | "mains" | "dos" | "jambe" | "torse" | "epaule" | "ventre" | "poitrine" | "avant"));
                    if nie(i) {
                        pose(&mut t.cicatrice, "aucune");
                    } else if oeil {
                        pose(&mut t.cicatrice, "oeil");
                    } else if !ailleurs {
                        pose(&mut t.cicatrice, "joue");
                    }
                }
                "borgne" | "cache" if mot == "borgne" || m(i + 1) == "oeil" => pose(&mut t.cicatrice, "bandeau"),
                "casque" | "heaume" | "casquee" => pose(&mut t.coiffe, if nie(i) { "aucune" } else { "casque" }),
                "capuche" | "capuchon" | "encapuchonne" | "encapuchonnee" => pose(&mut t.coiffe, if nie(i) { "aucune" } else { "capuche" }),
                "chapeau" | "beret" | "bonnet" | "toque" => pose(&mut t.coiffe, if nie(i) { "aucune" } else { "chapeau" }),
                _ => {}
            }
            let Some(s) = sujet(mot) else {
                i += 1;
                continue;
            };
            // Ce qui qualifie le sujet : un peu avant lui, puis après, jusqu'au sujet suivant.
            let debut = (i.saturating_sub(3)..i).rev().take_while(|k| m(*k) != "," && sujet(m(*k)).is_none() && !matches!(m(*k), "et" | "avec" | "a" | "aux" | "sous" | "dans" | "sur")).last().unwrap_or(i);
            let mut fin = i + 1;
            while fin < mots.len() && fin < i + 10 && sujet(m(fin)).is_none_or(|x| x == s) {
                // « cheveux blonds, un visage… » : après une virgule, seuls des adjectifs continuent.
                if m(fin) == "," && !(s == Sujet::Cheveux && (coiffure(m(fin + 1)).is_some() || couleur_cheveux(m(fin + 1)).is_some())) {
                    break;
                }
                fin += 1;
            }
            let trouve = |f: fn(&str) -> Option<&'static str>| (i..fin).chain(debut..i).find_map(|k| f(m(k)));
            match s {
                Sujet::Cheveux if nie(i) => pose(&mut t.coiffure, "chauve"),
                Sujet::Cheveux => {
                    if let Some(c) = trouve(couleur_cheveux) {
                        pose(&mut t.cheveux, c);
                    }
                    // Une tresse ou un chignon l'emportent sur la longueur.
                    let c: Vec<&str> = (debut..fin).filter_map(|k| coiffure(m(k))).collect();
                    if let Some(c) = c.iter().find(|c| matches!(**c, "tresses" | "attaches")).or_else(|| c.iter().find(|c| matches!(**c, "ras" | "courts"))).or(c.first()) {
                        pose(&mut t.coiffure, c);
                    }
                }
                Sujet::Peau => {
                    if let Some(c) = trouve(couleur_peau) {
                        pose(&mut t.peau, c);
                    }
                }
                Sujet::Yeux => {
                    if let Some(c) = trouve(couleur_yeux) {
                        pose(&mut t.yeux, c);
                    }
                }
                Sujet::Barbe if nie(i) => pose(&mut t.barbe, "aucune"),
                Sujet::Barbe => {
                    let longue = (debut..fin).any(|k| matches!(m(k), "longue" | "fournie" | "immense" | "tressee" | "fleuve" | "ceinture" | "epaisse" | "grande" | "broussailleuse"));
                    pose(&mut t.barbe, if mot.starts_with("moustache") { "moustache" } else if longue { "longue" } else { "courte" });
                    // La couleur de la barbe est celle des cheveux, à défaut d'autre chose.
                    if let Some(c) = trouve(couleur_cheveux).filter(|_| !texte.to_lowercase().contains("cheveu")) {
                        pose(&mut t.cheveux, c);
                    }
                }
                Sujet::Tenue => {
                    // « une robe et une armure de plaques » : le plus solide se voit le plus.
                    let c = (i..fin).filter_map(|k| matiere(m(k))).max_by_key(|c| ["tissu", "cuir", "mailles", "plaques"].iter().position(|x| x == c));
                    if let Some(c) = c.filter(|_| !nie(i)) {
                        let rang = |x: &str| ["", "tissu", "cuir", "mailles", "plaques"].iter().position(|y| *y == x);
                        if rang(c) > rang(&t.tenue) {
                            t.tenue = c.into();
                        }
                    }
                }
                Sujet::Autre => {}
            }
            i += 1;
        }
    }
    t
}

/// Les traits donnés par l'IA, en mots libres : « blond », « longs et tressés », « plates ».
pub fn lire_ia(v: &serde_json::Value) -> Traits {
    let mut t = Traits::default();
    for (cle, _, valeurs) in TRAITS {
        let brut = v[*cle].as_str().unwrap_or_default();
        let s = simplifier(brut);
        if s.is_empty() {
            continue;
        }
        let exact = valeurs.iter().find(|(k, n)| *k == s || simplifier(n) == s).map(|x| x.0);
        let mots = || s.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty());
        let lu = exact.or_else(|| match *cle {
            "peau" => mots().find_map(couleur_peau),
            "cheveux" => mots().find_map(couleur_cheveux),
            "coiffure" => mots().find_map(coiffure),
            "yeux" => mots().find_map(couleur_yeux),
            "tenue" => mots().find_map(matiere),
            "barbe" if mots().any(|m| matches!(m, "non" | "sans" | "pas" | "imberbe" | "glabre")) => Some("aucune"),
            "barbe" => mots().find_map(|m| match m { "moustache" => Some("moustache"), "longue" | "fournie" | "tressee" => Some("longue"), "courte" | "oui" | "barbe" | "bouc" => Some("courte"), _ => None }),
            "age" => mots().find_map(|m| match m { "jeune" => Some("jeune"), "vieux" | "vieille" | "age" | "agee" => Some("vieux"), "adulte" | "mur" | "mure" => Some("adulte"), x => x.parse::<i32>().ok().map(|n| if n < 23 { "jeune" } else if n < 55 { "adulte" } else { "vieux" }) }),
            "cicatrice" if mots().any(|m| matches!(m, "non" | "sans" | "pas")) => Some("aucune"),
            "cicatrice" => mots().find_map(|m| match m { "oeil" | "sourcil" => Some("oeil"), "oui" | "joue" | "visage" => Some("joue"), "bandeau" | "borgne" => Some("bandeau"), _ => None }),
            _ => None,
        });
        if let (Some(x), Some(champ)) = (lu, t.champ(cle)) {
            *champ = x.into();
        }
    }
    t
}

/// Ce qui s'est vraiment vu : la main du joueur, puis les mots, puis l'IA.
pub fn complets(main: &Traits, texte: &str, ia: &Traits) -> Traits {
    main.ou(&lire(texte)).ou(ia)
}

/// Dit ces traits en mots, pour l'IA qui raconte ou qui dessine.
pub fn en_mots(t: &Traits) -> String {
    let v = serde_json::to_value(t).unwrap_or_default();
    TRAITS
        .iter()
        .filter_map(|(cle, nom, valeurs)| {
            let x = v[*cle].as_str()?;
            let (_, texte) = valeurs.iter().find(|(k, _)| *k == x)?;
            Some(format!("{} : {}", nom.to_lowercase(), texte.to_lowercase()))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_mots_courants() {
        let v = |s: &str| serde_json::to_value(lire(s)).unwrap();
        let cas = [
            ("Hildegarde est une grande femme aux cheveux blonds coupés court, en armure de plaques cabossée.", r#"{"cheveux":"blonds","coiffure":"courts","tenue":"plaques"}"#),
            ("Ses yeux verts brillent sous de longs cheveux noirs. Une cicatrice barre sa joue gauche.", r#"{"cheveux":"noirs","coiffure":"longs","yeux":"verts","cicatrice":"joue"}"#),
            ("Un vieux nain à la longue barbe rousse, chauve, vêtu d'une cotte de mailles.", r#"{"cheveux":"roux","coiffure":"chauve","barbe":"longue","age":"vieux","tenue":"mailles"}"#),
            ("Peau mate, yeux bleus, pas de barbe. Il porte une vieille cape et un gilet de cuir.", r#"{"peau":"halee","yeux":"bleus","barbe":"aucune","tenue":"cuir"}"#),
            ("Elle a hérité de l'épée noire de son père et parle d'une voix claire.", "{}"),
            ("Une jeune elfe rousse, les cheveux tressés, une fine cicatrice sur l'œil droit, en robe de lin.", r#"{"cheveux":"roux","coiffure":"tresses","age":"jeune","cicatrice":"oeil","tenue":"tissu"}"#),
            ("Le crâne rasé, la peau noire, une moustache grise.", r#"{"peau":"noire","cheveux":"gris","barbe":"moustache"}"#),
            ("Cheveux châtains, longs et bouclés. Visage pâle.", r#"{"cheveux":"chatains","coiffure":"longs"}"#),
        ];
        for (texte, attendu) in cas {
            assert_eq!(v(texte), serde_json::from_str::<serde_json::Value>(attendu).unwrap(), "{texte}");
        }
        let main = Traits { cheveux: "verts".into(), ..Default::default() };
        let t = complets(&main, "cheveux blonds, peau claire", &Traits { peau: "noire".into(), tenue: "cuir".into(), ..Default::default() });
        assert_eq!((t.cheveux.as_str(), t.peau.as_str(), t.tenue.as_str()), ("verts", "claire", "cuir"));
        let ia = lire_ia(&serde_json::json!({ "cheveux": "Blonds", "coiffure": "coupés court", "barbe": "sans", "age": "60 ans", "tenue": "armure de plates", "peau": "hâlée" }));
        assert_eq!((ia.cheveux.as_str(), ia.barbe.as_str(), ia.age.as_str(), ia.tenue.as_str(), ia.peau.as_str()), ("blonds", "aucune", "vieux", "plaques", "halee"));
    }
}
