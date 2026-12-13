//! Persistent state: the world (survives every death) and the current hero.

use crate::data::*;
use crate::i18n::{pick, L};
use crate::rng::Rng;
use nanoserde::{DeJson, SerJson};

pub const SAVE_KEY: &str = "lineage_below_save";
pub const SAVE_VERSION: u32 = 1;
pub const PACK_SIZE: usize = 10;
pub const HUNGER_MAX: i32 = 10;

#[derive(Clone, Debug, SerJson, DeJson)]
pub struct Resource {
    pub id: String,
    pub stock: u32,
    pub max: u32,
    /// Generations left until the resource regrows to `max` (0 = not regrowing).
    pub regrow_in: u32,
    pub regrow_gens: u32,
    pub depleted_by: String,
    pub depleted_gen: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, SerJson, DeJson)]
pub enum Fate {
    /// Body lies in the dungeon with its gear, waiting to be found.
    Resting,
    /// Taken by the mycelium; walks the halls as a Spore Thrall.
    Sporebound,
    /// The cursed blade animates the corpse.
    Hollowed,
    /// Died at home; nothing left below.
    Departed,
    /// Buried by a descendant.
    Buried,
    /// Gear taken by a descendant.
    Looted,
    /// A returned ancestor put to rest by a descendant.
    Freed,
}

#[derive(Clone, Debug, SerJson, DeJson)]
pub struct Ancestor {
    pub name: String,
    pub generation: u32,
    /// Bilingual, see `i18n::pick`.
    pub cause: String,
    /// Bilingual relation to the previous head of the family ("child of X", "cousin of X").
    pub relation: String,
    pub female: bool,
    pub age: u32,
    pub depth: u32,
    pub items: Vec<Item>,
    pub fate: Fate,
    /// Bilingual short kinship to the previous head ("Daughter", "Cousin"); empty in old saves.
    #[nserde(default)]
    pub kin: String,
    #[nserde(default)]
    pub spouse: String,
    /// Children at the time of death (`born_at` holds their age then).
    #[nserde(default)]
    pub children: Vec<Child>,
    /// Map notes they carried when they died; a descendant can recover them from the body.
    #[nserde(default)]
    pub sketch: Vec<MapMark>,
    #[nserde(default)]
    pub sketch_deep: u32,
}

/// One landmark on a dungeon map: the depth and what is there (a room code, see `maps`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, SerJson, DeJson)]
pub struct MapMark {
    pub depth: u32,
    pub mark: u8,
}

/// A relative who comes down with the hero: an adult child or a hired cousin, uncle, aunt...
#[derive(Clone, Debug, SerJson, DeJson)]
pub struct Companion {
    pub name: String,
    /// Bilingual kinship ("Cousin", "Primo"), see `i18n::pick`.
    pub kin: String,
    pub female: bool,
    pub age: u32,
    pub might: i32,
    pub hp: i32,
    pub max_hp: i32,
    /// Gold asked for each descent (0 for the hero's own children).
    pub wage: u32,
    /// One of the hero's own children (an heir: losing them is losing an heir).
    pub child: bool,
    #[nserde(default)]
    pub look: Appearance,
}

#[derive(Clone, Debug, SerJson, DeJson)]
pub struct ActiveEvent {
    pub kind: WorldEventKind,
    pub gens_left: u32,
}

