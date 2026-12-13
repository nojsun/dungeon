//! Dungeon rooms: each function builds one event card with 2-5 choices.
//! Rooms read and write the persistent world, which is what makes later generations different.

use crate::data::*;
use crate::game::*;
use crate::state::*;
use crate::{bi, tr};

const AMBUSH: u8 = 0;
const N_ROOMS: usize = 22;

impl Game {
    fn room(&mut self, kind: SceneKind, title: String, body: String, choices: Vec<Choice>) {
        let mut scene = self.scene(kind);
        scene.count = self.scene_count(kind);
        self.show(Card { title, body, scene, choices, tone: Tone::Calm, tick: true });
    }

    fn scene_count(&mut self, kind: SceneKind) -> u32 {
        match kind {
            SceneKind::Tree => self.world.res("ember_fig").stock,
            SceneKind::Mushrooms => self.world.res("glowcaps").stock,
            SceneKind::Vein => self.world.res("silver_vein").stock,
            SceneKind::Pearls => self.world.res("pearl_bed").stock,
            SceneKind::Hive => self.world.res("hive").stock,
            SceneKind::IceTomb => self.world.res("frost_lilies").stock,
            SceneKind::LavaFlow => self.world.res("obsidian").stock,
            SceneKind::TrapHall => self.world.res("temple_idols").stock,
            _ => 0,
        }
    }

    pub fn lit(&self) -> bool {
        self.hero.as_ref().map(|h| biome_of_depth(h.depth) != 2 || h.torch_left > 0).unwrap_or(true)
    }

    fn has(&self, id: ItemId) -> bool {
        self.hero.as_ref().map(|h| h.has(id)).unwrap_or(false)
    }

    fn deplete(&mut self, id: &str, gens: u32) {
        let name = self.hero.as_ref().map(|h| h.name.clone()).unwrap_or_default();
        let gen = self.world.generation;
        let r = self.world.res(id);
        r.stock = 0;
        r.regrow_in = gens;
        r.depleted_by = name.clone();
        r.depleted_gen = gen;
        let rn_en = match id {
            "ember_fig" => "the Ember Fig tree",
            "glowcaps" => "the Glowcap patch",
            "silver_vein" => "the silver vein",
            "pearl_bed" => "the pearl bed",
            "frost_lilies" => "the frost lilies",
            "obsidian" => "the obsidian flow",
            "temple_idols" => "the temple idols",
            _ => "the pale hive",
        };
        let rn_es = match id {
            "ember_fig" => "la higuera de ascua",
            "glowcaps" => "la parcela de hongos",
            "silver_vein" => "la veta de plata",
            "pearl_bed" => "el lecho de perlas",
            "frost_lilies" => "los lirios de escarcha",
            "obsidian" => "la colada de obsidiana",
            "temple_idols" => "los ídolos del templo",
            _ => "la colmena pálida",
        };
        self.world.log(crate::i18n::both(format!("Gen {gen}: {name} stripped {rn_en}."), format!("Gen {gen}: {name} agotó {rn_es}.")));
    }

    /// Spend extra time (hunger, torches) without a new card.
    fn spend(&mut self, decisions: u32) {
        let h = self.h();
        for _ in 0..decisions {
            h.decisions += 1;
            if h.decisions % h.hunger_every() == 0 {
                if h.hunger > 0 {
                    h.hunger -= 1;
                    h.food_used += 1;
                } else {
                    h.hp -= 2;
                }
            }
        }
        if self.h().hp <= 0 {
            self.cause = bi!("starved in the dark", "murió de hambre en la oscuridad");
        }
    }

    fn loot_roll(&mut self) -> ItemId {
        use ItemId::*;
        let table: &[ItemId] = match self.biome() {
            0 => &[Garnet, Locket, BoneDice, DriedMeat, Torch, StaleBread, SilverOre],
            1 => &[Glowcap, Honeycomb, Garnet, Locket, DriedMeat, Draught],
            2 => &[DrownedPearl, SilverOre, GildedIdol, Torch, TravelRation, Locket],
            3 => &[FrostLily, SilverOre, Locket, TravelRation, FurCloak, Garnet],
            4 => &[Obsidian, Garnet, EmberFig, SilverOre, TravelRation, Draught],
            _ => &[JadeIdol, GildedIdol, Garnet, Draught, TravelRation, Honeycomb],
        };
        *self.rng.pick(table)
    }

    fn treasure(&mut self) -> String {
        let gold = self.rng.range(4, 12 + self.depth() as i32 * 2) as u32;
        self.h().gold += gold;
        let id = self.loot_roll();
        let got = self.give_id(id);
        tr!("{} You also find {} gold.", "{} También encuentras {} de oro.", got, gold)
    }

    fn random_enemy(&mut self) -> EnemyKind {
        let b = self.biome();
        let mut list: Vec<EnemyKind> = BIOMES[b].enemies.to_vec();
        if self.world.spores() > 1.2 {
            list.push(EnemyKind::Thrall);
        }
        *self.rng.pick(&list)
    }

    // ------------------------------------------------------------ room selection

    pub fn next_room(&mut self) {
        self.combat = None;
        let Some(h) = &self.hero else { return };
        if !h.in_dungeon {
            return self.town_card();
        }
        let depth = h.depth;
        let b = biome_of_depth(depth);
        if h.rooms_here >= 3 {
            return if depth % ROOMS_PER_BIOME == 0 { self.room_gate() } else { self.room_stairs() };
        }
        let met = h.met.clone();
        self.h().rooms_here += 1;

        // the family's own dead come first
        let mut returned = vec![];
        let mut resting = vec![];
        for (i, a) in self.world.ancestors.iter().enumerate() {
            if met.contains(&(i as u32)) {
                continue;
            }
            match a.fate {
                Fate::Sporebound | Fate::Hollowed if depth + 1 >= a.depth => returned.push(i),
                Fate::Resting if (a.depth as i32 - depth as i32).abs() <= 1 => resting.push(i),
                _ => {}
            }
        }
        if !returned.is_empty() && self.rng.chance(0.45) {
            let i = *self.rng.pick(&returned);
            return self.room_returned(i);
        }
        if !resting.is_empty() && self.rng.chance(0.55) {
            let i = *self.rng.pick(&resting);
            return self.room_corpse(i);
        }
        if !self.world.rivals.is_empty() && self.rng.chance(0.12) {
            return self.room_rival();
        }

        let w = &self.world;
        let danger = w.danger();
        let spores = w.spores();
        let mut weights = [0.0f32; N_ROOMS];
        weights[0] = 2.0 * danger;
        weights[1] = 1.3;
        weights[2] = 1.1;
        weights[3] = if b == 0 { 0.7 } else { 0.0 };
        weights[4] = if b == 0 { 1.0 } else { 0.0 };
        weights[5] = if b == 1 { 1.4 } else { 0.0 };
        weights[6] = if b == 0 || b == 2 { 0.8 } else { 0.0 };
        weights[7] = if b == 2 { 1.1 } else { 0.0 };
        weights[8] = if b == 1 { 0.9 } else { 0.0 };
        weights[9] = 1.0;
        weights[10] = if b == 0 && !w.flag("prisoner_done") { 0.8 } else { 0.0 };
        weights[11] = if w.flag("stall_open") { 0.7 } else { 0.2 };
        weights[12] = 0.7;
        weights[13] = if b == 2 { 1.1 } else if b == 4 { 0.0 } else { 0.6 };
        weights[14] = 0.7;
        weights[15] = if b != 1 { 0.6 } else { 0.0 };
        weights[16] = if b == 2 { 1.3 } else if b == 4 { 0.0 } else { 0.6 };
        weights[17] = if b == 1 { 1.1 } else { 0.15 * spores };
        weights[18] = 0.5;
        weights[19] = if b == 3 { 1.4 } else { 0.0 };
        weights[20] = if b == 4 { 1.4 } else { 0.0 };
        weights[21] = if b == 5 { 1.4 } else { 0.0 };
        // the map steers you toward landmarks your family has found on this level
        let known = self.known_marks(depth);
        for m in &known {
            if (*m as usize) < N_ROOMS {
                weights[*m as usize] *= 3.0;
            }
        }
        if (self.last_room as usize) < N_ROOMS && self.last_room != AMBUSH {
            weights[self.last_room as usize] = 0.0;
        }
        let pick = self.rng.weighted(&weights).unwrap_or(0) as u8;
        self.last_room = pick;
        if self.h().rooms_here == 1 {
            if let Some(t) = self.map_hint(depth) {
                self.note(t);
            }
        }
        self.sketch(depth, pick);
        match pick {
            0 => self.room_ambush(),
            1 => self.room_fork(),
            2 => self.room_door(),
            3 => self.room_altar(),
            4 => self.room_tree(),
            5 => self.room_mushrooms(),
            6 => self.room_vein(),
            7 => self.room_pearls(),
            8 => self.room_hive(),
            9 => self.room_chest(),
            10 => self.room_prisoner(),
            11 => self.room_merchant(String::new()),
            12 => self.room_shrine(),
            13 => self.room_pool(),
            14 => self.room_rubble(),
            15 => self.room_library(),
            16 => self.room_dark(),
            17 => self.room_spores(),
            19 => self.room_ice_tomb(),
            20 => self.room_lava_flow(),
            21 => self.room_trap_hall(),
            _ => self.room_delver(),
        }
    }

    // ------------------------------------------------------------ rooms

    fn room_ambush(&mut self) {
        let kind = self.random_enemy();
        let def = enemy(kind);
        let has_food = self.hero.as_ref().map(|h| h.pack.iter().any(|i| i.def().kind == Kind::Food)).unwrap_or(false);
        let beast = matches!(kind, EnemyKind::Gnawer | EnemyKind::Brute | EnemyKind::RimeWolf | EnemyKind::MagmaCrawler | EnemyKind::TempleAsp);
        let mut body = def.intro.t().to_string();
        if !self.lit() {
            body = tr!("In the dark you hear it before you see it. {}", "En la oscuridad lo oyes antes de verlo. {}", body);
        }
        let wits = self.h().wits;
        let choices = vec![
            ch(tr!("Fight", "Luchar"), move |g| g.fight(kind, None, Some(String::new()))),
            ch_req(tr!("Sneak past", "Pasar a hurtadillas"), tr!("Wits", "Ingenio"), true, move |g| {
                if g.check(wits, 6) {
                    g.result(tr!("Unseen", "Sin ser visto"), tr!("You hold your breath and slip by in the shadows.", "Contienes el aliento y te deslizas entre las sombras."), Tone::Good, SceneKind::Hall)
                } else {
                    g.fight(kind, None, Some(tr!("A loose stone clatters. It turns toward you.", "Una piedra suelta repiquetea. Se gira hacia ti.")))
                }
            }),
            ch_req(tr!("Throw it some food", "Lanzarle comida"), tr!("beasts only, costs food", "solo bestias, cuesta comida"), beast && has_food, |g| {
                let h = g.h();
                if let Some(p) = h.pack.iter().enumerate().filter(|(_, i)| i.def().kind == Kind::Food).min_by_key(|(_, i)| i.base_value()).map(|(p, _)| p) {
                    h.pack.remove(p);
                }
                g.result(tr!("Distracted", "Distraído"), tr!("It pounces on the food. You leave it chewing.", "Se lanza sobre la comida. Lo dejas masticando."), Tone::Calm, SceneKind::Hall)
            }),
        ];
        let mut scene = self.scene(SceneKind::Enemy);
        scene.look = Some(def.look);
        self.show(Card { title: def.name.t().into(), body, scene, choices, tone: Tone::Danger, tick: true });
    }

