//! `launcher.json`, publié sur le site : adresse, versions, profils et actualités.
use crate::{
    env::Env,
    erreur::{Erreur, Resultat},
    fichiers, telechargement,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FORMAT: u32 = 1;
/// Copie embarquée : le launcher s'ouvre même au tout premier démarrage sans réseau.
const SECOURS: &str = include_str!("../../launcher-secours.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub format: u32,
    pub serveur: Serveur,
    #[serde(default)]
    pub discord: String,
    pub versions: Versions,
    pub profils: Vec<Profil>,
    #[serde(default)]
    pub launcher: Publication,
    #[serde(default)]
    pub actualites: Vec<Actualite>,
    #[serde(default)]
    pub mods: Vec<Changement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Serveur {
    pub nom: String,
    #[serde(default)]
    pub adresse: String,
    /// Empreinte du certificat AutoModpack. Publique par nature.
    #[serde(default)]
    pub empreinte: String,
    /// Identifiant du pack AutoModpack (7 caractères). Vide : le joueur coche lui-même.
    #[serde(default)]
    pub pack: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Versions {
    pub minecraft: String,
    pub neoforge: String,
    /// Facultatif. Vide : l'empreinte est lue sur le dépôt officiel de NeoForge.
    #[serde(default)]
    pub neoforge_sha256: String,
    pub automodpack: String,
    pub automodpack_sha512: String,
    #[serde(default = "espace")]
    pub espace_disque_mo: u64,
}
fn espace() -> u64 {
    3000
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profil {
    pub id: String,
    pub nom: String,
    pub usage: String,
    pub texte: String,
    /// Mémoire conseillée, en Go.
    pub memoire: u32,
    /// Mémoire du PC à partir de laquelle ce profil est conseillé, en Go.
    pub conseille_des: u32,
    /// Groupes AutoModpack à cocher.
    pub groupes: Vec<String>,
    /// Lignes montrées au joueur : ce qu'il doit voir coché ou décoché.
    #[serde(default)]
    pub a_verifier: Vec<String>,
    pub options: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Publication {
    #[serde(default)]
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Actualite {
    pub date: String,
    pub titre: String,
    pub texte: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Changement {
    pub date: String,
    #[serde(default)]
    pub ajoutes: Vec<String>,
    #[serde(default)]
    pub modifies: Vec<String>,
    #[serde(default)]
    pub retires: Vec<String>,
}

fn sure(s: &str, plus: &str) -> bool {
    !s.is_empty() && s.len() < 80 && !s.contains("..") && s.chars().all(|c| c.is_ascii_alphanumeric() || plus.contains(c))
}
fn hexa(s: &str, n: usize) -> bool {
    s.len() == n && s.chars().all(|c| c.is_ascii_hexdigit())
}

impl Config {
    /// Refuse tout ce qui pourrait finir dans un chemin, une adresse ou un argument sans être attendu.
    pub fn lire(texte: &str) -> Result<Self, String> {
        let c: Self = serde_json::from_str(texte.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let v = &c.versions;
        let controles = [
            (c.format == FORMAT, "format inconnu"),
            (sure(&v.minecraft, "."), "versions.minecraft"),
            (sure(&v.neoforge, ".-"), "versions.neoforge"),
            (sure(&v.automodpack, ".-+"), "versions.automodpack"),
            (hexa(&v.automodpack_sha512, 128), "versions.automodpackSha512 : 128 caractères attendus"),
            (v.neoforge_sha256.is_empty() || hexa(&v.neoforge_sha256, 64), "versions.neoforgeSha256 : 64 caractères attendus"),
            (c.serveur.adresse.is_empty() || crate::serveur::decouper(&c.serveur.adresse).is_some(), "serveur.adresse"),
            (c.serveur.empreinte.is_empty() || hexa(&c.serveur.empreinte, 64), "serveur.empreinte : 64 caractères attendus"),
            (
                c.serveur.pack.is_empty() || (c.serveur.pack.len() == 7 && c.serveur.pack.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())),
                "serveur.pack : 7 lettres minuscules ou chiffres",
            ),
            (!c.serveur.nom.trim().is_empty(), "serveur.nom"),
            (
                c.discord.is_empty() || ["https://discord.gg/", "https://discord.com/invite/"].iter().any(|p| c.discord.strip_prefix(p).is_some_and(|r| sure(r, "-_"))),
                "discord : lien d'invitation attendu",
            ),
            (!c.profils.is_empty(), "profils"),
            (
                c.profils.iter().all(|p| {
                    sure(&p.id, "-") && (2..=32).contains(&p.memoire) && p.groupes.iter().all(|g| sure(g, "-_")) && p.options.iter().all(|(k, v)| {
                        sure(k, "._") && (v.is_boolean() || v.is_number() || v.as_str().is_some_and(|s| sure(s, "._")))
                    })
                }),
                "profils",
            ),
        ];
        match controles.iter().find(|(ok, _)| !ok) {
            Some((_, quoi)) => Err(format!("launcher.json : {quoi}")),
            None => Ok(c),
        }
    }

    pub fn profil(&self, id: &str) -> &Profil {
        self.profils.iter().find(|p| p.id == id).or_else(|| self.profils.iter().find(|p| p.id == "normal")).unwrap_or(&self.profils[0])
    }

    /// Profil conseillé selon la mémoire du PC. Un conseil, jamais une obligation.
    pub fn conseil(&self, memoire_pc: u32) -> &str {
        let ok = self.profils.iter().filter(|p| p.conseille_des <= memoire_pc).max_by_key(|p| p.conseille_des);
        &ok.or_else(|| self.profils.iter().min_by_key(|p| p.conseille_des)).unwrap().id
    }
}

fn cache(env: &Env) -> std::path::PathBuf {
    env.donnees.join("cache").join("launcher.json")
}

/// Dernière version connue, sans réseau.
pub fn locale(env: &Env) -> Config {
    std::fs::read_to_string(cache(env))
        .ok()
        .and_then(|t| Config::lire(&t).ok())
        .unwrap_or_else(|| Config::lire(SECOURS).expect("launcher-secours.json valide"))
}

/// Version du site. En cas d'échec, l'appelant garde la version locale.
pub fn distante(env: &Env) -> Resultat<Config> {
    let texte = telechargement::texte(&env.urls.config, "les informations du serveur")?;
    let c = Config::lire(&texte).map_err(|e| {
        Erreur::new(
            "config",
            "Informations illisibles.",
            "Le fichier publié sur le site contient une erreur.",
            "Préviens un admin. Le launcher garde les dernières informations valables.",
        )
        .detail(e)
    })?;
    fichiers::ecrire(&cache(env), texte.as_bytes())?;
    Ok(c)
}