#[derive(Clone, Debug, SerJson, DeJson)]
pub struct World {
    pub seed: u64,
    pub generation: u32,
    pub family: String,
    pub resources: Vec<Resource>,
    pub ancestors: Vec<Ancestor>,
    pub events: Vec<ActiveEvent>,
    pub flags: Vec<String>,
    /// Biome indices whose entrance a family member has reached (route unlocked).
    pub realms: Vec<u32>,
    pub chronicle: Vec<String>,
    pub family_gold: u32,
    pub heirloom: Option<Item>,
    pub deepest: u32,
    pub wealth_earned: u32,
    /// 0 none, 1 hut, 2 cottage, 3 manor. Passed down the line.
    pub home: u8,
    pub businesses: Vec<Biz>,
    /// The current hero's spouse and children (heir candidates).
    pub spouse: Option<String>,
    pub children: Vec<Child>,
    /// Furnishings bought for the family home; they stay with the house.
    #[nserde(default)]
    pub furnish: Vec<Furn>,
    /// The current head has written a will (no inheritance feud).
    #[nserde(default)]
    pub will: bool,
    /// Kin who left in anger after a feud; they may turn up in the dungeon.
    #[nserde(default)]
    pub rivals: Vec<String>,
    /// How each family business is run.
    #[nserde(default)]
    pub shops: Vec<Shop>,
    /// The family map: landmarks inked by those who came home alive.
    #[nserde(default)]
    pub map: Vec<MapMark>,
    /// Deepest level the family map covers.
    #[nserde(default)]
    pub map_deep: u32,
    /// Who last added to the map, bilingual-free plain name, and in which generation.
    #[nserde(default)]
    pub map_by: String,
    #[nserde(default)]
    pub map_gen: u32,
    /// Names given to weapons and armour (see `Item::nick`).
    #[nserde(default)]
    pub nicknames: Vec<String>,
    /// Relatives in the village willing to be hired for dives, and the generation they belong to.
    #[nserde(default)]
    pub kin_pool: Vec<Companion>,
    #[nserde(default)]
    pub kin_gen: u32,
}

/// A family business as it is run: size, workers, pricing and unsold goods.
#[derive(Clone, Copy, PartialEq, Eq, Debug, SerJson, DeJson)]
pub struct Shop {
    pub biz: Biz,
    /// 1..=3
    pub level: u8,
    pub staff: u8,
    /// 0 cheap, 1 fair, 2 dear
    pub price: u8,
    pub goods: u32,
    pub earned: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, SerJson, DeJson)]
pub enum Furn {
    Hearth,
    Cradle,
    Shrine,
    Larder,
    Bookshelf,
    WeaponRack,
    Strongbox,
    Portraits,
}

pub const ALL_FURN: [Furn; 8] = [Furn::Hearth, Furn::Cradle, Furn::Shrine, Furn::Larder, Furn::Bookshelf, Furn::WeaponRack, Furn::Strongbox, Furn::Portraits];

#[derive(Clone, Copy, PartialEq, Eq, Debug, SerJson, DeJson)]
pub enum Biz {
    Bakery,
    Apothecary,
    Smithy,
    TradingHouse,
    Tavern,
}

pub const ALL_BIZ: [Biz; 5] = [Biz::Bakery, Biz::Apothecary, Biz::Smithy, Biz::TradingHouse, Biz::Tavern];

/// How a person looks: one preset index per category (see `LOOK_PARTS`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, SerJson, DeJson)]
pub struct Appearance {
    pub hair: u8,
    pub hair_col: u8,
    pub beard: u8,
    pub outfit: u8,
    pub outfit_col: u8,
    pub hat: u8,
    pub skin: u8,
    /// False for saves made before appearances existed: roll one from the name.
    pub set: bool,
}

/// Category names and their presets, for the character creator.
pub const LOOK_PARTS: [(L, &[L]); 7] = [
    (L("Hair", "Pelo"), &[L("Bald", "Calvo"), L("Cropped", "Corto"), L("Long", "Largo"), L("Braids", "Trenzas"), L("Topknot", "Moño"), L("Wild", "Salvaje")]),
    (L("Hair colour", "Color de pelo"), &[L("Black", "Negro"), L("Brown", "Castaño"), L("Auburn", "Cobrizo"), L("Blond", "Rubio"), L("Ash", "Ceniza"), L("White", "Blanco")]),
    (L("Beard", "Barba"), &[L("None", "Ninguna"), L("Stubble", "Rala"), L("Short", "Corta"), L("Long", "Larga"), L("Forked", "Partida")]),
    (L("Outfit", "Ropa"), &[L("Tunic", "Túnica"), L("Robe", "Hábito"), L("Leather coat", "Abrigo de cuero"), L("Gown", "Vestido"), L("Mail and tabard", "Malla y tabardo")]),
    (L("Colours", "Colores"), &[L("Blue", "Azul"), L("Red", "Rojo"), L("Green", "Verde"), L("Brown", "Marrón"), L("Purple", "Púrpura"), L("Grey", "Gris")]),
    (L("Hat", "Sombrero"), &[L("None", "Ninguno"), L("Hood", "Capucha"), L("Wizard hat", "Sombrero de mago"), L("Cap", "Gorro"), L("Iron helm", "Yelmo")]),
    (L("Skin", "Piel"), &[L("Fair", "Clara"), L("Rosy", "Rosada"), L("Olive", "Oliva"), L("Tan", "Morena"), L("Deep", "Oscura")]),
];