    fn room_fork(&mut self) {
        let a = self.rng.range(0, 3);
        let b = self.rng.range(0, 3);
        self.fork_card(a, b, None);
    }

    fn fork_card(&mut self, a: i32, b: i32, hint: Option<String>) {
        let mut body = tr!(
            "The passage splits around a cracked pillar. Cold air comes from the left, a faint smell of smoke from the right.",
            "El pasaje se divide en torno a una columna agrietada. Aire frío viene de la izquierda, un leve olor a humo de la derecha."
        );
        if let Some(h) = &hint {
            body = format!("{body}\n\n{h}");
        }
        let wits = self.h().wits;
        let mut choices = vec![
            ch(tr!("Go left", "Ir a la izquierda"), move |g| g.fork_outcome(a)),
            ch(tr!("Go right", "Ir a la derecha"), move |g| g.fork_outcome(b)),
        ];
        if hint.is_none() {
            choices.push(ch_req(tr!("Listen at each passage", "Escuchar en cada pasaje"), tr!("Wits", "Ingenio"), true, move |g| {
                let hint = if g.check(wits, 5) {
                    let say = |o: i32| match o {
                        0 => tr!("silence", "silencio"),
                        1 => tr!("the clink of something metal", "el tintineo de algo metálico"),
                        2 => tr!("breathing", "una respiración"),
                        _ => tr!("a faint, regular ticking", "un leve tic-tac regular"),
                    };
                    tr!("From the left: {}. From the right: {}.", "Por la izquierda: {}. Por la derecha: {}.", say(a), say(b))
                } else {
                    tr!("You hear only your own heartbeat.", "Solo oyes tu propio corazón.")
                };
                g.fork_card(a, b, Some(hint));
            }));
            choices.push(ch_req(tr!("Throw a torch down each way", "Lanzar una antorcha por cada lado"), tr!("uses a Torch", "gasta una Antorcha"), self.has(ItemId::Torch), move |g| {
                g.h().take(ItemId::Torch);
                let say = |o: i32| match o {
                    0 => tr!("an empty passage", "un pasaje vacío"),
                    1 => tr!("something glinting", "algo que brilla"),
                    2 => tr!("eyes, reflecting the flame", "ojos que reflejan la llama"),
                    _ => tr!("pressure plates in the floor", "placas de presión en el suelo"),
                };
                let hint = tr!("Left: {}. Right: {}.", "Izquierda: {}. Derecha: {}.", say(a), say(b));
                g.fork_card(a, b, Some(hint));
            }));
        }
        self.room(SceneKind::Fork, tr!("A fork in the dark", "Una bifurcación"), body, choices);
    }

    fn fork_outcome(&mut self, o: i32) {
        match o {
            0 => self.result(tr!("A quiet passage", "Un pasaje tranquilo"), tr!("Nothing but dust and old footprints. Some of them might be your family's.", "Solo polvo y viejas huellas. Algunas podrían ser de tu familia."), Tone::Calm, SceneKind::Hall),
            1 => {
                let t = self.treasure();
                self.result(tr!("A forgotten niche", "Un nicho olvidado"), tr!("A collapsed niche holds a dead delver's stash. {}", "Un nicho derrumbado guarda el alijo de un explorador muerto. {}", t), Tone::Good, SceneKind::Hall)
            }
            2 => {
                let k = self.random_enemy();
                self.fight(k, None, None)
            }
            _ => {
                let luck = self.h().luck;
                if self.check(luck, 6) {
                    self.result(tr!("A trap", "Una trampa"), tr!("A plate clicks underfoot. You throw yourself flat as darts hiss overhead.", "Una placa cede bajo tu pie. Te tiras al suelo mientras pasan dardos silbando."), Tone::Calm, SceneKind::Hall)
                } else {
                    let d = self.rng.range(2, 4);
                    self.hurt(d, bi!("was killed by an old trap", "murió por una vieja trampa"));
                    self.result(tr!("A trap", "Una trampa"), tr!("A plate clicks underfoot. Darts bite into your side. (-{} health)", "Una placa cede bajo tu pie. Unos dardos se te clavan en el costado. (-{} salud)", d), Tone::Danger, SceneKind::Hall)
                }
            }
        }
    }

    fn room_door(&mut self) {
        let might = self.h().might;
        let wits = self.h().wits;
        let choices = vec![
            ch_req(tr!("Kick it in", "Derribarla a patadas"), tr!("Might", "Fuerza"), true, move |g| {
                if g.check(might, 6) {
                    let t = g.treasure();
                    g.result(tr!("The door gives way", "La puerta cede"), tr!("Rotten wood splinters. Inside, a burial store. {}", "La madera podrida se astilla. Dentro, un almacén funerario. {}", t), Tone::Good, SceneKind::Door)
                } else {
                    g.hurt(2, bi!("broke against a dungeon door", "se rompió contra una puerta de la mazmorra"));
                    if g.rng.chance(0.4) {
                        let k = g.random_enemy();
                        g.fight(k, None, Some(tr!("The noise brings something running.", "El ruido atrae a algo.")))
                    } else {
                        g.result(tr!("The door holds", "La puerta aguanta"), tr!("You bruise your heel. The door does not care. (-2 health)", "Te magullas el talón. A la puerta le da igual. (-2 salud)"), Tone::Calm, SceneKind::Door)
                    }
                }
            }),
            ch_req(tr!("Pick the lock", "Forzar la cerradura"), tr!("needs a Lockpick", "necesita una Ganzúa"), self.has(ItemId::Lockpick), move |g| {
                if g.check(wits, 4) {
                    let t = g.treasure();
                    g.result(tr!("Click", "Clic"), tr!("The lock turns sweetly. {}", "La cerradura gira con suavidad. {}", t), Tone::Good, SceneKind::Door)
                } else {
                    g.h().take(ItemId::Lockpick);
                    g.result(tr!("Snap", "Crac"), tr!("The pick snaps in the lock.", "La ganzúa se rompe dentro de la cerradura."), Tone::Calm, SceneKind::Door)
                }
            }),
            ch_req(tr!("Burn it down", "Quemarla"), tr!("uses a Torch, takes time", "gasta una Antorcha, lleva tiempo"), self.has(ItemId::Torch), |g| {
                g.h().take(ItemId::Torch);
                g.spend(4);
                let t = g.treasure();
                g.result(tr!("Ash and iron", "Ceniza y hierro"), tr!("The door smoulders for a long, hungry while, then falls. {}", "La puerta arde un largo y hambriento rato, y cae. {}", t), Tone::Good, SceneKind::Door)
            }),
            ch(tr!("Leave it closed", "Dejarla cerrada"), |g| g.next_room()),
        ];
        self.room(
            SceneKind::Door,
            tr!("A banded door", "Una puerta reforzada"),
            tr!("Oak bound with black iron, and a lock the size of your hand. Someone wanted this kept shut.", "Roble con bandas de hierro negro y una cerradura del tamaño de tu mano. Alguien quería mantenerla cerrada."),
            choices,
        );
    }

    fn room_altar(&mut self) {
        let faith = self.h().faith;
        let taken = self.world.flag("blade_taken");
        let pray = move |g: &mut Game| {
            if g.check(faith, 5) {
                let h = g.h();
                h.max_hp += 2;
                h.hp = h.max_hp;
                g.result(tr!("A blessing", "Una bendición"), tr!("Warmth spreads through your chest. (+2 max health, fully healed)", "Un calor se extiende por tu pecho. (+2 salud máxima, curado del todo)"), Tone::Good, SceneKind::Altar)
            } else {
                g.hurt(3, bi!("was struck down at a cursed altar", "fue fulminado en un altar maldito"));
                g.result(tr!("The altar answers", "El altar responde"), tr!("Something cold answers your prayer. (-3 health)", "Algo frío responde a tu plegaria. (-3 salud)"), Tone::Danger, SceneKind::Altar)
            }
        };
        if taken {
            let choices = vec![ch_req(tr!("Pray", "Rezar"), tr!("Faith", "Fe"), true, pray), ch(tr!("Move on", "Seguir"), |g| g.next_room())];
            self.room(
                SceneKind::Altar,
                tr!("An empty altar", "Un altar vacío"),
                tr!("The altar's cradle is empty. Someone of your blood took the blade, and the dust still remembers its shape.", "La cuna del altar está vacía. Alguien de tu sangre se llevó la hoja, y el polvo aún recuerda su forma."),
                choices,
            );
            return;
        }
        let choices = vec![
            ch(tr!("Take the blade", "Tomar la hoja"), |g| {
                g.world.set_flag("blade_taken");
                let t = g.give_id(ItemId::CursedBlade);
                g.result(
                    tr!("It is yours now", "Ahora es tuya"),
                    tr!("{} The hilt is warm, like a hand. Equip it from your pack, if you dare: it drinks from whoever carries it.", "{} La empuñadura está tibia, como una mano. Equípala desde la mochila si te atreves: bebe de quien la lleve.", t),
                    Tone::Danger,
                    SceneKind::Altar,
                )
            }),
            ch_req(tr!("Pray", "Rezar"), tr!("Faith", "Fe"), true, pray),
            ch(tr!("Pocket the offerings", "Embolsarse las ofrendas"), |g| {
                let gold = g.rng.range(5, 15) as u32;
                g.h().gold += gold;
                if g.rng.chance(0.35) {
                    g.fight(EnemyKind::Wraith, None, Some(tr!("You take {} gold. A lantern kindles behind the altar.", "Tomas {} de oro. Un farol se enciende tras el altar.", gold)))
                } else {
                    g.result(tr!("Offerings", "Ofrendas"), tr!("You scoop up {} gold in old coins.", "Recoges {} de oro en monedas antiguas.", gold), Tone::Good, SceneKind::Altar)
                }
            }),
            ch(tr!("Leave it be", "Dejarlo estar"), |g| g.next_room()),
        ];
        self.room(
            SceneKind::Altar,
            tr!("A humming blade", "Una hoja que zumba"),
            tr!("On a black altar lies a sword that hums like a wasp in a jar. Old coins are scattered around it as offerings.", "Sobre un altar negro yace una espada que zumba como una avispa en un frasco. Alrededor hay monedas viejas, como ofrendas."),
            choices,
        );
    }

