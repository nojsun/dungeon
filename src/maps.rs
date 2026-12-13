//! Dungeon maps. Each dive the hero sketches the landmarks they pass. Only a hero who climbs
//! out alive inks the sketch into the family map; a dead hero's notes stay on their body for a
//! descendant to find. The family map lets later dives start deeper, steers the hero toward
//! known landmarks and halves the realms' hazards on mapped levels.

use crate::data::*;
use crate::game::Game;
use crate::i18n::L;
use crate::state::MapMark;
use crate::tr;

/// Room codes worth putting on a map (same numbering as the room picker), plus the gate.
pub const GATE: u8 = 100;
const LANDMARKS: [u8; 12] = [3, 4, 5, 6, 7, 8, 11, 12, 15, 19, 20, 21];

/// Name and icon of a landmark. `biome` picks the gate's guardian relic.
pub fn mark_info(mark: u8, biome: usize) -> (L, ItemId) {
    use ItemId::*;
    match mark {
        3 => (L("Old altar", "Altar antiguo"), Locket),
        4 => (L("Ember Fig tree", "Higuera de ascua"), EmberFig),
        5 => (L("Glowcap patch", "Hongos brillantes"), Glowcap),
        6 => (L("Silver vein", "Veta de plata"), SilverOre),
        7 => (L("Pearl bed", "Lecho de perlas"), DrownedPearl),
        8 => (L("Pale hive", "Colmena pálida"), Honeycomb),
        11 => (L("Trader", "Comerciante"), TravelRation),
        12 => (L("Shrine", "Santuario"), Draught),
        15 => (L("Library", "Biblioteca"), WhisperTome),
        19 => (L("Frozen delver", "Explorador helado"), FrostLily),
        20 => (L("Obsidian flow", "Colada de obsidiana"), Obsidian),
        21 => (L("Hall of idols", "Sala de ídolos"), JadeIdol),
        _ => {
            const RELICS: [ItemId; 6] = [WardenCore, MatriarchHeart, DrownedCrown, RimeHeart, SlagCore, SerpentEye];
            (L("Realm gate", "Puerta del reino"), RELICS[biome.min(5)])
        }
    }
}

fn add(list: &mut Vec<MapMark>, m: MapMark) -> bool {
    if list.contains(&m) {
        false
    } else {
        list.push(m);
        true
    }
}

impl Game {
    /// Note the level the hero has reached and, if `room` is a landmark, put it on the sketch.
    pub fn sketch(&mut self, depth: u32, room: u8) {
        let Some(h) = self.hero.as_mut() else { return };
        h.sketch_deep = h.sketch_deep.max(depth);
        if room == GATE || LANDMARKS.contains(&room) {
            add(&mut h.sketch, MapMark { depth, mark: room });
        }
    }

    /// Landmarks known at a depth, from the family map and this dive's sketch.
    pub fn known_marks(&self, depth: u32) -> Vec<u8> {
        let mut out: Vec<u8> = self.world.map.iter().filter(|m| m.depth == depth).map(|m| m.mark).collect();
        if let Some(h) = &self.hero {
            for m in h.sketch.iter().filter(|m| m.depth == depth) {
                if !out.contains(&m.mark) {
                    out.push(m.mark);
                }
            }
        }
        out
    }

    /// Is this level on the family map (so its traps and hot rocks are marked)?
    pub fn mapped(&self, depth: u32) -> bool {
        depth > 0 && depth <= self.world.map_deep
    }

    /// Where the family map can take a hero straight down to, if it reaches past a realm entrance.
    pub fn map_shortcut(&self) -> Option<u32> {
        let d = self.world.map_deep;
        if d < 2 || (d - 1) % ROOMS_PER_BIOME == 0 {
            return None;
        }
        // only as deep as a realm the family has opened
        let b = biome_of_depth(d);
        if b > 0 && !self.world.realms.contains(&(b as u32)) {
            return None;
        }
        Some(d)
    }

    /// The hero made it home: ink the sketch into the family map. Returns a line for the report.
    pub fn ink_map(&mut self) -> Option<String> {
        let gen = self.world.generation;
        let h = self.hero.as_mut()?;
        let sketch = std::mem::take(&mut h.sketch);
        let deep = std::mem::take(&mut h.sketch_deep);
        let name = h.name.clone();
        let mut new = 0;
        for m in sketch {
            if add(&mut self.world.map, m) {
                new += 1;
            }
        }
        let deeper = deep > self.world.map_deep;
        if !deeper && new == 0 {
            return None;
        }
        self.world.map_deep = self.world.map_deep.max(deep);
        self.world.map_by = name;
        self.world.map_gen = gen;
        let d = self.world.map_deep;
        Some(if deeper {
            tr!(
                "At the kitchen table you ink your sketches into the family map. It now reaches depth {}.",
                "En la mesa de la cocina pasas tus bocetos a tinta en el mapa familiar. Ya llega a la profundidad {}.",
                d
            )
        } else {
            tr!("You add {} landmarks to the family map.", "Añades {} lugares al mapa familiar.", new)
        })
    }

    /// Take a fallen ancestor's map notes into this dive's sketch.
    pub fn recover_sketch(&mut self, ancestor: usize) -> Option<String> {
        let a = self.world.ancestors.get_mut(ancestor)?;
        if a.sketch.is_empty() && a.sketch_deep <= self.world.map_deep {
            return None;
        }
        let notes = std::mem::take(&mut a.sketch);
        let deep = std::mem::take(&mut a.sketch_deep);
        let h = self.hero.as_mut()?;
        for m in notes {
            add(&mut h.sketch, m);
        }
        h.sketch_deep = h.sketch_deep.max(deep);
        Some(tr!(
            "Their map notes are in a satchel, smudged but readable. Bring them home to ink them in.",
            "Sus notas del mapa están en un morral, borrosas pero legibles. Llévalas a casa para pasarlas a tinta."
        ))
    }

    /// A line for the first room of a level the map knows something about.
    pub fn map_hint(&self, depth: u32) -> Option<String> {
        let marks = self.known_marks(depth);
        let b = biome_of_depth(depth);
        if marks.is_empty() {
            return if self.mapped(depth) {
                Some(tr!("The family map marks this level's loose stones and dead ends.", "El mapa familiar marca las losas sueltas y los callejones de este nivel."))
            } else {
                None
            };
        }
        let names: Vec<&str> = marks.iter().map(|m| mark_info(*m, b).0.t()).collect();
        Some(tr!("Your map shows on this level: {}.", "Tu mapa muestra en este nivel: {}.", names.join(", ")))
    }
}
