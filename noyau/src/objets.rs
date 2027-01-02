//! Les objets magiques : les trouver, comprendre ce qu'ils font, les porter, s'en servir et les
//! recharger. Plus on est loin du pays de départ, plus ils sont puissants.
use crate::charme::*;
use crate::hasard::Alea;
use crate::magie::{GesteMagie, Source, erreur};
use crate::partie::*;
use crate::recit;
use crate::reglementation::{R, part, regle};
use crate::regles::*;
use crate::theme::Theme;
use crate::{Erreur, Resultat};
use serde_json::{Value, json};

/// En plus d'une arme et d'une armure.
const AUTRES_MAX: usize = 3;
const SAC_MAX: usize = 60;
/// Ce que vend un enchanteur, renouvelé chaque semaine.
const ETAL: usize = 4;
const SEMAINE: i64 = 7;
/// Énergie pour rendre une utilisation à un objet.
const PAR_USAGE: i32 = 3;

impl Partie {
    fn rang_ici(&self) -> u8 {
        (2 + (self.eloignement() / 2.0) as i32).clamp(1, 5) as u8
    }

    /// Un objet du tableau, parfois meilleur que son modèle quand on est loin.
    fn forger(&self, t: &Theme, alea: &mut Alea) -> Option<ObjetMagique> {
        let ici = i32::from(self.rang_ici());
        let urne: Vec<&ObjetMagique> = t
            .objets_magiques
            .iter()
            .filter(|o| i32::from(o.rang) <= ici && (o.sort.is_empty() || t.sort(&o.sort).is_some()))
            .flat_map(|o| std::iter::repeat_n(o, (5 - (ici - i32::from(o.rang))).max(1) as usize))
            .collect();
        if urne.is_empty() {
            return None;
        }
        let mut o = (*alea.choisir(&urne)).clone();
        if self.eloignement() >= 3.0 && alea.pourcent(35) {
            let avant = o.clone();
            if let Some(e) = o.effets.first_mut() {
                e.force += if matches!(e.sur, Some(Sur::Atout(Atout::Defense | Atout::Vie))) { 3 } else { 1 };
            } else if o.reserve_max > 0 {
                o.reserve_max = o.reserve_max * 3 / 2;
            } else {
                o.usages_max += i32::from(o.usages_max > 0);
            }
            o.borner();
            if o != avant {
                o.nom += " des anciens";
                o.prix = o.prix * 3 / 2;
            }
        }
        (o.usages, o.reserve) = (o.usages_max, o.reserve_max);
        o.connu = false;
        Some(o)
    }

    /// Peut-être un objet magique, parmi ce que l'on vient de gagner.
    pub(crate) fn trouver_un_objet(&mut self, chance: i32, ou: &str) {
        let chance = part(chance, R::ObjetsMagiques).min(100);
        if self.sac.len() >= SAC_MAX || !self.alea.pourcent(chance) {
            return;
        }
        let t = self.theme();
        let mut alea = self.alea.derive();
        let Some(mut o) = self.forger(&t, &mut alea) else { return };
        // Une étiquette, une légende connue : parfois, on sait tout de suite.
        o.connu = alea.pourcent(if matches!(o.genre, GenreObjet::Fiole | GenreObjet::Parchemin) { 50 } else { 25 });
        let n = self.ajouter_au_sac(o);
        let o = self.sac.iter().find(|o| o.n == n).unwrap();
        let texte = format!("{ou} : {}.{}", o.nom_vu(), if o.connu { format!(" {}", o.en_mots(&t)) } else { " Cet objet est magique, mais personne ne sait encore ce qu'il fait.".into() });
        self.informer(texte);
    }
    pub(crate) fn ajouter_au_sac(&mut self, mut o: ObjetMagique) -> u32 {
        self.prochain_objet += 1;
        o.n = self.prochain_objet;
        self.sac.push(o);
        self.prochain_objet
    }

    /// Ce que l'enchanteur de cette ville propose cette semaine, avec ses prix.
    fn etal(&self) -> Vec<(usize, ObjetMagique)> {
        if !self.chez_l_enchanteur() || regle(R::ObjetsMagiques) == 0 {
            return vec![];
        }
        let t = self.theme();
        let cle = self.cle_de_l_etal();
        let mut alea = Alea::new(crate::monde::graine(&format!("{}-{cle}", self.graine)));
        (0..ETAL)
            .filter_map(|k| Some((k, self.forger(&t, &mut alea)?)))
            .filter(|(k, _)| !self.achats_magiques.contains(&format!("{cle}-{k}")))
            .map(|(k, mut o)| {
                o.connu = true;
                o.prix = self.prix(o.prix).max(1);
                (k, o)
            })
            .collect()
    }
    fn cle_de_l_etal(&self) -> String {
        format!("{}-{}", self.lieu, self.jour() / SEMAINE)
    }