    fn room_tree(&mut self) {
        let r = self.world.res("ember_fig").clone();
        let rest = |g: &mut Game| {
            g.heal(3);
            g.result(tr!("Daylight", "Luz del día"), tr!("You rest a while in the thin daylight. (+3 health)", "Descansas un rato bajo la tenue luz del día. (+3 salud)"), Tone::Good, SceneKind::Tree)
        };
        if r.stock == 0 {
            let body = tr!(
                "A fig tree grows under a shaft of daylight, its branches bare. {} stripped it in generation {}. It will bear fruit again in {} generations.",
                "Una higuera crece bajo un rayo de luz, con las ramas desnudas. {} la agotó en la generación {}. Volverá a dar fruto en {} generaciones.",
                r.depleted_by,
                r.depleted_gen,
                r.regrow_in
            );
            let choices = vec![ch(tr!("Rest in the light", "Descansar en la luz"), rest), ch(tr!("Move on", "Seguir"), |g| g.next_room())];
            return self.room(SceneKind::Tree, tr!("A bare fig tree", "Una higuera desnuda"), body, choices);
        }
        let n = r.stock;
        let choices = vec![
            ch(tr!("Pick one fig", "Coger un higo"), |g| {
                let r = g.world.res("ember_fig");
                r.stock -= 1;
                if r.stock == 0 {
                    g.deplete("ember_fig", 3);
                }
                let t = g.give_id(ItemId::EmberFig);
                g.result(tr!("One fig", "Un higo"), tr!("{} The tree will have more for those who come after.", "{} El árbol tendrá más para los que vengan después.", t), Tone::Good, SceneKind::Tree)
            }),
            ch_req(tr!("Harvest every fig", "Cosechar todos los higos"), tr!("the tree will be bare for 3 generations", "el árbol quedará desnudo 3 generaciones"), true, move |g| {
                let mut got = 0;
                for _ in 0..n {
                    if g.h().pack.len() < PACK_SIZE {
                        g.h().pack.push(Item::new(ItemId::EmberFig));
                        got += 1;
                    }
                }
                g.deplete("ember_fig", 3);
                g.result(
                    tr!("Stripped bare", "Desnudo"),
                    tr!("You take {} figs and leave the branches bare. Your children will find nothing here.", "Te llevas {} higos y dejas las ramas desnudas. Tus hijos no encontrarán nada aquí.", got),
                    Tone::Calm,
                    SceneKind::Tree,
                )
            }),
            ch(tr!("Eat a fig here", "Comer un higo aquí"), |g| {
                let r = g.world.res("ember_fig");
                r.stock -= 1;
                if r.stock == 0 {
                    g.deplete("ember_fig", 3);
                }
                g.feed(3);
                g.heal(2);
                g.result(tr!("Sweet", "Dulce"), tr!("Warm juice runs down your chin. (+3 food, +2 health)", "Un jugo tibio te corre por la barbilla. (+3 comida, +2 salud)"), Tone::Good, SceneKind::Tree)
            }),
            ch(tr!("Rest in the light", "Descansar en la luz"), rest),
        ];
        self.room(
            SceneKind::Tree,
            tr!("The Ember Fig", "La Higuera de Ascua"),
            tr!(
                "A fig tree grows impossibly under a shaft of daylight. {} figs glow among its leaves like coals.",
                "Una higuera crece, imposible, bajo un rayo de luz. {} higos brillan entre sus hojas como brasas.",
                n
            ),
            choices,
        );
    }

    fn room_mushrooms(&mut self) {
        let r = self.world.res("glowcaps").clone();
        if r.stock == 0 {
            let body = tr!(
                "Only ash and stubs remain here. {} cleared this patch in generation {}. It returns in {} generations.",
                "Aquí solo quedan ceniza y tocones. {} arrasó esta parcela en la generación {}. Volverá en {} generaciones.",
                r.depleted_by,
                r.depleted_gen,
                r.regrow_in
            );
            return self.room(SceneKind::Mushrooms, tr!("A dead patch", "Una parcela muerta"), body, vec![ch(tr!("Move on", "Seguir"), |g| g.next_room())]);
        }
        let n = r.stock;
        let mask = self.has(ItemId::SporeMask);
        let choices = vec![
            ch_req(tr!("Gather a few", "Recoger unos pocos"), if mask { String::new() } else { tr!("risky without a mask", "arriesgado sin máscara") }, true, move |g| {
                let r = g.world.res("glowcaps");
                let take = r.stock.min(2);
                r.stock -= take;
                if r.stock == 0 {
                    g.deplete("glowcaps", 3);
                }
                let mut t = String::new();
                for _ in 0..take {
                    t = g.give_id(ItemId::Glowcap);
                }
                if !mask && g.rng.chance(0.25) {
                    g.infect();
                }
                g.result(tr!("Glowcaps", "Hongos brillantes"), t, Tone::Good, SceneKind::Mushrooms)
            }),
            ch_req(tr!("Harvest the whole patch", "Cosechar toda la parcela"), tr!("gone for 3 generations", "desaparece 3 generaciones"), true, move |g| {
                let mut got = 0;
                for _ in 0..n {
                    if g.h().pack.len() < PACK_SIZE {
                        g.h().pack.push(Item::new(ItemId::Glowcap));
                        got += 1;
                    }
                }
                g.deplete("glowcaps", 3);
                if !mask && g.rng.chance(0.5) {
                    g.infect();
                }
                g.result(tr!("Harvested", "Cosechado"), tr!("You fill your pack with {} glowcaps. The cavern dims.", "Llenas la mochila con {} hongos. La caverna se oscurece.", got), Tone::Calm, SceneKind::Mushrooms)
            }),
            ch_req(tr!("Burn the patch", "Quemar la parcela"), tr!("needs a Torch. Fewer thralls for 5 generations", "necesita Antorcha. Menos siervos durante 5 generaciones"), self.has(ItemId::Torch), |g| {
                g.h().take(ItemId::Torch);
                g.deplete("glowcaps", 5);
                g.result(
                    tr!("Fire", "Fuego"),
                    tr!("The caps scream as they burn. Fewer thralls will rise for a long while, but nothing will grow here either.", "Los hongos chillan al arder. Durante mucho tiempo se alzarán menos siervos, pero aquí tampoco crecerá nada."),
                    Tone::Calm,
                    SceneKind::Mushrooms,
                )
            }),
            ch(tr!("Leave them", "Dejarlos"), |g| g.next_room()),
        ];
        self.room(
            SceneKind::Mushrooms,
            tr!("A glowcap patch", "Una parcela de hongos brillantes"),
            tr!("{} glowcaps light the cavern teal. Alchemists pay well for them. The air shimmers with spores.", "{} hongos iluminan la caverna de turquesa. Los alquimistas pagan bien por ellos. El aire brilla de esporas.", n),
            choices,
        );
    }

    fn room_vein(&mut self) {
        let r = self.world.res("silver_vein").clone();
        if r.stock == 0 {
            let body = tr!(
                "Pick scars cover the wall where {} mined the silver out in generation {}. Miners say it may be found again in {} generations.",
                "Marcas de pico cubren el muro donde {} extrajo la plata en la generación {}. Los mineros dicen que podría volver en {} generaciones.",
                r.depleted_by,
                r.depleted_gen,
                r.regrow_in
            );
            return self.room(SceneKind::Vein, tr!("A worked-out vein", "Una veta agotada"), body, vec![ch(tr!("Move on", "Seguir"), |g| g.next_room())]);
        }
        let might = self.h().might;
        let n = r.stock;
        let choices = vec![
            ch_req(tr!("Pry a chunk loose", "Arrancar un trozo"), tr!("Might", "Fuerza"), true, move |g| {
                if g.check(might, 5) {
                    let r = g.world.res("silver_vein");
                    r.stock -= 1;
                    if r.stock == 0 {
                        g.deplete("silver_vein", 4);
                    }
                    let t = g.give_id(ItemId::SilverOre);
                    g.result(tr!("Silver", "Plata"), t, Tone::Good, SceneKind::Vein)
                } else {
                    g.hurt(2, bi!("was crushed in a rockfall", "murió aplastado por un derrumbe"));
                    g.result(tr!("Rockfall", "Derrumbe"), tr!("The rock shifts and a slab clips your shoulder. (-2 health)", "La roca se mueve y una losa te golpea el hombro. (-2 salud)"), Tone::Danger, SceneKind::Vein)
                }
            }),
            ch_req(tr!("Mine it all out", "Extraerla entera"), tr!("takes long, gone for 4 generations", "lleva tiempo, desaparece 4 generaciones"), true, move |g| {
                g.spend(n * 2);
                let mut got = 0;
                for _ in 0..n {
                    if g.h().pack.len() < PACK_SIZE {
                        g.h().pack.push(Item::new(ItemId::SilverOre));
                        got += 1;
                    }
                }
                g.deplete("silver_vein", 4);
                g.result(tr!("Worked out", "Agotada"), tr!("Hours of hacking. You carry off {} lumps of ore.", "Horas de picar. Te llevas {} trozos de mena.", got), Tone::Calm, SceneKind::Vein)
            }),
            ch(tr!("Leave it", "Dejarla"), |g| g.next_room()),
        ];
        self.room(SceneKind::Vein, tr!("A silver vein", "Una veta de plata"), tr!("Silver threads through the wall here, bright even in the dark. Smiths in the village pay well for ore.", "La plata atraviesa el muro, brillante incluso en la oscuridad. Los herreros pagan bien por la mena."), choices);
    }

    fn room_pearls(&mut self) {
        let r = self.world.res("pearl_bed").clone();
        if r.stock == 0 {
            let body = tr!("The pool's floor is bare. {} took every pearl in generation {}.", "El fondo del estanque está vacío. {} se llevó todas las perlas en la generación {}.", r.depleted_by, r.depleted_gen);
            return self.room(SceneKind::Pearls, tr!("An empty pool", "Un estanque vacío"), body, vec![ch(tr!("Move on", "Seguir"), |g| g.next_room())]);
        }
        let rope = self.has(ItemId::Rope);
        let luck = self.h().luck;
        let n = r.stock;
        let dive = move |g: &mut Game| {
            if rope || g.check(luck, 6) {
                let r = g.world.res("pearl_bed");
                r.stock -= 1;
                if r.stock == 0 {
                    g.deplete("pearl_bed", 4);
                }
                let t = g.give_id(ItemId::DrownedPearl);
                g.result(tr!("A pearl", "Una perla"), t, Tone::Good, SceneKind::Pearls)
            } else {
                g.hurt(4, bi!("drowned in the Vault", "se ahogó en la Bóveda"));
                g.result(tr!("Nearly drowned", "Casi ahogado"), tr!("Something tangles your leg. You claw back to the air, choking. (-4 health)", "Algo se enreda en tu pierna. Vuelves al aire a zarpazos, tosiendo. (-4 salud)"), Tone::Danger, SceneKind::Pearls)
            }
        };
        let choices = vec![
            ch_req(tr!("Dive for a pearl", "Bucear por una perla"), if rope { tr!("your Rope keeps you safe", "tu Cuerda te protege") } else { tr!("dangerous without a Rope", "peligroso sin Cuerda") }, true, dive),
            ch_req(tr!("Strip the whole bed", "Vaciar todo el lecho"), tr!("needs a Rope, gone for 4 generations", "necesita Cuerda, desaparece 4 generaciones"), rope, move |g| {
                let mut got = 0;
                for _ in 0..n {
                    if g.h().pack.len() < PACK_SIZE {
                        g.h().pack.push(Item::new(ItemId::DrownedPearl));
                        got += 1;
                    }
                }
                g.deplete("pearl_bed", 4);
                if g.rng.chance(0.4) {
                    g.fight(EnemyKind::Oarsman, None, Some(tr!("You surface with {} pearls. Something else surfaces too.", "Sales con {} perlas. Algo más sale también.", got)))
                } else {
                    g.result(tr!("Every pearl", "Todas las perlas"), tr!("You surface with {} pearls.", "Sales con {} perlas.", got), Tone::Good, SceneKind::Pearls)
                }
            }),
            ch(tr!("Leave the water alone", "No tocar el agua"), |g| g.next_room()),
        ];
        self.room(SceneKind::Pearls, tr!("The pearl bed", "El lecho de perlas"), tr!("Under black water, {} pale shapes glimmer: drowned pearls, cold as the dead.", "Bajo el agua negra brillan {} formas pálidas: perlas ahogadas, frías como los muertos.", n), choices);
    }

