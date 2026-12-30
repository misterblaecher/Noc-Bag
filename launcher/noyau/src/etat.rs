//! Ce que le launcher a fait, et ce qu'il a écrit : la base pour reprendre, réparer et respecter les choix du joueur.
use crate::{env::Env, erreur::Resultat, fichiers};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Etat {
    pub profil: String,
    /// Mémoire choisie à la main. Vide : celle du profil.
    pub memoire: Option<u32>,
    pub dossier: Option<PathBuf>,
    /// Dernière installation menée au bout.
    pub installe: Option<Installe>,
    /// Dernières valeurs écrites par le launcher. Une valeur différente dans le jeu vient donc du joueur.
    pub ecrit: Ecrit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Installe {
    pub neoforge: String,
    pub automodpack: String,
    pub adresse: String,
    pub empreinte: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ecrit {
    pub options: BTreeMap<String, String>,
    pub memoire: Option<u32>,
    pub groupes: Option<Vec<String>>,
    pub adresse: String,
    /// Couple adresse + empreinte déjà confié à AutoModpack.
    pub confiance: String,
    pub automodpack: String,
    /// Version de NeoForge que le launcher a ajoutée lui-même à `.minecraft`.
    pub neoforge: Vec<String>,
}

impl Default for Etat {
    fn default() -> Self {
        Self { profil: "normal".into(), memoire: None, dossier: None, installe: None, ecrit: Ecrit::default() }
    }
}

impl Etat {
    fn chemin(env: &Env) -> PathBuf {
        env.donnees.join("etat.json")
    }
    pub fn lire(env: &Env) -> Self {
        let f = Self::chemin(env);
        match std::fs::read(&f) {
            Err(_) => Self::default(),
            Ok(t) => serde_json::from_slice(&t).unwrap_or_else(|e| {
                fichiers::noter(&env.donnees, &format!("etat.json illisible, mis de côté : {e}"));
                let _ = std::fs::rename(&f, f.with_extension("illisible.json"));
                Self::default()
            }),
        }
    }
    pub fn enregistrer(&self, env: &Env) -> Resultat<()> {
        fichiers::ecrire(&Self::chemin(env), &serde_json::to_vec_pretty(self).unwrap())
    }
    pub fn jeu(&self, env: &Env) -> PathBuf {
        self.dossier.clone().unwrap_or_else(|| env.jeu_defaut.clone())
    }
}