impl Appearance {
    pub fn get(&self, part: usize) -> u8 {
        [self.hair, self.hair_col, self.beard, self.outfit, self.outfit_col, self.hat, self.skin][part]
    }

    pub fn set_part(&mut self, part: usize, v: u8) {
        let n = LOOK_PARTS[part].1.len() as u8;
        let v = v % n;
        match part {
            0 => self.hair = v,
            1 => self.hair_col = v,
            2 => self.beard = v,
            3 => self.outfit = v,
            4 => self.outfit_col = v,
            5 => self.hat = v,
            _ => self.skin = v,
        }
        self.set = true;
    }

    pub fn random(rng: &mut Rng, female: bool) -> Self {
        let mut a = Appearance { set: true, ..Default::default() };
        a.hair = if female { *rng.pick(&[2u8, 3, 4, 2, 5]) } else { rng.range(0, 5) as u8 };
        a.hair_col = rng.range(0, 4) as u8;
        a.beard = if female { 0 } else { rng.range(0, 4) as u8 };
        a.outfit = if female { *rng.pick(&[0u8, 1, 2, 3, 3]) } else { *rng.pick(&[0u8, 1, 2, 4, 0]) };
        a.outfit_col = rng.range(0, 5) as u8;
        a.hat = if rng.chance(0.5) { 0 } else { rng.range(1, 4) as u8 };
        a.skin = rng.range(0, 4) as u8;
        a
    }

    /// Stable look for someone with no saved appearance (spouses, old saves).
    pub fn from_seed(seed: u64, female: bool) -> Self {
        Appearance::random(&mut Rng::new(seed), female)
    }

    /// A child takes skin and hair colour from a parent, the rest is their own.
    pub fn inherit(parent: &Appearance, rng: &mut Rng, female: bool) -> Self {
        let mut a = Appearance::random(rng, female);
        a.skin = parent.skin;
        if rng.chance(0.7) {
            a.hair_col = parent.hair_col;
        }
        a
    }
}

#[derive(Clone, Debug, SerJson, DeJson)]
pub struct Child {
    pub name: String,
    /// Parent's age when the child was born.
    pub born_at: u32,
    pub talent: Trait,
    pub female: bool,
    #[nserde(default)]
    pub look: Appearance,
}

impl World {
    pub fn new(rng: &mut Rng) -> Self {
        let res = |id: &str, max: u32, gens: u32| Resource {
            id: id.to_string(),
            stock: max,
            max,
            regrow_in: 0,
            regrow_gens: gens,
            depleted_by: String::new(),
            depleted_gen: 0,
        };
        World {
            seed: rng.next_u64(),
            generation: 1,
            family: rng.pick(&FAMILY).to_string(),
            resources: vec![
                res("ember_fig", 5, 3),
                res("glowcaps", 6, 3),
                res("silver_vein", 4, 4),
                res("pearl_bed", 3, 4),
                res("hive", 3, 2),
                res("frost_lilies", 3, 3),
                res("obsidian", 4, 4),
                res("temple_idols", 2, 5),
            ],
            ancestors: vec![],
            events: vec![],
            flags: vec![],
            realms: vec![0],
            chronicle: vec![],
            family_gold: 0,
            heirloom: None,
            deepest: 0,
            wealth_earned: 0,
            home: 0,
            businesses: vec![],
            spouse: None,
            children: vec![],
            furnish: vec![],
            will: false,
            rivals: vec![],
            shops: vec![],
            map: vec![],
            map_deep: 0,
            map_by: String::new(),
            map_gen: 0,
            nicknames: vec![],
            kin_pool: vec![],
            kin_gen: 0,
        }
    }