    fn room_hive(&mut self) {
        let r = self.world.res("hive").clone();
        if r.stock == 0 {
            let body = tr!("The pale hive hangs broken and silent. {} took the last comb in generation {}.", "La colmena pálida cuelga rota y silenciosa. {} se llevó el último panal en la generación {}.", r.depleted_by, r.depleted_gen);
            return self.room(SceneKind::Hive, tr!("A silent hive", "Una colmena silenciosa"), body, vec![ch(tr!("Move on", "Seguir"), |g| g.next_room())]);
        }
        let n = r.stock;
        let torch = self.has(ItemId::Torch);
        let take_one = |g: &mut Game| {
            let r = g.world.res("hive");
            r.stock -= 1;
            if r.stock == 0 {
                g.deplete("hive", 2);
            }
            g.give_id(ItemId::Honeycomb)
        };
        let choices = vec![
            ch_req(tr!("Smoke them out", "Ahumarlas"), tr!("uses a Torch", "gasta una Antorcha"), torch, move |g| {
                g.h().take(ItemId::Torch);
                let t = take_one(g);
                g.result(tr!("Honey", "Miel"), tr!("The bees drift into sleep. {}", "Las abejas se adormecen. {}", t), Tone::Good, SceneKind::Hive)
            }),
            ch(tr!("Grab a comb and run", "Coger un panal y correr"), move |g| {
                let t = take_one(g);
                g.hurt(3, bi!("was stung to death by pale bees", "murió picado por abejas pálidas"));
                g.result(tr!("Stung", "Picado"), tr!("{} The stings burn like nettles. (-3 health)", "{} Las picaduras arden como ortigas. (-3 salud)", t), Tone::Danger, SceneKind::Hive)
            }),
            ch_req(tr!("Take every comb", "Llevarse todos los panales"), tr!("needs a Torch, gone for 2 generations", "necesita Antorcha, desaparece 2 generaciones"), torch, move |g| {
                g.h().take(ItemId::Torch);
                let mut got = 0;
                for _ in 0..n {
                    if g.h().pack.len() < PACK_SIZE {
                        g.h().pack.push(Item::new(ItemId::Honeycomb));
                        got += 1;
                    }
                }
                g.deplete("hive", 2);
                g.result(tr!("The hive dies", "La colmena muere"), tr!("You take {} combs. The humming stops.", "Te llevas {} panales. El zumbido cesa.", got), Tone::Calm, SceneKind::Hive)
            }),
            ch(tr!("Leave the bees be", "Dejar a las abejas"), |g| g.next_room()),
        ];
        self.room(SceneKind::Hive, tr!("A pale hive", "Una colmena pálida"), tr!("A hive the size of a barrel hangs from the cavern roof, dripping pale honey. Blind white bees crawl over it.", "Una colmena del tamaño de un barril cuelga del techo, goteando miel pálida. Abejas blancas y ciegas se arrastran por ella."), choices);
    }

    fn room_chest(&mut self) {
        let wits = self.h().wits;
        let might = self.h().might;
        let luck = self.h().luck;
        let mimic = self.depth() > 2 && self.rng.chance(0.12);
        let open = move |g: &mut Game, safe: bool| {
            if mimic {
                return g.fight(EnemyKind::Gnawer, None, Some(tr!("The lid opens. The chest has teeth. A nest of gnawers boils out!", "La tapa se abre. El cofre tiene dientes. ¡Un nido de roedores sale en tropel!")));
            }
            if !safe && !g.check(luck, 5) {
                g.hurt(3, bi!("was killed by a trapped chest", "murió por un cofre con trampa"));
                let t = g.treasure();
                return g.result(tr!("Trapped", "Trampa"), tr!("A needle bites your thumb. (-3 health) {}", "Una aguja te muerde el pulgar. (-3 salud) {}", t), Tone::Danger, SceneKind::Chest);
            }
            let t = g.treasure();
            g.result(tr!("Treasure", "Tesoro"), t, Tone::Good, SceneKind::Chest)
        };
        let choices = vec![
            ch(tr!("Open it", "Abrirlo"), move |g| open(g, false)),
            ch_req(tr!("Check it for traps first", "Buscar trampas primero"), tr!("Wits", "Ingenio"), true, move |g| {
                if mimic && g.check(wits, 6) {
                    return g.result(tr!("Breathing", "Respira"), tr!("The chest is breathing. You back away slowly.", "El cofre respira. Retrocedes despacio."), Tone::Calm, SceneKind::Chest);
                }
                let safe = g.check(wits, 5);
                open(g, safe)
            }),
            ch_req(tr!("Smash it open", "Romperlo"), tr!("Might, may break what's inside", "Fuerza, puede romper el contenido"), true, move |g| {
                if mimic {
                    return open(g, true);
                }
                if g.check(might, 5) {
                    let gold = g.rng.range(6, 14) as u32;
                    g.h().gold += gold;
                    g.result(tr!("Splinters", "Astillas"), tr!("Whatever was fragile is now dust, but {} gold survives.", "Lo frágil es ahora polvo, pero sobreviven {} de oro.", gold), Tone::Calm, SceneKind::Chest)
                } else {
                    g.result(tr!("Sore hands", "Manos doloridas"), tr!("The chest wins.", "El cofre gana."), Tone::Calm, SceneKind::Chest)
                }
            }),
            ch(tr!("Leave it", "Dejarlo"), |g| g.next_room()),
        ];
        self.room(SceneKind::Chest, tr!("An iron-bound chest", "Un cofre con herrajes"), tr!("A heavy chest sits alone in an alcove, too clean for the dust around it.", "Un cofre pesado descansa solo en un nicho, demasiado limpio para el polvo que lo rodea."), choices);
    }

    /// A relative who lost an inheritance feud comes to collect.
    fn room_rival(&mut self) {
        let i = self.rng.range(0, self.world.rivals.len() as i32 - 1) as usize;
        let name = self.world.rivals[i].clone();
        let first = name.split(' ').next().unwrap_or(&name).to_string();
        let gold = self.h().gold;
        let (faith, wits) = (self.h().faith, self.h().wits);
        let ask = (gold / 2).max(1);
        let n1 = name.clone();
        let n2 = name.clone();
        let f2 = first.clone();
        let choices = vec![
            ch_req(tr!("Pay what they ask", "Pagar lo que piden"), tr!("{} gold, and the grudge ends", "{} de oro, y se acaba el rencor", ask), gold >= ask, move |g| {
                g.h().gold -= ask;
                g.world.rivals.retain(|r| r != &n1);
                g.result(tr!("Settled", "Saldado"), tr!("They count the coins twice, then nod. The debt of blood is paid.", "Cuentan las monedas dos veces y asienten. La deuda de sangre está pagada."), Tone::Calm, SceneKind::Hall)
            }),
            ch_req(tr!("Talk about the old days", "Hablar de los viejos tiempos"), tr!("Faith or Wits", "Fe o Ingenio"), true, move |g| {
                if g.check(faith.max(wits), 6) {
                    g.world.rivals.retain(|r| r != &n2);
                    let t = g.give_id(ItemId::Draught);
                    g.h().gold += 10;
                    let gen = g.world.generation;
                    g.world.log(bi!("Gen {}: {} made peace with estranged kin.", "Gen {}: {} hizo las paces con un pariente distanciado.", gen, n2));
                    g.result(tr!("Reconciled", "Reconciliados"), tr!("{} laughs for the first time in years and presses gifts on you: {} and 10 gold.", "{} ríe por primera vez en años y te regala: {} y 10 de oro.", f2, t), Tone::Good, SceneKind::Hall)
                } else {
                    g.hurt(3, bi!("was stabbed by bitter kin", "fue apuñalado por un pariente resentido"));
                    g.result(tr!("Old wounds", "Viejas heridas"), tr!("The talk turns sour, then sharp. A knife flashes before they vanish into the dark. (-3 health)", "La charla se agria y luego se afila. Un cuchillo destella antes de que desaparezcan en la oscuridad. (-3 salud)"), Tone::Danger, SceneKind::Hall)
                }
            }),
            ch(tr!("Draw steel", "Desenvainar"), move |g| {
                g.world.rivals.retain(|r| r != &name);
                g.fight(EnemyKind::Sentry, None, Some(tr!("\"Your line stole everything from me.\"", "\"Tu linaje me lo robó todo.\"")));
                if let Some(c) = g.combat.as_mut() {
                    c.name = crate::i18n::both(format!("{first}, Bitter Kin"), format!("{first}, Pariente Resentido"));
                    c.look = Look::Knight;
                }
                g.combat_card();
            }),
        ];
        let mut scene = self.scene(SceneKind::Enemy);
        scene.look = Some(Look::Knight);
        self.show(Card {
            title: tr!("Estranged kin", "Pariente distanciado"),
            body: tr!(
                "A figure steps out of the shadows wearing your family's face. It is {}, who lost the inheritance feud and never forgave it. \"You owe me.\"",
                "Una figura sale de las sombras con el rostro de tu familia. Es {}, que perdió la disputa por la herencia y nunca lo perdonó. \"Me debes.\"",
                self.world.rivals[i]
            ),
            scene,
            choices,
            tone: Tone::Danger,
            tick: true,
        });
    }

