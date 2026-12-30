//! Lecture et écriture NBT sans perte, juste assez pour `servers.dat`.
use crate::{
    erreur::Resultat,
    fichiers,
};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    /// Types simples et tableaux : gardés octet par octet.
    Brut(u8, Vec<u8>),
    Texte(Vec<u8>),
    Liste(u8, Vec<Tag>),
    Objet(Vec<(Vec<u8>, Tag)>),
}

impl Tag {
    fn id(&self) -> u8 {
        match self {
            Self::Brut(t, _) => *t,
            Self::Texte(_) => 8,
            Self::Liste(..) => 9,
            Self::Objet(_) => 10,
        }
    }
    pub fn texte(&self) -> Option<String> {
        if let Self::Texte(t) = self { Some(String::from_utf8_lossy(t).into_owned()) } else { None }
    }
    pub fn get(&self, cle: &str) -> Option<&Tag> {
        if let Self::Objet(o) = self { o.iter().find(|(k, _)| k == cle.as_bytes()).map(|(_, v)| v) } else { None }
    }
}

struct Lecteur<'a>(&'a [u8]);
impl<'a> Lecteur<'a> {
    fn prendre(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> {
        self.prendre(1).map(|b| b[0])
    }
    fn chaine(&mut self) -> Option<Vec<u8>> {
        let n = u16::from_be_bytes(self.prendre(2)?.try_into().ok()?) as usize;
        self.prendre(n).map(<[u8]>::to_vec)
    }
    fn tag(&mut self, t: u8, profondeur: u8) -> Option<Tag> {
        if profondeur > 64 {
            return None;
        }
        Some(match t {
            1..=6 => Tag::Brut(t, self.prendre([1, 2, 4, 8, 4, 8][t as usize - 1])?.to_vec()),
            7 | 11 | 12 => {
                let tete = self.0;
                let n = i32::from_be_bytes(self.prendre(4)?.try_into().ok()?);
                let octets = usize::try_from(n).ok()?.checked_mul(match t { 7 => 1, 11 => 4, _ => 8 })?;
                self.prendre(octets)?;
                Tag::Brut(t, tete[..4 + octets].to_vec())
            }
            8 => Tag::Texte(self.chaine()?),
            9 => {
                let genre = self.u8()?;
                let n = i32::from_be_bytes(self.prendre(4)?.try_into().ok()?).max(0);
                if genre == 0 && n > 0 {
                    return None;
                }
                Tag::Liste(genre, (0..n).map(|_| self.tag(genre, profondeur + 1)).collect::<Option<_>>()?)
            }
            10 => {
                let mut o = vec![];
                loop {
                    match self.u8()? {
                        0 => break Tag::Objet(o),
                        g => {
                            let k = self.chaine()?;
                            o.push((k, self.tag(g, profondeur + 1)?));
                        }
                    }
                }
            }
            _ => return None,
        })
    }
}

fn chaine(s: &mut Vec<u8>, t: &[u8]) {
    s.extend((t.len() as u16).to_be_bytes());
    s.extend(t);
}
fn sortir(s: &mut Vec<u8>, t: &Tag) {
    match t {
        Tag::Brut(_, b) => s.extend(b),
        Tag::Texte(b) => chaine(s, b),
        Tag::Liste(g, l) => {
            s.push(*g);
            s.extend((l.len() as i32).to_be_bytes());
            l.iter().for_each(|x| sortir(s, x));
        }
        Tag::Objet(o) => {
            for (k, v) in o {
                s.push(v.id());
                chaine(s, k);
                sortir(s, v);
            }
            s.push(0);
        }
    }
}

pub fn decoder(b: &[u8]) -> Option<Tag> {
    let mut l = Lecteur(b);
    if l.u8()? != 10 {
        return None;
    }
    l.chaine()?;
    l.tag(10, 0)
}
pub fn encoder(t: &Tag) -> Vec<u8> {
    let mut s = vec![10, 0, 0];
    sortir(&mut s, t);
    s
}

/// Ajoute le serveur à la liste multijoueur, ou met à jour l'entrée que le launcher avait créée.
pub fn inscrire(jeu: &Path, nom: &str, adresse: &str, ancienne: &str) -> Resultat<()> {
    let f = jeu.join("servers.dat");
    let mut racine = if f.is_file() {
        let b = fichiers::lire(&f)?;
        match decoder(&b) {
            Some(t) => t,
            None => {
                // Illisible, le jeu l'ignorerait aussi : on garde une copie et on repart d'une liste vide.
                fichiers::ecrire(&jeu.join("servers.dat.illisible"), &b)?;
                Tag::Objet(vec![])
            }
        }
    } else {
        Tag::Objet(vec![])
    };
    let Tag::Objet(o) = &mut racine else { unreachable!() };
    if !matches!(o.iter().find(|(k, _)| k == b"servers"), Some((_, Tag::Liste(10, _)))) {
        o.retain(|(k, _)| k != b"servers");
        o.push((b"servers".to_vec(), Tag::Liste(10, vec![])));
    }
    let Some((_, Tag::Liste(_, liste))) = o.iter_mut().find(|(k, _)| k == b"servers") else { unreachable!() };
    let ip = |t: &Tag| t.get("ip").and_then(Tag::texte).unwrap_or_default();
    if liste.iter().any(|t| ip(t).eq_ignore_ascii_case(adresse)) {
        return Ok(());
    }
    match liste.iter_mut().find(|t| !ancienne.is_empty() && ip(t).eq_ignore_ascii_case(ancienne)) {
        Some(Tag::Objet(e)) => {
            for (k, v) in e.iter_mut() {
                if k == b"ip" {
                    *v = Tag::Texte(adresse.as_bytes().to_vec());
                }
            }
        }
        _ => liste.insert(
            0,
            Tag::Objet(vec![(b"name".to_vec(), Tag::Texte(nom.as_bytes().to_vec())), (b"ip".to_vec(), Tag::Texte(adresse.as_bytes().to_vec()))]),
        ),
    }
    fichiers::ecrire(&f, &encoder(&racine))
}