    pub fn res(&mut self, id: &str) -> &mut Resource {
        if let Some(i) = self.resources.iter().position(|r| r.id == id) {
            return &mut self.resources[i];
        }
        // older saves predate the deeper realms' resources
        let (max, gens) = match id {
            "frost_lilies" => (3, 3),
            "obsidian" => (4, 4),
            "temple_idols" => (2, 5),
            _ => (3, 3),
        };
        self.resources.push(Resource { id: id.to_string(), stock: max, max, regrow_in: 0, regrow_gens: gens, depleted_by: String::new(), depleted_gen: 0 });
        self.resources.last_mut().unwrap()
    }

    pub fn has_furn(&self, f: Furn) -> bool {
        self.furnish.contains(&f)
    }

    pub fn has_biz(&self, b: Biz) -> bool {
        self.businesses.contains(&b)
    }

    /// The running state of an owned business (created on first use for older saves).
    pub fn shop(&mut self, b: Biz) -> &mut Shop {
        if let Some(i) = self.shops.iter().position(|s| s.biz == b) {
            return &mut self.shops[i];
        }
        self.shops.push(Shop { biz: b, level: 1, staff: 0, price: 1, goods: 0, earned: 0 });
        self.shops.last_mut().unwrap()
    }

    pub fn flag(&self, f: &str) -> bool {
        self.flags.iter().any(|x| x == f)
    }

    pub fn set_flag(&mut self, f: &str) {
        if !self.flag(f) {
            self.flags.push(f.to_string());
        }
    }

    /// How world events move demand for what each business sells.
    pub fn product_demand(&self, b: Biz) -> f32 {
        let mut m = 1.0;
        for e in &self.events {
            m *= match (b, e.kind) {
                (Biz::Bakery, WorldEventKind::Drought) => 1.8,
                (Biz::Bakery, WorldEventKind::Bounty) => 0.6,
                (Biz::Apothecary, WorldEventKind::SporeBloom) => 1.7,
                (Biz::Smithy, WorldEventKind::WarlordRaids) => 1.6,
                (Biz::Smithy, WorldEventKind::EmpireRise) => 1.3,
                (Biz::TradingHouse, WorldEventKind::RelicFever | WorldEventKind::ProspectorRush) => 1.3,
                (Biz::Tavern, WorldEventKind::ProspectorRush | WorldEventKind::EmpireRise) => 1.4,
                (Biz::Tavern, WorldEventKind::WarlordRaids) => 0.7,
                _ => 1.0,
            };
        }
        m
    }

    pub fn has_event(&self, k: WorldEventKind) -> bool {
        self.events.iter().any(|e| e.kind == k)
    }

    fn product(&self, f: impl Fn(&WorldEventDef) -> f32) -> f32 {
        self.events.iter().map(|e| f(&world_event(e.kind))).product()
    }

    pub fn danger(&self) -> f32 {
        self.product(|d| d.danger).clamp(0.4, 2.2)
    }

    pub fn spores(&self) -> f32 {
        let burned = if self.res_ref("glowcaps").map(|r| r.stock == 0).unwrap_or(false) { 0.6 } else { 1.0 };
        self.product(|d| d.spores) * burned
    }

    pub fn smith_mult(&self) -> f32 {
        self.product(|d| d.smith)
    }

    fn res_ref(&self, id: &str) -> Option<&Resource> {
        self.resources.iter().find(|r| r.id == id)
    }

    /// Multiplier the market applies when buying an item of this kind from the player.
    pub fn sell_mult(&self, kind: Kind) -> f32 {
        let all = self.product(|d| d.all);
        let k = match kind {
            Kind::Food => self.product(|d| d.food),
            Kind::Ore | Kind::Gem => self.product(|d| d.ore),
            Kind::Relic | Kind::Tome => self.product(|d| d.relic),
            Kind::Herb => self.product(|d| d.herb),
            _ => 1.0,
        };
        all * k
    }

    /// Multiplier on what the market charges. Taxes do not lower shop prices; food scarcity raises them.
    pub fn buy_mult(&self, kind: Kind) -> f32 {
        match kind {
            Kind::Food => self.product(|d| d.food),
            _ => 1.0 / self.product(|d| d.all).max(0.5),
        }
    }