    fn room_prisoner(&mut self) {
        let might = self.h().might;
        let has_food = self.hero.as_ref().map(|h| h.pack.iter().any(|i| i.def().kind == Kind::Food)).unwrap_or(false);
        let pick_ok = self.has(ItemId::Lockpick);
        let free = move |g: &mut Game| {
            g.world.set_flag("prisoner_done");
            g.world.set_flag("prisoner_freed");
            let gen = g.world.generation;
            let me = g.h().name.clone();
            g.world.log(bi!("Gen {}: {} freed a prisoner in the Crypts.", "Gen {}: {} liberó a un prisionero en las Criptas.", gen, me));
            g.h().gold += 10;
            g.result(
                tr!("Freed", "Libre"),
                tr!(
                    "The chains fall. The prisoner presses 10 hidden gold into your hand and swears your family will always have a friend below.",
                    "Las cadenas caen. El prisionero te pone 10 de oro escondidos en la mano y jura que tu familia siempre tendrá un amigo allá abajo."
                ),
                Tone::Good,
                SceneKind::Prisoner,
            )
        };
        let choices = vec![
            ch_req(tr!("Break the chains", "Romper las cadenas"), tr!("Might", "Fuerza"), true, move |g| {
                if g.check(might, 6) {
                    free(g)
                } else {
                    g.hurt(1, bi!("died straining at iron chains", "murió forcejeando con cadenas"));
                    g.result(tr!("Too strong", "Demasiado fuertes"), tr!("The chains hold. The prisoner weeps. Maybe another day, or another of your blood.", "Las cadenas aguantan. El prisionero llora. Quizá otro día, u otro de tu sangre."), Tone::Calm, SceneKind::Prisoner)
                }
            }),
            ch_req(tr!("Pick the shackles", "Forzar los grilletes"), tr!("needs a Lockpick", "necesita una Ganzúa"), pick_ok, free),
            ch_req(tr!("Share some food", "Compartir comida"), tr!("costs food", "cuesta comida"), has_food, |g| {
                let h = g.h();
                if let Some(p) = h.pack.iter().position(|i| i.def().kind == Kind::Food) {
                    h.pack.remove(p);
                }
                h.luck += 1;
                g.result(tr!("Kindness", "Bondad"), tr!("They eat like a wolf and bless your name. You feel luckier. (+1 Luck)", "Come como un lobo y bendice tu nombre. Te sientes con más suerte. (+1 Suerte)"), Tone::Good, SceneKind::Prisoner)
            }),
            ch(tr!("Rob them", "Robarle"), |g| {
                g.world.set_flag("prisoner_done");
                g.world.set_flag("prisoner_robbed");
                let gen = g.world.generation;
                let me = g.h().name.clone();
                g.world.log(bi!("Gen {}: {} robbed a chained prisoner.", "Gen {}: {} robó a un prisionero encadenado.", gen, me));
                let t = g.give_id(ItemId::Locket);
                g.result(tr!("Shameful", "Vergonzoso"), tr!("{} They curse your bloodline as you walk away.", "{} Maldice tu linaje mientras te alejas.", t), Tone::Grim, SceneKind::Prisoner)
            }),
            ch(tr!("Walk past", "Pasar de largo"), |g| g.next_room()),
        ];
        self.room(SceneKind::Prisoner, tr!("A chained prisoner", "Un prisionero encadenado"), tr!("Someone is chained to the wall, thin as a rake, wearing a merchant's ruined silks. \"Please,\" they croak.", "Alguien está encadenado al muro, flaco como un rastrillo, con sedas de mercader destrozadas. \"Por favor\", grazna."), choices);
    }

    pub fn room_merchant(&mut self, notice: String) {
        let friend = self.world.flag("stall_open");
        let markup = if friend { 1.2 } else { 1.6 };
        let price = |base: u32| (base as f32 * markup).round() as u32;
        let gold = self.h().gold;
        let full = self.h().pack.len() >= PACK_SIZE;
        let buy = |id: ItemId, cost: u32| {
            move |g: &mut Game| {
                g.h().gold -= cost;
                let t = g.give_id(id);
                g.room_merchant(t);
            }
        };
        let (r, t, d) = (price(12), price(5), price(16));
        let valuables: u32 = self.hero.as_ref().map(|h| h.pack.iter().filter(|i| matches!(i.def().kind, Kind::Gem | Kind::Relic | Kind::Ore | Kind::Tome)).map(|i| i.base_value() * 6 / 10).sum()).unwrap_or(0);
        let choices = vec![
            ch_req(tr!("Buy a Travel Ration", "Comprar una Ración de Viaje"), tr!("{} gold", "{} de oro", r), gold >= r && !full, buy(ItemId::TravelRation, r)),
            ch_req(tr!("Buy a Torch", "Comprar una Antorcha"), tr!("{} gold", "{} de oro", t), gold >= t && !full, buy(ItemId::Torch, t)),
            ch_req(tr!("Buy a Healing Draught", "Comprar un Tónico Curativo"), tr!("{} gold", "{} de oro", d), gold >= d && !full, buy(ItemId::Draught, d)),
            ch_req(tr!("Sell your valuables", "Vender tus objetos de valor"), tr!("{} gold, a poor price", "{} de oro, mal precio", valuables), valuables > 0, |g| {
                let h = g.h();
                let mut total = 0;
                h.pack.retain(|i| {
                    if matches!(i.def().kind, Kind::Gem | Kind::Relic | Kind::Ore | Kind::Tome) {
                        total += i.base_value() * 6 / 10;
                        false
                    } else {
                        true
                    }
                });
                h.gold += total;
                h.earned += total;
                g.room_merchant(tr!("Sold for {} gold.", "Vendido por {} de oro.", total));
            }),
            ch(tr!("Move on", "Seguir"), |g| g.next_room()),
        ];
        let mut body = if friend {
            tr!(
                "The prisoner your family once freed keeps a lamp-lit stall here now. \"For your blood, a fair price,\" they say.",
                "El prisionero que tu familia liberó tiene ahora aquí un puesto iluminado. \"Para tu sangre, un precio justo\", dice."
            )
        } else {
            tr!("A hooded peddler sits on a crate, wares spread on a blanket. Prices are steep down here.", "Un buhonero encapuchado está sentado en una caja, con su mercancía sobre una manta. Aquí abajo los precios son altos.")
        };
        if !notice.is_empty() {
            body = format!("{notice}\n\n{body}");
        }
        let mut scene = self.scene(SceneKind::Merchant);
        scene.count = friend as u32;
        self.show(Card { title: tr!("A trader below", "Un comerciante bajo tierra"), body, scene, choices, tone: Tone::Calm, tick: false });
    }

    fn room_shrine(&mut self) {
        let faith = self.h().faith;
        let gold = self.h().gold;
        let defiled = self.world.flag("shrine_desecrated");
        let cleanse = |g: &mut Game, full: bool| {
            let h = g.h();
            if full {
                h.hp = h.max_hp;
                h.infection = 0;
            } else {
                h.hp = (h.hp + 6).min(h.max_hp);
                h.infection = h.infection.saturating_sub(1);
            }
        };
        let choices = vec![
            ch_req(tr!("Pray", "Rezar"), tr!("Faith", "Fe"), true, move |g| {
                if g.check(faith, if defiled { 8 } else { 5 }) {
                    cleanse(g, true);
                    g.result(tr!("Answered", "Escuchado"), tr!("Light fills you. Your wounds close and the spore rot burns away.", "La luz te llena. Tus heridas se cierran y la podredumbre se quema."), Tone::Good, SceneKind::Shrine)
                } else {
                    g.result(tr!("Silence", "Silencio"), if defiled { tr!("The defiled saint does not answer your family anymore.", "El santo profanado ya no responde a tu familia.") } else { tr!("Only silence.", "Solo silencio.") }, Tone::Calm, SceneKind::Shrine)
                }
            }),
            ch_req(tr!("Leave an offering", "Dejar una ofrenda"), tr!("5 gold", "5 de oro"), gold >= 5, move |g| {
                g.h().gold -= 5;
                cleanse(g, false);
                g.result(tr!("Accepted", "Aceptada"), tr!("The candles flare. You feel stronger. (+6 health, some spore rot cleansed)", "Las velas se avivan. Te sientes más fuerte. (+6 salud, algo de podredumbre limpia)"), Tone::Good, SceneKind::Shrine)
            }),
            ch_req(tr!("Pry the idol from its niche", "Arrancar el ídolo de su nicho"), tr!("angers the saint for generations", "enfurece al santo durante generaciones"), !defiled, |g| {
                g.world.set_flag("shrine_desecrated");
                if !g.world.has_event(WorldEventKind::SaintsWrath) {
                    g.world.events.push(ActiveEvent { kind: WorldEventKind::SaintsWrath, gens_left: 3 });
                }
                let gen = g.world.generation;
                let me = g.h().name.clone();
                g.world.log(bi!("Gen {}: {} desecrated the Hollow Saint's shrine.", "Gen {}: {} profanó el santuario del Santo Hueco.", gen, me));
                let t = g.give_id(ItemId::GildedIdol);
                g.result(tr!("Desecration", "Profanación"), tr!("{} Every candle goes out at once. The dungeon will be angrier for your children.", "{} Todas las velas se apagan a la vez. La mazmorra estará más furiosa para tus hijos.", t), Tone::Grim, SceneKind::Shrine)
            }),
            ch(tr!("Move on", "Seguir"), |g| g.next_room()),
        ];
        let body = if defiled {
            tr!("The Hollow Saint's shrine. Its niche is empty where your family tore out the idol. The candles burn black.", "El santuario del Santo Hueco. Su nicho está vacío donde tu familia arrancó el ídolo. Las velas arden negras.")
        } else {
            tr!("A small shrine to the Hollow Saint, candles still burning after who knows how long. A gilded idol sits in the niche.", "Un pequeño santuario al Santo Hueco, con velas que aún arden tras quién sabe cuánto. Un ídolo dorado ocupa el nicho.")
        };
        self.room(SceneKind::Shrine, tr!("A shrine", "Un santuario"), body, choices);
    }

    fn room_pool(&mut self) {
        let wits = self.h().wits;
        let choices = vec![
            ch(tr!("Drink", "Beber"), |g| {
                if g.rng.chance(0.55) {
                    g.heal(3);
                    g.result(tr!("Cold water", "Agua fría"), tr!("Clean and cold. (+3 health)", "Limpia y fría. (+3 salud)"), Tone::Good, SceneKind::Pool)
                } else {
                    g.hurt(2, bi!("died of bad water", "murió por agua envenenada"));
                    g.result(tr!("Foul water", "Agua podrida"), tr!("It tastes of iron and something worse. (-2 health)", "Sabe a hierro y a algo peor. (-2 salud)"), Tone::Danger, SceneKind::Pool)
                }
            }),
            ch_req(tr!("Fish for coins", "Pescar monedas"), tr!("Wits", "Ingenio"), true, move |g| {
                if g.check(wits, 5) {
                    let gold = g.rng.range(3, 12) as u32;
                    g.h().gold += gold;
                    g.result(tr!("Wishes", "Deseos"), tr!("Generations of wishes: {} gold.", "Generaciones de deseos: {} de oro.", gold), Tone::Good, SceneKind::Pool)
                } else {
                    g.result(tr!("Slippery", "Resbaladizo"), tr!("Your fingers find only slime.", "Tus dedos solo encuentran lodo."), Tone::Calm, SceneKind::Pool)
                }
            }),
            ch(tr!("Wash your wounds", "Lavar tus heridas"), |g| {
                g.heal(2);
                g.result(tr!("Clean", "Limpio"), tr!("You clean the grime from your cuts. (+2 health)", "Limpias la mugre de tus cortes. (+2 salud)"), Tone::Good, SceneKind::Pool)
            }),
            ch(tr!("Move on", "Seguir"), |g| g.next_room()),
        ];
        self.room(SceneKind::Pool, tr!("A still pool", "Un estanque quieto"), tr!("A pool of black water, perfectly still. Coins glint at the bottom.", "Un estanque de agua negra, totalmente quieto. Brillan monedas en el fondo."), choices);
    }

