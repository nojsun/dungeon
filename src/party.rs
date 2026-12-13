//! Travelling companions. Adult children come for free; cousins, uncles and aunts from the
//! village ask a wage for every descent. Companions fight beside the hero and can take blows
//! for them. The deeper realms cannot be entered without enough of them.

use crate::data::*;
use crate::game::{Game, Row, RowAct};
use crate::i18n::{both, pick};
use crate::state::{Appearance, Companion};
use crate::tr;

pub const MAX_PARTY: usize = 3;

/// Companions a realm demands before you may enter it.
pub fn party_need(biome: usize) -> usize {
    match biome {
        3 => 1,
        4 => 2,
        5 => 3,
        _ => 0,
    }
}

const KIN: [(&str, &str, &str, &str); 5] = [
    ("Cousin", "Primo", "Cousin", "Prima"),
    ("Uncle", "Tío", "Aunt", "Tía"),
    ("Nephew", "Sobrino", "Niece", "Sobrina"),
    ("Brother-in-law", "Cuñado", "Sister-in-law", "Cuñada"),
    ("Second cousin", "Primo segundo", "Second cousin", "Prima segunda"),
];

impl Game {
    pub fn party_len(&self) -> usize {
        self.hero.as_ref().map(|h| h.party.len()).unwrap_or(0)
    }

    /// Relatives in the village this generation (rolled once per generation).
    pub fn refresh_kin(&mut self) {
        if self.world.kin_gen == self.world.generation && !self.world.kin_pool.is_empty() {
            return;
        }
        self.world.kin_gen = self.world.generation;
        let fam = self.world.family.clone();
        let mut pool = vec![];
        for _ in 0..4 {
            let female = self.rng.chance(0.5);
            let ki = self.rng.range(0, KIN.len() as i32 - 1) as usize;
            let k = KIN[ki];
            let (en, es) = if female { (k.2, k.3) } else { (k.0, k.1) };
            let might = self.rng.range(3, 7);
            let max_hp = self.rng.range(10, 16);
            let wage = (4 + might * 2 + max_hp / 2) as u32;
            // uncles and aunts are older, nephews and nieces barely grown
            let age = match ki {
                1 => self.rng.range(36, 58),
                2 => self.rng.range(17, 26),
                _ => self.rng.range(18, 45),
            } as u32;
            let look = Appearance::random(&mut self.rng, female);
            pool.push(Companion { name: format!("{} {fam}", given_name(&mut self.rng, female)), kin: both(en.into(), es.into()), female, age, might, hp: max_hp, max_hp, wage, child: false, look });
        }
        self.world.kin_pool = pool;
    }

    /// The hero's children old enough (16) to come along, as companions.
    fn adult_children(&self) -> Vec<Companion> {
        let Some(h) = &self.hero else { return vec![] };
        self.world
            .children
            .iter()
            .filter_map(|c| {
                let age = h.age.saturating_sub(c.born_at);
                if age < 16 || h.party.iter().any(|p| p.child && p.name == c.name) {
                    return None;
                }
                let (en, es) = if c.female { ("Daughter", "Hija") } else { ("Son", "Hijo") };
                let bonus = match c.talent {
                    Trait::Brave | Trait::Hardy => 2,
                    Trait::Frail => -1,
                    _ => 0,
                };
                Some(Companion {
                    name: c.name.clone(),
                    kin: both(en.into(), es.into()),
                    female: c.female,
                    age,
                    might: 4 + bonus,
                    hp: 13 + bonus * 2,
                    max_hp: 13 + bonus * 2,
                    wage: 0,
                    child: true,
                    look: c.look,
                })
            })
            .collect()
    }

    /// Rows for the Party page.
    pub fn party_rows(&self) -> Vec<Row> {
        let Some(h) = &self.hero else { return vec![] };
        let mut rows = vec![];
        let full = h.party.len() >= MAX_PARTY;
        rows.push(Row::heading(tr!("With you ({}/{})", "Contigo ({}/{})", h.party.len(), MAX_PARTY)));
        if h.party.is_empty() {
            rows.push(Row {
                head: false,
                icon: None,
                label: tr!("You go down alone", "Bajas solo"),
                sub: tr!(
                    "The Rimefrost needs 1 companion, the Molten Forge 2, the Sunken Temple 3.",
                    "La Escarcha necesita 1 acompañante, la Forja 2, el Templo Hundido 3."
                ),
                buttons: vec![],
            });
        }
        for (i, c) in h.party.iter().enumerate() {
            rows.push(Row {
                head: false,
                icon: None,
                label: format!("{} ({})", c.name, pick(&c.kin)),
                sub: member_line(c),
                buttons: if h.in_dungeon { vec![] } else { vec![(tr!("Send home", "Mandar a casa"), true, RowAct::Dismiss(i))] },
            });
        }
        if h.in_dungeon {
            return rows;
        }
        let kids = self.adult_children();
        let pool: Vec<&Companion> = self.world.kin_pool.iter().filter(|k| !h.party.iter().any(|p| p.name == k.name)).collect();
        rows.push(Row::heading(tr!("Family who could come", "Familia que podría venir")));
        if kids.is_empty() && pool.is_empty() {
            rows.push(Row { head: false, icon: None, label: tr!("Nobody right now", "Nadie por ahora"), sub: String::new(), buttons: vec![] });
        }
        for (i, c) in kids.iter().enumerate() {
            rows.push(Row {
                head: false,
                icon: None,
                label: format!("{} ({}, {})", c.name, pick(&c.kin), c.age),
                sub: tr!("{} Your own blood: no wage, but if they fall you lose an heir.", "{} Tu propia sangre: sin sueldo, pero si caen pierdes un heredero.", member_line(c)),
                buttons: vec![(tr!("Bring along", "Llevar"), !full, RowAct::HireChild(i))],
            });
        }
        for (i, c) in self.world.kin_pool.iter().enumerate() {
            if h.party.iter().any(|p| p.name == c.name) {
                continue;
            }
            rows.push(Row {
                head: false,
                icon: None,
                label: format!("{} ({}, {})", c.name, pick(&c.kin), c.age),
                sub: member_line(c),
                buttons: vec![(tr!("Hire: {} gold/dive", "Contratar: {} oro/bajada", c.wage), !full, RowAct::HireKin(i))],
            });
        }
        rows
    }