    fn trouve(&self, n: u32) -> Option<&ObjetMagique> {
        self.sac.iter().chain(self.groupe.iter().flat_map(|p| &p.porte)).find(|o| o.n == n)
    }
    fn trouve_mut(&mut self, n: u32) -> Option<&mut ObjetMagique> {
        self.sac.iter_mut().chain(self.groupe.iter_mut().flat_map(|p| &mut p.porte)).find(|o| o.n == n)
    }
    /// Dans le sac, ou sur ce personnage.
    fn sous_la_main(&self, qui: usize, n: u32) -> Resultat<&ObjetMagique> {
        self.sac.iter().chain(&self.groupe[qui].porte).find(|o| o.n == n).ok_or_else(|| Erreur::Regle("Cet objet n'est plus là.".into()))
    }
    fn oter(&mut self, n: u32) -> Option<ObjetMagique> {
        if let Some(i) = self.sac.iter().position(|o| o.n == n) {
            return Some(self.sac.remove(i));
        }
        for p in &mut self.groupe {
            if let Some(i) = p.porte.iter().position(|o| o.n == n) {
                let o = p.porte.remove(i);
                p.ajuster();
                return Some(o);
            }
        }
        None
    }
    /// Ses objets magiques reviennent au groupe : il est mort, ou il s'en va.
    pub(crate) fn reprendre_ses_objets(&mut self, heros: usize) {
        let p = &mut self.groupe[heros];
        let objets = std::mem::take(&mut p.porte);
        p.charmes.clear();
        p.ajuster();
        if !objets.is_empty() {
            self.informer(format!("Le groupe garde ses objets magiques : {}.", recit::liste(&objets.iter().map(ObjetMagique::nom_vu).collect::<Vec<_>>())));
            self.sac.extend(objets);
        }
    }

    fn reconnaitre(&mut self, n: u32) {
        let t = self.theme();
        if let Some(o) = self.trouve_mut(n).filter(|o| !o.connu) {
            o.connu = true;
            let texte = format!("C'était donc cela : {}. {}", o.nom, o.en_mots(&t));
            self.informer(texte);
        }
    }

