//! Les étapes du bouton principal. Chacune vérifie d'abord si elle est déjà faite : relancer ne casse rien.
use crate::{
    automodpack,
    config::Config,
    env::{Env, Officiel},
    erreur::{Erreur, Resultat},
    etat::{Etat, Installe},
    fichiers, java, nbt, neoforge, officiel, options, profils,
};
use serde::Serialize;
use std::path::{Path, PathBuf};

const MARQUE: &str = ".nocbag";
/// Gardés à la désinstallation, sauf demande contraire : ce que le joueur a créé.
const SOUVENIRS: [&str; 3] = ["saves", "screenshots", "schematics"];

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Situation {
    Installer,
    MettreAJour,
    Jouer,
}

#[derive(Debug, Clone, Serialize)]
pub struct Avancement {
    pub numero: u8,
    pub total: u8,
    pub etape: &'static str,
    /// Avancement global, de 0 à 1.
    pub valeur: f64,
}

/// Choix du joueur que le launcher a laissés tels quels.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Gardes {
    pub options: Vec<String>,
    pub memoire: Option<u32>,
    pub groupes: bool,
}

// Texte affiché, et part de l'étape dans l'avancement global.
const ETAPES: [(&str, f64); 7] = [
    ("Vérification du PC", 0.03),
    ("Création du dossier de jeu", 0.02),
    ("Installation de NeoForge", 0.70),
    ("Téléchargement d’AutoModpack", 0.15),
    ("Écriture des réglages du profil", 0.04),
    ("Ajout du serveur à ta liste", 0.03),
    ("Ouverture du launcher officiel", 0.03),
];

struct Suivi<'a> {
    dire: &'a mut dyn FnMut(Avancement),
}
impl Suivi<'_> {
    fn a(&mut self, i: usize, part: f64) {
        self.avec(i, part, ETAPES[i].0);
    }
    fn avec(&mut self, i: usize, part: f64, etape: &'static str) {
        let avant: f64 = ETAPES[..i].iter().map(|e| e.1).sum();
        (self.dire)(Avancement { numero: i as u8 + 1, total: 7, etape, valeur: (avant + ETAPES[i].1 * part.clamp(0.0, 1.0)).min(1.0) });
    }
}

fn voulu(c: &Config) -> Installe {
    Installe {
        neoforge: c.versions.neoforge.clone(),
        automodpack: c.versions.automodpack.clone(),
        adresse: c.serveur.adresse.clone(),
        empreinte: c.serveur.empreinte.clone(),
    }
}

pub fn memoire(e: &Etat, c: &Config) -> u32 {
    e.memoire.unwrap_or(c.profil(&e.profil).memoire)
}

pub fn situation(env: &Env, e: &Etat, c: &Config) -> Situation {
    let Some(i) = &e.installe else { return Situation::Installer };
    if !e.jeu(env).is_dir() || !profils::present(env) || !neoforge::en_place(env, &i.neoforge, false) {
        return Situation::Installer;
    }
    // Adresse retirée du site : le serveur est fermé, il n'y a rien à mettre à jour chez le joueur.
    let mut v = voulu(c);
    if v.adresse.is_empty() {
        v.adresse = i.adresse.clone();
    }
    if *i != v {
        return Situation::MettreAJour;
    }
    if automodpack::en_place(&e.jeu(env), &c.versions, &e.ecrit) { Situation::Jouer } else { Situation::Installer }
}

fn preparer_dossier(jeu: &Path) -> Resultat<()> {
    let neuf = std::fs::read_dir(jeu).map_or(true, |mut d| d.next().is_none());
    fichiers::creer(jeu)?;
    if neuf {
        fichiers::ecrire(&jeu.join(MARQUE), "Dossier créé par le launcher Noc-Bag.\n".as_bytes())?;
    }
    Ok(())
}

/// Réglages, groupes, confiance, liste des serveurs et profil officiel.
fn regler(env: &Env, e: &mut Etat, c: &Config, icone: &str, s: &mut Suivi) -> Resultat<Gardes> {
    let jeu = e.jeu(env);
    let p = c.profil(&e.profil).clone();
    s.a(4, 0.0);
    let mut g = Gardes { options: options::appliquer(&jeu, &p.options, &mut e.ecrit.options)?, ..Default::default() };
    g.groupes = automodpack::choisir_groupes(&jeu, &c.serveur.pack, &p.groupes, &mut e.ecrit)?;
    e.enregistrer(env)?;
    s.a(4, 0.6);
    let v = profils::Voulu { version: neoforge::version(&c.versions.neoforge), jeu: &jeu, memoire: memoire(e, c), icone: icone.into() };
    g.memoire = profils::inscrire(env, &v, &mut e.ecrit.memoire)?;
    e.enregistrer(env)?;
    s.a(5, 0.0);
    if !c.serveur.adresse.is_empty() {
        nbt::inscrire(&jeu, &c.serveur.nom, &c.serveur.adresse, &e.ecrit.adresse)?;
        e.ecrit.adresse = c.serveur.adresse.clone();
        automodpack::confier(&jeu, c, &mut e.ecrit)?;
    }
    e.enregistrer(env)?;
    s.a(5, 1.0);
    Ok(g)
}

fn go(octets: u64) -> String {
    format!("{:.1}", octets as f64 / 1e9).replace('.', ",")
}

pub type Ouvrir<'a> = &'a dyn Fn(&Officiel) -> Resultat<()>;