    pub fn party_act(&mut self, act: RowAct) {
        match act {
            RowAct::HireChild(i) => {
                if let Some(c) = self.adult_children().get(i).cloned() {
                    if self.party_len() < MAX_PARTY {
                        self.notice = tr!("{} will come with you.", "{} vendrá contigo.", c.name);
                        self.h().party.push(c);
                    }
                }
            }
            RowAct::HireKin(i) => {
                if let Some(c) = self.world.kin_pool.get(i).cloned() {
                    if self.party_len() < MAX_PARTY {
                        self.notice = tr!("{} will come for {} gold each descent.", "{} vendrá por {} de oro cada bajada.", c.name, c.wage);
                        self.h().party.push(c);
                    }
                }
            }
            RowAct::Dismiss(i) => {
                if i < self.party_len() {
                    let c = self.h().party.remove(i);
                    self.notice = tr!("{} stays in the village.", "{} se queda en la aldea.", c.name);
                }
            }
            _ => {}
        }
    }

    /// At the start of a descent: heal everyone, pay wages (those you cannot pay stay home).
    pub fn party_set_out(&mut self) {
        let mut left = vec![];
        let h = self.h();
        let mut i = 0;
        while i < h.party.len() {
            let wage = h.party[i].wage;
            if h.gold >= wage {
                h.gold -= wage;
                let c = &mut h.party[i];
                c.hp = c.max_hp;
                i += 1;
            } else {
                left.push(h.party.remove(i).name);
            }
        }
        let n = self.party_len();
        if n > 0 {
            let names: Vec<String> = self.h().party.iter().map(|c| c.name.split(' ').next().unwrap_or("").to_string()).collect();
            self.note(tr!("With you: {}.", "Contigo: {}.", names.join(", ")));
        }
        if !left.is_empty() {
            self.note(tr!("You cannot pay {}; they stay home.", "No puedes pagar a {}; se quedan en casa.", left.join(", ")));
        }
    }

    /// Companions' blows in a combat round. Returns extra damage and a line.
    pub fn party_strike(&mut self, hero_hit: bool) -> (i32, Option<String>) {
        let n = self.party_len();
        if n == 0 {
            return (0, None);
        }
        let mut dmg = 0;
        let mut who = vec![];
        for i in 0..n {
            let (might, first) = {
                let c = &self.hero.as_ref().unwrap().party[i];
                (c.might, c.name.split(' ').next().unwrap_or("").to_string())
            };
            if hero_hit || self.rng.chance(0.5) {
                dmg += (might / 3).max(1);
                who.push(first);
            }
        }
        if dmg == 0 {
            return (0, None);
        }
        (dmg, Some(tr!("{} strike too (+{}).", "{} también golpean (+{}).", who.join(", "), dmg)))
    }

    /// Maybe a companion steps in front of a blow. Returns the line if they did.
    pub fn party_absorb(&mut self, dmg: i32, foe: &str) -> Option<String> {
        let n = self.party_len();
        if n == 0 || !self.rng.chance(0.1 + 0.1 * n as f32) {
            return None;
        }
        let i = self.rng.range(0, n as i32 - 1) as usize;
        let gen = self.world.generation;
        let h = self.h();
        let c = &mut h.party[i];
        c.hp -= dmg;
        let first = c.name.split(' ').next().unwrap_or("").to_string();
        if c.hp > 0 {
            return Some(tr!("{} takes the blow for you (-{}).", "{} recibe el golpe por ti (-{}).", first, dmg));
        }
        let fallen = h.party.remove(i);
        let me = h.name.clone();
        if fallen.child {
            self.world.children.retain(|k| k.name != fallen.name);
        }
        let (en, es) = foe.split_once(crate::i18n::SEP).unwrap_or((foe, foe));
        self.world.log(both(
            format!("Gen {gen}: {} fell beside {me}, slain by {en}.", fallen.name),
            format!("Gen {gen}: {} cayó junto a {me}, abatido por {es}.", fallen.name),
        ));
        self.sfx.push(crate::audio::Sfx::Death);
        Some(tr!("{} takes the blow meant for you, and falls. They do not get up.", "{} recibe el golpe que era para ti, y cae. No se levanta.", first))
    }
}

fn member_line(c: &Companion) -> String {
    tr!("Might {}, health {}/{}.", "Fuerza {}, salud {}/{}.", c.might, c.hp.max(0), c.max_hp)
}
