//! Core game flow: cards and choices, heroes, town, market, combat, death and generations.
//! Nothing here touches rendering, so the rules can be unit-tested natively.

use crate::audio::Sfx;
use crate::data::*;
use crate::i18n::{pick, SEP};
use crate::rng::Rng;
use crate::state::*;
use crate::{bi, tr};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SceneKind {
    Title,
    Village,
    Hall,
    Fork,
    Door,
    Altar,
    Tree,
    Mushrooms,
    Vein,
    Pearls,
    Hive,
    Corpse,
    Chest,
    Prisoner,
    Merchant,
    Stairs,
    Shrine,
    Pool,
    Rubble,
    Library,
    Dark,
    SporeTunnel,
    Gate,
    Enemy,
    Home,
    IceTomb,
    LavaFlow,
    TrapHall,
}

/// What the home scene shows: house level, furnishings (bit per `Furn`) and the family
/// (age in the low 7 bits, 0x80 = female).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct HomeView {
    pub level: u8,
    pub furn: u16,
    pub people: [u8; 6],
    pub looks: [Appearance; 6],
    pub n: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scene {
    pub kind: SceneKind,
    pub biome: usize,
    /// Kind-specific amount (fruit left, mushrooms left, boss flag...).
    pub count: u32,
    pub look: Option<Look>,
    pub seed: u64,
    /// False when the hero stands in darkness without a torch.
    pub lit: bool,
    pub home: HomeView,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Calm,
    Danger,
    Good,
    Grim,
}

pub type Act = Box<dyn FnOnce(&mut Game)>;

pub struct Choice {
    pub label: String,
    pub hint: String,
    pub enabled: bool,
    pub act: Option<Act>,
}

pub fn ch(label: impl Into<String>, f: impl FnOnce(&mut Game) + 'static) -> Choice {
    Choice { label: label.into(), hint: String::new(), enabled: true, act: Some(Box::new(f)) }
}

/// A choice with a hint; disabled choices stay visible (greyed) so players learn what they need.
/// Decisions between each health point the spore rot takes, by stage.
pub fn rot_every(rot: u32) -> u32 {
    match rot {
        1 => 4,
        2 => 3,
        _ => 2,
    }
}

pub fn ch_req(label: impl Into<String>, hint: impl Into<String>, enabled: bool, f: impl FnOnce(&mut Game) + 'static) -> Choice {
    Choice { label: label.into(), hint: hint.into(), enabled, act: Some(Box::new(f)) }
}

