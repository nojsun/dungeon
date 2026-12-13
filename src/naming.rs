//! Renaming: the family (dynasty) name, and names for weapons and armour that stay with the
//! piece as it is inherited, looted from the dead, or carried by a Hollowed ancestor.

use crate::data::*;
use crate::game::{Game, Overlay};
use crate::tr;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RenameTarget {
    Family,
    Weapon,
    Armor,
    Pack(usize),
}

pub const NAME_MAX: usize = 18;

const FIRST: [&str; 16] = ["Grim", "Ember", "Frost", "Widow", "Oath", "Dusk", "Raven", "Thorn", "Ash", "Storm", "Bone", "Wolf", "Gloam", "Iron", "Hollow", "Briar"];
const SECOND: [&str; 12] = ["fang", "bite", "song", "maker", "keeper", "brand", "edge", "thorn", "ward", "mourn", "hide", "wake"];

/// Keep letters (accents too), spaces, hyphens and apostrophes; squeeze spaces; cap the length.
pub fn clean(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_alphabetic() || c == '-' || c == '\'' {
            out.push(c);
        } else if c.is_whitespace() && !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
        if out.chars().count() >= NAME_MAX {
            break;
        }
    }
    out.trim().to_string()
}

impl Game {
    fn target_item(&mut self, t: RenameTarget) -> Option<&mut Item> {
        let h = self.hero.as_mut()?;
        match t {
            RenameTarget::Weapon => h.weapon.as_mut(),
            RenameTarget::Armor => h.armor.as_mut(),
            RenameTarget::Pack(i) => h.pack.get_mut(i),
            RenameTarget::Family => None,
        }
    }

    pub fn open_rename(&mut self, t: RenameTarget) {
        self.rename_text = match t {
            RenameTarget::Family => self.world.family.clone(),
            _ => self.target_item(t).and_then(|it| it.nickname()).unwrap_or_default(),
        };
        self.rename = Some(t);
        self.overlay = Overlay::Rename;
    }

    /// Title and hint for the rename page.
    pub fn rename_prompt(&self) -> (String, String) {
        match self.rename {
            Some(RenameTarget::Family) => (
                tr!("Rename the dynasty", "Renombrar la dinastía"),
                tr!(
                    "The living take the new name; the dead keep the one they died with. Your descendants will carry it.",
                    "Los vivos toman el nuevo nombre; los muertos conservan el suyo. Tus descendientes lo llevarán."
                ),
            ),
            Some(t) => {
                let base = self.hero.as_ref().and_then(|h| match t {
                    RenameTarget::Weapon => h.weapon,
                    RenameTarget::Armor => h.armor,
                    RenameTarget::Pack(i) => h.pack.get(i).copied(),
                    RenameTarget::Family => None,
                });
                let what = base.map(|b| b.def().name.t().to_string()).unwrap_or_default();
                (
                    tr!("Name your {}", "Nombra tu {}", what),
                    tr!(
                        "A named piece keeps its name when it is inherited or found on the dead. Leave it empty to remove the name.",
                        "Una pieza con nombre lo conserva al heredarse o encontrarse entre los muertos. Déjalo vacío para quitarlo."
                    ),
                )
            }
            None => (String::new(), String::new()),
        }
    }

    pub fn rename_random(&mut self) {
        self.rename_text = match self.rename {
            Some(RenameTarget::Family) => {
                let cur = self.world.family.clone();
                let mut n = self.rng.pick(&FAMILY).to_string();
                if n == cur {
                    n = self.rng.pick(&FAMILY).to_string();
                }
                n
            }
            _ => format!("{}{}", self.rng.pick(&FIRST), self.rng.pick(&SECOND)),
        };
    }

    /// Apply the typed name. Returns false (with a notice) if it is not acceptable.
    pub fn rename_commit(&mut self) -> bool {
        let Some(t) = self.rename else { return false };
        let name = clean(&self.rename_text);
        match t {
            RenameTarget::Family => {
                if name.chars().count() < 2 {
                    self.notice = tr!("A family name needs at least two letters.", "Un apellido necesita al menos dos letras.");
                    return false;
                }
                let old = std::mem::replace(&mut self.world.family, name.clone());
                if old != name {
                    if let Some(h) = self.hero.as_mut() {
                        if let Some(first) = h.name.strip_suffix(&format!(" {old}")) {
                            h.name = format!("{first} {name}");
                        }
                    }
                    let gen = self.world.generation;
                    self.world.log(crate::i18n::both(
                        format!("Gen {gen}: the {old} line takes the name {name}."),
                        format!("Gen {gen}: el linaje {old} toma el nombre {name}."),
                    ));
                }
                self.notice = tr!("You are now the {} family.", "Ahora sois la familia {}.", name);
            }
            _ => {
                let mut nick = 0u16;
                let reuse = match self.target_item(t) {
                    Some(it) => (it.nick > 0).then_some(it.nick),
                    None => return false,
                };
                if !name.is_empty() {
                    nick = match reuse {
                        Some(k) if (k as usize) <= self.world.nicknames.len() => {
                            self.world.nicknames[k as usize - 1] = name.clone();
                            k
                        }
                        _ => {
                            self.world.nicknames.push(name.clone());
                            self.world.nicknames.len() as u16
                        }
                    };
                }
                set_nicknames(&self.world.nicknames);
                let it = self.target_item(t).unwrap();
                it.nick = nick;
                let base = it.def().name.t().to_string();
                self.notice = if name.is_empty() {
                    tr!("Your {} has no name again.", "Tu {} vuelve a no tener nombre.", base)
                } else {
                    tr!("Your {} is now called {}.", "Tu {} ahora se llama {}.", base, name)
                };
            }
        }
        self.rename = None;
        self.overlay = match t {
            RenameTarget::Family => Overlay::Estate,
            _ => Overlay::Pack,
        };
        self.save();
        true
    }

    pub fn rename_cancel(&mut self) {
        let back = match self.rename {
            Some(RenameTarget::Family) => Overlay::Estate,
            _ => Overlay::Pack,
        };
        self.rename = None;
        self.overlay = back;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning_names() {
        assert_eq!(clean("  Zoë   von  Glut!! "), "Zoë von Glut");
        assert_eq!(clean("abcdefghijklmnopqrstuvwxyz").chars().count(), NAME_MAX);
        assert_eq!(clean("<script>"), "script");
    }
}