    fn room_rubble(&mut self) {
        let luck = self.h().luck;
        let choices = vec![
            ch_req(tr!("Dig through", "Cavar"), tr!("takes time and food", "lleva tiempo y comida"), true, |g| {
                g.spend(4);
                if g.rng.chance(0.45) {
                    let t = g.treasure();
                    g.result(tr!("Buried things", "Cosas enterradas"), tr!("Under the stones, a crushed delver's purse. {}", "Bajo las piedras, la bolsa de un explorador aplastado. {}", t), Tone::Good, SceneKind::Rubble)
                } else {
                    g.result(tr!("Through", "Al otro lado"), tr!("Sore hands and a clear path.", "Manos doloridas y camino libre."), Tone::Calm, SceneKind::Rubble)
                }
            }),
            ch_req(tr!("Squeeze through the gap", "Escurrirse por el hueco"), tr!("Luck", "Suerte"), true, move |g| {
                if g.check(luck, 5) {
                    g.result(tr!("Through", "Al otro lado"), tr!("You wriggle through, scraped but whole.", "Te escurres, arañado pero entero."), Tone::Calm, SceneKind::Rubble)
                } else {
                    g.hurt(3, bi!("was crushed in a collapse", "murió aplastado en un derrumbe"));
                    g.result(tr!("Collapse", "Derrumbe"), tr!("The pile shifts on top of you. (-3 health)", "El montón se te viene encima. (-3 salud)"), Tone::Danger, SceneKind::Rubble)
                }
            }),
            ch(tr!("Find another way", "Buscar otro camino"), |g| {
                g.spend(2);
                g.next_room()
            }),
        ];
        self.room(SceneKind::Rubble, tr!("A collapsed passage", "Un pasaje derrumbado"), tr!("The ceiling came down here long ago. There is a gap near the top, just wide enough.", "El techo se vino abajo hace mucho. Hay un hueco arriba, justo lo bastante ancho."), choices);
    }

    fn room_library(&mut self) {
        let wits = self.h().wits;
        let lit = self.lit();
        let choices = vec![
            ch_req(tr!("Read a while", "Leer un rato"), if lit { tr!("Wits", "Ingenio") } else { tr!("too dark to read", "demasiado oscuro para leer") }, lit, move |g| {
                if g.check(wits, 5) {
                    g.h().wits += 1;
                    g.result(tr!("Insight", "Revelación"), tr!("An old bestiary teaches you how things down here move. (+1 Wits)", "Un viejo bestiario te enseña cómo se mueven las cosas aquí abajo. (+1 Ingenio)"), Tone::Good, SceneKind::Library)
                } else {
                    g.h().faith = (g.h().faith - 1).max(0);
                    g.result(tr!("Whispers", "Susurros"), tr!("The words crawl off the page and into your dreams. (-1 Faith)", "Las palabras se arrastran fuera de la página y entran en tus sueños. (-1 Fe)"), Tone::Danger, SceneKind::Library)
                }
            }),
            ch(tr!("Take the whispering tome", "Llevarse el tomo susurrante"), |g| {
                let t = g.give_id(ItemId::WhisperTome);
                g.result(tr!("A heavy book", "Un libro pesado"), tr!("{} Scholars in the village would pay for it.", "{} Los eruditos de la aldea pagarían por él.", t), Tone::Good, SceneKind::Library)
            }),
            ch(tr!("Burn the shelves for warmth", "Quemar los estantes para calentarse"), |g| {
                g.heal(4);
                g.result(tr!("Warmth", "Calor"), tr!("Centuries of learning keep you warm for an hour. (+4 health)", "Siglos de saber te calientan durante una hora. (+4 salud)"), Tone::Calm, SceneKind::Library)
            }),
            ch(tr!("Move on", "Seguir"), |g| g.next_room()),
        ];
        self.room(SceneKind::Library, tr!("A sunken library", "Una biblioteca hundida"), tr!("Shelves of swollen books line a low room. Most are pulp. A few still whisper.", "Estantes de libros hinchados cubren una sala baja. Casi todos son pulpa. Algunos aún susurran."), choices);
    }

    fn room_dark(&mut self) {
        let luck = self.h().luck;
        let choices = vec![
            ch_req(tr!("Light a torch and search", "Encender una antorcha y buscar"), tr!("uses a Torch", "gasta una Antorcha"), self.has(ItemId::Torch), |g| {
                g.h().take(ItemId::Torch);
                let a = g.treasure();
                let b = if g.rng.chance(0.5) { format!(" {}", g.treasure()) } else { String::new() };
                g.result(tr!("Light", "Luz"), tr!("The flame reveals a gallery of grave goods. {}{}", "La llama revela una galería de ajuares funerarios. {}{}", a, b), Tone::Good, SceneKind::Dark)
            }),
            ch_req(tr!("Feel your way along the wall", "Avanzar a tientas por el muro"), tr!("Luck", "Suerte"), true, move |g| {
                if g.check(luck, 5) {
                    let t = g.treasure();
                    g.result(tr!("Fingertips", "A tientas"), tr!("Your fingers close on something. {}", "Tus dedos se cierran sobre algo. {}", t), Tone::Good, SceneKind::Dark)
                } else if g.rng.chance(0.4) {
                    let k = g.random_enemy();
                    g.fight(k, None, Some(tr!("Something in the dark touches you back.", "Algo en la oscuridad te toca a ti.")))
                } else {
                    g.hurt(2, bi!("fell in the dark", "cayó en la oscuridad"));
                    g.result(tr!("A fall", "Una caída"), tr!("The floor ends. You fall hard. (-2 health)", "El suelo se acaba. Caes con fuerza. (-2 salud)"), Tone::Danger, SceneKind::Dark)
                }
            }),
            ch(tr!("Turn back", "Dar la vuelta"), |g| g.next_room()),
        ];
        self.room(SceneKind::Dark, tr!("A lightless gallery", "Una galería sin luz"), tr!("The passage opens into total darkness. You hear dripping, and something faintly glitters.", "El pasaje se abre a una oscuridad total. Oyes goteo, y algo brilla débilmente."), choices);
    }

    fn room_spores(&mut self) {
        let luck = self.h().luck;
        let choices = vec![
            ch_req(tr!("Put on your mask and push through", "Ponerte la máscara y cruzar"), tr!("needs a Spore Mask", "necesita Máscara de Esporas"), self.has(ItemId::SporeMask), |g| {
                let t = g.treasure();
                g.result(tr!("Through the haze", "A través de la bruma"), tr!("Behind the haze lies a thrall's nest, and what they dragged there. {}", "Tras la bruma hay un nido de siervos, y lo que arrastraron allí. {}", t), Tone::Good, SceneKind::SporeTunnel)
            }),
            ch_req(tr!("Hold your breath and run", "Contener el aliento y correr"), tr!("Luck", "Suerte"), true, move |g| {
                if g.check(luck, 6) {
                    g.result(tr!("Through", "Al otro lado"), tr!("You burst out the far side, lungs on fire, clean.", "Sales por el otro lado con los pulmones ardiendo, limpio."), Tone::Calm, SceneKind::SporeTunnel)
                } else {
                    g.infect();
                    g.result(tr!("A breath", "Un aliento"), tr!("Halfway through, you gasp.", "A mitad de camino, jadeas."), Tone::Danger, SceneKind::SporeTunnel)
                }
            }),
            ch_req(tr!("Go the long way around", "Dar el rodeo largo"), tr!("costs time and food", "cuesta tiempo y comida"), true, |g| {
                g.spend(5);
                g.next_room()
            }),
        ];
        self.room(SceneKind::SporeTunnel, tr!("A spore-choked tunnel", "Un túnel ahogado en esporas"), tr!("The tunnel ahead is thick with drifting, glowing spores. Breathing here is how thralls are made.", "El túnel está lleno de esporas brillantes a la deriva. Respirar aquí es como se hacen los siervos."), choices);
    }

    fn room_delver(&mut self) {
        let might = self.h().might;
        let has_food = self.hero.as_ref().map(|h| h.pack.iter().any(|i| i.def().kind == Kind::Food)).unwrap_or(false);
        let choices = vec![
            ch_req(tr!("Sell them some food", "Venderle comida"), tr!("they pay double", "paga el doble"), has_food, |g| {
                let h = g.h();
                if let Some(p) = h.pack.iter().position(|i| i.def().kind == Kind::Food) {
                    let it = h.pack.remove(p);
                    let price = it.base_value() * 2;
                    h.gold += price;
                    h.earned += price;
                    return g.result(tr!("A deal", "Un trato"), tr!("They pay {} gold for your {}.", "Te paga {} de oro por {}.", price, it.name()), Tone::Good, SceneKind::Hall);
                }
                g.next_room()
            }),
            ch(tr!("Share their fire", "Compartir su fuego"), |g| {
                g.heal(3);
                let t = g.give_id(ItemId::Torch);
                g.result(tr!("Company", "Compañía"), tr!("You trade stories of the deep. (+3 health) They give you a spare torch. {}", "Intercambiáis historias de las profundidades. (+3 salud) Te da una antorcha de sobra. {}", t), Tone::Good, SceneKind::Hall)
            }),
            ch_req(tr!("Rob them", "Robarle"), tr!("Might", "Fuerza"), true, move |g| {
                if g.check(might, 6) {
                    let t = g.treasure();
                    g.result(tr!("Robbery", "Robo"), tr!("They flee into the dark, leaving their pack. {}", "Huye a la oscuridad dejando su mochila. {}", t), Tone::Grim, SceneKind::Hall)
                } else {
                    g.hurt(4, bi!("was stabbed by another delver", "fue apuñalado por otro explorador"));
                    g.result(tr!("A knife", "Un cuchillo"), tr!("They were faster. (-4 health)", "Fue más rápido. (-4 salud)"), Tone::Danger, SceneKind::Hall)
                }
            }),
            ch(tr!("Nod and move on", "Saludar y seguir"), |g| g.next_room()),
        ];
        self.room(SceneKind::Hall, tr!("Another delver", "Otro explorador"), tr!("Another delver from the village sits by a small fire, counting their haul.", "Otro explorador de la aldea está junto a una pequeña hoguera, contando su botín."), choices);
    }