pub struct Card {
    pub title: String,
    pub body: String,
    pub scene: Scene,
    pub choices: Vec<Choice>,
    pub tone: Tone,
    /// Choosing an option costs a dungeon "decision" (hunger, torches, curses tick).
    pub tick: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Overlay {
    None,
    Pack,
    Buy,
    Sell,
    Smith,
    Chronicle,
    Tree,
    Estate,
    /// The character creator.
    Look,
    /// Running the family businesses.
    Shops,
    /// The family's dungeon map.
    Map,
    /// Companions for the next descent.
    Party,
    /// Typing a new name for the family or a piece of gear.
    Rename,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowAct {
    Use(usize),
    Equip(usize),
    Drop(usize),
    Sell(usize),
    SellWeapon,
    SellArmor,
    Buy(usize),
    UpgradeWeapon,
    UpgradeArmor,
    BuyHome,
    BuyBiz(usize),
    BuyFurn(usize),
    /// Step one appearance part forward (true) or back.
    Look(usize, bool),
    LookRandom,
    ShopWork(usize),
    ShopPrice(usize, bool),
    ShopUpgrade(usize),
    ShopHire(usize),
    Rename(crate::naming::RenameTarget),
    HireChild(usize),
    HireKin(usize),
    Dismiss(usize),
}

impl Row {
    pub fn heading(label: String) -> Row {
        Row { head: true, icon: None, label, sub: String::new(), buttons: vec![] }
    }
}

pub struct Row {
    /// A section heading rather than an entry.
    pub head: bool,
    /// Item shown in a framed slot at the left of the row.
    pub icon: Option<Item>,
    pub label: String,
    pub sub: String,
    pub buttons: Vec<(String, bool, RowAct)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resp {
    Strike,
    Guard,
    Dodge,
    Heal,
    Flee,
}

pub struct Combat {
    pub kind: EnemyKind,
    /// Bilingual name (see `i18n::pick`).
    pub name: String,
    pub hp: i32,
    pub max_hp: i32,
    pub bonus: i32,
    pub next: usize,
    pub ancestor: Option<usize>,
    pub loot: Vec<Item>,
    pub gold: u32,
    pub look: Look,
    pub log: String,
    /// What the hero makes of the coming attack: one kind (a clear read) or two (unsure).
    pub shown: Vec<AtkKind>,
}

#[derive(Default)]
pub struct Fx {
    /// Player took damage (red flash); decays in the renderer.
    pub hurt: f32,
    /// Enemy took damage.
    pub hit: f32,
    /// Enemy attack lunge.
    pub lunge: f32,
    /// Telegraphed intent in combat: 0 none, 1-5 an attack kind (see `AtkKind::ALL`), 6 unclear.
    pub tell: u8,
}

pub struct Game {
    pub world: World,
    pub hero: Option<Character>,
    pub rng: Rng,
    pub card: Card,
    pub combat: Option<Combat>,
    pub overlay: Overlay,
    pub fx: Fx,
    /// Sounds only the rules know about; drained by the main loop each frame.
    pub sfx: Vec<Sfx>,
    /// Increments whenever a new card is shown (UI uses it for fades and scene rebuilds).
    pub card_id: u64,
    pub notice: String,
    pub(crate) cause: String,
    pub(crate) last_room: u8,
    pub(crate) notes: Vec<String>,
    /// What the rename page is naming, and the text typed so far.
    pub rename: Option<crate::naming::RenameTarget>,
    pub rename_text: String,
}

pub fn blank_card() -> Card {
    Card {
        title: String::new(),
        body: String::new(),
        scene: Scene { kind: SceneKind::Title, biome: 0, count: 0, look: None, seed: 1, lit: true, home: HomeView::default() },
        choices: vec![],
        tone: Tone::Calm,
        tick: false,
    }
}

fn bi2(en: &str, es: &str) -> String {
    format!("{en}{SEP}{es}")
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let save = Save::load();
        let world = match &save {
            Some(s) => s.world.clone(),
            None => World::new(&mut rng),
        };
        let mut g = Game {
            world,
            hero: save.as_ref().and_then(|s| s.hero.clone()),
            rng,
            card: blank_card(),
            combat: None,
            overlay: Overlay::None,
            fx: Fx::default(),
            sfx: Vec::new(),
            card_id: 0,
            notice: String::new(),
            cause: String::new(),
            last_room: 255,
            notes: vec![],
            rename: None,
            rename_text: String::new(),
        };
        set_nicknames(&g.world.nicknames);
        if let Some(h) = g.hero.as_mut() {
            if !h.look.set {
                h.look = Appearance::from_seed(h.name.bytes().fold(7u64, |a, b| a.wrapping_mul(31) ^ b as u64), h.female);
            }
        }
        g.title_card(save.is_some());
        g
    }

    // ------------------------------------------------------------ helpers

    pub fn h(&mut self) -> &mut Character {
        self.hero.as_mut().expect("no hero")
    }

    pub fn save(&self) {
        set_nicknames(&self.world.nicknames);
        Save { version: SAVE_VERSION, world: self.world.clone(), hero: self.hero.clone() }.store();
    }

    pub fn scene(&mut self, kind: SceneKind) -> Scene {
        let (biome, lit) = match &self.hero {
            Some(h) if h.in_dungeon => (biome_of_depth(h.depth), biome_of_depth(h.depth) != 2 || h.torch_left > 0),
            _ => (0, true),
        };
        Scene { kind, biome, count: 0, look: None, seed: self.rng.next_u64(), lit, home: HomeView::default() }
    }

    pub fn show(&mut self, mut card: Card) {
        if !self.notes.is_empty() {
            card.body.push_str("\n\n");
            card.body.push_str(&self.notes.join(" "));
            self.notes.clear();
        }
        self.card = card;
        self.card_id += 1;
    }

    pub fn note(&mut self, s: impl Into<String>) {
        self.notes.push(s.into());
    }

    /// Chance roll against a stat. Stat equal to dc is a coin flip; luck nudges every roll.
    pub fn check(&mut self, stat: i32, dc: i32) -> bool {
        let luck = self.hero.as_ref().map(|h| h.luck).unwrap_or(5);
        let p = (0.5 + (stat - dc) as f32 * 0.08 + (luck - 5) as f32 * 0.015).clamp(0.08, 0.93);
        self.rng.chance(p)
    }

    /// Damage the hero. `cause` is bilingual (`bi!`) and is remembered if this kills them.
    pub fn hurt(&mut self, n: i32, cause: String) -> i32 {
        if n <= 0 {
            return 0;
        }
        let h = self.h();
        h.hp -= n;
        if h.hp <= 0 {
            self.cause = cause;
        }
        self.fx.hurt = 1.0;
        n
    }

    pub fn heal(&mut self, n: i32) {
        let h = self.h();
        h.hp = (h.hp + n).min(h.max_hp);
    }

    pub fn feed(&mut self, n: i32) {
        let h = self.h();
        h.hunger = (h.hunger + n).min(HUNGER_MAX);
    }

    /// Put an item in the pack. Returns a sentence describing what happened.
    pub fn give(&mut self, item: Item) -> String {
        let h = self.h();
        if h.pack.len() >= PACK_SIZE {
            tr!("Your pack is full, so you leave the {} behind.", "Tu mochila está llena, así que dejas {} atrás.", item.name())
        } else {
            h.pack.push(item);
            tr!("You take the {}.", "Tomas: {}.", item.name())
        }
    }

    pub fn give_id(&mut self, id: ItemId) -> String {
        self.give(Item::new(id))
    }

    pub fn depth(&self) -> u32 {
        self.hero.as_ref().map(|h| h.depth).unwrap_or(0)
    }

    pub fn biome(&self) -> usize {
        biome_of_depth(self.depth())
    }

    /// Show an outcome with a single "Continue" that leads to the next room.
    pub fn result(&mut self, title: impl Into<String>, body: impl Into<String>, tone: Tone, kind: SceneKind) {
        let scene = self.scene(kind);
        self.show(Card {
            title: title.into(),
            body: body.into(),
            scene,
            choices: vec![ch(tr!("Continue", "Continuar"), |g| g.next_room())],
            tone,
            tick: false,
        });
    }

    /// Run a chosen option: tick the dungeon clock, run the option, then check for death and save.
    pub fn choose(&mut self, i: usize) {
        self.sfx.clear();
        if self.overlay != Overlay::None || i >= self.card.choices.len() || !self.card.choices[i].enabled {
            return;
        }
        let Some(act) = self.card.choices[i].act.take() else { return };
        if self.card.tick {
            self.decision_tick();
        }
        if self.dead() {
            self.die(self.cause.clone());
        } else {
            act(self);
            self.life_tick();
            if self.dead() {
                self.die(self.cause.clone());
            }
        }
        self.save();
    }

    fn dead(&self) -> bool {
        self.hero.as_ref().map(|h| h.hp <= 0).unwrap_or(false)
    }

    /// One dungeon decision passes: hunger, torches, curses and spores.
    fn decision_tick(&mut self) {
        let biome = self.biome();
        let spores = self.world.spores();
        let h = self.h();
        if !h.in_dungeon {
            return;
        }
        h.decisions += 1;
        let every = h.hunger_every();
        let mut starving = false;
        if h.decisions % every == 0 {
            if h.hunger > 0 {
                h.hunger -= 1;
                h.food_used += 1;
                if h.hunger == 2 {
                    self.note(tr!("Your stomach knots. Eat something soon.", "Se te encoge el estómago. Come algo pronto."));
                }
            } else {
                starving = true;
            }
        }
        if starving {
            self.hurt(2, bi!("starved in the dark", "murió de hambre en la oscuridad"));
            self.note(tr!("You are starving. (-2 health)", "Te mueres de hambre. (-2 salud)"));
        }
        // torches: only the Drowned Vault is truly lightless
        let h = self.h();
        if h.torch_left > 0 {
            h.torch_left -= 1;
            if h.torch_left == 0 && biome == 2 {
                if h.take(ItemId::Torch) {
                    h.torch_left = 6;
                    self.note(tr!("Your torch gutters out; you light a fresh one.", "Tu antorcha se apaga; enciendes otra."));
                } else {
                    self.note(tr!("Your last torch gutters out. Darkness closes in.", "Tu última antorcha se apaga. La oscuridad se cierra."));
                }
            }
        } else if biome == 2 && h.take(ItemId::Torch) {
            h.torch_left = 6;
            self.note(tr!("You light a torch against the dark.", "Enciendes una antorcha contra la oscuridad."));
        }
        // cursed blade
        let h = self.h();
        if h.carries_cursed() && h.decisions % 3 == 0 {
            self.hurt(1, bi!("was drained dry by a cursed blade", "fue desangrado por una hoja maldita"));
            self.note(tr!("The cursed blade drinks from you. (-1 health)", "La hoja maldita bebe de ti. (-1 salud)"));
        }
        // spore rot eats away slowly; the worse it is, the faster
        let h = self.h();
        let rot = h.infection;
        if rot > 0 && h.decisions % rot_every(rot) == 0 {
            self.hurt(1, bi!("was consumed by the mycelium", "fue consumido por el micelio"));
            self.note(tr!("The rot feeds on you. (-1 health)", "La podredumbre se alimenta de ti. (-1 salud)"));
        }
        // the deeper realms each have their own hazard, warded off by one item
        let h = self.h();
        let decisions = h.decisions;
        if biome == 3 && !h.has(ItemId::FurCloak) && decisions % 2 == 0 {
            if h.hunger > 0 {
                h.hunger -= 1;
                h.food_used += 1;
                self.note(tr!("The cold gnaws at you; your body burns food to stay warm. (-1 hunger)", "El frío te roe; tu cuerpo quema comida para no helarse. (-1 hambre)"));
            } else {
                self.hurt(1, bi!("froze to death in the Rimefrost", "murió congelado en la Escarcha"));
                self.note(tr!("Frost creeps into your bones. (-1 health)", "La escarcha se mete en tus huesos. (-1 salud)"));
            }
        }
        let here = self.h().depth;
        let mapped = if self.mapped(here) { 0.5 } else { 1.0 };
        if biome == 4 && !self.h().has(ItemId::CinderBoots) && self.rng.chance(0.3 * mapped) {
            self.sfx.push(Sfx::Hurt);
            self.hurt(2, bi!("was burned alive on the Forge floor", "murió quemado en el suelo de la Forja"));
            self.note(tr!("The rock under your feet is glowing. Your boots smoke. (-2 health)", "La roca bajo tus pies brilla. Tus botas humean. (-2 salud)"));
        }
        if biome == 5 && self.rng.chance(0.22 * mapped) {
            if self.h().has(ItemId::ProbingPole) {
                if self.rng.chance(0.4) {
                    self.note(tr!("Your pole sinks a floor stone with a click. Darts hiss across the empty air ahead.", "Tu pértiga hunde una losa con un clic. Los dardos silban en el aire vacío ante ti."));
                }
            } else {
                self.sfx.push(Sfx::Hurt);
                self.hurt(3, bi!("was killed by a temple trap", "murió en una trampa del templo"));
                self.note(tr!("A stone sinks under your heel. Darts fly from the walls. (-3 health)", "Una losa se hunde bajo tu talón. Vuelan dardos de los muros. (-3 salud)"));
            }
        }
        // spores in the Grotto
        let h = self.h();
        if biome == 1 && !h.has(ItemId::SporeMask) && self.rng.chance(0.12 * spores) {
            self.infect();
        } else if self.h().infection > 0 && self.rng.chance(0.06 * spores) {
            self.infect();
        }
    }

    pub fn infect(&mut self) {
        self.sfx.push(Sfx::Spore);
        let h = self.h();
        if h.infection >= 3 {
            self.note(tr!(
                "The spores find nothing left to take root in. Get a draught or a shrine, or get out.",
                "Las esporas no encuentran dónde arraigar. Busca un tónico o un santuario, o sal."
            ));
            return;
        }
        h.infection += 1;
        match h.infection {
            1 => self.note(tr!(
                "Your skin itches. Pale threads grow under your nails. (Spore rot 1/3: -1 health every 4 decisions)",
                "Te pica la piel. Crecen hilos pálidos bajo tus uñas. (Podredumbre 1/3: -1 salud cada 4 decisiones)"
            )),
            2 => self.note(tr!(
                "Spore rot spreads up your arms. A draught or a shrine could burn it out. (2/3: -1 health every 3 decisions)",
                "La podredumbre sube por tus brazos. Un tónico o un santuario podrían quemarla. (2/3: -1 salud cada 3 decisiones)"
            )),
            _ => self.note(tr!(
                "The rot reaches your chest. Every breath feeds it. (3/3: -1 health every 2 decisions)",
                "La podredumbre llega a tu pecho. Cada aliento la alimenta. (3/3: -1 salud cada 2 decisiones)"
            )),
        }
    }

    // ------------------------------------------------------------ title, heroes, generations

    pub fn title_card(&mut self, has_save: bool) {
        let mut choices = vec![];
        if has_save {
            let gen = self.world.generation;
            let fam = self.world.family.clone();
            choices.push(ch(tr!("Continue the {} line (generation {})", "Continuar el linaje {} (generación {})", fam, gen), |g| match &g.hero {
                Some(h) if h.in_dungeon => {
                    g.note(tr!("You wake where you made camp.", "Despiertas donde acampaste."));
                    g.next_room()
                }
                Some(_) => g.town_card(),
                None => g.new_hero(None),
            }));
            choices.push(ch(tr!("Start a new bloodline", "Empezar un nuevo linaje"), |g| g.confirm_reset()));
        } else {
            choices.push(ch(tr!("Begin a bloodline", "Comenzar un linaje"), |g| {
                g.world = World::new(&mut g.rng);
                g.hero = None;
                g.new_hero(None);
            }));
        }
        let es = crate::i18n::es();
        choices.push(ch(if es { "English" } else { "Español" }, move |g| {
            crate::i18n::set_spanish(!es);
            g.title_card(has_save);
        }));
        let scene = Scene { kind: SceneKind::Title, biome: 0, count: 0, look: None, seed: 7, lit: true, home: HomeView::default() };
        self.show(Card {
            title: "Lineage Below".into(),
            body: tr!(
                "Beneath the village of {} the dungeon waits, and it remembers.\n\nEach life is one generation. What you take, break, free or leave behind stays that way for your children, and for theirs.",
                "Bajo la aldea de {} aguarda la mazmorra, y recuerda.\n\nCada vida es una generación. Lo que tomes, rompas, liberes o abandones seguirá así para tus hijos, y para los hijos de tus hijos.",
                VILLAGE
            ),
            scene,
            choices,
            tone: Tone::Calm,
            tick: false,
        });
    }

    fn confirm_reset(&mut self) {
        let scene = self.scene(SceneKind::Title);
        self.show(Card {
            title: tr!("Abandon this bloodline?", "¿Abandonar este linaje?"),
            body: tr!(
                "Every generation, every grudge and every regrown tree will be forgotten.",
                "Cada generación, cada rencor y cada árbol rebrotado serán olvidados."
            ),
            scene,
            choices: vec![
                ch(tr!("Yes, start over", "Sí, empezar de nuevo"), |g| {
                    crate::storage::remove(SAVE_KEY);
                    g.world = World::new(&mut g.rng);
                    g.hero = None;
                    g.new_hero(None);
                }),
                ch(tr!("No, go back", "No, volver"), |g| g.title_card(true)),
            ],
            tone: Tone::Grim,
            tick: false,
        });
    }

    /// Create the next hero: a chosen child, or a distant cousin if there are no children.
    pub fn new_hero(&mut self, child: Option<Child>) {
        let cousin = child.is_none() && !self.world.ancestors.is_empty();
        if cousin {
            self.world.family_gold /= 2;
        }
        self.world.children.clear();
        self.world.spouse = None;
        let home = self.world.home;
        let prev = self.world.ancestors.last().map(|a| a.name.clone());
        let r = &mut self.rng;
        let (female, given, age, relation, kin) = match (&child, &prev) {
            (Some(c), Some(p)) => {
                let rel = if c.female { bi!("daughter of {}", "hija de {}", p) } else { bi!("son of {}", "hijo de {}", p) };
                let kin = if c.female { bi!("Daughter", "Hija") } else { bi!("Son", "Hijo") };
                (c.female, c.name.clone(), 16, rel, kin)
            }
            (None, Some(p)) => {
                let female = r.chance(0.5);
                let (en, es, lo, hi) = match (r.range(0, 3), female) {
                    (0, false) => ("cousin", "primo", 16, 40),
                    (0, true) => ("cousin", "prima", 16, 40),
                    (1, false) => ("younger brother", "hermano menor", 16, 38),
                    (1, true) => ("younger sister", "hermana menor", 16, 38),
                    (2, false) => ("nephew", "sobrino", 16, 30),
                    (2, true) => ("niece", "sobrina", 16, 30),
                    (_, false) => ("uncle", "tío", 30, 50),
                    (_, true) => ("aunt", "tía", 30, 50),
                };
                let kin = crate::i18n::both(capitalize(en), capitalize(es));
                (female, given_name(r, female), r.range(lo, hi) as u32, crate::i18n::both(format!("{en} of {p}"), format!("{es} de {p}")), kin)
            }
            _ => {
                let female = r.chance(0.5);
                let rel = if female { bi!("founder of the line", "fundadora del linaje") } else { bi!("founder of the line", "fundador del linaje") };
                let kin = if female { bi!("Founder", "Fundadora") } else { bi!("Founder", "Fundador") };
                (female, given_name(r, female), r.range(16, 26) as u32, rel, kin)
            }
        };
        let mut traits: Vec<Trait> = child.as_ref().map(|c| vec![c.talent]).unwrap_or_default();
        let n_traits = if r.chance(0.5) || (home >= 3 && r.chance(0.5)) { 2 } else { 1 }.max(traits.len());
        while traits.len() < n_traits {
            let t = *r.pick(&ALL_TRAITS);
            let clash = matches!(
                (t, traits.first()),
                (Trait::Frail, Some(Trait::Hardy)) | (Trait::Hardy, Some(Trait::Frail)) | (Trait::Glutton, Some(Trait::Frugal)) | (Trait::Frugal, Some(Trait::Glutton))
            );
            if !traits.contains(&t) && !clash {
                traits.push(t);
            }
        }
        let (mut might, mut wits, mut luck, mut faith) = (r.range(2, 7), r.range(2, 7), r.range(2, 7), r.range(2, 7));
        let mut max_hp = 16 + r.range(0, 4) + if home >= 2 { 2 } else { 0 };
        if home >= 3 {
            might += 1;
            wits += 1;
            luck += 1;
            faith += 1;
        }
        for t in &traits {
            match t {
                Trait::Brave => might += 2,
                Trait::Scholar => wits += 3,
                Trait::Pious => faith += 3,
                Trait::Lucky => luck += 3,
                Trait::Frail => max_hp -= 4,
                Trait::Hardy => max_hp += 5,
                _ => {}
            }
        }
        // the family home shapes every heir
        if self.world.has_furn(Furn::Shrine) {
            faith += 2;
        }
        if self.world.has_furn(Furn::Bookshelf) {
            wits += 2;
        }
        if self.world.has_furn(Furn::Portraits) {
            luck += 2;
        }
        self.world.will = false;
        let rack = self.world.has_furn(Furn::WeaponRack);
        let gold = self.world.family_gold;
        self.world.family_gold = 0;
        let heirloom = self.world.heirloom.take();
        let mut h = Character {
            name: format!("{given} {}", self.world.family),
            female,
            relation,
            kin,
            look: match &child {
                Some(c) if c.look.set => c.look,
                _ => Appearance::random(&mut self.rng, female),
            },
            age,
            traits,
            might,
            wits,
            luck,
            faith,
            hp: max_hp,
            max_hp,
            hunger: 8,
            gold: gold + 10,
            pack: vec![Item::new(ItemId::StaleBread), Item::new(ItemId::StaleBread), Item::new(ItemId::Torch)],
            weapon: Some(Item::new(if rack { ItemId::IronSword } else { ItemId::RustedSword })),
            armor: None,
            depth: 0,
            in_dungeon: false,
            decisions: 0,
            food_used: 0,
            infection: 0,
            torch_left: 0,
            rooms_here: 0,
            dives: 0,
            earned: 0,
            life_decisions: 0,
            met: vec![],
            sketch: vec![],
            sketch_deep: 0,
            party: vec![],
        };
        let mut inherit = String::new();
        if cousin {
            inherit.push_str(&tr!(" With no children left behind, a relative takes up the name, and half the savings go to lawyers.", " Sin hijos, un pariente toma el apellido, y la mitad de los ahorros se va en abogados."));
        }
        if home > 0 || !self.world.businesses.is_empty() {
            inherit.push_str(&tr!(" The family estate passes to you.", " El patrimonio familiar pasa a ti."));
        }
        if gold > 0 {
            inherit.push_str(&tr!(" Your family leaves you {} gold.", " Tu familia te deja {} de oro.", gold));
        }
        if let Some(item) = heirloom {
            match item.def().kind {
                Kind::Weapon => h.weapon = Some(item),
                Kind::Armor => h.armor = Some(item),
                _ => h.pack.push(item),
            }
            inherit.push_str(&tr!(" You inherit the family heirloom: {}.", " Heredas la reliquia familiar: {}.", item.name()));
        }
        let traits_txt: Vec<String> = h.traits.iter().map(|t| format!("{} ({})", t.name(), t.desc())).collect();
        let body = tr!(
            "{}. Generation {} of {}. Age {}.\n\nTraits: {}.\nMight {}  Wits {}  Luck {}  Faith {}  Health {}.{}",
            "{}. Generación {} de {}. Edad {}.\n\nRasgos: {}.\nFuerza {}  Ingenio {}  Suerte {}  Fe {}  Salud {}.{}",
            capitalize(pick(&h.relation)),
            self.world.generation,
            VILLAGE,
            h.age,
            traits_txt.join(", "),
            h.might,
            h.wits,
            h.luck,
            h.faith,
            h.max_hp,
            inherit
        );
        let title = if child.is_some() || prev.is_none() {
            tr!("{} comes of age", "{} alcanza la mayoría de edad", h.name)
        } else {
            tr!("{} takes up the name", "{} toma el apellido", h.name)
        };
        let gen = self.world.generation;
        self.world.log(bi!("Gen {}: {} came of age.", "Gen {}: {} alcanzó la mayoría de edad.", gen, h.name));
        self.hero = Some(h);
        let scene = self.scene(SceneKind::Village);
        self.show(Card {
            title,
            body,
            scene,
            choices: vec![
                ch(tr!("Walk to the dungeon's mouth", "Caminar hasta la boca de la mazmorra"), |g| g.town_card()),
                ch(tr!("Change your appearance", "Cambiar tu aspecto"), |g| g.open_creator()),
            ],
            tone: Tone::Good,
            tick: false,
        });
    }

    /// The hero dies: record them as an ancestor, then advance one generation.
    pub fn die(&mut self, cause: String) {
        self.sfx.push(Sfx::Death);
        let Some(h) = self.hero.take() else { return };
        self.combat = None;
        self.overlay = Overlay::None;
        let fate = if !h.in_dungeon {
            Fate::Departed
        } else if h.infection > 0 || cause.contains("mycelium") {
            Fate::Sporebound
        } else if h.carries_cursed() {
            Fate::Hollowed
        } else {
            Fate::Resting
        };
        // children's `born_at` now becomes their age
        for c in self.world.children.iter_mut() {
            c.born_at = h.age.saturating_sub(c.born_at);
        }
        let spouse = self.world.spouse.take().unwrap_or_default();
        let items = if h.in_dungeon { h.all_items() } else { vec![] };
        let kept = if h.in_dungeon && !self.world.has_furn(Furn::Strongbox) { h.gold / 2 } else { h.gold };
        self.world.family_gold += kept;
        if !h.in_dungeon {
            self.world.heirloom = h.all_items().into_iter().filter(|i| !i.def().cursed).max_by_key(|i| i.base_value());
        }
        self.world.wealth_earned += h.earned;
        let gen = self.world.generation;
        let (c_en, c_es) = cause.split_once(SEP).unwrap_or((&cause, &cause));
        self.world.log(bi2(
            &format!("Gen {gen}: {} {c_en} at age {}.", h.name, h.age),
            &format!("Gen {gen}: {} {c_es} a los {} años.", h.name, h.age),
        ));
        self.world.ancestors.push(Ancestor {
            name: h.name.clone(),
            generation: gen,
            cause: cause.clone(),
            relation: h.relation.clone(),
            female: h.female,
            age: h.age,
            depth: h.depth.max(1),
            items,
            fate,
            kin: h.kin.clone(),
            spouse,
            children: self.world.children.clone(),
            sketch: h.sketch.clone(),
            sketch_deep: h.sketch_deep,
        });
        let fate_txt = match fate {
            Fate::Sporebound => tr!(
                "The spores will not let the body rest. Something wearing your face still walks below.",
                "Las esporas no dejan descansar el cuerpo. Algo con tu rostro aún camina allá abajo."
            ),
            Fate::Hollowed => tr!(
                "The cursed blade is still in the dead hand. It will not stay down.",
                "La hoja maldita sigue en la mano muerta. No se quedará en el suelo."
            ),
            Fate::Resting => tr!(
                "The body lies where it fell, gear and all, for someone of your blood to find.",
                "El cuerpo yace donde cayó, con todo su equipo, esperando a alguien de tu sangre."
            ),
            _ => tr!("Mourned in the village. The family keeps what you left behind.", "Llorado en la aldea. La familia guarda lo que dejaste."),
        };
        let body = tr!(
            "{} {}, aged {}.\n\n{}\n\nThe family keeps {} gold.",
            "{} {}, a los {} años.\n\n{}\n\nLa familia conserva {} de oro.",
            h.name,
            pick(&cause),
            h.age,
            fate_txt,
            kept
        );
        let scene = Scene { kind: SceneKind::Title, biome: biome_of_depth(h.depth), count: 0, look: None, seed: 3, lit: true, home: HomeView::default() };
        self.show(Card {
            title: tr!("{} is dead", "{} ha muerto", h.first_name()),
            body,
            scene,
            choices: vec![ch(tr!("One generation passes...", "Pasa una generación..."), |g| g.generation_card())],
            tone: Tone::Grim,
            tick: false,
        });
    }

    fn generation_card(&mut self) {
        let lines = self.advance_generation();
        let body = if lines.is_empty() { tr!("The years pass quietly.", "Los años pasan en calma.") } else { lines.join("\n\n") };
        let scene = Scene { kind: SceneKind::Title, biome: 0, count: 0, look: None, seed: 11, lit: true, home: HomeView::default() };
        self.show(Card {
            title: tr!("Generation {}", "Generación {}", self.world.generation),
            body,
            scene,
            choices: vec![ch(tr!("Meet your heir", "Conocer a tu heredero"), |g| g.heir_card())],
            tone: Tone::Calm,
            tick: false,
        });
    }

    /// The world moves forward one generation. Returns the chronicle lines to show.
    pub fn advance_generation(&mut self) -> Vec<String> {
        self.sfx.push(Sfx::Bell);
        let mut out = vec![];
        self.world.generation += 1;
        let gen = self.world.generation;

        for r in self.world.resources.iter_mut() {
            if r.regrow_in > 0 {
                r.regrow_in -= 1;
                if r.regrow_in == 0 {
                    r.stock = r.max;
                    out.push(match r.id.as_str() {
                        "ember_fig" => tr!("The Ember Fig tree in the Crypts bears fruit again.", "La higuera de ascua de las Criptas vuelve a dar fruto."),
                        "glowcaps" => tr!("Glowcaps have crept back over the Grotto's ashes.", "Los hongos brillantes han vuelto a cubrir las cenizas de la Gruta."),
                        "silver_vein" => tr!("Miners say the silver vein has been found again, deeper in the rock.", "Los mineros dicen que la veta de plata ha reaparecido, más adentro."),
                        "pearl_bed" => tr!("Pearls have grown back in the Drowned Vault's pools.", "Las perlas han vuelto a crecer en los estanques de la Bóveda."),
                        "frost_lilies" => tr!("Frost lilies bloom again in the Rimefrost ice.", "Los lirios de escarcha vuelven a florecer en el hielo."),
                        "obsidian" => tr!("The Forge's lava has cooled into fresh obsidian.", "La lava de la Forja se ha enfriado en obsidiana nueva."),
                        "temple_idols" => tr!("Temple priests' ghosts have set new idols on the altars below.", "Los fantasmas de los sacerdotes han puesto nuevos ídolos en los altares."),
                        _ => tr!("The pale hive in the Grotto is humming again.", "La colmena pálida de la Gruta vuelve a zumbar."),
                    });
                }
            } else if r.stock < r.max {
                r.stock += 1;
            }
        }

        let mut ended = vec![];
        self.world.events.retain_mut(|e| {
            e.gens_left = e.gens_left.saturating_sub(1);
            if e.gens_left == 0 {
                ended.push(world_event(e.kind).name.t());
                false
            } else {
                true
            }
        });
        for n in ended {
            out.push(tr!("{} has ended.", "{} ha terminado.", n));
        }

        let rolls = self.rng.chance(0.6) as u32 + self.rng.chance(0.2) as u32;
        for _ in 0..rolls {
            let k = *self.rng.pick(&RANDOM_EVENTS);
            if self.world.has_event(k) {
                continue;
            }
            let opposite = match k {
                WorldEventKind::Drought => Some(WorldEventKind::Bounty),
                WorldEventKind::Bounty => Some(WorldEventKind::Drought),
                WorldEventKind::EmpireRise => Some(WorldEventKind::WarlordRaids),
                WorldEventKind::WarlordRaids => Some(WorldEventKind::EmpireRise),
                _ => None,
            };
            if let Some(o) = opposite {
                if self.world.has_event(o) {
                    self.world.events.retain(|e| e.kind != o);
                    if o == WorldEventKind::EmpireRise {
                        out.push(tr!("The Aurelian Pact collapses. Its garrisons march away.", "El Pacto Aureliano se derrumba. Sus guarniciones se marchan."));
                    }
                }
            }
            let def = world_event(k);
            self.world.events.push(ActiveEvent { kind: k, gens_left: def.gens });
            out.push(format!("{}: {}", def.name.t(), def.announce.t()));
            self.world.log(bi2(&format!("Gen {gen}: {}.", def.name.0), &format!("Gen {gen}: {}.", def.name.1)));
        }

        let bloom = self.world.has_event(WorldEventKind::SporeBloom);
        let spores = self.world.spores();
        for a in self.world.ancestors.iter_mut() {
            if a.fate != Fate::Resting {
                continue;
            }
            let p = if bloom { 0.4 } else if biome_of_depth(a.depth) == 1 { 0.3 * spores } else { 0.0 };
            if self.rng.chance(p) {
                a.fate = Fate::Sporebound;
                out.push(tr!("Spores found the body of {}. It no longer lies still.", "Las esporas encontraron el cuerpo de {}. Ya no yace quieto.", a.name));
            }
        }

        self.estate_generation(&mut out);

        if self.world.flag("prisoner_freed") && !self.world.flag("stall_open") {
            self.world.set_flag("stall_open");
            out.push(tr!(
                "The prisoner your family freed has opened a trading stall in the dungeon's halls.",
                "El prisionero que tu familia liberó ha abierto un puesto de comercio en las salas de la mazmorra."
            ));
        }
        out
    }

    // ------------------------------------------------------------ town

    pub fn town_card(&mut self) {
        self.combat = None;
        let world_events: Vec<&str> = self.world.events.iter().map(|e| world_event(e.kind).name.t()).collect();
        let h = self.h();
        h.in_dungeon = false;
        let age = h.age;
        let name = h.first_name().to_string();
        let mut body = tr!(
            "{} stands at the mouth of the dungeon above {}. Age {}.",
            "{} está en la boca de la mazmorra, sobre {}. Edad {}.",
            name,
            VILLAGE,
            age
        );
        if !world_events.is_empty() {
            body.push_str(&tr!("\n\nThese days: {}.", "\n\nEn estos tiempos: {}.", world_events.join("; ")));
        }
        let choices = vec![
            ch(tr!("Descend into the dungeon", "Descender a la mazmorra"), |g| g.route_card()),
            ch(tr!("Visit the market and smithy", "Visitar el mercado y la herrería"), |g| g.overlay = Overlay::Buy),
            ch(tr!("Home, family and business", "Hogar, familia y negocios"), |g| g.estate_card()),
            ch(tr!("Read the family chronicle", "Leer la crónica familiar"), |g| g.overlay = Overlay::Chronicle),
            ch(tr!("Retire and pass on the family name", "Retirarse y legar el apellido"), |g| g.retire()),
        ];
        let scene = self.scene(SceneKind::Village);
        self.show(Card { title: VILLAGE.into(), body, scene, choices, tone: Tone::Calm, tick: false });
    }

    fn route_card(&mut self) {
        self.route_page(0)
    }

    /// Choose a realm to enter. With many routes known they are shown three at a time.
    fn route_page(&mut self, page: usize) {
        let realms: Vec<usize> = (0..BIOMES.len()).filter(|i| *i == 0 || self.world.realms.contains(&(*i as u32))).collect();
        let mut entries: Vec<(String, u32)> = vec![];
        if let Some(d) = self.map_shortcut() {
            entries.push((tr!("Follow the family map to depth {}", "Seguir el mapa familiar hasta la profundidad {}", d), d));
        }
        let party = self.party_len();
        for &i in &realms {
            let depth = i as u32 * ROOMS_PER_BIOME + 1;
            let name = BIOMES[i].name.t();
            let label = if i == 0 {
                tr!("Enter {}", "Entrar en {}", name)
            } else {
                match realm_need(i) {
                    Some(need) if !self.hero.as_ref().map(|h| h.has(need)).unwrap_or(false) => {
                        tr!("Route to {} (no {})", "Ruta a {} (sin {})", name, item(need).name.t())
                    }
                    _ => tr!("Take the family route to {}", "Tomar la ruta familiar a {}", name),
                }
            };
            entries.push((label, depth));
        }
        if entries.len() == 1 {
            return self.descend(1);
        }
        let per = if entries.len() <= 4 { 4 } else { 3 };
        let pages = entries.len().div_ceil(per);
        let page = page % pages;
        let mut choices = vec![];
        for (label, depth) in entries.into_iter().skip(page * per).take(per) {
            let need = crate::party::party_need(biome_of_depth(depth));
            if party < need {
                let hint = if need == 1 {
                    tr!("Needs 1 companion; you have none. Hire family under Party.", "Necesita 1 acompañante; no tienes ninguno. Contrata familia en Grupo.")
                } else {
                    tr!("Needs {} companions; you have {}. Hire family under Party.", "Necesita {} acompañantes; tienes {}. Contrata familia en Grupo.", need, party)
                };
                choices.push(ch_req(label, hint, false, move |g| g.descend(depth)));
            } else {
                choices.push(ch(label, move |g| g.descend(depth)));
            }
        }
        if pages > 1 {
            choices.push(ch(tr!("Other routes...", "Otras rutas..."), move |g| g.route_page(page + 1)));
        }
        choices.push(ch(tr!("Not today", "Hoy no"), |g| g.town_card()));
        let scene = self.scene(SceneKind::Village);
        self.show(Card {
            title: tr!("Which way down?", "¿Por dónde bajar?"),
            body: tr!(
                "Your family has mapped routes to deeper realms. Each realm has its own dangers and needs.",
                "Tu familia ha trazado rutas a reinos más profundos. Cada reino tiene sus peligros y necesidades."
            ),
            scene,
            choices,
            tone: Tone::Calm,
            tick: false,
        });
    }

    pub fn descend(&mut self, depth: u32) {
        self.sfx.push(Sfx::Steps);
        let h = self.h();
        h.in_dungeon = true;
        h.depth = depth;
        h.rooms_here = 0;
        h.food_used = 0;
        h.decisions = 0;
        h.dives += 1;
        let b = biome_of_depth(depth);
        self.descend_perks();
        self.notes.push(tr!("You descend into {}. {}", "Desciendes a {}. {}", BIOMES[b].name.t(), BIOMES[b].blurb.t()));
        self.party_set_out();
        if b == 1 && !self.h().has(ItemId::SporeMask) {
            self.note(tr!("Without a spore mask, every breath here is a risk.", "Sin máscara de esporas, cada respiración aquí es un riesgo."));
        }
        if b == 2 && !self.h().has(ItemId::Torch) {
            self.note(tr!("You have no torch. The Vault is utterly dark.", "No tienes antorcha. La Bóveda está completamente a oscuras."));
        }
        if b >= 3 {
            if let Some(need) = realm_need(b) {
                if !self.h().has(need) {
                    self.note(tr!("You came without a {}. This realm will make you pay for it.", "Has venido sin {}. Este reino te lo hará pagar.", item(need).name.t()));
                }
            }
        }
        self.last_room = 255;
        self.next_room();
    }

    pub fn retire(&mut self) {
        let scene = self.scene(SceneKind::Village);
        let gold = self.h().gold;
        self.show(Card {
            title: tr!("Lay down the torch?", "¿Dejar la antorcha?"),
            body: tr!(
                "You will live out your days in {}. Your heir inherits all {} gold, the estate and your finest possession. One generation will pass.",
                "Vivirás tus días en {}. Tu heredero recibe los {} de oro, el patrimonio y tu mejor posesión. Pasará una generación.",
                VILLAGE,
                gold
            ),
            scene,
            choices: vec![
                ch(tr!("Retire", "Retirarse"), |g| {
                    let more = g.rng.range(8, 30) as u32;
                    g.h().age += more;
                    g.die(bi!("died peacefully in old age", "murió en paz, ya anciano"));
                }),
                ch(tr!("Not yet", "Todavía no"), |g| g.town_card()),
            ],
            tone: Tone::Calm,
            tick: false,
        });
    }

    /// Leaving the dungeon early costs as much food as the descent did.
    pub fn leave_prompt(&mut self) {
        let Some(h) = &self.hero else { return };
        if !h.in_dungeon || self.combat.is_some() || self.card.title.is_empty() {
            return;
        }
        let cost = self.climb_cost();
        let h = self.hero.as_ref().unwrap();
        let hunger = h.hunger;
        let food_in_pack: i32 = h.pack.iter().map(|i| i.def().food).sum();
        let mut body = tr!(
            "The way up is known and quicker than the way down: it costs {} food (half of the {} you have eaten down here). You have {} in your belly and {} more in your pack.",
            "El camino de subida es conocido y más rápido que la bajada: cuesta {} de comida (la mitad de los {} que has comido aquí abajo). Tienes {} en el estómago y {} más en la mochila.",
            cost,
            h.food_used,
            hunger,
            food_in_pack
        );
        if h.has(ItemId::Rope) || self.mapped(h.depth) {
            body.push_str(&tr!(" (Your rope or family map already shortens the climb.)", " (Tu cuerda o el mapa familiar ya acortan la subida.)"));
        }
        let short = cost - hunger - food_in_pack;
        if short > 0 {
            body.push_str(&tr!(
                "\n\nYou are {} food short. Each missing meal costs about 2 health on the climb, but you will crawl out alive.",
                "\n\nTe faltan {} de comida. Cada comida que falte cuesta unos 2 de salud al subir, pero saldrás arrastrándote con vida.",
                short
            ));
        }
        // keep the current room so "stay" can return to it
        let old = std::mem::replace(&mut self.card, blank_card());
        let scene = old.scene;
        let mut old_slot = Some(old);
        self.show(Card {
            title: tr!("Climb back to the surface?", "¿Volver a la superficie?"),
            body,
            scene,
            choices: vec![
                ch(tr!("Climb out", "Subir"), |g| g.climb_out()),
                ch(tr!("Stay below", "Quedarse abajo"), move |g| {
                    if let Some(c) = old_slot.take() {
                        g.card = c;
                        g.card_id += 1;
                    }
                }),
            ],
            tone: Tone::Calm,
            tick: false,
        });
    }

    /// Food the climb to the surface costs: half of what was eaten on the way down, less one
    /// for a rope (shafts straight up) and one if this level is on the family map.
    pub fn climb_cost(&self) -> i32 {
        let Some(h) = &self.hero else { return 0 };
        let mut c = (h.food_used as i32 + 1) / 2;
        if h.has(ItemId::Rope) {
            c -= 1;
        }
        if self.mapped(h.depth) {
            c -= 1;
        }
        c.max(0)
    }

    fn climb_out(&mut self) {
        let mut cost = self.climb_cost();
        let mut lines = vec![];
        // spend the belly first, then eat from the pack (cheapest food first)
        let h = self.h();
        let from_belly = cost.min(h.hunger);
        h.hunger -= from_belly;
        cost -= from_belly;
        while cost > 0 {
            let h = self.h();
            let best = h.pack.iter().enumerate().filter(|(_, i)| i.def().food > 0).min_by_key(|(_, i)| i.base_value()).map(|(p, _)| p);
            let Some(p) = best else { break };
            let it = h.pack.remove(p);
            let f = it.def().food;
            if f > cost {
                h.hunger = (h.hunger + f - cost).min(HUNGER_MAX);
                cost = 0;
            } else {
                cost -= f;
            }
            lines.push(tr!("You eat the {} on the way.", "Te comes {} por el camino.", it.name()));
        }
        let depth = self.h().depth;
        let mut lost = 0;
        while cost > 0 {
            let luck = self.h().luck;
            if self.rng.chance(0.2 + luck as f32 * 0.02) {
                lines.push(tr!(
                    "You find a nest of beetles and eat them raw. It is enough to keep going.",
                    "Encuentras un nido de escarabajos y te los comes crudos. Basta para seguir."
                ));
            } else {
                // the climb weakens you but never kills: you crawl out at worst with 1 health
                let h = self.h();
                let before = h.hp;
                h.hp = (h.hp - 2).max(1);
                lost += before - h.hp;
            }
            cost -= 1;
        }
        if lost > 0 {
            lines.push(tr!("Hunger gnaws at you all the way up. (-{} health)", "El hambre te roe durante toda la subida. (-{} salud)", lost));
        }
        let h = self.h();
        h.in_dungeon = false;
        h.torch_left = 0;
        let infected = h.infection > 0;
        if infected {
            lines.push(tr!("The spore rot still itches under your skin.", "La podredumbre aún te pica bajo la piel."));
        }
        lines.insert(0, tr!("You haul yourself out into daylight.", "Sales a rastras a la luz del día."));
        if let Some(t) = self.ink_map() {
            lines.push(t);
        }
        self.world.deepest = self.world.deepest.max(depth);
        // old age catches up with everyone
        let age = self.h().age;
        if age > 50 && self.rng.chance((age - 50) as f32 * 0.04) {
            self.die(bi!("died in their sleep, old and tired", "murió mientras dormía, viejo y cansado"));
            return;
        }
        let text = lines.join(" ");
        self.town_card();
        self.card.body = format!("{text}\n\n{}", self.card.body);
    }

    // ------------------------------------------------------------ market and pack

    pub fn sell_price(&self, item: &Item) -> u32 {
        let d = item.def();
        let mut p = item.base_value() as f32 * self.world.sell_mult(d.kind);
        if self.hero.as_ref().map(|h| h.has_trait(Trait::Greedy)).unwrap_or(false) {
            p *= 1.15;
        }
        if d.cursed {
            p *= 1.3; // collectors love a cursed thing
        }
        if self.world.has_biz(Biz::TradingHouse) {
            p *= 1.2;
        }
        if d.kind == Kind::Herb && self.world.has_biz(Biz::Apothecary) {
            p *= 1.3;
        }
        p.round().max(1.0) as u32
    }

    pub fn buy_price(&self, idx: usize) -> u32 {
        let (id, base) = MARKET_STOCK[idx];
        let own = if self.world.has_biz(Biz::TradingHouse) { 0.85 } else { 1.0 };
        (base as f32 * self.world.buy_mult(item(id).kind) * own).round().max(1.0) as u32
    }

    pub fn upgrade_cost(&self, it: &Item) -> u32 {
        let own = if self.world.has_biz(Biz::Smithy) { 0.7 } else { 1.0 };
        ((12.0 + it.def().value as f32 * 0.4) * (it.lvl as f32 + 1.0) * self.world.smith_mult() * own).round() as u32
    }

    fn stat_line(it: &Item) -> String {
        let d = it.def();
        match d.kind {
            Kind::Food | Kind::Herb => tr!("+{} food. ", "+{} comida. ", d.food),
            Kind::Weapon => tr!("+{} attack. ", "+{} ataque. ", it.attack()),
            Kind::Armor => tr!("+{} defence. ", "+{} defensa. ", it.defense()),
            Kind::Potion => tr!("+{} health. ", "+{} salud. ", d.heal),
            _ => String::new(),
        }
    }

    pub fn rows(&self) -> Vec<Row> {
        let Some(h) = &self.hero else { return vec![] };
        let mut rows = vec![];
        match self.overlay {
            Overlay::Pack => {
                use crate::naming::RenameTarget;
                let slots = [(tr!("Weapon", "Arma"), h.weapon, RenameTarget::Weapon), (tr!("Armour", "Armadura"), h.armor, RenameTarget::Armor)];
                for (slot, it, target) in slots {
                    if let Some(it) = it {
                        rows.push(Row { head: false,
                            icon: Some(it),
                            label: format!("{slot}: {}", it.name()),
                            sub: format!("{}{}", Self::stat_line(&it), it.def().desc.t()),
                            buttons: vec![(tr!("Name", "Nombrar"), true, RowAct::Rename(target))],
                        });
                    }
                }
                for (i, it) in h.pack.iter().enumerate() {
                    let d = it.def();
                    let mut b = vec![];
                    match d.kind {
                        Kind::Food | Kind::Herb => b.push((tr!("Eat", "Comer"), true, RowAct::Use(i))),
                        Kind::Potion => b.push((tr!("Drink", "Beber"), true, RowAct::Use(i))),
                        Kind::Weapon | Kind::Armor => {
                            b.push((tr!("Equip", "Equipar"), true, RowAct::Equip(i)));
                            b.push((tr!("Name", "Nombrar"), true, RowAct::Rename(RenameTarget::Pack(i))));
                        }
                        _ => {}
                    }
                    b.push((tr!("Drop", "Tirar"), true, RowAct::Drop(i)));
                    rows.push(Row { head: false, icon: Some(*it), label: it.name(), sub: format!("{}{}", Self::stat_line(it), d.desc.t()), buttons: b });
                }
            }
            Overlay::Sell => {
                for (i, it) in h.pack.iter().enumerate() {
                    let p = self.sell_price(it);
                    rows.push(Row { head: false,
                        icon: Some(*it),
                        label: it.name(),
                        sub: tr!("Worth {} gold in calmer times.", "Vale {} de oro en tiempos tranquilos.", it.base_value()),
                        buttons: vec![(tr!("Sell: {} gold", "Vender: {} oro", p), true, RowAct::Sell(i))],
                    });
                }
                if let Some(w) = h.weapon {
                    rows.push(Row { head: false,
                        icon: Some(w),
                        label: tr!("{} (equipped)", "{} (equipada)", w.name()),
                        sub: tr!("Your weapon.", "Tu arma."),
                        buttons: vec![(tr!("Sell: {} gold", "Vender: {} oro", self.sell_price(&w)), true, RowAct::SellWeapon)],
                    });
                }
                if let Some(a) = h.armor {
                    rows.push(Row { head: false,
                        icon: Some(a),
                        label: tr!("{} (equipped)", "{} (equipada)", a.name()),
                        sub: tr!("Your armour.", "Tu armadura."),
                        buttons: vec![(tr!("Sell: {} gold", "Vender: {} oro", self.sell_price(&a)), true, RowAct::SellArmor)],
                    });
                }
            }
            Overlay::Buy => {
                for (i, (id, _)) in MARKET_STOCK.iter().enumerate() {
                    let it = Item::new(*id);
                    let p = self.buy_price(i);
                    let d = it.def();
                    // say plainly what the purchase changes
                    let worth = match d.kind {
                        Kind::Food => tr!("{:.2} gold per food point. ", "{:.2} oro por punto de comida. ", p as f32 / d.food.max(1) as f32),
                        Kind::Weapon => {
                            let now = h.weapon.map(|w| w.attack()).unwrap_or(0);
                            if it.attack() > now {
                                tr!("+{} attack over what you carry. ", "+{} de ataque sobre lo que llevas. ", it.attack() - now)
                            } else {
                                tr!("No better than your weapon. ", "No mejora tu arma. ")
                            }
                        }
                        Kind::Armor => {
                            let now = h.armor.map(|a| a.defense()).unwrap_or(0);
                            if it.defense() > now {
                                tr!("Blocks {} more damage per hit. ", "Bloquea {} de daño más por golpe. ", it.defense() - now)
                            } else {
                                tr!("No better than your armour. ", "No mejora tu armadura. ")
                            }
                        }
                        _ => String::new(),
                    };
                    rows.push(Row { head: false,
                        icon: Some(it),
                        label: it.name(),
                        sub: format!("{}{}{}", Self::stat_line(&it), worth, d.desc.t()),
                        buttons: vec![(tr!("Buy: {} gold", "Comprar: {} oro", p), h.gold >= p && h.pack.len() < PACK_SIZE, RowAct::Buy(i))],
                    });
                }
            }
            Overlay::Smith => {
                let ore = h.has(ItemId::SilverOre);
                let slots = [(tr!("Weapon", "Arma"), h.weapon, RowAct::UpgradeWeapon), (tr!("Armour", "Armadura"), h.armor, RowAct::UpgradeArmor)];
                for (slot, it, act) in slots {
                    match it {
                        Some(it) if it.lvl < max_level(it.id) => {
                            let mut c = self.upgrade_cost(&it);
                            if ore {
                                c /= 2;
                            }
                            let tip = if ore {
                                tr!(" Uses one Silver Ore for half price.", " Usa una Mena de Plata a mitad de precio.")
                            } else {
                                tr!(" Bring Silver Ore to halve the price.", " Trae Mena de Plata para pagar la mitad.")
                            };
                            rows.push(Row { head: false,
                                icon: Some(it),
                                label: format!("{slot}: {}", it.name()),
                                sub: format!("{}{}", tr!("Upgrade to +{} (max +{}): one more point.", "Mejorar a +{} (máx. +{}): un punto más.", it.lvl + 1, max_level(it.id)), tip),
                                buttons: vec![(tr!("Upgrade: {} gold", "Mejorar: {} oro", c), h.gold >= c, act)],
                            });
                        }
                        Some(it) => rows.push(Row { head: false, icon: Some(it), label: format!("{slot}: {}", it.name()), sub: tr!("Fully upgraded.", "Mejorado al máximo."), buttons: vec![] }),
                        None => rows.push(Row { head: false,
                            icon: None,
                            label: tr!("{}: none", "{}: ninguna", slot),
                            sub: tr!("Buy one at the market first.", "Compra una en el mercado primero."),
                            buttons: vec![],
                        }),
                    }
                }
            }
            Overlay::Chronicle => {
                let w = &self.world;
                rows.push(Row { head: false,
                    icon: None,
                    label: tr!("The {} line, generation {}", "El linaje {}, generación {}", w.family, w.generation),
                    sub: tr!(
                        "Deepest descent: {}. Wealth earned: {} gold. Realms mapped: {}.",
                        "Descenso más hondo: {}. Riqueza ganada: {} de oro. Reinos trazados: {}.",
                        w.deepest,
                        w.wealth_earned,
                        w.realms.len()
                    ),
                    buttons: vec![],
                });
                for e in &w.events {
                    let d = world_event(e.kind);
                    rows.push(Row { head: false,
                        icon: None,
                        label: d.name.t().into(),
                        sub: tr!("{} ({} more generations)", "{} ({} generaciones más)", d.announce.t(), e.gens_left),
                        buttons: vec![],
                    });
                }
                for r in &w.resources {
                    if r.regrow_in > 0 {
                        rows.push(Row { head: false,
                            icon: None,
                            label: tr!("{}: depleted", "{}: agotado", resource_name(&r.id)),
                            sub: tr!(
                                "Stripped by {} in generation {}. Regrows in {} generations.",
                                "Agotado por {} en la generación {}. Se recupera en {} generaciones.",
                                r.depleted_by,
                                r.depleted_gen,
                                r.regrow_in
                            ),
                            buttons: vec![],
                        });
                    }
                }
                for line in w.chronicle.iter().rev().take(30) {
                    rows.push(Row { head: false, icon: None, label: pick(line).to_string(), sub: String::new(), buttons: vec![] });
                }
            }
            Overlay::Tree => {
                let w = &self.world;
                rows.push(Row { head: false,
                    icon: None,
                    label: tr!("The {} family tree", "Árbol familiar de los {}", w.family),
                    sub: tr!("{} generations. Each head of the family, from the founder down.", "{} generaciones. Cada cabeza de familia, desde el fundador.", w.generation),
                    buttons: vec![],
                });
                for a in w.ancestors.iter() {
                    let fate = match a.fate {
                        Fate::Resting => tr!("lies unburied below", "yace sin sepultura allá abajo"),
                        Fate::Sporebound => tr!("walks below, taken by spores", "camina abajo, tomado por las esporas"),
                        Fate::Hollowed => tr!("walks below, held by the cursed blade", "camina abajo, preso de la hoja maldita"),
                        Fate::Departed => tr!("buried in the village", "enterrado en la aldea"),
                        Fate::Buried => tr!("laid to rest below by kin", "sepultado abajo por su familia"),
                        Fate::Looted => tr!("bones picked clean by kin", "huesos despojados por su familia"),
                        Fate::Freed => tr!("put to rest by kin", "liberado por su familia"),
                    };
                    rows.push(Row { head: false,
                        icon: None,
                        label: tr!("Gen {}  {}", "Gen {}  {}", a.generation, a.name),
                        sub: tr!(
                            "{}. {} at {}, depth {}. Now {}.",
                            "{}. {} a los {}, profundidad {}. Ahora {}.",
                            capitalize(pick(&a.relation)),
                            capitalize(a.cause_text()),
                            a.age,
                            a.depth,
                            fate
                        ),
                        buttons: vec![],
                    });
                }
                if let Some(h) = &self.hero {
                    rows.push(Row { head: false,
                        icon: None,
                        label: tr!("Gen {}  {} (you)", "Gen {}  {} (tú)", w.generation, h.name),
                        sub: tr!("{}. Age {}.", "{}. Edad {}.", capitalize(pick(&h.relation)), h.age),
                        buttons: vec![],
                    });
                    if let Some(s) = &w.spouse {
                        rows.push(Row { head: false, icon: None, label: format!("   + {s}"), sub: tr!("Spouse", "Cónyuge"), buttons: vec![] });
                    }
                    for c in &w.children {
                        let rel = if c.female { tr!("Daughter", "Hija") } else { tr!("Son", "Hijo") };
                        rows.push(Row { head: false, icon: None, label: format!("   > {}", c.name), sub: format!("{rel}. {}: {}", c.talent.name(), c.talent.desc()), buttons: vec![] });
                    }
                }
            }
            Overlay::Estate => rows = self.estate_rows(),
            Overlay::Shops => rows = self.shop_rows(),
            Overlay::Party => rows = self.party_rows(),
            Overlay::Map | Overlay::Rename => {}
            Overlay::Look => {
                let look = h.look;
                for (i, (part, opts)) in LOOK_PARTS.iter().enumerate() {
                    let v = look.get(i) as usize;
                    rows.push(Row { head: false,
                        icon: None,
                        label: format!("{}: {}", part.t(), opts[v.min(opts.len() - 1)].t()),
                        sub: format!("{} / {}", v + 1, opts.len()),
                        buttons: vec![("<".to_string(), true, RowAct::Look(i, false)), (">".to_string(), true, RowAct::Look(i, true))],
                    });
                }
                rows.push(Row { head: false, icon: None, label: tr!("Surprise me", "Sorpréndeme"), sub: tr!("A random look.", "Un aspecto al azar."), buttons: vec![(tr!("Roll", "Tirar"), true, RowAct::LookRandom)] });
            }
            Overlay::None => {}
        }
        rows
    }

    pub fn row_act(&mut self, act: RowAct) {
        self.notice.clear();
        match act {
            RowAct::BuyHome | RowAct::BuyBiz(_) | RowAct::BuyFurn(_) => self.estate_act(act),
            RowAct::Rename(t) => self.open_rename(t),
            RowAct::HireChild(_) | RowAct::HireKin(_) | RowAct::Dismiss(_) => self.party_act(act),
            RowAct::ShopWork(_) | RowAct::ShopPrice(..) | RowAct::ShopUpgrade(_) | RowAct::ShopHire(_) => self.shop_act(act),
            RowAct::Look(part, fwd) => {
                let n = LOOK_PARTS[part].1.len() as u8;
                let h = self.h();
                let v = h.look.get(part);
                h.look.set_part(part, if fwd { v + 1 } else { v + n - 1 });
                self.card.scene = self.mirror_scene();
            }
            RowAct::LookRandom => {
                let female = self.h().female;
                let look = Appearance::random(&mut self.rng, female);
                self.h().look = look;
                self.card.scene = self.mirror_scene();
            }
            RowAct::Use(i) => {
                let it = self.h().pack.remove(i);
                let d = it.def();
                self.feed(d.food);
                self.heal(d.heal);
                self.notice = tr!("You eat the {}.", "Te comes {}.", d.name.t());
                if it.id == ItemId::Draught {
                    self.notice = tr!("The draught burns going down.", "El tónico quema al bajar.");
                    if self.h().infection > 0 {
                        self.h().infection -= 1;
                        self.notice.push_str(&tr!(" Some of the spore rot burns away.", " Parte de la podredumbre se quema."));
                    }
                }
                if it.id == ItemId::Glowcap && self.rng.chance(0.35) {
                    let before = std::mem::take(&mut self.notes);
                    self.infect();
                    self.notice = format!("{} {}", tr!("It tastes of damp earth...", "Sabe a tierra húmeda..."), self.notes.join(" "));
                    self.notes = before;
                    if self.dead() {
                        self.die(self.cause.clone());
                    }
                }
            }
            RowAct::Equip(i) => {
                let h = self.h();
                let it = h.pack.remove(i);
                let old = if it.def().kind == Kind::Weapon { h.weapon.replace(it) } else { h.armor.replace(it) };
                if let Some(o) = old {
                    h.pack.push(o);
                }
                self.notice = tr!("You equip the {}.", "Te equipas: {}.", it.name());
            }
            RowAct::Drop(i) => {
                let it = self.h().pack.remove(i);
                self.notice = tr!("You leave the {} behind.", "Dejas {} atrás.", it.name());
            }
            RowAct::Sell(i) => {
                let it = self.h().pack[i];
                let p = self.sell_price(&it);
                let h = self.h();
                h.pack.remove(i);
                h.gold += p;
                h.earned += p;
                if it.id == ItemId::CursedBlade {
                    self.world.flags.retain(|f| f != "blade_taken");
                    self.notice = tr!(
                        "The collector pays {} gold and hurries off. They say the blade found its way back to its altar.",
                        "El coleccionista paga {} de oro y se marcha deprisa. Dicen que la hoja volvió sola a su altar.",
                        p
                    );
                } else {
                    self.notice = tr!("Sold the {} for {} gold.", "Vendiste {} por {} de oro.", it.name(), p);
                }
            }
            RowAct::SellWeapon | RowAct::SellArmor => {
                let it = if act == RowAct::SellWeapon { self.h().weapon.take() } else { self.h().armor.take() };
                if let Some(it) = it {
                    let p = self.sell_price(&it);
                    let h = self.h();
                    h.gold += p;
                    h.earned += p;
                    self.notice = tr!("Sold the {} for {} gold.", "Vendiste {} por {} de oro.", it.name(), p);
                }
            }
            RowAct::Buy(i) => {
                let p = self.buy_price(i);
                let h = self.h();
                if h.gold >= p && h.pack.len() < PACK_SIZE {
                    h.gold -= p;
                    h.pack.push(Item::new(MARKET_STOCK[i].0));
                    self.notice = tr!("Bought: {}.", "Comprado: {}.", item(MARKET_STOCK[i].0).name.t());
                }
            }
            RowAct::UpgradeWeapon | RowAct::UpgradeArmor => {
                let it = if act == RowAct::UpgradeWeapon { self.h().weapon } else { self.h().armor };
                if let Some(it) = it {
                    let mut c = self.upgrade_cost(&it);
                    let ore = self.h().has(ItemId::SilverOre);
                    if ore {
                        c /= 2;
                    }
                    let h = self.h();
                    if h.gold >= c && it.lvl < max_level(it.id) {
                        h.gold -= c;
                        if ore {
                            h.take(ItemId::SilverOre);
                        }
                        let slot = if act == RowAct::UpgradeWeapon { &mut h.weapon } else { &mut h.armor };
                        if let Some(s) = slot {
                            s.lvl += 1;
                            let n = s.name();
                            self.notice = tr!("The smith hands back your {}.", "El herrero te devuelve: {}.", n);
                            self.sfx.push(Sfx::Anvil);
                        }
                    }
                }
            }
        }
        self.save();
    }

    // ------------------------------------------------------------ combat

    pub fn fight(&mut self, kind: EnemyKind, ancestor: Option<usize>, intro: Option<String>) {
        let def = enemy(kind);
        let depth = self.depth() as i32;
        let danger = self.world.danger();
        // the deep realms are meant for a party, not a lone hero
        let deep = 1.0 + 0.3 * (biome_of_depth(depth as u32) as f32 - 2.0).max(0.0);
        let mut hp = ((def.hp + depth / 2) as f32 * (0.8 + 0.2 * danger) * deep).round() as i32;
        let mut name = bi2(def.name.0, def.name.1);
        let mut look = def.look;
        let mut loot = vec![];
        if let Some(ai) = ancestor {
            let a = &self.world.ancestors[ai];
            let first = a.first_name().to_string();
            if a.fate == Fate::Sporebound {
                name = bi!("{}, Spore-Ridden", "{}, Plagado de Esporas", first);
                hp += 6;
                look = Look::Fungal;
            } else {
                name = bi!("Hollowed {}", "{} el Vaciado", first);
                look = Look::Knight;
            }
            loot = a.items.clone();
        } else if def.boss {
            loot = def.loot.iter().map(|i| Item::new(*i)).collect();
        } else if self.rng.chance(0.6) && !def.loot.is_empty() {
            loot.push(Item::new(*self.rng.pick(def.loot)));
        }
        let gold = self.rng.range(def.gold.0, def.gold.1).max(0) as u32;
        let next = self.rng.range(0, def.attacks.len() as i32 - 1) as usize;
        self.combat = Some(Combat {
            kind,
            name,
            hp,
            max_hp: hp,
            bonus: depth / ROOMS_PER_BIOME as i32,
            next,
            ancestor,
            loot,
            gold,
            look,
            log: intro.unwrap_or_else(|| def.intro.t().to_string()),
            shown: vec![],
        });
        self.combat_card();
    }

    pub fn combat_card(&mut self) {
        let h = self.hero.as_ref().unwrap();
        let reads = h.wits >= 7 || h.has_trait(Trait::Scholar);
        let wits = h.wits;
        let heal_item = h.pack.iter().filter(|i| i.def().heal > 0).max_by_key(|i| i.def().heal).map(|i| i.name());
        let flee_p = self.flee_chance();
        let c = self.combat.as_ref().unwrap();
        let def = enemy(c.kind);
        let atk = &def.attacks[c.next];
        let mut body = String::new();
        if !c.log.is_empty() {
            body.push_str(&c.log);
            body.push_str("\n\n");
        }
        body.push_str(atk.tell.t());
        // read the attack: sharp minds always do, others are sometimes torn between two
        let kind = atk.kind;
        let clear = reads || self.rng.chance(0.55 + wits as f32 * 0.05);
        let shown = if clear {
            vec![kind]
        } else if self.rng.chance(0.5) {
            vec![kind, kind.decoy()]
        } else {
            vec![kind.decoy(), kind]
        };
        if shown.len() == 1 {
            body.push_str(&tr!("\n\nYou read it: {}.", "\n\nLo adivinas: {}.", kind.label()));
        } else {
            body.push_str(&tr!(
                "\n\n{} or {}? You can't tell.",
                "\n\n¿{} o {}? No lo tienes claro.",
                capitalize(shown[0].label()),
                shown[1].label()
            ));
        }
        self.fx.tell = if shown.len() == 1 { kind.index() + 1 } else { 6 };
        let counters = |r: Resp| shown.iter().any(|k| best_answer(*k) == r);
        let hint = |r: Resp, en: &str, es: &str| {
            let t = if crate::i18n::es() { es } else { en }.to_string();
            if counters(r) { format!("» {t}") } else { t }
        };
        let mut choices = vec![
            ch_req(tr!("Strike", "Atacar"), hint(Resp::Strike, "beats feints and curses", "vence fintas y maldiciones"), true, |g| g.combat_turn(Resp::Strike)),
            ch_req(tr!("Guard", "Cubrirse"), hint(Resp::Guard, "beats quick strikes", "vence ataques rápidos"), true, |g| g.combat_turn(Resp::Guard)),
            ch_req(tr!("Dodge", "Esquivar"), hint(Resp::Dodge, "beats heavy blows and grabs", "vence golpes pesados y agarres"), true, |g| g.combat_turn(Resp::Dodge)),
        ];

        match heal_item {
            Some(n) => choices.push(ch(tr!("Use {}", "Usar {}", n), |g| g.combat_turn(Resp::Heal))),
            None => choices.push(ch_req(tr!("Use a healing item", "Usar un objeto curativo"), tr!("none in your pack", "no tienes ninguno"), false, |_| {})),
        }
        choices.push(ch_req(tr!("Flee", "Huir"), tr!("{}% chance", "{}% de probabilidad", (flee_p * 100.0) as i32), true, |g| g.combat_turn(Resp::Flee)));
        let title = format!("{}  ({}/{})", pick(&c.name), c.hp.max(0), c.max_hp);
        let look = c.look;
        let boss = def.boss as u32;
        let mut scene = self.scene(SceneKind::Enemy);
        scene.look = Some(look);
        scene.count = boss;
        // keep the same backdrop through the whole fight
        if self.card.scene.kind == SceneKind::Enemy {
            scene.seed = self.card.scene.seed;
        }
        if let Some(c) = self.combat.as_mut() {
            c.shown = shown;
        }
        self.show(Card { title, body, scene, choices, tone: Tone::Danger, tick: true });
    }

    fn flee_chance(&self) -> f32 {
        let h = self.hero.as_ref().unwrap();
        let boss = self.combat.as_ref().map(|c| enemy(c.kind).boss).unwrap_or(false);
        let base = if boss { 0.2 } else { 0.4 };
        (base + h.luck as f32 * 0.035 + if h.has_trait(Trait::Nimble) { 0.1 } else { 0.0 }).min(0.9)
    }

    pub fn combat_turn(&mut self, resp: Resp) {
        let Some(c) = self.combat.as_ref() else { return };
        let def = enemy(c.kind);
        let atk = &def.attacks[c.next];
        let power = atk.power + c.bonus;
        let fungal = matches!(c.kind, EnemyKind::Thrall | EnemyKind::Brute | EnemyKind::Matriarch);
        let name_bi = c.name.clone();
        let h = self.hero.as_ref().unwrap();
        let my_attack = h.attack();
        let defense = h.defense();
        let nimble = h.has_trait(Trait::Nimble);
        let pious = h.faith >= 7 || h.has_trait(Trait::Pious);
        let luck = h.luck;
        let an = atk.name.t();
        use AtkKind::*;
        use Resp::*;

        if resp == Flee && self.rng.chance(self.flee_chance()) {
            self.combat = None;
            return self.result(
                tr!("You escape", "Escapas"),
                tr!("You turn and run. {} does not follow far.", "Te das la vuelta y corres. {} no te sigue lejos.", pick(&name_bi)),
                Tone::Calm,
                SceneKind::Hall,
            );
        }
        let mut lines: Vec<String> = vec![];
        let (mut take, deal): (f32, f32) = match (atk.kind, resp) {
            (_, Flee) => {
                lines.push(tr!("You try to run, but it cuts you off.", "Intentas huir, pero te corta el paso."));
                (1.0, 0.0)
            }
            (_, Heal) => {
                let h = self.h();
                let best = h.pack.iter().enumerate().filter(|(_, i)| i.def().heal > 0).max_by_key(|(_, i)| i.def().heal).map(|(p, _)| p);
                if let Some(p) = best {
                    let it = h.pack.remove(p);
                    let d = it.def();
                    self.heal(d.heal);
                    self.feed(d.food);
                    if it.id == ItemId::Draught && self.h().infection > 0 {
                        self.h().infection -= 1;
                    }
                    lines.push(tr!("You gulp down the {} (+{} health).", "Te tragas {} (+{} salud).", d.name.t(), d.heal));
                }
                (0.75, 0.0)
            }
            (Heavy, Dodge) => {
                lines.push(tr!("You roll under the {} and strike its exposed side.", "Ruedas bajo el {} y golpeas su flanco expuesto.", an));
                (0.0, 1.0)
            }
            (Heavy, Guard) => {
                lines.push(tr!("You brace. The blow drives you to one knee.", "Aguantas. El golpe te hinca de rodillas."));
                (0.5, 0.0)
            }
            (Heavy, Strike) => {
                lines.push(tr!("You trade blows, but its strike lands harder.", "Intercambiáis golpes, pero el suyo pega más fuerte."));
                (1.0, 0.5)
            }
            (Swift, Guard) => {
                lines.push(tr!("You turn the {} aside and answer with a short cut.", "Desvías el {} y respondes con un corte rápido.", an));
                (0.0, 0.5)
            }
            (Swift, Strike) => {
                lines.push(tr!("You meet speed with speed. Both of you bleed.", "Respondes a la velocidad con velocidad. Ambos sangráis."));
                (0.5, 1.0)
            }
            (Swift, Dodge) => {
                lines.push(tr!("Too quick. It catches you mid-step.", "Demasiado rápido. Te alcanza a medio paso."));
                (1.0, 0.0)
            }
            (Feint, Strike) => {
                lines.push(tr!("You ignore the feint and hit it squarely.", "Ignoras la finta y le golpeas de lleno."));
                (0.0, 1.0)
            }
            (Feint, Dodge) => {
                lines.push(tr!("You jump back from nothing. The real blow only grazes you.", "Saltas atrás ante nada. El golpe real solo te roza."));
                (0.5, 0.0)
            }
            (Feint, Guard) => {
                lines.push(tr!("You guard the wrong side. It slips around your defence.", "Cubres el lado equivocado. Se cuela por tu defensa."));
                (1.0, 0.0)
            }
            (Grab, Dodge) => {
                lines.push(tr!("You twist out of its reach.", "Te escabulles de su alcance."));
                (0.0, 0.0)
            }
            (Grab, Strike) => {
                lines.push(tr!("It grabs you, but you hack at the grasping limb.", "Te agarra, pero tajas la extremidad que te sujeta."));
                (0.5, 1.0)
            }
            (Grab, Guard) => {
                lines.push(tr!("It seizes you and shakes. Food spills from your pack.", "Te atrapa y te sacude. Se te cae comida de la mochila."));
                let h = self.h();
                h.hunger = (h.hunger - 1).max(0);
                (1.0, 0.0)
            }
            (Hex, Strike) => {
                lines.push(tr!("You strike before the curse is finished. Part of it still lands.", "Golpeas antes de que acabe la maldición. Parte te alcanza igual."));
                (0.5, 1.0)
            }
            (Hex, Dodge) => {
                lines.push(tr!("You dive away from the worst of it.", "Te lanzas lejos de lo peor."));
                (0.5, 0.0)
            }
            (Hex, Guard) => {
                lines.push(tr!("Steel is no shield against this.", "El acero no protege de esto."));
                (1.0, 0.0)
            }
        };
        // a perfect read can still slip
        if take == 0.0 && resp != Heal {
            let slip = (0.3 - luck as f32 * 0.025 - if nimble && resp == Dodge { 0.15 } else { 0.0 }).max(0.03);
            if self.rng.chance(slip) {
                take = 0.5;
                lines.push(tr!("But your footing slips.", "Pero resbalas."));
            }
        }
        if atk.kind == Hex && pious {
            take *= 0.5;
        }
        let mut dmg_taken = 0;
        if take > 0.0 {
            dmg_taken = ((power as f32 * take).round() as i32 - defense).max(1);
            let (en, es) = name_bi.split_once(SEP).unwrap_or((&name_bi, &name_bi));
            if let Some(line) = self.party_absorb(dmg_taken, &name_bi) {
                lines.push(line);
                dmg_taken = 0;
            } else {
                self.hurt(dmg_taken, bi2(&format!("was slain by {en}"), &format!("fue abatido por {es}")));
            }
            self.fx.lunge = 1.0;
            if fungal && atk.kind == Hex && !self.h().has(ItemId::SporeMask) && self.rng.chance(0.5) {
                self.infect();
            }
        }
        if take == 0.0 && resp == Guard {
            self.sfx.push(Sfx::Block);
        } else if take == 0.0 && resp == Dodge {
            self.sfx.push(Sfx::Whoosh);
        } else if resp == Strike && deal == 0.0 {
            self.sfx.push(Sfx::Whoosh);
        }
        let mut dmg_dealt = 0;
        if deal > 0.0 {
            dmg_dealt = ((my_attack as f32 * deal).round() as i32).max(1);
            self.fx.hit = 1.0;
        }
        if resp != Heal {
            let (extra, line) = self.party_strike(dmg_dealt > 0);
            dmg_dealt += extra;
            lines.extend(line);
        }
        let mut summary = lines.join(" ");
        if dmg_taken > 0 || dmg_dealt > 0 {
            summary.push_str(&tr!(" (You take {}, deal {}.)", " (Recibes {}, infliges {}.)", dmg_taken, dmg_dealt));
        }
        let n_attacks = def.attacks.len() as i32;
        let next = self.rng.range(0, n_attacks - 1) as usize;
        let c = self.combat.as_mut().unwrap();
        c.hp -= dmg_dealt;
        c.next = next;
        c.log = summary;
        if self.dead() {
            return;
        }
        if self.combat.as_ref().unwrap().hp <= 0 {
            self.win_fight();
        } else {
            self.combat_card();
        }
    }

    fn win_fight(&mut self) {
        self.sfx.push(Sfx::Victory);
        let c = self.combat.take().unwrap();
        let def = enemy(c.kind);
        let mut lines = vec![c.log.clone(), tr!("{} falls.", "{} cae.", pick(&c.name))];
        if c.gold > 0 {
            self.h().gold += c.gold;
            lines.push(tr!("You find {} gold.", "Encuentras {} de oro.", c.gold));
        }
        for it in &c.loot {
            lines.push(self.give(*it));
        }
        let gen = self.world.generation;
        let me = self.h().name.clone();
        if let Some(ai) = c.ancestor {
            let a = &mut self.world.ancestors[ai];
            a.fate = Fate::Freed;
            a.items.clear();
            let n = a.name.clone();
            self.world.log(bi!("Gen {}: {} put {} to rest.", "Gen {}: {} dio descanso a {}.", gen, me, n));
            lines.push(tr!("{} is finally still. You close their eyes.", "{} por fin está quieto. Le cierras los ojos.", n));
        }
        if def.boss {
            let b = self.biome();
            self.world.set_flag(&format!("gate_{b}"));
            self.world.log(bi!("Gen {}: {} defeated {}.", "Gen {}: {} derrotó a {}.", gen, me, def.name.0));
            let scene = self.scene(SceneKind::Gate);
            let mut choices = vec![];
            if b + 1 < BIOMES.len() {
                let depth = self.depth() + 1;
                choices.push(self.realm_door(tr!("Pass through into {}", "Cruzar hacia {}", BIOMES[b + 1].name.t()), depth));
            }
            choices.push(ch(tr!("Catch your breath here", "Recuperar el aliento aquí"), |g| g.next_room()));
            lines.push(tr!("The gate stands open. It will stay open for your descendants.", "La puerta queda abierta. Seguirá abierta para tus descendientes."));
            self.show(Card { title: tr!("Victory", "Victoria"), body: lines.join(" "), scene, choices, tone: Tone::Good, tick: false });
            return;
        }
        self.result(tr!("Victory", "Victoria"), lines.join(" "), Tone::Good, SceneKind::Hall);
    }

    /// A way into the next realm, locked while the party is too small for it.
    pub fn realm_door(&self, label: String, depth: u32) -> Choice {
        let need = crate::party::party_need(biome_of_depth(depth));
        let have = self.party_len();
        if have < need {
            let hint = if need == 1 {
                tr!("Too dangerous without a companion. Hire family under Party.", "Demasiado peligroso sin un acompañante. Contrata familia en Grupo.")
            } else {
                tr!("Too dangerous with fewer than {} companions (you have {}).", "Demasiado peligroso con menos de {} acompañantes (tienes {}).", need, have)
            };
            ch_req(label, hint, false, move |g| g.enter_realm(depth))
        } else {
            ch(label, move |g| g.enter_realm(depth))
        }
    }

    pub fn enter_realm(&mut self, depth: u32) {
        let b = biome_of_depth(depth);
        if !self.world.realms.contains(&(b as u32)) {
            self.world.realms.push(b as u32);
            let gen = self.world.generation;
            let me = self.h().name.clone();
            self.world.log(bi2(
                &format!("Gen {gen}: {me} uncovered {}.", BIOMES[b].name.0),
                &format!("Gen {gen}: {me} descubrió {}.", BIOMES[b].name.1),
            ));
            self.note(tr!(
                "You have uncovered a new realm. Your descendants can now take this route from the village.",
                "Has descubierto un nuevo reino. Tus descendientes podrán tomar esta ruta desde la aldea."
            ));
        }
        let h = self.h();
        h.depth = depth;
        h.rooms_here = 0;
        self.world.deepest = self.world.deepest.max(depth);
        self.notes.insert(0, tr!("You enter {}. {}", "Entras en {}. {}", BIOMES[b].name.t(), BIOMES[b].blurb.t()));
        self.next_room();
    }
}

pub fn resource_name(id: &str) -> &'static str {
    match id {
        "ember_fig" => tr_s("Ember Fig tree", "Higuera de ascua"),
        "glowcaps" => tr_s("Glowcap patch", "Parcela de hongos brillantes"),
        "silver_vein" => tr_s("Silver vein", "Veta de plata"),
        "pearl_bed" => tr_s("Pearl bed", "Lecho de perlas"),
        "frost_lilies" => tr_s("Frost lilies", "Lirios de escarcha"),
        "obsidian" => tr_s("Obsidian flow", "Colada de obsidiana"),
        "temple_idols" => tr_s("Temple idols", "Ídolos del templo"),
        _ => tr_s("Pale hive", "Colmena pálida"),
    }
}

pub fn tr_s(en: &'static str, es: &'static str) -> &'static str {
    crate::i18n::L(en, es).t()
}

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays thousands of random decisions across many generations, in both languages,
    /// checking that every card is playable and nothing panics.
    /// A family of four generations: married with children, a cousin taking over, and so on.
    fn sample_family() -> Game {
        let dir = std::env::temp_dir().join(format!("lb_tree_{}", std::process::id()));
        std::env::set_var("XDG_DATA_HOME", &dir);
        std::env::set_var("HOME", &dir);
        let mut g = Game::new(42);
        g.world = World::new(&mut Rng::new(42));
        g.hero = None;
        g.new_hero(None);
        let kid = |name: &str, female: bool, born_at: u32| Child { name: name.into(), born_at, talent: Trait::Lucky, female, look: Appearance::default() };
        let plan: [(bool, Vec<Child>, usize); 4] = [
            (true, vec![kid("Anke", true, 22), kid("Bartek", false, 25), kid("Jonas", false, 28)], 1),
            (false, vec![], 0),
            (true, vec![kid("Zofia", true, 24), kid("Emil", false, 27)], 0),
            (true, vec![kid("Greta", true, 20), kid("Lukas", false, 23)], 9),
        ];
        for (married, kids, heir) in plan {
            if married {
                let female = !g.h().female;
                g.world.spouse = Some(format!("{} Nowak", given_name(&mut g.rng, female)));
            }
            let age = g.h().age.max(30);
            g.h().age = age;
            g.world.children = kids.into_iter().map(|mut c| { c.born_at = c.born_at.min(age); c }).collect();
            if heir == 9 {
                break;
            }
            g.die(bi2("was slain by a Cave Gnawer", "fue abatido por un Roedor"));
            g.advance_generation();
            let child = g.world.children.get(heir).cloned();
            g.new_hero(child);
        }
        g
    }

    #[test]
    fn running_a_business() {
        let mut g = sample_family();
        g.world.businesses = vec![crate::state::Biz::Bakery];
        g.h().gold = 500;
        g.h().in_dungeon = false;
        let before = g.h().gold;
        g.row_act(RowAct::ShopWork(0));
        assert!(g.h().gold > before, "a shift should earn money");
        g.row_act(RowAct::ShopUpgrade(0));
        g.row_act(RowAct::ShopHire(0));
        assert_eq!(g.world.shops[0].level, 2);
        assert_eq!(g.world.shops[0].staff, 1);
        assert!(g.year_income() > 0);
        let rows = g.shop_rows();
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn inheritance_feud_outcomes() {
        for pick in 0..3 {
            let mut g = sample_family();
            g.world.family_gold = 0;
            g.h().gold = 100;
            g.h().in_dungeon = false;
            g.die(bi2("died of old age", "murió de viejo"));
            g.advance_generation();
            assert_eq!(g.world.children.len(), 2);
            g.feud_card();
            assert_eq!(g.card.choices.len(), 3);
            g.choose(pick);
            if pick == 0 {
                // an even split still lets you choose the heir
                g.choose(0);
            }
            assert!(g.hero.is_some(), "option {pick} left no heir");
            assert_eq!(g.hero.as_ref().unwrap().age, 16);
            if pick > 0 {
                assert_eq!(g.world.rivals.len(), 1, "option {pick} should exile the sibling");
            }
        }
    }

    #[test]
    fn family_tree_shape() {
        let mut g = sample_family();
        g.world.home = 3;
        g.world.furnish = crate::state::ALL_FURN.to_vec();
        g.world.businesses = vec![crate::state::Biz::Bakery, crate::state::Biz::Tavern];
        g.h().gold = 400;
        let rows = g.family_tree();
        // founder, 3 siblings, cousin, 2 siblings with the hero, hero's 2 children
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[1].people.len(), 3);
        assert_eq!(rows[1].head, Some(1));
        assert!(matches!(rows[2].link, TreeLink::Relative(_)));
        assert_eq!(rows[3].people.len(), 2);
        assert!(rows[3].people[0].0.you && rows[3].people[0].1.is_some());
        assert_eq!(rows[4].head, None);
        if let Ok(p) = std::env::var("LB_DUMP_SAVE") {
            use nanoserde::SerJson;
            std::fs::write(p, Save { version: SAVE_VERSION, world: g.world.clone(), hero: g.hero.clone() }.serialize_json()).unwrap();
        }
    }

    #[test]
    fn random_playthrough() {
        let dir = std::env::temp_dir().join(format!("lb_test_{}", std::process::id()));
        std::env::set_var("XDG_DATA_HOME", &dir);
        std::env::set_var("HOME", &dir);
        for seed in 0..6u64 {
            crate::i18n::set_spanish(seed % 2 == 1);
            let mut g = Game::new(seed * 7919 + 1);
            let mut r = Rng::new(seed);
            let mut max_gen = 0;
            for step in 0..6000 {
                if g.overlay != Overlay::None {
                    let rows = g.rows();
                    let acts: Vec<RowAct> = rows.iter().flat_map(|row| row.buttons.iter().filter(|b| b.1).map(|b| b.2)).collect();
                    if !acts.is_empty() && r.chance(0.6) {
                        g.row_act(*r.pick(&acts));
                    } else {
                        g.overlay = Overlay::None;
                    }
                    continue;
                }
                let n = g.card.choices.len();
                assert!(n >= 1 && n <= 5, "card '{}' has {} choices", g.card.title, n);
                let enabled: Vec<usize> = (0..n).filter(|i| g.card.choices[*i].enabled).collect();
                assert!(!enabled.is_empty(), "card '{}' has no enabled choice (step {step})", g.card.title);
                // avoid the reset button so bloodlines grow
                let pick = *r.pick(&enabled);
                if g.card.choices[pick].label.contains("new bloodline") || g.card.choices[pick].label.contains("nuevo linaje") {
                    g.choose(enabled[0]);
                } else {
                    g.choose(pick);
                }
                if r.chance(0.03) && g.hero.as_ref().map(|h| h.in_dungeon).unwrap_or(false) {
                    g.leave_prompt();
                }
                if r.chance(0.02) && g.hero.is_some() {
                    g.overlay = Overlay::Pack;
                }
                max_gen = max_gen.max(g.world.generation);
            }
            assert!(max_gen >= 2, "seed {seed}: never advanced a generation");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn deeper_realms_play() {
        let dir = std::env::temp_dir().join(format!("lb_test_deep_{}", std::process::id()));
        std::env::set_var("XDG_DATA_HOME", &dir);
        std::env::set_var("HOME", &dir);
        let mut seen = [0u32; 6];
        for seed in 0..4u64 {
            let mut g = Game::new(seed * 104729 + 3);
            let mut r = Rng::new(seed + 99);
            for _ in 0..4000 {
                if g.overlay != Overlay::None {
                    g.overlay = Overlay::None;
                    continue;
                }
                let in_dungeon = g.hero.as_ref().map(|h| h.in_dungeon).unwrap_or(true);
                if !in_dungeon && g.card.scene.kind == SceneKind::Village && r.chance(0.5) {
                    let b = r.range(3, 6) as u32;
                    if r.chance(0.5) {
                        for id in [ItemId::FurCloak, ItemId::CinderBoots, ItemId::ProbingPole] {
                            g.h().pack.push(Item::new(id));
                        }
                    }
                    g.descend(b * ROOMS_PER_BIOME + 1);
                }
                if g.hero.as_ref().map(|h| h.in_dungeon).unwrap_or(false) {
                    seen[g.biome()] += 1;
                }
                let n = g.card.choices.len();
                assert!(n >= 1 && n <= 5, "card '{}' has {} choices", g.card.title, n);
                let enabled: Vec<usize> = (0..n).filter(|i| g.card.choices[*i].enabled).collect();
                assert!(!enabled.is_empty(), "card '{}' has no enabled choice", g.card.title);
                let pick = *r.pick(&enabled);
                if g.card.choices[pick].label.contains("new bloodline") {
                    g.choose(enabled[0]);
                } else {
                    g.choose(pick);
                }
            }
        }
        for b in 3..6 {
            assert!(seen[b] > 20, "realm {b} barely visited: {seen:?}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn maps_are_kept_only_by_survivors() {
        let mut g = sample_family();
        g.world.map.clear();
        g.world.map_deep = 0;
        g.descend(1);
        g.sketch(2, 6);
        g.sketch(3, 12);
        g.sketch(7, 4); // too deep: not yet a known realm
        assert_eq!(g.h().sketch.len(), 3);
        assert!(g.ink_map().is_some());
        assert_eq!(g.world.map_deep, 7);
        assert!(g.h().sketch.is_empty());
        assert_eq!(g.known_marks(2), vec![6]);
        assert!(g.mapped(5) && !g.mapped(8));
        // depth 7 lies in the Grotto: only a shortcut once that realm is open
        g.world.realms = vec![0];
        assert_eq!(g.map_shortcut(), None);
        g.world.realms = vec![0, 1];
        assert_eq!(g.map_shortcut(), Some(7));
        // a hero who dies keeps their sketch on the body, and an heir can recover it
        g.sketch(9, 7);
        let n = g.world.ancestors.len();
        g.die(bi2("was slain", "fue abatido"));
        assert_eq!(g.world.ancestors[n].sketch.len(), 1);
        g.advance_generation();
        let child = g.world.children.first().cloned();
        g.new_hero(child);
        assert!(g.recover_sketch(n).is_some());
        assert_eq!(g.h().sketch_deep, 9);
        assert!(g.world.ancestors[n].sketch.is_empty());
    }

    #[test]
    fn renaming_family_and_weapons() {
        use crate::naming::RenameTarget;
        let mut g = sample_family();
        let old = g.world.family.clone();
        let first = g.h().first_name().to_string();
        g.open_rename(RenameTarget::Family);
        g.rename_text = "  von   Glut ".into();
        assert!(g.rename_commit());
        assert_eq!(g.world.family, "von Glut");
        assert_eq!(g.h().name, format!("{first} von Glut"));
        assert!(g.world.chronicle.iter().any(|l| l.contains(&old)));
        g.h().weapon = Some(Item::new(ItemId::IronSword));
        g.open_rename(RenameTarget::Weapon);
        g.rename_text = "Grimfang".into();
        assert!(g.rename_commit());
        let w = g.h().weapon.unwrap();
        assert!(w.name().starts_with("Grimfang ("));
        // renaming again reuses the slot; clearing removes the name
        g.open_rename(RenameTarget::Weapon);
        assert_eq!(g.rename_text, "Grimfang");
        g.rename_text = "Oathkeeper".into();
        g.rename_commit();
        assert_eq!(g.world.nicknames.len(), 1);
        g.open_rename(RenameTarget::Weapon);
        g.rename_text.clear();
        g.rename_commit();
        assert_eq!(g.h().weapon.unwrap().nick, 0);
        // a one-letter family name is refused
        g.open_rename(RenameTarget::Family);
        g.rename_text = "X".into();
        assert!(!g.rename_commit());
    }

    #[test]
    fn climbing_out_is_survivable() {
        let mut g = sample_family();
        g.descend(1);
        let h = g.h();
        h.food_used = 9;
        h.hunger = 0;
        h.hp = 3;
        h.pack.retain(|i| i.def().food == 0);
        h.pack.retain(|i| i.id != ItemId::Rope);
        assert_eq!(g.climb_cost(), 5);
        g.climb_out();
        let h = g.h();
        assert!(!h.in_dungeon, "the hero should reach the surface");
        assert!(h.hp >= 1);
        // a rope shortens the climb
        g.h().pack.push(Item::new(ItemId::Rope));
        g.h().food_used = 4;
        g.h().in_dungeon = true;
        g.world.map_deep = 0;
        assert_eq!(g.climb_cost(), 1);
        g.world.map_deep = 5;
        assert_eq!(g.climb_cost(), 0, "a mapped level shortens it again");
    }

    #[test]
    fn family_companions_and_deep_gates() {
        use crate::party::party_need;
        let mut g = sample_family();
        g.h().age = 45; // Greta and Lukas are grown now
        g.refresh_kin();
        assert_eq!(g.world.kin_pool.len(), 4);
        assert!(g.party_rows().iter().any(|r| r.head));
        let depth = |b: u32| b * ROOMS_PER_BIOME + 1;
        assert!(!g.realm_door("x".into(), depth(3)).enabled, "the Rimefrost needs a companion");
        g.party_act(RowAct::HireChild(0));
        g.party_act(RowAct::HireKin(0));
        assert_eq!(g.party_len(), 2);
        assert!(g.h().party[0].child && g.h().party[0].wage == 0);
        assert!(g.realm_door("x".into(), depth(4)).enabled);
        assert!(!g.realm_door("x".into(), depth(5)).enabled, "the Sunken Temple needs three");
        assert_eq!(party_need(5), 3);
        // a relative you cannot pay stays home; your own child comes for free
        g.h().gold = 0;
        g.descend(1);
        assert_eq!(g.party_len(), 1);
        // they fight beside you
        let (extra, line) = g.party_strike(true);
        assert!(extra >= 1 && line.is_some());
        // and may die for you
        let name = g.h().party[0].name.clone();
        g.h().party[0].hp = 1;
        let mut tries = 0;
        while g.party_len() > 0 && tries < 500 {
            g.party_absorb(5, "wolf\u{1f}lobo");
            tries += 1;
        }
        assert_eq!(g.party_len(), 0);
        assert!(!g.world.children.iter().any(|c| c.name == name), "a fallen child is no longer an heir");
        assert!(g.world.chronicle.last().unwrap().contains(&name));
    }

    #[test]
    fn spore_rot_kills_slowly() {
        let mut g = sample_family();
        g.descend(1);
        g.h().pack.retain(|i| i.id != ItemId::SporeMask);
        g.h().hp = 10;
        for _ in 0..5 {
            g.infect();
        }
        assert_eq!(g.h().infection, 3);
        assert_eq!(g.h().hp, 10, "infection alone never kills on the spot");
        g.world.resources.iter_mut().for_each(|r| r.stock = 0);
        let start = g.h().decisions;
        let mut n = 0;
        while g.h().hp > 0 && n < 100 {
            g.h().hunger = HUNGER_MAX;
            g.h().hp = g.h().hp.min(10);
            let before = g.h().hp;
            g.decision_tick();
            assert!(before - g.h().hp <= 4, "at most a slow drain per decision");
            n += 1;
        }
        assert!(g.h().decisions - start >= 8, "several decisions to react before rot is lethal");
    }

    #[test]
    fn save_roundtrip() {
        let mut rng = Rng::new(5);
        let w = World::new(&mut rng);
        let s = Save { version: SAVE_VERSION, world: w, hero: None };
        use nanoserde::{DeJson, SerJson};
        let txt = s.serialize_json();
        let back = Save::deserialize_json(&txt).expect("parse");
        assert_eq!(back.world.family, s.world.family);
        assert_eq!(back.world.resources.len(), 8);
    }
}

// ---- family tree ------------------------------------------------------------------------

/// One person on the family tree.
#[derive(Clone, Debug)]
pub struct TreeNode {
    pub name: String,
    pub female: bool,
    pub age: u32,
    /// Short kinship or role, localised ("Daughter", "Wife", "Founder").
    pub role: String,
    /// Second line, localised ("Died at 34", "Age 16").
    pub note: String,
    /// Longer text shown when the card is tapped.
    pub detail: String,
    pub dead: bool,
    pub you: bool,
    pub fate: Option<Fate>,
    /// Drives the procedural portrait.
    pub seed: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TreeLink {
    /// The founder's row.
    Root,
    /// Children of the couple above.
    Children,
    /// A relative who took over (dashed line, with this label).
    Relative(String),
}

/// A row of the tree: people with their optional spouse, and which one continues the line.
#[derive(Clone, Debug)]
pub struct TreeRow {
    pub people: Vec<(TreeNode, Option<TreeNode>)>,
    pub head: Option<usize>,
    pub link: TreeLink,
}

fn hash_str(s: &str) -> u64 {
    // FNV-1a
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

pub fn fate_text(f: Fate) -> String {
    match f {
        Fate::Resting => tr!("lies unburied below", "yace sin sepultura allá abajo"),
        Fate::Sporebound => tr!("walks below, taken by spores", "camina abajo, tomado por las esporas"),
        Fate::Hollowed => tr!("walks below, held by the cursed blade", "camina abajo, preso de la hoja maldita"),
        Fate::Departed => tr!("buried in the village", "enterrado en la aldea"),
        Fate::Buried => tr!("laid to rest below by kin", "sepultado abajo por su familia"),
        Fate::Looted => tr!("bones picked clean by kin", "huesos despojados por su familia"),
        Fate::Freed => tr!("put to rest by kin", "liberado por su familia"),
    }
}

fn child_node(c: &Child, age: u32, family: &str) -> TreeNode {
    let role = if c.female { tr!("Daughter", "Hija") } else { tr!("Son", "Hijo") };
    TreeNode {
        name: c.name.clone(),
        female: c.female,
        age,
        role: role.clone(),
        note: tr!("Age {}", "Edad {}", age),
        detail: tr!("{} {}. {}: {}", "{} {}. {}: {}", c.name, family, c.talent.name(), c.talent.desc()),
        dead: false,
        you: false,
        fate: None,
        seed: hash_str(&c.name) ^ (c.female as u64) << 7,
    }
}

fn spouse_node(name: &str, female: bool, age: u32, dead: bool) -> TreeNode {
    let role = if female { tr!("Wife", "Esposa") } else { tr!("Husband", "Esposo") };
    TreeNode {
        name: name.split(' ').next().unwrap_or(name).to_string(),
        female,
        age,
        role: role.clone(),
        note: String::new(),
        detail: tr!("{}, married into the family.", "{}, casado/a con la familia.", name),
        dead,
        you: false,
        fate: None,
        seed: hash_str(name) ^ 0x5bd1_e995,
    }
}

impl Game {
    /// The family as rows of couples, from the founder down to the current hero's children.
    pub fn family_tree(&self) -> Vec<TreeRow> {
        let w = &self.world;
        let mut rows: Vec<TreeRow> = vec![];
        // every head of the family, the living hero last
        struct Head<'a> {
            node: TreeNode,
            kin_en: String,
            spouse: Option<TreeNode>,
            children: Vec<(&'a Child, u32)>,
        }
        let mut heads: Vec<Head> = vec![];
        for a in &w.ancestors {
            let kin = if a.kin.is_empty() { a.relation.split(" of ").next().unwrap_or("").to_string() } else { a.kin.clone() };
            let role = capitalize(pick(&kin));
            let cause = capitalize(a.cause_text());
            heads.push(Head {
                node: TreeNode {
                    name: a.first_name().to_string(),
                    female: a.female,
                    age: a.age,
                    role,
                    note: tr!("Died at {}", "Murió a los {}", a.age),
                    detail: tr!(
                        "{}, gen {}. {}. {} at {}, depth {}. Now {}.",
                        "{}, gen {}. {}. {} a los {}, profundidad {}. Ahora {}.",
                        a.name,
                        a.generation,
                        capitalize(pick(&a.relation)),
                        cause,
                        a.age,
                        a.depth,
                        fate_text(a.fate)
                    ),
                    dead: true,
                    you: false,
                    fate: Some(a.fate),
                    seed: hash_str(&a.name) ^ (a.female as u64) << 7,
                },
                kin_en: kin.split(crate::i18n::SEP).next().unwrap_or("").to_lowercase(),
                spouse: if a.spouse.is_empty() { None } else { Some(spouse_node(&a.spouse, !a.female, a.age, true)) },
                children: a.children.iter().map(|c| (c, c.born_at)).collect(),
            });
        }
        if let Some(h) = &self.hero {
            heads.push(Head {
                node: TreeNode {
                    name: h.first_name().to_string(),
                    female: h.female,
                    age: h.age,
                    role: tr!("You", "Tú"),
                    note: tr!("Age {}", "Edad {}", h.age),
                    detail: tr!("{}, gen {}. {}. Age {}.", "{}, gen {}. {}. Edad {}.", h.name, w.generation, capitalize(pick(&h.relation)), h.age),
                    dead: false,
                    you: true,
                    fate: None,
                    seed: hash_str(&h.name) ^ (h.female as u64) << 7,
                },
                kin_en: if h.kin.is_empty() { h.relation.split(" of ").next().unwrap_or("").to_string() } else { pick_en(&h.kin) }.to_lowercase(),
                spouse: w.spouse.as_ref().map(|s| spouse_node(s, !h.female, h.age, false)),
                children: w.children.iter().map(|c| (c, h.age.saturating_sub(c.born_at))).collect(),
            });
        }
        let n = heads.len();
        for i in 0..n {
            let is_child = heads[i].kin_en.starts_with("son") || heads[i].kin_en.starts_with("daughter");
            let me = TreeNode { ..heads[i].node.clone() };
            let my_spouse = heads[i].spouse.clone();
            if i > 0 && is_child && !heads[i - 1].children.is_empty() {
                // the heir stands among the siblings
                let mut people = vec![];
                let mut head = None;
                let full = &w.ancestors.get(i).map(|a| a.name.clone()).or_else(|| self.hero.as_ref().map(|h| h.name.clone())).unwrap_or_default();
                for (c, age) in &heads[i - 1].children {
                    if head.is_none() && full.starts_with(&format!("{} ", c.name)) {
                        head = Some(people.len());
                        people.push((me.clone(), my_spouse.clone()));
                    } else {
                        people.push((child_node(c, *age, &w.family), None));
                    }
                }
                if head.is_none() {
                    head = Some(people.len());
                    people.push((me, my_spouse));
                }
                rows.push(TreeRow { people, head, link: TreeLink::Children });
            } else {
                let link = if i == 0 {
                    TreeLink::Root
                } else if is_child {
                    TreeLink::Children
                } else {
                    TreeLink::Relative(me.role.clone())
                };
                rows.push(TreeRow { people: vec![(me, my_spouse)], head: Some(0), link });
            }
        }
        // the last head's children, if no heir has been chosen from them yet
        if let Some(last) = heads.last() {
            if !last.children.is_empty() {
                let people = last.children.iter().map(|(c, age)| (child_node(c, *age, &w.family), None)).collect();
                rows.push(TreeRow { people, head: None, link: TreeLink::Children });
            }
        }
        rows
    }
}

fn pick_en(s: &str) -> String {
    s.split(crate::i18n::SEP).next().unwrap_or(s).to_string()
}

/// The answer that takes no damage from an attack kind.
pub fn best_answer(k: AtkKind) -> Resp {
    match k {
        AtkKind::Heavy | AtkKind::Grab => Resp::Dodge,
        AtkKind::Swift => Resp::Guard,
        AtkKind::Feint | AtkKind::Hex => Resp::Strike,
    }
}

#[cfg(test)]
mod economy {
    use super::*;

    /// Nothing in the market can be bought and sold back at a profit, even with every bonus.
    #[test]
    fn no_market_arbitrage() {
        for (id, price) in MARKET_STOCK {
            let best_sell = item(*id).value as f32 * 1.15 * 1.2 * if item(*id).kind == Kind::Herb { 1.3 } else { 1.0 };
            let cheapest_buy = *price as f32 * 0.85;
            assert!(best_sell.round() <= cheapest_buy.round(), "{:?}: sells {best_sell} buys {cheapest_buy}", id);
        }
    }
}