/// Bouton INSTALLER, METTRE À JOUR et « Réparer » (`complet`).
pub fn installer(env: &Env, e: &mut Etat, c: &Config, icone: &str, complet: bool, ouvrir: Ouvrir, dire: &mut dyn FnMut(Avancement)) -> Resultat<Gardes> {
    let mut s = Suivi { dire };
    let jeu = e.jeu(env);
    let v = &c.versions;

    s.a(0, 0.0);
    let off = officiel::trouver(env)?;
    profils::exiger(env)?;
    officiel::exiger_ferme(&jeu)?;
    let neoforge_ok = neoforge::en_place(env, &v.neoforge, complet);
    let besoin = if neoforge_ok && e.installe.is_some() { 300 } else { v.espace_disque_mo } * 1_000_000;
    for d in [&jeu, &env.minecraft, &env.donnees] {
        if let Some(libre) = fichiers::espace_libre(d).filter(|l| *l < besoin) {
            return Err(Erreur::new(
                "espace",
                "Pas assez de place.",
                format!("Il faut {} Go libres, il en reste {}.", go(besoin), go(libre)),
                "Libère de l’espace sur ce disque, ou choisis un autre dossier dans Réglages. Puis réessaie.",
            )
            .detail(d.display()));
        }
    }
    s.a(0, 1.0);

    s.a(1, 0.0);
    preparer_dossier(&jeu)?;
    s.a(1, 1.0);

    if !neoforge_ok {
        let java = match java::trouver(env) {
            Some(j) => j,
            None => {
                s.avec(2, 0.0, "Téléchargement de Java 21");
                java::obtenir(env, &mut |x| s.avec(2, x * 0.2, "Téléchargement de Java 21"))?
            }
        };
        s.avec(2, 0.2, "Téléchargement de NeoForge");
        let jar = neoforge::installateur(env, v, &mut |x| s.avec(2, 0.2 + x * 0.05, "Téléchargement de NeoForge"))?;
        let ajoute = !env.minecraft.join("versions").join(neoforge::version(&v.neoforge)).exists();
        neoforge::installer(env, &v.neoforge, &java, &jar, &mut |x| s.a(2, 0.25 + x * 0.75))?;
        if ajoute && !e.ecrit.neoforge.contains(&v.neoforge) {
            e.ecrit.neoforge.push(v.neoforge.clone());
        }
        e.enregistrer(env)?;
    }
    s.a(2, 1.0);

    if complet {
        e.ecrit.confiance.clear();
    }
    s.a(3, 0.0);
    automodpack::installer(env, &jeu, v, &mut e.ecrit, &mut |x| s.a(3, x))?;
    e.enregistrer(env)?;
    s.a(3, 1.0);

    let g = regler(env, e, c, icone, &mut s)?;
    e.installe = Some(voulu(c));
    e.enregistrer(env)?;
    if !complet {
        s.a(6, 0.0);
        ouvrir(&off)?;
    }
    s.a(6, 1.0);
    Ok(g)
}

/// Bouton JOUER : réapplique le profil choisi, puis ouvre le launcher officiel.
pub fn jouer(env: &Env, e: &mut Etat, c: &Config, icone: &str, ouvrir: Ouvrir) -> Resultat<Gardes> {
    let off = officiel::trouver(env)?;
    officiel::exiger_ferme(&e.jeu(env))?;
    let g = regler(env, e, c, icone, &mut Suivi { dire: &mut |_| {} })?;
    ouvrir(&off)?;
    Ok(g)
}

/// Traduit le dossier choisi par le joueur en dossier de jeu sûr.
pub fn dossier_choisi(env: &Env, choisi: &Path) -> Resultat<PathBuf> {
    if choisi.starts_with(&env.minecraft) || choisi.starts_with(&env.donnees) {
        return Err(Erreur::new(
            "dossier",
            "Dossier refusé.",
            "Ce dossier appartient déjà à Minecraft ou au launcher.",
            "Choisis un dossier ailleurs, par exemple sur un autre disque.",
        ));
    }
    let vide = std::fs::read_dir(choisi).map_or(true, |mut d| d.next().is_none());
    let jeu = if vide || choisi.join(MARQUE).is_file() { choisi.to_path_buf() } else { choisi.join("Noc-Bag") };
    preparer_dossier(&jeu)?;
    let essai = jeu.join(".essai");
    fichiers::ecrire(&essai, b"")?;
    let _ = std::fs::remove_file(essai);
    Ok(jeu)
}

/// Retire ce que le launcher a ajouté. Renvoie vrai si des fichiers du joueur restent dans le dossier de jeu.
pub fn desinstaller(env: &Env, e: &mut Etat, tout: bool) -> Resultat<bool> {
    let jeu = e.jeu(env);
    officiel::exiger_ferme(&jeu)?;
    profils::retirer(env)?;
    for v in std::mem::take(&mut e.ecrit.neoforge) {
        if !profils::version_utilisee(env, &neoforge::version(&v)) {
            neoforge::retirer(env, &v)?;
        }
    }
    let supprimer = |p: &Path| if p.is_dir() && !p.is_symlink() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }.map_err(|x| Erreur::disque(p, x));
    // Sans notre marque, le dossier existait avant nous : on n'y supprime rien.
    if jeu.join(MARQUE).is_file() {
        for f in std::fs::read_dir(&jeu).map_err(|x| Erreur::disque(&jeu, x))?.flatten() {
            let nom = f.file_name();
            if nom == MARQUE || (!tout && SOUVENIRS.iter().any(|s| nom == *s)) {
                continue;
            }
            supprimer(&f.path())?;
        }
        if std::fs::read_dir(&jeu).is_ok_and(|d| d.count() == 1) {
            supprimer(&jeu)?;
        }
    }
    for d in ["java", "atelier", "telechargements", "inventaires"] {
        let d = env.donnees.join(d);
        if d.exists() {
            supprimer(&d)?;
        }
    }
    *e = Etat { profil: e.profil.clone(), ..Default::default() };
    e.enregistrer(env)?;
    Ok(jeu.exists())
}