    fn room_corpse(&mut self, i: usize) {
        self.h().met.push(i as u32);
        let a = self.world.ancestors[i].clone();
        let gear: Vec<String> = a.items.iter().map(|it| it.name()).collect();
        let gear_txt = if gear.is_empty() { tr!("nothing", "nada") } else { gear.join(", ") };
        let body = tr!(
            "Bones in a cloak you know from family stories: {} of generation {}, who {}. They still carry: {}.",
            "Huesos con una capa que conoces de las historias familiares: {} de la generación {}, que {}. Aún lleva: {}.",
            a.name,
            a.generation,
            a.cause_text(),
            gear_txt
        );
        let mut body = body;
        if let Some(t) = self.recover_sketch(i) {
            body = format!("{body}\n\n{t}");
        }
        let faith = self.h().faith;
        let choices = vec![
            ch_req(tr!("Take their gear", "Tomar su equipo"), String::new(), !a.items.is_empty(), move |g| {
                let items = std::mem::take(&mut g.world.ancestors[i].items);
                g.world.ancestors[i].fate = Fate::Looted;
                let lines: Vec<String> = items.into_iter().map(|it| g.give(it)).collect();
                g.result(tr!("Inheritance", "Herencia"), lines.join(" "), Tone::Calm, SceneKind::Corpse)
            }),
            ch_req(tr!("Keep one keepsake, bury the rest", "Guardar un recuerdo y enterrar el resto"), tr!("a blessing", "una bendición"), !a.items.is_empty(), move |g| {
                let items = std::mem::take(&mut g.world.ancestors[i].items);
                g.world.ancestors[i].fate = Fate::Buried;
                let best = items.into_iter().filter(|it| !it.def().cursed).max_by_key(|it| it.base_value());
                let mut t = String::new();
                if let Some(b) = best {
                    t = g.give(b);
                }
                g.h().luck += 1;
                g.result(tr!("Laid to rest", "Descanso"), tr!("{} You feel watched over. (+1 Luck)", "{} Te sientes protegido. (+1 Suerte)", t), Tone::Good, SceneKind::Corpse)
            }),
            ch_req(tr!("Bury them with everything", "Enterrarlo con todo"), tr!("Faith", "Fe"), true, move |g| {
                g.world.ancestors[i].fate = Fate::Buried;
                g.world.ancestors[i].items.clear();
                let h = g.h();
                h.luck += 1;
                h.hp = h.max_hp;
                if g.check(faith, 4) {
                    g.h().faith += 1;
                }
                g.result(tr!("Laid to rest", "Descanso"), tr!("You build a cairn and say their name. A calm settles over you. (Healed, +1 Luck)", "Levantas un túmulo y dices su nombre. Te invade la calma. (Curado, +1 Suerte)"), Tone::Good, SceneKind::Corpse)
            }),
            ch(tr!("Leave them", "Dejarlo"), |g| g.next_room()),
        ];
        self.room(SceneKind::Corpse, tr!("Family bones", "Huesos de familia"), body, choices);
    }

    fn room_returned(&mut self, i: usize) {
        self.h().met.push(i as u32);
        let a = self.world.ancestors[i].clone();
        let spore = a.fate == Fate::Sporebound;
        let gear: Vec<String> = a.items.iter().map(|it| it.name()).collect();
        let gear_txt = if gear.is_empty() { tr!("nothing", "nada") } else { gear.join(", ") };
        let body = if spore {
            tr!(
                "It wears the face of {} (generation {}), threaded with white mould. Caps sprout from its shoulders. It still carries: {}.",
                "Lleva el rostro de {} (generación {}), cosido de moho blanco. Le brotan hongos de los hombros. Aún lleva: {}.",
                a.name,
                a.generation,
                gear_txt
            )
        } else {
            tr!(
                "{} (generation {}) walks toward you, the cursed blade fused to their hand. It still carries: {}.",
                "{} (generación {}) camina hacia ti con la hoja maldita fundida a su mano. Aún lleva: {}.",
                a.name,
                a.generation,
                gear_txt
            )
        };
        let faith = self.h().faith;
        let luck = self.h().luck;
        let kind = if spore { EnemyKind::Thrall } else { EnemyKind::Hollowed };
        let choices = vec![
            ch(tr!("Fight to free them", "Luchar para liberarlo"), move |g| g.fight(kind, Some(i), Some(String::new()))),
            ch_req(tr!("Speak their name", "Pronunciar su nombre"), tr!("Faith", "Fe"), true, move |g| {
                if g.check(faith, 7) {
                    let items = std::mem::take(&mut g.world.ancestors[i].items);
                    g.world.ancestors[i].fate = Fate::Freed;
                    let lines: Vec<String> = items.into_iter().map(|it| g.give(it)).collect();
                    g.result(tr!("Remembered", "Recordado"), tr!("It stops. Something behind the eyes remembers. It lays down its burden and crumbles. {}", "Se detiene. Algo tras los ojos recuerda. Deja su carga y se desmorona. {}", lines.join(" ")), Tone::Good, SceneKind::Corpse)
                } else {
                    g.fight(kind, Some(i), Some(tr!("It hears its name and screams.", "Oye su nombre y grita.")))
                }
            }),
            ch_req(tr!("Run", "Correr"), tr!("Luck", "Suerte"), true, move |g| {
                if g.check(luck, 5) {
                    g.result(tr!("Escaped", "Escapaste"), tr!("You run. It will still be here for the next of your blood.", "Corres. Seguirá aquí para el próximo de tu sangre."), Tone::Calm, SceneKind::Hall)
                } else {
                    g.fight(kind, Some(i), Some(tr!("It is faster than it looks.", "Es más rápido de lo que parece.")))
                }
            }),
        ];
        let mut scene = self.scene(SceneKind::Enemy);
        scene.look = Some(if spore { Look::Fungal } else { Look::Knight });
        let title = if spore { tr!("{}, Spore-Ridden", "{}, Plagado de Esporas", a.first_name()) } else { tr!("Hollowed {}", "{} el Vaciado", a.first_name()) };
        self.show(Card { title, body, scene, choices, tone: Tone::Danger, tick: true });
    }

    fn room_stairs(&mut self) {
        let depth = self.depth();
        let rope = self.has(ItemId::Rope);
        let can_skip = (depth + 1) % ROOMS_PER_BIOME != 0 && depth % ROOMS_PER_BIOME != 0;
        let choices = vec![
            ch(tr!("Descend", "Descender"), move |g| {
                let h = g.h();
                h.depth = depth + 1;
                h.rooms_here = 0;
                g.world.deepest = g.world.deepest.max(depth + 1);
                g.note(tr!("You descend to depth {}.", "Desciendes a la profundidad {}.", depth + 1));
                g.next_room()
            }),
            ch_req(tr!("Rope down the shaft", "Bajar por el pozo con cuerda"), tr!("needs a Rope, skips a level", "necesita Cuerda, salta un nivel"), rope && can_skip, move |g| {
                let h = g.h();
                h.depth = depth + 2;
                h.rooms_here = 0;
                if g.rng.chance(0.3) {
                    g.h().take(ItemId::Rope);
                    g.note(tr!("The rope frays and you leave it behind.", "La cuerda se deshilacha y la dejas atrás."));
                }
                g.world.deepest = g.world.deepest.max(depth + 2);
                g.note(tr!("You drop to depth {}.", "Bajas a la profundidad {}.", depth + 2));
                g.next_room()
            }),
            ch(tr!("Rest on the steps", "Descansar en los escalones"), |g| {
                g.heal(3);
                if g.rng.chance(0.25) {
                    let k = g.random_enemy();
                    g.fight(k, None, Some(tr!("You doze off, and wake to something sniffing at you.", "Te quedas dormido y despiertas con algo olfateándote.")))
                } else {
                    g.h().rooms_here = 2;
                    g.result(tr!("Rest", "Descanso"), tr!("You sleep a little. (+3 health)", "Duermes un poco. (+3 salud)"), Tone::Good, SceneKind::Stairs)
                }
            }),
        ];
        self.room(
            SceneKind::Stairs,
            tr!("Stairs down", "Escaleras abajo"),
            tr!("Worn steps spiral down into deeper dark. Beside them, an old shaft drops straight down. (Depth {})", "Escalones gastados bajan en espiral hacia una oscuridad más honda. Junto a ellos, un viejo pozo cae a plomo. (Profundidad {})", depth),
            choices,
        );
    }

    fn room_gate(&mut self) {
        let b = self.biome();
        let depth = self.depth();
        self.sketch(depth, crate::maps::GATE);
        let boss = BIOMES[b].boss;
        let bdef = enemy(boss);
        let last = b + 1 >= BIOMES.len();
        if self.world.flag(&format!("gate_{b}")) {
            let mut choices = vec![];
            choices.push(self.realm_door(
                if last { tr!("Go deeper still", "Bajar aún más") } else { tr!("Pass into {}", "Pasar a {}", BIOMES[b + 1].name.t()) },
                depth + 1,
            ));
            choices.push(ch(tr!("Rest by the broken gate", "Descansar junto a la puerta rota"), |g| {
                g.heal(4);
                g.h().rooms_here = 1;
                g.result(tr!("Rest", "Descanso"), tr!("Your family's victory keeps this place quiet. (+4 health)", "La victoria de tu familia mantiene este lugar en calma. (+4 salud)"), Tone::Good, SceneKind::Gate)
            }));
            return self.room(
                SceneKind::Gate,
                tr!("The broken gate", "La puerta rota"),
                tr!("The great gate stands open, its guardian shattered by your family long ago. {} lies beyond.", "La gran puerta está abierta; tu familia destrozó a su guardián hace tiempo. Más allá está {}.", if last { tr!("the deep", "lo profundo") } else { BIOMES[b + 1].name.t().to_string() }),
                choices,
            );
        }
        let relic = self.hero.as_ref().and_then(|h| h.pack.iter().position(|i| i.def().kind == Kind::Relic && i.base_value() >= 40));
        let choices = vec![
            ch(tr!("Challenge {}", "Desafiar a {}", bdef.name.t()), move |g| g.fight(boss, None, None)),
            ch_req(tr!("Offer a relic to pass, this once", "Ofrecer una reliquia para pasar, solo esta vez"), tr!("needs a relic worth 40+", "necesita una reliquia de 40+"), relic.is_some() && !last && self.party_len() >= crate::party::party_need(biome_of_depth(depth + 1)), move |g| {
                if let Some(p) = relic {
                    g.h().pack.remove(p);
                }
                g.enter_realm(depth + 1)
            }),
            ch(tr!("Turn back", "Dar la vuelta"), |g| {
                g.h().rooms_here = 1;
                g.next_room()
            }),
        ];
        let mut scene = self.scene(SceneKind::Gate);
        scene.look = Some(bdef.look);
        scene.count = 1;
        self.show(Card {
            title: tr!("The gate of {}", "La puerta de {}", BIOMES[b].name.t()),
            body: tr!(
                "A gate of black stone closes the way down. Before it waits {}. No one of your blood has passed it yet.",
                "Una puerta de piedra negra cierra el camino. Ante ella aguarda {}. Nadie de tu sangre la ha cruzado aún.",
                bdef.name.t()
            ),
            scene,
            choices,
            tone: Tone::Danger,
            tick: true,
        });
    }
    // ------------------------------------------------------------ deeper realms

