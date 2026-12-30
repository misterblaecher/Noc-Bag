//! Une erreur dit toujours ce qui s'est passé et quoi faire. Le détail technique va dans le journal.
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Erreur {
    /// Identifiant stable, pour les tests et le journal. Jamais montré seul au joueur.
    pub code: &'static str,
    pub titre: String,
    pub quoi: String,
    pub action: String,
    /// Bouton d'aide facultatif, en plus de « Réessayer ».
    pub aide: Option<&'static str>,
    #[serde(skip)]
    pub detail: String,
}

pub type Resultat<T> = Result<T, Erreur>;

impl Erreur {
    pub fn new(code: &'static str, titre: &str, quoi: impl Into<String>, action: impl Into<String>) -> Self {
        Self { code, titre: titre.into(), quoi: quoi.into(), action: action.into(), aide: None, detail: String::new() }
    }
    pub fn aide(mut self, cible: &'static str) -> Self {
        self.aide = Some(cible);
        self
    }
    pub fn detail(mut self, d: impl std::fmt::Display) -> Self {
        self.detail = d.to_string();
        self
    }

    pub fn reseau(quoi: &str, d: impl std::fmt::Display) -> Self {
        Self::new(
            "reseau",
            "Connexion coupée.",
            format!("Impossible de télécharger {quoi}."),
            "Vérifie ta connexion Internet, puis réessaie. Ce qui est déjà téléchargé est gardé.",
        )
        .detail(d)
    }
    pub fn empreinte(quoi: &str, d: impl std::fmt::Display) -> Self {
        Self::new(
            "empreinte",
            "Fichier refusé.",
            format!("Le fichier reçu pour {quoi} n’est pas celui attendu. Il a été supprimé."),
            "Réessaie. Si le problème revient, préviens un admin : le fichier publié a peut-être changé.",
        )
        .detail(d)
    }
    pub fn disque(chemin: &std::path::Path, e: std::io::Error) -> Self {
        let plein = e.kind() == std::io::ErrorKind::StorageFull;
        let verrou = matches!(e.raw_os_error(), Some(32) | Some(33)) && cfg!(windows);
        let (titre, quoi, action) = if plein {
            ("Disque plein.", "Il n’y a plus de place pour écrire les fichiers.".to_string(), "Libère de l’espace, puis réessaie.")
        } else if verrou {
            ("Fichier occupé.", format!("Un autre programme utilise « {} ».", nom(chemin)), "Ferme Minecraft et son launcher, puis réessaie.")
        } else {
            ("Écriture impossible.", format!("Windows refuse l’accès à « {} ».", nom(chemin)), "Ferme Minecraft, vérifie ton antivirus, puis réessaie.")
        };
        Self::new("disque", titre, quoi, action).aide("journaux").detail(format!("{} : {e}", chemin.display()))
    }
}

fn nom(c: &std::path::Path) -> String {
    c.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| c.display().to_string())
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {} {} ({})", self.code, self.titre, self.quoi, self.detail)
    }
}