    /// Add a bilingual (`bi!`) line to the family chronicle.
    pub fn log(&mut self, line: String) {
        self.chronicle.push(line);
        if self.chronicle.len() > 60 {
            self.chronicle.remove(0);
        }
    }
}

#[derive(Clone, Debug, SerJson, DeJson)]
pub struct Character {
    pub name: String,
    pub female: bool,
    /// Bilingual relation to the previous head of the family.
    pub relation: String,
    /// Bilingual short kinship ("Son", "Niece", "Founder").
    #[nserde(default)]
    pub kin: String,
    #[nserde(default)]
    pub look: Appearance,
    pub age: u32,
    pub traits: Vec<Trait>,
    pub might: i32,
    pub wits: i32,
    pub luck: i32,
    pub faith: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub hunger: i32,
    pub gold: u32,
    pub pack: Vec<Item>,
    pub weapon: Option<Item>,
    pub armor: Option<Item>,
    pub depth: u32,
    pub in_dungeon: bool,
    pub decisions: u32,
    /// Hunger points spent since entering the dungeon this dive.
    pub food_used: u32,
    pub infection: u32,
    /// Decisions left on the currently lit torch.
    pub torch_left: u32,
    pub rooms_here: u32,
    pub dives: u32,
    pub earned: u32,
    /// Decisions made over the whole life; every 12 is one year.
    pub life_decisions: u32,
    /// Ancestor indices already encountered this life.
    pub met: Vec<u32>,
    /// This dive's map sketch: only kept if they make it home.
    #[nserde(default)]
    pub sketch: Vec<MapMark>,
    #[nserde(default)]
    pub sketch_deep: u32,
    /// Relatives travelling with the hero.
    #[nserde(default)]
    pub party: Vec<Companion>,
}

impl Character {
    pub fn has_trait(&self, t: Trait) -> bool {
        self.traits.contains(&t)
    }

    pub fn first_name(&self) -> &str {
        self.name.split(' ').next().unwrap_or(&self.name)
    }

    pub fn attack(&self) -> i32 {
        2 + self.might / 2 + self.weapon.map(|w| w.attack()).unwrap_or(0)
    }

    pub fn defense(&self) -> i32 {
        self.armor.map(|a| a.defense()).unwrap_or(0)
    }

    pub fn count(&self, id: ItemId) -> usize {
        self.pack.iter().filter(|i| i.id == id).count()
    }

    pub fn has(&self, id: ItemId) -> bool {
        self.count(id) > 0
    }

    /// Remove one item of this kind from the pack.
    pub fn take(&mut self, id: ItemId) -> bool {
        if let Some(p) = self.pack.iter().position(|i| i.id == id) {
            self.pack.remove(p);
            true
        } else {
            false
        }
    }

    pub fn carries_cursed(&self) -> bool {
        self.weapon.map(|w| w.def().cursed).unwrap_or(false) || self.pack.iter().any(|i| i.def().cursed)
    }

    pub fn hunger_every(&self) -> u32 {
        if self.has_trait(Trait::Glutton) {
            2
        } else if self.has_trait(Trait::Frugal) {
            4
        } else {
            3
        }
    }

    /// Every item the hero carries, equipment included.
    pub fn all_items(&self) -> Vec<Item> {
        let mut v = self.pack.clone();
        v.extend(self.weapon);
        v.extend(self.armor);
        v
    }
}

#[derive(Clone, Debug, SerJson, DeJson)]
pub struct Save {
    pub version: u32,
    pub world: World,
    pub hero: Option<Character>,
}

impl Save {
    pub fn load() -> Option<Save> {
        let s = crate::storage::get(SAVE_KEY)?;
        let save = Save::deserialize_json(&s).ok()?;
        (save.version == SAVE_VERSION).then_some(save)
    }

    pub fn store(&self) {
        crate::storage::set(SAVE_KEY, &self.serialize_json());
    }
}

impl Ancestor {
    pub fn first_name(&self) -> &str {
        self.name.split(' ').next().unwrap_or(&self.name)
    }
    pub fn cause_text(&self) -> &str {
        pick(&self.cause)
    }
}