    pub(crate) fn manier(&mut self, g: GesteMagie, t: &Theme) -> Resultat<()> {
        let present = |p: &Partie, qui: usize| if p.groupe.get(qui).is_some_and(|h| h.debout()) { Ok(()) } else { erreur("Ce personnage ne peut pas agir maintenant.") };
        match g {
            GesteMagie::Utiliser { personnage: qui, objet, vise } => {
                let agit = match &self.combat {
                    Some(c) => c.combattants[c.actif()].heros == Some(qui),
                    None => true,
                };
                present(self, qui)?;
                if !agit {
                    return erreur("Ce n'est pas à ce personnage d'agir.");
                }
                let o = self.sous_la_main(qui, objet)?.clone();
                let (s, source) = self.usage(qui, &o, t)?;
                // On ne savait pas ce que c'était : on l'apprend en s'en servant, utile ou non.
                let vise = match self.viser(qui, &s, vise, source) {
                    Ok(v) => v,
                    Err(_) if !o.connu => match self.visees(qui, &s, source) {
                        Ok(v) => v[0].vise,
                        Err(_) => {
                            self.reconnaitre(objet);
                            return Ok(());
                        }
                    },
                    Err(e) => return Err(e),
                };
                self.reconnaitre(objet);
                if let Some(x) = self.trouve_mut(objet) {
                    x.depenser(s.cout());
                }
                if self.trouve(objet).is_some_and(ObjetMagique::epuise) {
                    self.oter(objet);
                }
                self.jeter_un_sort(qui, &s, vise, source, &o.nom);
            }
            GesteMagie::Equiper { personnage: qui, objet } => {
                self.au_calme()?;
                present(self, qui)?;
                let genre = match self.trouve(objet) {
                    Some(o) if o.genre.se_porte() => o.genre,
                    _ => return erreur("Cet objet ne se porte pas."),
                };
                let unique = matches!(genre, GenreObjet::Arme | GenreObjet::Armure);
                let p = &self.groupe[qui];
                let autres = p.porte.iter().filter(|o| !matches!(o.genre, GenreObjet::Arme | GenreObjet::Armure) && o.n != objet).count();
                if !unique && autres >= AUTRES_MAX {
                    return erreur(format!("{} porte déjà trois objets magiques, en plus de son arme et de son armure.", p.nom));
                }
                let o = self.oter(objet).unwrap();
                let p = &mut self.groupe[qui];
                let rendu = if unique { p.porte.iter().position(|x| x.genre == genre).map(|i| p.porte.remove(i)) } else { None };
                let texte = format!("{} porte maintenant : {}.", p.nom, o.nom_vu());
                let avant = p.pv_max();
                p.porte.push(o);
                // La vie en plus se gagne en se soignant, pas en changeant de bijou.
                p.pv = p.pv.min(avant).min(p.pv_max());
                p.ajuster();
                self.sac.extend(rendu);
                self.informer(texte);
                self.reconnaitre(objet);
            }
            GesteMagie::Ranger { personnage: qui, objet } => {
                self.au_calme()?;
                let Some(p) = self.groupe.get(qui).filter(|p| p.porte.iter().any(|o| o.n == objet)) else { return erreur("Ce personnage ne porte pas cet objet.") };
                let nom = p.nom.clone();
                let o = self.oter(objet).unwrap();
                self.informer(format!("{nom} range cet objet dans le sac du groupe : {}.", o.nom_vu()));
                self.sac.push(o);
            }
            GesteMagie::Etudier { personnage: qui, objet } => {
                self.au_calme()?;
                present(self, qui)?;
                let jour = self.jour();
                let o = self.trouve(objet).ok_or_else(|| Erreur::Regle("Cet objet n'est plus là.".into()))?;
                if o.connu || o.etudie == Some(jour) {
                    return erreur("Il n'y a rien de plus à en apprendre aujourd'hui.");
                }
                let (nom, m) = (o.nom_vu().to_lowercase(), 10 - 10 * (i32::from(o.rang) - 1));
                self.passer(60);
                let i = self.essayer(qui, Competence::Savoir, m, |q, i| recit::etude(q, &nom, i));
                if i.reussie() {
                    self.reconnaitre(objet);
                } else if let Some(o) = self.trouve_mut(objet) {
                    o.etudie = Some(jour);
                }
            }
            GesteMagie::Recopier { personnage: qui, objet } => {
                self.au_calme()?;
                present(self, qui)?;
                let o = self.trouve(objet).filter(|o| o.genre == GenreObjet::Parchemin && o.connu).ok_or_else(|| Erreur::Regle("Il faut un parchemin que l'on sait lire.".into()))?;
                let Some(s) = t.sort(&o.sort) else { return erreur("Ce parchemin ne contient aucun sort que l'on puisse apprendre.") };
                let p = &mut self.groupe[qui];
                if !p.peut_apprendre(s) {
                    return erreur(format!("{} ne peut pas apprendre « {} » : il faut une magie de niveau {}, et ne pas déjà connaître ce sort.", p.nom, s.nom, s.niveau));
                }
                p.sorts.push(s.id.clone());
                p.sorts_en_plus += 1;
                let texte = format!("{} recopie le sort « {} » dans sa mémoire. L'encre pâlit, et le parchemin tombe en poussière.", p.nom, s.nom);
                self.oter(objet);
                self.passer(120);
                self.informer(texte);
            }
            GesteMagie::Verser { personnage: qui, objet } => {
                self.au_calme()?;
                present(self, qui)?;
                let energie = self.groupe[qui].energie;
                let o = self.trouve_mut(objet).filter(|o| o.recharge == Recharge::Magicien && !o.plein()).ok_or_else(|| Erreur::Regle("Cet objet ne se recharge pas ainsi.".into()))?;
                let verse = if o.reserve_max > 0 {
                    let n = energie.min(o.reserve_max - o.reserve);
                    o.reserve += n;
                    n
                } else {
                    let n = (energie / PAR_USAGE).min(o.usages_max - o.usages);
                    o.usages += n;
                    n * PAR_USAGE
                };
                if verse == 0 {
                    return erreur("Pas assez d'énergie pour cela.");
                }
                let nom = o.nom_vu().to_string();
                let p = &mut self.groupe[qui];
                p.energie -= verse;
                let texte = format!("{} verse {verse} points d'énergie dans cet objet : {nom}.", p.nom);
                self.informer(texte);
            }
            GesteMagie::Jeter { objet } => {
                self.au_calme()?;
                let Some(o) = self.oter(objet) else { return erreur("Cet objet n'est plus là.") };
                self.informer(format!("Le groupe laisse cet objet derrière lui : {}.", o.nom_vu()));
            }
            GesteMagie::Nommer { objet, nom, description } => {
                let Some(o) = self.trouve_mut(objet).filter(|o| o.connu) else { return erreur("Il faut d'abord savoir ce qu'est cet objet.") };
                if nom.trim().is_empty() {
                    return erreur("Il lui faut un nom.");
                }
                (o.nom, o.description) = (nom, description);
                o.borner();
            }
            GesteMagie::Acheter { numero } => {
                let Some((k, mut o)) = self.etal().into_iter().find(|x| x.0 == numero) else { return erreur("Cet objet n'est plus à vendre.") };
                if self.or < o.prix || self.sac.len() >= SAC_MAX {
                    return erreur("Le groupe ne peut pas l'acheter.");
                }
                self.or -= o.prix;
                self.achats_magiques.push(format!("{}-{k}", self.cle_de_l_etal()));
                let texte = format!("Achat : {}, pour {} {}.", o.nom, o.prix, t.monnaie);
                o.etudie = None;
                self.ajouter_au_sac(o);
                self.informer(texte);
            }
            GesteMagie::Vendre { objet } => {
                let Some(o) = self.trouve(objet).filter(|_| self.chez_l_enchanteur()) else { return erreur("Personne n'achète cela ici.") };
                let gain = prix_de_vente(o);
                let nom = o.nom_vu().to_string();
                self.oter(objet);
                self.or += gain;
                self.informer(format!("Vendu : {nom}, pour {gain} {}.", t.monnaie));
            }
            GesteMagie::Expertiser { objet } => {
                let Some(o) = self.trouve(objet).filter(|o| self.chez_l_enchanteur() && !o.connu) else { return erreur("Il n'y a rien à expertiser.") };
                let prix = self.prix(prix_expertise(o));
                if self.or < prix {
                    return erreur(format!("L'enchanteur demande {prix} {}.", t.monnaie));
                }
                self.or -= prix;
                self.informer(format!("L'enchanteur examine l'objet à la loupe, pour {prix} {}.", t.monnaie));
                self.reconnaitre(objet);
            }
            GesteMagie::Recharger { objet } => {
                let Some(o) = self.trouve(objet).filter(|o| self.chez_l_enchanteur() && rechargeable_ici(o)) else { return erreur("Cet objet ne se recharge pas ici.") };
                let prix = self.prix(prix_recharge(o));
                if self.or < prix {
                    return erreur(format!("L'enchanteur demande {prix} {}.", t.monnaie));
                }
                self.or -= prix;
                let o = self.trouve_mut(objet).unwrap();
                o.recharger(100);
                let texte = format!("L'enchanteur recharge cet objet, pour {prix} {} : {}.", t.monnaie, o.nom_vu());
                self.informer(texte);
            }
            _ => unreachable!("traité avec les sorts"),
        }
        Ok(())
    }