    fn room_ice_tomb(&mut self) {
        let r = self.world.res("frost_lilies").clone();
        let torch = self.has(ItemId::Torch);
        let might = self.h().might;
        let lilies = r.stock;
        let body = if lilies > 0 {
            tr!(
                "A delver is frozen upright in a wall of blue ice, pack still on their back. Around their boots grow {} frost lilies.",
                "Un explorador está congelado de pie en un muro de hielo azul, con la mochila a la espalda. A sus pies crecen {} lirios de escarcha.",
                lilies
            )
        } else {
            tr!(
                "A delver is frozen upright in a wall of blue ice. The lilies at their feet were picked bare by {} in generation {}.",
                "Un explorador está congelado de pie en un muro de hielo azul. {} arrancó los lirios a sus pies en la generación {}.",
                r.depleted_by,
                r.depleted_gen
            )
        };
        let mut choices = vec![
            ch_req(tr!("Melt them free with a torch", "Derretir el hielo con una antorcha"), tr!("uses a Torch", "gasta una Antorcha"), torch, |g| {
                g.h().take(ItemId::Torch);
                let gold = g.rng.range(6, 18) as u32;
                g.h().gold += gold;
                let id = *g.rng.pick(&[ItemId::ChainShirt, ItemId::Locket, ItemId::TravelRation, ItemId::FurCloak, ItemId::SilverOre]);
                let t = g.give_id(id);
                g.result(tr!("Thawed", "Descongelado"), tr!("The ice weeps and lets go. {} Their purse holds {} gold.", "El hielo llora y lo suelta. {} Su bolsa guarda {} de oro.", t, gold), Tone::Good, SceneKind::IceTomb)
            }),
            ch_req(tr!("Hack at the ice", "Picar el hielo"), tr!("Might, slow", "Fuerza, lento"), true, move |g| {
                g.spend(2);
                if g.check(might, 6) {
                    let t = g.give_id(ItemId::SilverOre);
                    g.result(tr!("Chipped free", "Liberado a golpes"), tr!("Your arms ache, but the pack comes loose. {}", "Te duelen los brazos, pero la mochila se suelta. {}", t), Tone::Good, SceneKind::IceTomb)
                } else {
                    g.hurt(2, bi!("was crushed by falling ice", "murió aplastado por el hielo"));
                    g.result(tr!("Icefall", "Caída de hielo"), tr!("A shelf of ice cracks off above you. (-2 health)", "Una placa de hielo se desprende sobre ti. (-2 salud)"), Tone::Danger, SceneKind::IceTomb)
                }
            }),
        ];
        if lilies > 0 {
            choices.push(ch(tr!("Pick a frost lily", "Coger un lirio de escarcha"), |g| {
                let r = g.world.res("frost_lilies");
                r.stock -= 1;
                if r.stock == 0 {
                    g.deplete("frost_lilies", 3);
                }
                let t = g.give_id(ItemId::FrostLily);
                g.result(tr!("Frost lily", "Lirio de escarcha"), t, Tone::Good, SceneKind::IceTomb)
            }));
        }
        choices.push(ch(tr!("Leave them to the cold", "Dejarlo al frío"), |g| g.next_room()));
        self.room(SceneKind::IceTomb, tr!("The frozen delver", "El explorador helado"), body, choices);
    }

    fn room_lava_flow(&mut self) {
        let r = self.world.res("obsidian").clone();
        let boots = self.has(ItemId::CinderBoots);
        let nimble = self.h().wits;
        let n = r.stock;
        if n == 0 {
            let body = tr!(
                "A river of lava, crusted at the edges. {} broke off all the black glass here in generation {}; it will take {} generations to cool again.",
                "Un río de lava con los bordes encostrados. {} arrancó todo el vidrio negro en la generación {}; tardará {} generaciones en volver a enfriarse.",
                r.depleted_by,
                r.depleted_gen,
                r.regrow_in
            );
            return self.room(SceneKind::LavaFlow, tr!("A cooled-out flow", "Una colada agotada"), body, vec![ch(tr!("Move on", "Seguir"), |g| g.next_room())]);
        }
        let cross = move |g: &mut Game| {
            if boots || g.check(nimble, 6) {
                let r = g.world.res("obsidian");
                r.stock -= 1;
                if r.stock == 0 {
                    g.deplete("obsidian", 4);
                }
                let t = g.give_id(ItemId::Obsidian);
                g.result(tr!("Black glass", "Vidrio negro"), t, Tone::Good, SceneKind::LavaFlow)
            } else {
                g.hurt(4, bi!("fell into a lava river", "cayó en un río de lava"));
                g.result(tr!("Scorched", "Abrasado"), tr!("The crust breaks under you. You haul yourself out, trousers on fire. (-4 health)", "La costra se rompe bajo ti. Sales a rastras, con los pantalones ardiendo. (-4 salud)"), Tone::Danger, SceneKind::LavaFlow)
            }
        };
        let choices = vec![
            ch_req(
                tr!("Cross the crust for obsidian", "Cruzar la costra por obsidiana"),
                if boots { tr!("your Cinder Boots keep you safe", "tus Botas de Ceniza te protegen") } else { tr!("Wits, dangerous without Cinder Boots", "Ingenio, peligroso sin Botas de Ceniza") },
                true,
                cross,
            ),
            ch_req(tr!("Break off every shard", "Arrancar todas las esquirlas"), tr!("needs Cinder Boots, gone for 4 generations", "necesita Botas de Ceniza, desaparece 4 generaciones"), boots, move |g| {
                g.spend(n);
                let mut got = 0;
                for _ in 0..n {
                    if g.h().pack.len() < PACK_SIZE {
                        g.h().pack.push(Item::new(ItemId::Obsidian));
                        got += 1;
                    }
                }
                g.deplete("obsidian", 4);
                if g.rng.chance(0.4) {
                    g.fight(EnemyKind::MagmaCrawler, None, Some(tr!("You pry loose {} shards. The lava bulges and something climbs out.", "Arrancas {} esquirlas. La lava se hincha y algo trepa fuera.", got)))
                } else {
                    g.result(tr!("Every shard", "Todas las esquirlas"), tr!("You pry loose {} shards of obsidian.", "Arrancas {} esquirlas de obsidiana.", got), Tone::Good, SceneKind::LavaFlow)
                }
            }),
            ch(tr!("Keep to the cool rock", "Seguir por la roca fría"), |g| g.next_room()),
        ];
        self.room(
            SceneKind::LavaFlow,
            tr!("The lava river", "El río de lava"),
            tr!("A river of lava slides past, crusted black where it cools. On the crust stand {} spires of obsidian.", "Un río de lava se desliza, encostrado de negro donde se enfría. Sobre la costra se alzan {} agujas de obsidiana.", n),
            choices,
        );
    }

    fn room_trap_hall(&mut self) {
        let r = self.world.res("temple_idols").clone();
        let pole = self.has(ItemId::ProbingPole);
        let pick = self.has(ItemId::Lockpick);
        let wits = self.h().wits;
        let n = r.stock;
        if n == 0 {
            let body = tr!(
                "A long hall of carved floor stones leads to bare altars. {} took the idols in generation {}. Darts still stick out of the walls.",
                "Un largo pasillo de losas talladas lleva a altares vacíos. {} se llevó los ídolos en la generación {}. Aún sobresalen dardos de los muros.",
                r.depleted_by,
                r.depleted_gen
            );
            return self.room(SceneKind::TrapHall, tr!("Empty altars", "Altares vacíos"), body, vec![ch(tr!("Move on", "Seguir"), |g| g.next_room())]);
        }
        let walk = move |g: &mut Game| {
            if pole || g.check(wits, 7) {
                let r = g.world.res("temple_idols");
                r.stock -= 1;
                if r.stock == 0 {
                    g.deplete("temple_idols", 5);
                }
                let t = g.give_id(ItemId::JadeIdol);
                g.result(
                    tr!("A jade idol", "Un ídolo de jade"),
                    tr!("Stone by stone, you find the safe path. {}", "Losa a losa, encuentras el camino seguro. {}", t),
                    Tone::Good,
                    SceneKind::TrapHall,
                )
            } else {
                g.hurt(4, bi!("was killed by a temple trap", "murió en una trampa del templo"));
                g.result(tr!("Click", "Clic"), tr!("A stone sinks. Darts sing from the walls. (-4 health)", "Una losa se hunde. Los dardos cantan desde los muros. (-4 salud)"), Tone::Danger, SceneKind::TrapHall)
            }
        };
        let choices = vec![
            ch_req(
                tr!("Cross to the altars", "Cruzar hasta los altares"),
                if pole { tr!("your Probing Pole finds the traps", "tu Pértiga encuentra las trampas") } else { tr!("Wits, deadly without a Probing Pole", "Ingenio, mortal sin Pértiga") },
                true,
                walk,
            ),
            ch_req(tr!("Jam the dart holes, then take them all", "Atascar los agujeros y llevártelos todos"), tr!("needs a Lockpick, gone for 5 generations", "necesita Ganzúa, desaparece 5 generaciones"), pick, move |g| {
                g.h().take(ItemId::Lockpick);
                g.spend(2);
                let mut got = 0;
                for _ in 0..n {
                    if g.h().pack.len() < PACK_SIZE {
                        g.h().pack.push(Item::new(ItemId::JadeIdol));
                        got += 1;
                    }
                }
                g.deplete("temple_idols", 5);
                if g.rng.chance(0.5) {
                    g.fight(EnemyKind::JadeGuardian, None, Some(tr!("You lift {} idols. On the last plinth, a stone warrior turns its head.", "Levantas {} ídolos. En el último pedestal, un guerrero de piedra gira la cabeza.", got)))
                } else {
                    g.result(tr!("Every idol", "Todos los ídolos"), tr!("Your lockpick snaps in the last hole, but you leave with {} idols.", "Tu ganzúa se rompe en el último agujero, pero te vas con {} ídolos.", got), Tone::Good, SceneKind::TrapHall)
                }
            }),
            ch(tr!("Not worth it", "No vale la pena"), |g| g.next_room()),
        ];
        self.room(
            SceneKind::TrapHall,
            tr!("The hall of altars", "La sala de los altares"),
            tr!("A hall of carved floor stones runs to {} jade idols on their altars. Tiny holes pock the walls at knee height.", "Una sala de losas talladas lleva a {} ídolos de jade en sus altares. Agujeritos salpican los muros a la altura de la rodilla.", n),
            choices,
        );
    }

}
