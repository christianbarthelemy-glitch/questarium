//! Les habitants et les adversaires joués par l'IA.
//!
//! Après son récit, le conteur dit en quelques lignes de JSON ce que les personnages
//! qu'il joue ont décidé. Le programme garde ce que les règles permettent et ignore le
//! reste : une réponse illisible, courante avec un petit modèle local, laisse le récit intact.
use crate::combat::{Combattant, Ordre};
use crate::ia::mot;
use crate::libre::{OBJETS_MAX, court, simplifier, trouver};
use crate::partie::Partie;
use crate::recit;
use crate::theme::GenreLieu;
use serde_json::Value;

/// Sépare le récit des décisions.
pub const MARQUE: &str = "===PNJ===";
const MEMOIRE_MAX: usize = 12;
const COMPAGNONS_MAX: usize = 2;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decision {
    pub nom: String,
    pub decision: String,
    pub cible: String,
    pub souvenir: String,
    pub apparence: String,
    pub voix: String,
    pub but: String,
    pub secret: String,
    /// Ce qu'il vient d'apprendre au groupe.
    pub information: String,
}

/// La fin de la consigne du conteur : comment déclarer ce que font les personnages qu'il joue.
pub fn consigne(p: &Partie) -> String {
    let exemple = |nom: &str, decision: &str, cible: &str, plus: &str| format!("{MARQUE}\n[{{\"nom\":\"{nom}\",\"decision\":\"{decision}\",\"cible\":\"{cible}\"{plus}}}]");
    if let Some(c) = &p.combat {
        let (Some(a), Some(h)) = (c.camp(false).next(), c.camp(true).next()) else { return " Écris seulement le récit.".into() };
        return format!(
            "\n\nAprès le récit, dis comment les adversaires encore debout vont se battre, selon leur nature et leur intelligence. Va à la ligne et écris exactement sous cette forme :\n{}\n\
Une ligne de JSON par adversaire qui change de tactique. decision : attaquer (cible : le personnage visé), proteger, aider (cible : un autre adversaire) ou fuir. \
Le programme lance les dés : ne dis pas dans le récit si leurs prochains coups portent.",
            exemple(&c.combattants[a].nom, "attaquer", &c.combattants[h].nom, "")
        );
    }
    let accompagner = if p.invitation { "- accompagner : invité par le groupe, il accepte de partir avec lui\n" } else { "" };
    let mut presents = p.presents().filter(|(_, h)| h.a_terre != Some(p.jour()));
    let Some((_, premier)) = presents.next() else { return " Écris seulement le récit.".into() };
    let mut s = format!(
        "\n\nAprès le récit, si un habitant y a décidé, dit ou appris quelque chose d'important, va à la ligne et écris exactement sous cette forme :\n{}\n\
decision : une seule, celle que montre ton récit, parmi :\n\
- rien\n\
- apprecier ou se_facher : son avis sur le groupe change\n\
- confier : il apprend au groupe quelque chose d'utile (une affaire, un lieu)\n\
- avouer : il révèle son secret\n\
- donner : cible = l'objet, « argent » ou « remede »\n\
- partir : il s'en va ; cible = le lieu où il va, ou rien s'il revient demain\n\
{accompagner}- quitter : il cesse d'accompagner le groupe\n\
- attaquer : hostile, il se jette sur le groupe ; le programme lance alors le combat, ne raconte pas les coups\n\
information : ce qu'il vient d'apprendre de précis au groupe, en une phrase complète avec les noms et les lieux ; vide s'il n'a rien appris de neuf. Tout ce qu'il révèle dans ton récit doit y être.\n\
souvenir : ce qu'il retiendra de ce moment, en une phrase courte. Au plus trois habitants. Sans invitation du joueur, personne ne se joint au groupe. Le récit ne doit pas montrer un don, un départ ou une attaque que tu n'écris pas là.",
        exemple(&premier.nom, "rien", "", ",\"information\":\"\",\"souvenir\":\"Le groupe m'a parlé avec respect.\"")
    );
    if let Some((_, h)) = p.presents().find(|(_, h)| h.rencontre && h.apparence.is_empty()).or_else(|| p.presents().find(|(_, h)| h.apparence.is_empty())) {
        s += &format!("\nTu joues {} pour la première fois : ajoute aussi à sa ligne \"apparence\", \"voix\", \"but\" (ce qu'il veut) et \"secret\", une phrase courte chacun.", h.nom);
    }
    s
}

/// Le récit d'un côté, ce qui le suit de l'autre.
pub fn separer(reponse: &str) -> (&str, &str) {
    let debut = ["===", "\n```", "\n[{", "\n[ {", "\n{\""].iter().filter_map(|m| reponse.find(m)).min().unwrap_or(reponse.len());
    reponse.split_at(debut)
}