    /// Ce que fait cet objet quand ce personnage s'en sert maintenant.
    fn usage(&self, qui: usize, o: &ObjetMagique, t: &Theme) -> Resultat<(Sort, Source)> {
        let Some(mut s) = o.sort_lance(t) else { return erreur("Cet objet agit tout seul, quand on le porte.") };
        if !o.pret(s.cout()) {
            return erreur("Cet objet est vide.");
        }
        let porte = self.groupe[qui].porte.iter().any(|x| x.n == o.n);
        if !porte && self.combat.is_some() && !matches!(o.genre, GenreObjet::Fiole | GenreObjet::Parchemin) {
            return erreur("En plein combat, il faudrait le porter.");
        }
        let source = if o.genre == GenreObjet::Parchemin { Source::Parchemin } else { Source::Objet };
        s.nom = o.nom.clone();
        Ok((s, source))
    }

    pub(crate) fn vue_objets(&self, t: &Theme, agissants: &[usize]) -> Value {
        let ville = self.chez_l_enchanteur();
        let calme = self.au_calme().is_ok();
        let vu = |o: &ObjetMagique, porteur: Option<usize>| {
            let qui: Vec<usize> = agissants.iter().copied().filter(|q| porteur.is_none_or(|p| p == *q)).collect();
            // Qui peut s'en servir maintenant, et sur qui. Un objet inconnu s'essaie sans savoir.
            let usages: Vec<Value> = qui
                .iter()
                .filter_map(|q| {
                    let (s, source) = self.usage(*q, o, t).ok()?;
                    let v = match self.visees(*q, &s, source) {
                        Ok(v) if o.connu => v,
                        _ if !o.connu => vec![],
                        _ => return None,
                    };
                    Some(json!({ "personnage": q, "nom": self.groupe[*q].nom, "cibles": v }))
                })
                .collect();
            let savants: Vec<Value> = if calme && !o.connu && o.etudie != Some(self.jour()) {
                let m = 10 - 10 * (i32::from(o.rang) - 1) + regle(R::BonusActions) + self.elan();
                let mut v: Vec<(i32, usize)> = agissants.iter().map(|q| (self.groupe[*q].chance(Competence::Savoir, m), *q)).collect();
                v.sort_by_key(|x| -x.0);
                v.into_iter().map(|(c, q)| json!({ "personnage": q, "nom": self.groupe[q].nom, "chance": c })).collect()
            } else {
                vec![]
            };
            let gens = |f: &dyn Fn(usize) -> bool| -> Vec<Value> { if calme { agissants.iter().filter(|q| f(**q)).map(|q| json!({ "personnage": q, "nom": self.groupe[*q].nom })).collect() } else { vec![] } };
            let ecrit = if o.connu && o.genre == GenreObjet::Parchemin { t.sort(&o.sort) } else { None };
            json!({
                "n": o.n, "nom": o.nom_vu(), "genre": o.genre, "sorte": o.genre.nom(), "connu": o.connu, "description": if o.connu { o.description.as_str() } else { "" }, "effet": o.en_mots(t),
                "base": t.arme(&o.base).map(|a| format!("{}, dé {}", a.nom, a.de)).or_else(|| t.armure(&o.base).map(|a| format!("{}, protection {}", a.nom, a.protection))),
                "usages": o.usages, "usages_max": o.usages_max, "reserve": o.reserve, "reserve_max": o.reserve_max,
                "porteur": porteur, "se_porte": o.genre.se_porte(), "usages_possibles": usages, "savants": savants,
                "eleves": gens(&|q| ecrit.is_some_and(|s| self.groupe[q].peut_apprendre(s))),
                "verseurs": gens(&|q| o.recharge == Recharge::Magicien && !o.plein() && self.groupe[q].energie >= if o.reserve_max > 0 { 1 } else { PAR_USAGE }),
                "vente": ville.then(|| prix_de_vente(o)),
                "expertise": (ville && !o.connu).then(|| self.prix(prix_expertise(o))),
                "recharge_prix": (ville && rechargeable_ici(o)).then(|| self.prix(prix_recharge(o))),
            })
        };
        json!({
            "sac": self.sac.iter().map(|o| vu(o, None)).collect::<Vec<_>>(),
            "portes": self.groupe.iter().enumerate().filter(|(_, p)| p.vivant()).flat_map(|(i, p)| p.porte.iter().map(move |o| (i, o))).map(|(i, o)| vu(o, Some(i))).collect::<Vec<_>>(),
            "enchanteur": ville,
            "etal": self.etal().into_iter().map(|(k, o)| json!({ "numero": k, "nom": o.nom, "sorte": o.genre.nom(), "genre": o.genre, "description": o.description, "effet": o.en_mots(t), "prix": o.prix })).collect::<Vec<_>>(),
        })
    }
}

fn prix_de_vente(o: &ObjetMagique) -> i32 {
    // Vendu sans savoir ce que c'est, on n'en tire presque rien.
    (o.prix / if o.connu { 2 } else { 6 }).max(1)
}
fn prix_expertise(o: &ObjetMagique) -> i32 {
    10 + 5 * i32::from(o.rang)
}
fn prix_recharge(o: &ObjetMagique) -> i32 {
    3 * (o.reserve_max - o.reserve) + 10 * (o.usages_max - o.usages)
}
fn rechargeable_ici(o: &ObjetMagique) -> bool {
    matches!(o.recharge, Recharge::Enchanteur | Recharge::Magicien) && !o.plein()
}