/// Lit les décisions, même entourées de texte ou coupées au milieu.
pub fn lire_decisions(texte: &str) -> Vec<Decision> {
    let mut v = vec![];
    let (mut profondeur, mut debut, mut dans_mot, mut echappe) = (0, 0, false, false);
    for (i, c) in texte.char_indices() {
        if dans_mot {
            match c {
                _ if echappe => echappe = false,
                '\\' => echappe = true,
                '"' => dans_mot = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => dans_mot = profondeur > 0,
            '{' => {
                if profondeur == 0 {
                    debut = i;
                }
                profondeur += 1;
            }
            '}' if profondeur > 0 => {
                profondeur -= 1;
                if profondeur == 0
                    && let Ok(x) = serde_json::from_str::<Value>(&texte[debut..=i])
                {
                    ramasser(&x, &mut v);
                }
            }
            _ => {}
        }
    }
    v.truncate(6);
    v
}

fn ramasser(x: &Value, v: &mut Vec<Decision>) {
    let Some(o) = x.as_object() else { return };
    let champ = |c: &str| mot(&x[c]);
    if champ("nom").is_empty() {
        // {"pnj": [ … ]} : certains modèles ajoutent une enveloppe.
        for l in o.values().filter_map(Value::as_array).flatten() {
            ramasser(l, v);
        }
        return;
    }
    v.push(Decision {
        nom: champ("nom"),
        decision: simplifier(&champ("decision")).replace([' ', '-'], "_"),
        cible: champ("cible"),
        souvenir: champ("souvenir"),
        apparence: champ("apparence"),
        voix: champ("voix"),
        but: champ("but"),
        secret: champ("secret"),
        information: champ("information"),
    });
}

impl Partie {
    /// Applique ce que l'IA fait faire à ses personnages, dans les limites des règles.
    pub fn jouer_pnj(&mut self, decisions: &[Decision]) {
        if self.perdue {
            return;
        }
        if self.combat.is_some() {
            decisions.iter().for_each(|d| self.ordonner(d));
            return;
        }
        for d in decisions {
            if let Some(h) = self.habitant_ici(&d.nom) {
                self.jouer_habitant(h, d);
            }
            if self.combat.is_some() {
                return;
            }
        }
    }

    fn ordonner(&mut self, d: &Decision) {
        let c = self.combat.as_mut().unwrap();
        let trouver_camp = |heros: bool, nom: &str| trouver(c.camp(heros).map(|i| (i, c.combattants[i].nom.as_str())), nom);
        let Some(i) = trouver_camp(false, &d.nom) else { return };
        let ordre = match d.decision.as_str() {
            "attaquer" | "viser" => trouver_camp(true, &d.cible).map(|cible| Ordre::Viser { cible }),
            "proteger" | "se_proteger" => Some(Ordre::Proteger),
            "aider" => trouver_camp(false, &d.cible).map(|cible| Ordre::Aider { cible }),
            "fuir" | "se_rendre" => Some(Ordre::Fuir),
            _ => return,
        };
        c.combattants[i].ordre = ordre;
    }

    fn jouer_habitant(&mut self, i: usize, d: &Decision) {
        let jour = self.jour();
        let h = &mut self.monde.habitants[i];
        if h.a_terre == Some(jour) {
            return;
        }
        h.rencontre = true;
        // Ce qui est déjà écrit ne change plus : le joueur l'a lu, ou corrigé.
        for (champ, valeur) in [(&mut h.apparence, &d.apparence), (&mut h.voix, &d.voix), (&mut h.but, &d.but)] {
            if champ.is_empty() {
                *champ = court(valeur, 300);
            }
        }
        if h.secret.is_empty() && h.memoire.is_empty() {
            h.secret = court(&d.secret, 300);
        }
        let souvenir = court(&d.souvenir, 200);
        if !souvenir.is_empty() && h.memoire.last() != Some(&souvenir) {
            h.memoire.push(souvenir);
            if h.memoire.len() > MEMOIRE_MAX {
                h.memoire.remove(0);
            }
        }
        let nom = h.nom.clone();
        // Ce qui a été dit dans le récit est noté, pour que rien ne se perde.
        let information = court(&d.information, 260);
        if information.chars().count() > 12 && self.apprendre(Some(i), &information) {
            self.informer(format!("Appris de {nom} : {information}"));
        }
        let h = &mut self.monde.habitants[i];
        match d.decision.as_str() {
            "apprecier" | "se_facher" | "facher" => {
                let avant = h.attitude;
                h.attitude = (avant + if d.decision == "apprecier" { 1 } else { -1 }).clamp(-2, 2);
                if h.attitude != avant {
                    let a = recit::attitude(h.attitude, h.genre);
                    self.informer(format!("{nom} est maintenant {a}."));
                }
            }
            "confier" if h.discute != Some(jour) => {
                h.discute = Some(jour);
                self.confidence(i);
            }
            "avouer" if !h.secret.is_empty() => {
                let secret = std::mem::take(&mut h.secret);
                h.memoire.push(format!("J'ai avoué au groupe : {secret}"));
                self.informer(format!("Secret de {nom} : {secret}"));
                self.retenir(&format!("{nom} a révélé son secret : {secret}"));
            }
            "donner" if h.attitude >= 0 && h.don != Some(jour) => {
                h.don = Some(jour);
                self.recevoir(&nom, &d.cible);
            }
            "partir" => self.partir(i, &d.cible),
            "accompagner" => {
                // Personne ne s'invite : il faut que le joueur l'ait proposé.
                if self.invitation && h.attitude >= 0 && !h.suit && self.monde.habitants.iter().filter(|x| x.suit).count() < COMPAGNONS_MAX {
                    self.monde.habitants[i].suit = true;
                    self.informer(format!("{nom} vous accompagne désormais."));
                }
            }
            "quitter" if h.suit => {
                h.suit = false;
                self.informer(format!("{nom} ne vous accompagne plus."));
            }
            "attaquer" if self.menace.is_none() => {
                // Un ami se ravise ; pour les autres, le récit montre l'assaut : le combat a bien lieu.
                if h.attitude > 0 {
                    h.attitude -= 1;
                    let a = recit::attitude(h.attitude, h.genre);
                    self.informer(format!("{nom} retient son geste au dernier moment, et reste {a}."));
                    return;
                }
                h.attitude = -2;
                h.suit = false;
                self.combat_habitant = Some(i);
                self.agresse = true;
                self.engager(vec![Combattant::habitant(&self.monde.habitants[i])], false);
            }
            _ => {}
        }
    }

    fn recevoir(&mut self, nom: &str, quoi: &str) {
        let q = simplifier(quoi);
        let t = self.theme();
        if ["argent", "or", "piece", "monnaie"].iter().any(|m| q == *m || q.starts_with("piece")) || q == simplifier(&t.monnaie) {
            let n = self.alea.entre(4, 15);
            self.or += n;
            self.informer(format!("{nom} vous donne {n} {}.", t.monnaie));
        } else if q.contains("remede") || q.contains("potion") || q == simplifier(&t.remede) {
            self.remedes += 1;
            self.informer(format!("{nom} vous donne : {} (vous en avez {}).", t.remede, self.remedes));
        } else {
            let objet = court(quoi, 60);
            if !objet.is_empty() && self.objets.len() < OBJETS_MAX {
                self.informer(format!("{nom} vous donne : {objet}."));
                self.objets.push(objet);
            }
        }
    }

    /// Un habitant part vers un lieu habité que le groupe connaît, s'il est nommé : on doit pouvoir
    /// l'y retrouver. Sinon il s'absente pour la journée, et revient chez lui.
    fn partir(&mut self, i: usize, vers: &str) {
        let contree = self.monde.lieux[self.lieu].contree;
        let habite = |g| matches!(g, GenreLieu::Ville | GenreLieu::Village);
        let lieux = self.monde.lieux.iter().enumerate();
        let possibles = lieux.filter(|(k, x)| *k != self.lieu && x.connu && x.contree == contree && habite(x.genre)).map(|(k, x)| (k, x.nom.as_str()));
        let ou = trouver(possibles, vers);
        let jour = self.jour();
        let h = &mut self.monde.habitants[i];
        let (nom, suivait) = (h.nom.clone(), std::mem::take(&mut h.suit));
        match ou {
            Some(k) => {
                h.lieu = k;
                h.foyer = None;
                // En route aujourd'hui : il n'arrive pas avant le groupe.
                h.absent = Some(jour);
                let texte = format!("{nom} est en route : {}.", self.monde.lieux[k].nom);
                self.informer(texte);
            }
            None if suivait => self.rentrer(i),
            None => {
                h.absent = Some(jour);
                self.informer(format!("{nom} s'en va, et reviendra demain."));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reponses_mal_formees() {
        let (r, d) = separer("Elle sourit.\n===PNJ===\n[{\"nom\":\"Maë\",\"decision\":\"Se facher\"},{\"nom\":\"Bor");
        assert_eq!(r.trim(), "Elle sourit.");
        let d = lire_decisions(d);
        assert_eq!((d.len(), d[0].decision.as_str()), (1, "se_facher"));
        let (r, d) = separer("Il part.\n```json\n{\"pnj\":[{\"nom\":\"Bor\",\"decision\":\"partir\",\"cible\":\"a } b\"}]}\n```");
        assert_eq!(r, "Il part.");
        assert_eq!(lire_decisions(d)[0].cible, "a } b");
        assert_eq!(separer("Rien de spécial."), ("Rien de spécial.", ""));
        assert!(lire_decisions("=== n'importe quoi { \"").is_empty());
    }
}
