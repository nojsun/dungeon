//! Static game content: items, enemies, traits, world events, names.
//! Everything here is plain data so new content is a matter of adding rows.

use crate::i18n::L;
use nanoserde::{DeJson, SerJson};

// ---------------------------------------------------------------- items

#[derive(Clone, Copy, PartialEq, Eq, Debug, SerJson, DeJson)]
pub enum ItemId {
    // food
    StaleBread,
    EmberFig,
    DriedMeat,
    TravelRation,
    Honeycomb,
    Glowcap,
    // ore, gems, valuables
    SilverOre,
    Garnet,
    DrownedPearl,
    BoneDice,
    Locket,
    GildedIdol,
    WhisperTome,
    WardenCore,
    MatriarchHeart,
    DrownedCrown,
    // weapons
    RustedSword,
    IronSword,
    WarAxe,
    CursedBlade,
    // armour
    LeatherJerkin,
    ChainShirt,
    WardenPlate,
    // tools / keys to areas
    Torch,
    SporeMask,
    Rope,
    Lockpick,
    // potions
    Draught,
    // deeper realms (appended so icon indices stay stable)
    FurCloak,
    CinderBoots,
    ProbingPole,
    FrostLily,
    Obsidian,
    JadeIdol,
    RimeHeart,
    SlagCore,
    SerpentEye,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Food,
    Herb,
    Ore,
    Gem,
    Relic,
    Tome,
    Weapon,
    Armor,
    Tool,
    Potion,
}

pub struct ItemDef {
    pub name: L,
    pub kind: Kind,
    pub value: u32,
    /// Hunger points restored when eaten.
    pub food: i32,
    pub heal: i32,
    pub attack: i32,
    pub defense: i32,
    pub cursed: bool,
    pub desc: L,
}

const fn d(name: L, kind: Kind, value: u32, desc: L) -> ItemDef {
    ItemDef { name, kind, value, food: 0, heal: 0, attack: 0, defense: 0, cursed: false, desc }
}

pub fn item(id: ItemId) -> ItemDef {
    use ItemId::*;
    use Kind::*;
    match id {
        StaleBread => ItemDef { food: 2, ..d(L("Stale Bread", "Pan Duro"), Food, 1, L("Hard as a brick. Still food.", "Duro como un ladrillo. Pero es comida.")) },
        EmberFig => ItemDef { food: 3, heal: 2, ..d(L("Ember Fig", "Higo de Ascua"), Food, 6, L("Warm to the touch, sweet as honey.", "Tibio al tacto, dulce como la miel.")) },
        DriedMeat => ItemDef { food: 4, ..d(L("Dried Meat", "Carne Seca"), Food, 2, L("Salted strips. Best not to ask.", "Tiras saladas. Mejor no preguntar.")) },
        TravelRation => ItemDef { food: 6, ..d(L("Travel Ration", "Ración de Viaje"), Food, 3, L("Oats, lard and nuts, wrapped in wax cloth.", "Avena, manteca y nueces envueltas en tela encerada.")) },
        Honeycomb => ItemDef { food: 5, heal: 4, ..d(L("Cave Honeycomb", "Panal de la Cueva"), Food, 14, L("Pale honey from bees that never saw the sun.", "Miel pálida de abejas que nunca vieron el sol.")) },
        Glowcap => ItemDef { food: 1, ..d(L("Glowcap", "Hongo Brillante"), Herb, 9, L("Alchemists pay well. Eating it is a gamble.", "Los alquimistas pagan bien. Comerlo es una apuesta.")) },
        SilverOre => d(L("Silver Ore", "Mena de Plata"), Ore, 14, L("A fist-sized lump veined with silver. Smiths want it.", "Un trozo del tamaño de un puño, veteado de plata. Los herreros lo quieren.")),
        Garnet => d(L("Uncut Garnet", "Granate en Bruto"), Gem, 25, L("Dark red, like old blood in lamplight.", "Rojo oscuro, como sangre vieja a la luz de una lámpara.")),
        DrownedPearl => d(L("Drowned Pearl", "Perla Ahogada"), Gem, 40, L("Grey-green and cold. It never warms.", "Gris verdosa y fría. Nunca se calienta.")),
        BoneDice => d(L("Bone Dice", "Dados de Hueso"), Relic, 18, L("They always roll a six. That is the problem.", "Siempre sacan un seis. Ese es el problema.")),
        Locket => d(L("Tarnished Locket", "Relicario Deslustrado"), Relic, 30, L("A painted face inside, worn to nothing.", "Dentro, un rostro pintado, gastado hasta desaparecer.")),
        GildedIdol => d(L("Gilded Idol", "Ídolo Dorado"), Relic, 45, L("A squat god with ruby eyes. Heavier than it looks.", "Un dios rechoncho con ojos de rubí. Pesa más de lo que parece.")),
        WhisperTome => d(L("Whispering Tome", "Tomo Susurrante"), Tome, 35, L("The pages rustle when nobody is reading.", "Las páginas crujen cuando nadie lee.")),
        WardenCore => d(L("Warden's Core", "Núcleo del Guardián"), Relic, 120, L("A forge-hot stone heart, still faintly beating.", "Un corazón de piedra ardiente como una forja, aún late débilmente.")),
        MatriarchHeart => d(L("Matriarch's Heart", "Corazón de la Matriarca"), Relic, 150, L("A knot of mycelium that hums a lullaby.", "Un nudo de micelio que tararea una nana.")),
        DrownedCrown => d(L("Drowned Crown", "Corona Ahogada"), Relic, 220, L("Coral-crusted gold. The king will not need it now.", "Oro cubierto de coral. El rey ya no la necesitará.")),
        RustedSword => ItemDef { attack: 1, ..d(L("Rusted Sword", "Espada Oxidada"), Weapon, 8, L("Better than your fists. Barely.", "Mejor que tus puños. Apenas.")) },
        IronSword => ItemDef { attack: 3, ..d(L("Iron Sword", "Espada de Hierro"), Weapon, 19, L("Honest steel from the village smith.", "Acero honrado del herrero del pueblo.")) },
        WarAxe => ItemDef { attack: 5, ..d(L("Bearded War Axe", "Hacha de Guerra Barbada"), Weapon, 41, L("Heavy, hungry, reliable.", "Pesada, hambrienta, fiable.")) },
        CursedBlade => ItemDef { attack: 7, cursed: true, ..d(L("Cursed Blade", "Hoja Maldita"), Weapon, 70, L("Cuts deep. Drinks a little of you every few steps.", "Corta hondo. Bebe un poco de ti cada pocos pasos.")) },
        LeatherJerkin => ItemDef { defense: 1, ..d(L("Leather Jerkin", "Jubón de Cuero"), Armor, 11, L("Boiled leather, stitched twice.", "Cuero hervido, cosido dos veces.")) },
        ChainShirt => ItemDef { defense: 3, ..d(L("Chain Shirt", "Cota de Malla"), Armor, 38, L("Rings of iron that sing when you move.", "Anillas de hierro que cantan al moverte.")) },
        WardenPlate => ItemDef { defense: 4, ..d(L("Warden-stone Plate", "Coraza de Piedra Guardiana"), Armor, 140, L("Carved from a fallen Warden. Warm against the skin.", "Tallada de un Guardián caído. Tibia contra la piel.")) },
        Torch => d(L("Torch", "Antorcha"), Tool, 2, L("Pitch and rag. Lights dark places. Burns out.", "Brea y trapo. Ilumina lugares oscuros. Se consume.")),
        SporeMask => d(L("Spore Mask", "Máscara de Esporas"), Tool, 9, L("Waxed linen and charcoal. Keeps the Grotto out of your lungs.", "Lino encerado y carbón. Mantiene la Gruta fuera de tus pulmones.")),
        Rope => d(L("Rope", "Cuerda"), Tool, 3, L("Thirty feet of hemp. Opens shafts and sheer drops.", "Diez metros de cáñamo. Abre pozos y caídas a pique.")),
        Lockpick => d(L("Lockpick", "Ganzúa"), Tool, 2, L("Bent wire. Might snap in a stubborn lock.", "Alambre doblado. Puede romperse en una cerradura terca.")),
        FurCloak => d(L("Wolf-fur Cloak", "Capa de Piel de Lobo"), Tool, 10, L("Heavy and warm. The Rimefrost cannot bite through it.", "Pesada y cálida. La escarcha no puede atravesarla.")),
        CinderBoots => d(L("Cinder Boots", "Botas de Ceniza"), Tool, 12, L("Iron-shod soles packed with ash clay. Walk where the floor glows.", "Suelas herradas rellenas de arcilla de ceniza. Camina donde el suelo arde.")),
        ProbingPole => d(L("Probing Pole", "Pértiga de Tanteo"), Tool, 3, L("Ten feet of ash wood. Tap the floor before you trust it.", "Tres metros de fresno. Tantea el suelo antes de fiarte de él.")),
        FrostLily => ItemDef { food: 2, heal: 3, ..d(L("Frost Lily", "Lirio de Escarcha"), Herb, 16, L("Blooms only in ice. Healers pay well; it soothes as you chew.", "Solo florece en el hielo. Los curanderos pagan bien; alivia al masticarlo.")) },
        Obsidian => d(L("Obsidian Shard", "Esquirla de Obsidiana"), Gem, 30, L("Black glass from the fire below, sharp enough to shave with.", "Vidrio negro del fuego de abajo, tan afilado que corta el pelo.")),
        JadeIdol => d(L("Jade Idol", "Ídolo de Jade"), Relic, 55, L("A coiled serpent carved in green stone. Its tongue is gold.", "Una serpiente enroscada tallada en piedra verde. Su lengua es de oro.")),
        RimeHeart => d(L("Rime Heart", "Corazón de Escarcha"), Relic, 260, L("A heart of blue ice that never melts, even in a forge.", "Un corazón de hielo azul que nunca se derrite, ni en una forja.")),
        SlagCore => d(L("Slag Core", "Núcleo de Escoria"), Relic, 300, L("Still molten inside its black crust. It ticks as it cools.", "Aún fundido bajo su costra negra. Chasquea al enfriarse.")),
        SerpentEye => d(L("Serpent's Eye", "Ojo de la Serpiente"), Relic, 360, L("An emerald the size of a fist. It follows you when you move.", "Una esmeralda del tamaño de un puño. Te sigue cuando te mueves.")),
        Draught => ItemDef { heal: 9, ..d(L("Healing Draught", "Tónico Curativo"), Potion, 6, L("Bitter red tonic. Also burns out spore rot.", "Tónico rojo y amargo. También quema la podredumbre de esporas.")) },
    }
}

/// An item instance. `lvl` is the smith upgrade level (0..=3) for weapons and armour.
#[derive(Clone, Copy, PartialEq, Debug, SerJson, DeJson)]
pub struct Item {
    pub id: ItemId,
    pub lvl: u8,
    /// A name the family gave this piece: index + 1 into `World::nicknames` (0 = none).
    #[nserde(default)]
    pub nick: u16,
}

thread_local! {
    static NICKS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Mirror the world's item names so `Item::name` can show them without a world reference.
pub fn set_nicknames(names: &[String]) {
    NICKS.with(|n| {
        let mut n = n.borrow_mut();
        if n.as_slice() != names {
            *n = names.to_vec();
        }
    });
}

impl Item {
    pub fn new(id: ItemId) -> Self {
        Item { id, lvl: 0, nick: 0 }
    }

    /// The family's name for this piece, if it has one.
    pub fn nickname(&self) -> Option<String> {
        if self.nick == 0 {
            return None;
        }
        NICKS.with(|n| n.borrow().get(self.nick as usize - 1).filter(|s| !s.is_empty()).cloned())
    }
    pub fn def(&self) -> ItemDef {
        item(self.id)
    }
    pub fn name(&self) -> String {
        let base = if self.lvl > 0 { format!("{} +{}", item(self.id).name.t(), self.lvl) } else { item(self.id).name.t().to_string() };
        match self.nickname() {
            Some(n) => format!("{n} ({base})"),
            None => base,
        }
    }
    pub fn attack(&self) -> i32 {
        let d = self.def();
        if d.kind == Kind::Weapon { d.attack + self.lvl as i32 } else { 0 }
    }
    pub fn defense(&self) -> i32 {
        let d = self.def();
        if d.kind == Kind::Armor { d.defense + self.lvl as i32 } else { 0 }
    }
    pub fn base_value(&self) -> u32 {
        self.def().value * (10 + 4 * self.lvl as u32) / 10
    }
}

/// What the village market sells, with base prices.
/// Base market prices. Bigger food is cheaper per point (and saves pack space); gear is priced
/// so one good dive pays for the next step up.
pub const MARKET_STOCK: &[(ItemId, u32)] = &[
    (ItemId::StaleBread, 3),
    (ItemId::DriedMeat, 5),
    (ItemId::TravelRation, 7),
    (ItemId::Torch, 4),
    (ItemId::Rope, 7),
    (ItemId::Lockpick, 5),
    (ItemId::SporeMask, 18),
    (ItemId::Draught, 12),
    (ItemId::FurCloak, 22),
    (ItemId::CinderBoots, 26),
    (ItemId::ProbingPole, 6),
    (ItemId::IronSword, 35),
    (ItemId::WarAxe, 75),
    (ItemId::LeatherJerkin, 20),
    (ItemId::ChainShirt, 70),
];

/// How far the smith can improve a piece: junk takes one upgrade, good steel three.
pub fn max_level(id: ItemId) -> u8 {
    match id {
        ItemId::RustedSword => 1,
        ItemId::LeatherJerkin => 2,
        _ => 3,
    }
}

// ---------------------------------------------------------------- combat

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AtkKind {
    Heavy,
    Swift,
    Feint,
    Grab,
    Hex,
}

impl AtkKind {
    pub const ALL: [AtkKind; 5] = [AtkKind::Heavy, AtkKind::Swift, AtkKind::Feint, AtkKind::Grab, AtkKind::Hex];

    /// Short name for the intent badge.
    pub fn short(self) -> &'static str {
        match self {
            AtkKind::Heavy => L("Heavy blow", "Golpe pesado"),
            AtkKind::Swift => L("Quick strike", "Ataque rápido"),
            AtkKind::Feint => L("Feint", "Finta"),
            AtkKind::Grab => L("Grab", "Agarre"),
            AtkKind::Hex => L("Curse", "Maldición"),
        }
        .t()
    }

    /// What a less sharp eye might mistake this attack for (always needs a different answer).
    pub fn decoy(self) -> AtkKind {
        match self {
            AtkKind::Heavy => AtkKind::Feint,
            AtkKind::Feint => AtkKind::Heavy,
            AtkKind::Swift => AtkKind::Grab,
            AtkKind::Grab => AtkKind::Swift,
            AtkKind::Hex => AtkKind::Heavy,
        }
    }

    pub fn index(self) -> u8 {
        AtkKind::ALL.iter().position(|k| *k == self).unwrap_or(0) as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            AtkKind::Heavy => L("a heavy blow", "un golpe pesado"),
            AtkKind::Swift => L("a quick strike", "un ataque rápido"),
            AtkKind::Feint => L("a feint", "una finta"),
            AtkKind::Grab => L("a grab", "un agarre"),
            AtkKind::Hex => L("a curse", "una maldición"),
        }
        .t()
    }
}

pub struct Attack {
    pub name: L,
    pub tell: L,
    pub kind: AtkKind,
    pub power: i32,
}

const fn a(name: L, kind: AtkKind, power: i32, tell: L) -> Attack {
    Attack { name, tell, kind, power }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, SerJson, DeJson)]
pub enum EnemyKind {
    Gnawer,
    Sentry,
    Thrall,
    Wraith,
    Warden,
    Brute,
    Matriarch,
    Oarsman,
    DrownedKing,
    Hollowed,
    RimeWolf,
    FrostThane,
    HoarfrostQueen,
    CinderImp,
    MagmaCrawler,
    SlagColossus,
    TempleAsp,
    JadeGuardian,
    CoiledGod,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Beast,
    Skeleton,
    Fungal,
    Wraith,
    Golem,
    Mushroom,
    Drowned,
    King,
    Knight,
    Wolf,
    Thane,
    Queen,
    Imp,
    Crawler,
    Colossus,
    Serpent,
    Jade,
}

pub struct EnemyDef {
    pub name: L,
    pub hp: i32,
    pub attacks: &'static [Attack],
    pub look: Look,
    pub loot: &'static [ItemId],
    pub gold: (i32, i32),
    pub intro: L,
    pub boss: bool,
}

use AtkKind::*;

static GNAWER: [Attack; 3] = [
    a(L("Lunge", "Embestida"), Swift, 3, L("It coils low on the flagstones, whiskers twitching toward your throat.", "Se enrosca sobre las losas, con los bigotes temblando hacia tu garganta.")),
    a(L("Gnash", "Dentellada"), Heavy, 5, L("It rears up on its hind legs, jaws wide enough to swallow your fist.", "Se alza sobre las patas traseras, con fauces capaces de tragarse tu puño.")),
    a(L("Skitter", "Correteo"), Feint, 3, L("It darts left, then right, then left again, too fast to follow.", "Corre a la izquierda, a la derecha, otra vez a la izquierda, demasiado rápido para seguirlo.")),
];
static SENTRY: [Attack; 4] = [
    a(L("Overhead Cleave", "Tajo Alto"), Heavy, 6, L("The sentry lifts its notched axe high above its skull.", "El centinela alza su hacha mellada por encima del cráneo.")),
    a(L("Shield Bash", "Golpe de Escudo"), Swift, 3, L("It tucks behind its rotten shield and shuffles forward, fast.", "Se esconde tras su escudo podrido y avanza arrastrando los pies, rápido.")),
    a(L("Hollow Feint", "Finta Hueca"), Feint, 4, L("Its axe dips, but its empty sockets stay fixed on your off-hand.", "Su hacha baja, pero sus cuencas vacías no se apartan de tu otra mano.")),
    a(L("Grave Grip", "Garra de Tumba"), Grab, 4, L("A bony hand stretches toward you, fingers spread.", "Una mano huesuda se estira hacia ti, con los dedos abiertos.")),
];
static THRALL: [Attack; 4] = [
    a(L("Spore Burst", "Estallido de Esporas"), Hex, 4, L("Its back swells. The pale caps along its spine begin to tremble.", "Su espalda se hincha. Los sombreros pálidos de su espina empiezan a temblar.")),
    a(L("Lurching Swing", "Golpe Tambaleante"), Heavy, 5, L("It drags one arm back, the muscle knotted with white threads.", "Echa un brazo atrás, con el músculo anudado de hilos blancos.")),
    a(L("Tendril Snare", "Lazo de Zarcillos"), Grab, 3, L("Fine threads unspool from its fingertips toward your ankles.", "Hilos finos brotan de sus dedos hacia tus tobillos.")),
    a(L("Twitching Jab", "Pinchazo Espasmódico"), Swift, 3, L("Its head jerks sideways. Its arm is already moving.", "Su cabeza da un tirón hacia un lado. Su brazo ya se mueve.")),
];
static WRAITH: [Attack; 5] = [
    a(L("Wail", "Lamento"), Hex, 4, L("The lantern dims. The hood opens onto nothing, and inhales.", "El farol se atenúa. La capucha se abre a la nada, e inhala.")),
    a(L("Flicker", "Parpadeo"), Feint, 3, L("It vanishes. The lantern hangs alone in the dark.", "Desaparece. El farol queda colgando solo en la oscuridad.")),
    a(L("Cold Touch", "Toque Helado"), Grab, 4, L("A grey hand reaches out, trailing frost across the air.", "Una mano gris se extiende, dejando escarcha en el aire.")),
    a(L("Chain Lash", "Latigazo de Cadena"), Swift, 4, L("The lantern's chain whips back over its shoulder.", "La cadena del farol restalla hacia atrás sobre su hombro.")),
    a(L("Flare", "Fogonazo"), Hex, 5, L("The lantern blazes white. Your shadow stretches behind you.", "El farol arde en blanco. Tu sombra se estira detrás de ti.")),
];
static WARDEN: [Attack; 5] = [
    a(L("Earthshaker", "Sacudetierra"), Heavy, 7, L("The Warden raises both fists. Dust sifts down from the vault.", "El Guardián alza ambos puños. Cae polvo de la bóveda.")),
    a(L("Rubble Hurl", "Lanzamiento de Escombros"), Swift, 4, L("It tears a block from the wall and draws back its arm.", "Arranca un bloque del muro y echa el brazo atrás.")),
    a(L("Pillar Sweep", "Barrido de Columna"), Heavy, 6, L("It braces a shoulder against a pillar and begins to heave.", "Apoya un hombro contra una columna y empieza a empujar.")),
    a(L("Binding Glyph", "Glifo Atador"), Hex, 5, L("A rune on its chest kindles, orange as a forge mouth.", "Una runa en su pecho se enciende, naranja como la boca de una forja.")),
    a(L("Crushing Grip", "Apretón Aplastante"), Grab, 6, L("It spreads one enormous hand, palm open, and steps in.", "Abre una mano enorme, con la palma extendida, y se acerca.")),
];
static BRUTE: [Attack; 4] = [
    a(L("Cap Slam", "Golpe de Sombrero"), Heavy, 6, L("It bows its huge cap like a ram about to charge.", "Inclina su enorme sombrero como un carnero a punto de embestir.")),
    a(L("Spore Puff", "Soplo de Esporas"), Hex, 3, L("Its gills flutter. A shimmering haze gathers around it.", "Sus láminas se agitan. Una bruma brillante se reúne a su alrededor.")),
    a(L("Root Grab", "Agarre de Raíz"), Grab, 4, L("Roots ripple under the soil toward your boots.", "Las raíces ondulan bajo la tierra hacia tus botas.")),
    a(L("Shoulder Rush", "Embestida de Hombro"), Swift, 4, L("It drops its shoulder and its legs bunch.", "Baja el hombro y tensa las piernas.")),
];
static MATRIARCH: [Attack; 5] = [
    a(L("Choking Bloom", "Floración Asfixiante"), Hex, 6, L("Every cap in the cavern turns toward you and opens.", "Cada sombrero de la caverna se gira hacia ti y se abre.")),
    a(L("Mycelial Lash", "Látigo de Micelio"), Swift, 5, L("A cable of white fibre snaps taut across the floor.", "Un cable de fibra blanca se tensa de golpe sobre el suelo.")),
    a(L("Engulf", "Engullir"), Grab, 6, L("The soft wall of her body ripples and leans close.", "El muro blando de su cuerpo ondula y se inclina hacia ti.")),
    a(L("Stalk Crash", "Choque de Tallo"), Heavy, 7, L("A stalk thick as a tree trunk sways back, groaning.", "Un tallo grueso como un tronco se balancea hacia atrás, gimiendo.")),
    a(L("False Calm", "Falsa Calma"), Feint, 4, L("She goes still. The humming stops. Too still.", "Se queda quieta. El zumbido cesa. Demasiado quieta.")),
];
static OARSMAN: [Attack; 4] = [
    a(L("Oar Sweep", "Barrido de Remo"), Heavy, 6, L("It swings the oar back, water streaming from the blade.", "Echa el remo atrás, chorreando agua por la pala.")),
    a(L("Undertow", "Resaca"), Grab, 5, L("The water at your knees starts to pull.", "El agua a la altura de tus rodillas empieza a tirar.")),
    a(L("Ripple Feint", "Finta de Ondas"), Feint, 4, L("It slaps the water. Spray hides its hands.", "Golpea el agua. La espuma oculta sus manos.")),
    a(L("Boathook Jab", "Pinchazo de Bichero"), Swift, 4, L("The hook on its oar's end turns toward your belly.", "El gancho del extremo del remo apunta a tu vientre.")),
];
static KING: [Attack; 5] = [
    a(L("Tidal Crush", "Aplastamiento de Marea"), Heavy, 8, L("The King lifts his trident and the pool rises with it.", "El Rey alza su tridente y el estanque se eleva con él.")),
    a(L("Brine Curse", "Maldición de Salmuera"), Hex, 6, L("He speaks a word. Salt crusts your lips.", "Pronuncia una palabra. La sal te cubre los labios.")),
    a(L("Royal Feint", "Finta Real"), Feint, 5, L("He bows, courtly and slow, the trident swinging low.", "Hace una reverencia, cortés y lenta, con el tridente balanceándose bajo.")),
    a(L("Drag Below", "Arrastrar al Fondo"), Grab, 7, L("Drowned hands break the surface all around you.", "Manos ahogadas rompen la superficie a tu alrededor.")),
    a(L("Trident Thrust", "Estocada de Tridente"), Swift, 5, L("Three points of green bronze level at your chest.", "Tres puntas de bronce verde apuntan a tu pecho.")),
];
static HOLLOWED: [Attack; 4] = [
    a(L("Cursed Cleave", "Tajo Maldito"), Heavy, 7, L("The blade in its hand drinks the torchlight as it rises.", "La hoja en su mano bebe la luz de la antorcha al alzarse.")),
    a(L("Familiar Feint", "Finta Familiar"), Feint, 4, L("It moves the way you move. The way your blood moves.", "Se mueve como tú. Como se mueve tu sangre.")),
    a(L("Hungry Blade", "Hoja Hambrienta"), Swift, 5, L("The cursed edge twitches toward you on its own.", "El filo maldito se crispa hacia ti por sí solo.")),
    a(L("Last Embrace", "Último Abrazo"), Grab, 4, L("It opens its arms as if to greet a child.", "Abre los brazos como para recibir a un hijo.")),
];

pub fn enemy(k: EnemyKind) -> EnemyDef {
    use EnemyKind::*;
    use ItemId::*;
    match k {
        Gnawer => EnemyDef { name: L("Cave Gnawer", "Roedor de Cueva"), hp: 9, attacks: &GNAWER, look: Look::Beast, loot: &[DriedMeat, BoneDice], gold: (0, 4), intro: L("Something long and pale scrabbles out of a crack in the wall, teeth first.", "Algo largo y pálido sale a rastras de una grieta del muro, dientes primero."), boss: false },
        Sentry => EnemyDef { name: L("Bone Sentry", "Centinela de Hueso"), hp: 14, attacks: &SENTRY, look: Look::Skeleton, loot: &[RustedSword, Locket, Garnet], gold: (3, 10), intro: L("A skeleton in rusted mail steps out of its alcove, still keeping its old watch.", "Un esqueleto con malla oxidada sale de su nicho, aún cumpliendo su vieja guardia."), boss: false },
        Thrall => EnemyDef { name: L("Spore Thrall", "Siervo de Esporas"), hp: 12, attacks: &THRALL, look: Look::Fungal, loot: &[Glowcap, Glowcap], gold: (0, 6), intro: L("A body walks toward you on strings of white mould. Its eyes are caps.", "Un cuerpo camina hacia ti sostenido por hilos de moho blanco. Sus ojos son sombreros de hongo."), boss: false },
        Wraith => EnemyDef { name: L("Lantern Wraith", "Espectro del Farol"), hp: 11, attacks: &WRAITH, look: Look::Wraith, loot: &[WhisperTome, Locket], gold: (4, 12), intro: L("A lantern floats down the corridor. Something wears a robe beneath it.", "Un farol flota por el pasillo. Algo viste una túnica debajo."), boss: false },
        Warden => EnemyDef { name: L("Stone Warden", "Guardián de Piedra"), hp: 32, attacks: &WARDEN, look: Look::Golem, loot: &[WardenCore], gold: (20, 40), intro: L("The statue at the gate opens its eyes. Embers glow where its heart should be.", "La estatua de la puerta abre los ojos. Brillan brasas donde debería estar su corazón."), boss: true },
        Brute => EnemyDef { name: L("Glowcap Brute", "Bruto Brillante"), hp: 16, attacks: &BRUTE, look: Look::Mushroom, loot: &[Glowcap, Honeycomb], gold: (0, 8), intro: L("A mushroom the size of an ox uproots itself and shambles closer.", "Un hongo del tamaño de un buey se arranca del suelo y se acerca arrastrándose."), boss: false },
        Matriarch => EnemyDef { name: L("Mycelial Matriarch", "Matriarca del Micelio"), hp: 36, attacks: &MATRIARCH, look: Look::Mushroom, loot: &[MatriarchHeart], gold: (25, 50), intro: L("The cavern wall breathes. It is not a wall. It is her.", "El muro de la caverna respira. No es un muro. Es ella."), boss: true },
        Oarsman => EnemyDef { name: L("Drowned Oarsman", "Remero Ahogado"), hp: 15, attacks: &OARSMAN, look: Look::Drowned, loot: &[DrownedPearl, SilverOre], gold: (5, 14), intro: L("A bloated figure rows a boat that is not there, straight toward you.", "Una figura hinchada rema en un bote que no existe, directo hacia ti."), boss: false },
        DrownedKing => EnemyDef { name: L("The Drowned King", "El Rey Ahogado"), hp: 40, attacks: &KING, look: Look::King, loot: &[DrownedCrown], gold: (40, 80), intro: L("On a throne of barnacled stone, the King lifts his crowned head.", "En un trono de piedra cubierta de percebes, el Rey alza su cabeza coronada."), boss: true },
        RimeWolf => EnemyDef { name: L("Rime Wolf", "Lobo de Escarcha"), hp: 15, attacks: &WOLF, look: Look::Wolf, loot: &[DriedMeat, FurCloak], gold: (0, 6), intro: L("Frost crackles. A white wolf pads out of the blizzard haze, breath steaming.", "La escarcha cruje. Un lobo blanco sale de la bruma helada, con el aliento humeante."), boss: false },
        FrostThane => EnemyDef { name: L("Frozen Thane", "Señor Helado"), hp: 19, attacks: &THANE, look: Look::Thane, loot: &[FrostLily, ChainShirt, Locket], gold: (6, 16), intro: L("A lord in frozen mail breaks free of the wall of ice that held him.", "Un señor con malla congelada se libera del muro de hielo que lo retenía."), boss: false },
        HoarfrostQueen => EnemyDef { name: L("The Hoarfrost Queen", "La Reina de la Escarcha"), hp: 44, attacks: &QUEEN, look: Look::Queen, loot: &[RimeHeart], gold: (45, 90), intro: L("The throne room is one great icicle. She rises from it, crowned in frost.", "La sala del trono es un gran carámbano. Ella se alza de él, coronada de escarcha."), boss: true },
        CinderImp => EnemyDef { name: L("Cinder Imp", "Diablillo de Ceniza"), hp: 13, attacks: &IMP, look: Look::Imp, loot: &[Obsidian, EmberFig], gold: (4, 14), intro: L("Something small and burning cackles from a crack in the glowing rock.", "Algo pequeño y ardiente se ríe desde una grieta de la roca incandescente."), boss: false },
        MagmaCrawler => EnemyDef { name: L("Magma Crawler", "Reptador de Magma"), hp: 20, attacks: &CRAWLER, look: Look::Crawler, loot: &[Obsidian, SilverOre], gold: (2, 10), intro: L("A plated thing hauls itself out of the lava, its back cooling to black.", "Una cosa acorazada sale de la lava, con el lomo enfriándose a negro."), boss: false },
        SlagColossus => EnemyDef { name: L("The Slag Colossus", "El Coloso de Escoria"), hp: 48, attacks: &COLOSSUS, look: Look::Colossus, loot: &[SlagCore], gold: (50, 100), intro: L("The forge-pit stirs. A giant of black slag stands, lava running from its joints.", "El pozo de la forja se agita. Un gigante de escoria negra se alza, con lava en las juntas."), boss: true },
        TempleAsp => EnemyDef { name: L("Temple Asp", "Áspid del Templo"), hp: 14, attacks: &ASP, look: Look::Serpent, loot: &[Draught, Garnet], gold: (3, 12), intro: L("Scales slide over carved stone. A serpent as long as a cart rears up.", "Escamas resbalan sobre la piedra tallada. Una serpiente larga como un carro se alza."), boss: false },
        JadeGuardian => EnemyDef { name: L("Jade Guardian", "Guardián de Jade"), hp: 22, attacks: &JADE, look: Look::Jade, loot: &[JadeIdol, GildedIdol], gold: (8, 18), intro: L("A green stone warrior steps down from its plinth, spear lowering.", "Un guerrero de piedra verde baja de su pedestal y baja la lanza."), boss: false },
        CoiledGod => EnemyDef { name: L("The Coiled God", "El Dios Enroscado"), hp: 52, attacks: &GOD, look: Look::Serpent, loot: &[SerpentEye], gold: (60, 120), intro: L("The idol was never an idol. Its coils unwind around the whole sanctum.", "El ídolo nunca fue un ídolo. Sus anillos se desenroscan alrededor de todo el santuario."), boss: true },
        Hollowed => EnemyDef { name: L("Hollowed", "Vaciado"), hp: 18, attacks: &HOLLOWED, look: Look::Knight, loot: &[], gold: (0, 0), intro: L("", ""), boss: false },
    }
}

// ---------------------------------------------------------------- biomes

pub struct Biome {
    pub name: L,
    pub blurb: L,
    pub enemies: &'static [EnemyKind],
    pub boss: EnemyKind,
}

pub const BIOMES: [Biome; 6] = [
    Biome {
        name: L("the Ashen Crypts", "las Criptas de Ceniza"),
        blurb: L("Torchlit halls of grey stone, where the old dead keep their watch.", "Salas de piedra gris a la luz de antorchas, donde los viejos muertos montan guardia."),
        enemies: &[EnemyKind::Gnawer, EnemyKind::Sentry, EnemyKind::Wraith],
        boss: EnemyKind::Warden,
    },
    Biome {
        name: L("the Glowcap Grotto", "la Gruta Brillante"),
        blurb: L("Caverns lit by fungus. The air is thick with spores. Bring a mask.", "Cavernas iluminadas por hongos. El aire está cargado de esporas. Trae una máscara."),
        enemies: &[EnemyKind::Thrall, EnemyKind::Brute, EnemyKind::Gnawer],
        boss: EnemyKind::Matriarch,
    },
    Biome {
        name: L("the Drowned Vault", "la Bóveda Ahogada"),
        blurb: L("Flooded arches in total darkness. Nothing grows. Bring torches.", "Arcos inundados en total oscuridad. Nada crece. Trae antorchas."),
        enemies: &[EnemyKind::Oarsman, EnemyKind::Wraith, EnemyKind::Sentry],
        boss: EnemyKind::DrownedKing,
    },
    Biome {
        name: L("the Rimefrost Halls", "las Salas de Escarcha"),
        blurb: L("Halls buried in blue ice. The cold eats your strength. Bring a fur cloak.", "Salas enterradas en hielo azul. El frío devora tus fuerzas. Trae una capa de piel."),
        enemies: &[EnemyKind::RimeWolf, EnemyKind::FrostThane, EnemyKind::Wraith],
        boss: EnemyKind::HoarfrostQueen,
    },
    Biome {
        name: L("the Molten Forge", "la Forja Fundida"),
        blurb: L("Rivers of lava under a black glass sky. The floor burns. Bring cinder boots.", "Ríos de lava bajo un cielo de vidrio negro. El suelo quema. Trae botas de ceniza."),
        enemies: &[EnemyKind::CinderImp, EnemyKind::MagmaCrawler, EnemyKind::Sentry],
        boss: EnemyKind::SlagColossus,
    },
    Biome {
        name: L("the Sunken Temple", "el Templo Hundido"),
        blurb: L("A jungle temple swallowed by the earth, full of old traps. Bring a probing pole.", "Un templo de la selva tragado por la tierra, lleno de trampas antiguas. Trae una pértiga."),
        enemies: &[EnemyKind::TempleAsp, EnemyKind::JadeGuardian, EnemyKind::Oarsman],
        boss: EnemyKind::CoiledGod,
    },
];

/// The item that makes a realm safe, if it needs one.
pub fn realm_need(b: usize) -> Option<ItemId> {
    match b {
        1 => Some(ItemId::SporeMask),
        2 => Some(ItemId::Torch),
        3 => Some(ItemId::FurCloak),
        4 => Some(ItemId::CinderBoots),
        5 => Some(ItemId::ProbingPole),
        _ => None,
    }
}

pub const ROOMS_PER_BIOME: u32 = 4;

pub fn biome_of_depth(depth: u32) -> usize {
    (((depth.max(1) - 1) / ROOMS_PER_BIOME) as usize).min(BIOMES.len() - 1)
}

// ---------------------------------------------------------------- traits

#[derive(Clone, Copy, PartialEq, Eq, Debug, SerJson, DeJson)]
pub enum Trait {
    Brave,
    Nimble,
    Scholar,
    Pious,
    Lucky,
    Frail,
    Hardy,
    Greedy,
    Glutton,
    Frugal,
}

pub const ALL_TRAITS: [Trait; 10] = [
    Trait::Brave,
    Trait::Nimble,
    Trait::Scholar,
    Trait::Pious,
    Trait::Lucky,
    Trait::Frail,
    Trait::Hardy,
    Trait::Greedy,
    Trait::Glutton,
    Trait::Frugal,
];

impl Trait {
    pub fn name(self) -> &'static str {
        match self {
            Trait::Brave => L("Brave", "Valiente"),
            Trait::Nimble => L("Nimble", "Ágil"),
            Trait::Scholar => L("Scholar", "Erudito"),
            Trait::Pious => L("Pious", "Devoto"),
            Trait::Lucky => L("Lucky", "Afortunado"),
            Trait::Frail => L("Frail", "Frágil"),
            Trait::Hardy => L("Hardy", "Robusto"),
            Trait::Greedy => L("Silver-tongued", "Pico de Oro"),
            Trait::Glutton => L("Big Appetite", "Gran Apetito"),
            Trait::Frugal => L("Frugal Eater", "Come Poco"),
        }
        .t()
    }
    pub fn desc(self) -> &'static str {
        match self {
            Trait::Brave => L("+2 Might", "+2 Fuerza"),
            Trait::Nimble => L("Dodges rarely slip, flees better", "Esquiva mejor y huye mejor"),
            Trait::Scholar => L("+3 Wits, reads enemy intent", "+3 Ingenio, lee las intenciones del enemigo"),
            Trait::Pious => L("+3 Faith, curses hurt less", "+3 Fe, las maldiciones duelen menos"),
            Trait::Lucky => L("+3 Luck", "+3 Suerte"),
            Trait::Frail => L("-4 max health", "-4 salud máxima"),
            Trait::Hardy => L("+5 max health", "+5 salud máxima"),
            Trait::Greedy => L("Sells for 15% more", "Vende un 15% más caro"),
            Trait::Glutton => L("Gets hungry faster", "Le entra hambre antes"),
            Trait::Frugal => L("Gets hungry slower", "Le entra hambre más tarde"),
        }
        .t()
    }
}

// ---------------------------------------------------------------- world events

#[derive(Clone, Copy, PartialEq, Eq, Debug, SerJson, DeJson)]
pub enum WorldEventKind {
    Drought,
    Bounty,
    EmpireRise,
    WarlordRaids,
    ProspectorRush,
    RelicFever,
    SporeBloom,
    GuildTax,
    SaintsWrath,
    SmithGuild,
}

pub struct WorldEventDef {
    pub name: L,
    pub announce: L,
    pub gens: u32,
    pub food: f32,
    pub ore: f32,
    pub relic: f32,
    pub herb: f32,
    pub all: f32,
    pub danger: f32,
    pub spores: f32,
    pub smith: f32,
}

const fn we(name: L, gens: u32, announce: L) -> WorldEventDef {
    WorldEventDef { name, announce, gens, food: 1.0, ore: 1.0, relic: 1.0, herb: 1.0, all: 1.0, danger: 1.0, spores: 1.0, smith: 1.0 }
}

pub fn world_event(k: WorldEventKind) -> WorldEventDef {
    use WorldEventKind::*;
    match k {
        Drought => WorldEventDef { food: 2.5, ..we(L("The Long Drought", "La Gran Sequía"), 3, L("The rains failed. Fields crack, and food sells for its weight in silver.", "Las lluvias no llegaron. Los campos se agrietan y la comida se vende a precio de plata.")) },
        Bounty => WorldEventDef { food: 0.5, ..we(L("A Bountiful Harvest", "Una Cosecha Abundante"), 2, L("Granaries overflow. Food is cheap, and nobody pays much for figs.", "Los graneros rebosan. La comida es barata y nadie paga mucho por los higos.")) },
        EmpireRise => WorldEventDef { danger: 0.65, relic: 1.2, ..we(L("Rise of the Aurelian Pact", "Auge del Pacto Aureliano"), 4, L("A young empire garrisons the valley. Patrols clear the upper halls; the dungeon is safer.", "Un joven imperio ocupa el valle. Sus patrullas limpian las salas altas; la mazmorra es más segura.")) },
        WarlordRaids => WorldEventDef { danger: 1.4, all: 0.85, ..we(L("The Warlord's Raids", "Las Incursiones del Caudillo"), 3, L("Raiders burn the outlying farms. Desperate things move in the dark, and the market is thin.", "Los saqueadores queman las granjas. Cosas desesperadas se mueven en la oscuridad y el mercado está flaco.")) },
        ProspectorRush => WorldEventDef { ore: 0.55, ..we(L("The Prospectors' Rush", "La Fiebre de los Buscadores"), 2, L("Fortune-seekers flood the village. Ore and gems are suddenly cheap.", "Los buscafortunas inundan el pueblo. La mena y las gemas valen poco de repente.")) },
        RelicFever => WorldEventDef { relic: 1.9, ..we(L("Relic Fever", "Fiebre de Reliquias"), 2, L("Scholars from the capital will pay anything for relics and old tomes.", "Los eruditos de la capital pagan lo que sea por reliquias y tomos antiguos.")) },
        SporeBloom => WorldEventDef { spores: 2.0, herb: 2.0, danger: 1.15, ..we(L("The Spore Bloom", "La Floración de Esporas"), 2, L("A pale bloom spreads down from the Grotto. The dead do not rest easy.", "Una floración pálida se extiende desde la Gruta. Los muertos no descansan en paz.")) },
        GuildTax => WorldEventDef { all: 0.8, ..we(L("The Merchant Guild's Tithe", "El Diezmo del Gremio"), 3, L("The guild takes a fifth of every sale. Prices for your loot fall.", "El gremio se queda una quinta parte de cada venta. Tu botín vale menos.")) },
        SaintsWrath => WorldEventDef { danger: 1.3, ..we(L("The Hollow Saint's Wrath", "La Ira del Santo Hueco"), 3, L("A desecrated shrine bleeds anger into the halls.", "Un santuario profanado derrama ira por las salas.")) },
        SmithGuild => WorldEventDef { smith: 0.6, ..we(L("The Smiths' Guild Arrives", "Llega el Gremio de Herreros"), 3, L("Master smiths open a forge in the village. Upgrades are cheaper.", "Maestros herreros abren una forja en el pueblo. Las mejoras son más baratas.")) },
    }
}

/// Events that can be rolled between generations (the Saint's Wrath only comes from desecration).
pub const RANDOM_EVENTS: [WorldEventKind; 9] = [
    WorldEventKind::Drought,
    WorldEventKind::Bounty,
    WorldEventKind::EmpireRise,
    WorldEventKind::WarlordRaids,
    WorldEventKind::ProspectorRush,
    WorldEventKind::RelicFever,
    WorldEventKind::SporeBloom,
    WorldEventKind::GuildTax,
    WorldEventKind::SmithGuild,
];

// ---------------------------------------------------------------- names (German and Polish)

pub const GIVEN_M: [&str; 20] = [
    "Anselm", "Conrad", "Dietrich", "Friedrich", "Jörg", "Klaus", "Matthias", "Rupert", "Wolfram", "Heinrich",
    "Bogdan", "Czesław", "Kazimierz", "Mieczysław", "Radosław", "Stanisław", "Zbigniew", "Witold", "Przemysław", "Jarosław",
];
pub const GIVEN_F: [&str; 20] = [
    "Bertha", "Elke", "Gisela", "Hedwig", "Ingrid", "Liesel", "Ottilie", "Ursula", "Greta", "Mechthild",
    "Agnieszka", "Dorota", "Grażyna", "Jadwiga", "Łucja", "Wanda", "Bożena", "Zofia", "Halina", "Małgorzata",
];

pub fn given_name(rng: &mut crate::rng::Rng, female: bool) -> String {
    if female { rng.pick(&GIVEN_F) } else { rng.pick(&GIVEN_M) }.to_string()
}

pub const FAMILY: [&str; 16] = [
    "Eisenhart", "Falkenrath", "Kessler", "Steinbach", "Wolff", "Brandt", "Dunkelmann", "Grauweiler",
    "Nowak", "Wójcik", "Kowalczyk", "Mazur", "Krawczyk", "Zając", "Sikora", "Baran",
];
pub const VILLAGE: &str = "Glutbach";
static WOLF: [Attack; 4] = [
    a(L("Pounce", "Salto"), Heavy, 6, L("It sinks back on its haunches, every muscle bunched to spring.", "Se agacha sobre las patas traseras, con cada músculo tenso para saltar.")),
    a(L("Snap", "Mordisco"), Swift, 4, L("Its lips peel back. The jaws are already closing.", "Retrae los labios. Las fauces ya se cierran.")),
    a(L("Circle", "Rodeo"), Feint, 3, L("It paces sideways around you, eyes never leaving yours.", "Te rodea de lado, sin apartar los ojos de los tuyos.")),
    a(L("Drag Down", "Derribo"), Grab, 5, L("It drops low and lunges for your ankle.", "Se agacha y se lanza a por tu tobillo.")),
];
static THANE: [Attack; 4] = [
    a(L("Glacier Cleave", "Tajo Glaciar"), Heavy, 7, L("Ice cracks off his greatsword as he heaves it overhead.", "El hielo se desprende de su mandoble al alzarlo sobre la cabeza.")),
    a(L("Frost Oath", "Juramento Helado"), Hex, 5, L("He mutters an oath. Rime spreads across your armour.", "Murmura un juramento. La escarcha se extiende por tu armadura.")),
    a(L("Pommel Strike", "Golpe de Pomo"), Swift, 4, L("He reverses his grip, pommel aimed at your teeth.", "Invierte el agarre, con el pomo apuntando a tus dientes.")),
    a(L("Frozen Grasp", "Agarre Helado"), Grab, 5, L("A gauntlet white with frost reaches for your collar.", "Un guantelete blanco de escarcha busca tu cuello.")),
];
static QUEEN: [Attack; 5] = [
    a(L("Avalanche", "Avalancha"), Heavy, 8, L("She raises her sceptre. The ceiling groans under its ice.", "Alza su cetro. El techo gime bajo su hielo.")),
    a(L("Shard Volley", "Lluvia de Esquirlas"), Swift, 5, L("A dozen icicles turn their points toward you.", "Una docena de carámbanos giran sus puntas hacia ti.")),
    a(L("Winter's Kiss", "Beso del Invierno"), Hex, 6, L("She leans close and breathes. Your fingers go numb.", "Se inclina y respira. Tus dedos se entumecen.")),
    a(L("Mirror Ice", "Hielo Espejo"), Feint, 5, L("Three of her stand in the ice walls. Only one is moving.", "Hay tres de ella en los muros de hielo. Solo una se mueve.")),
    a(L("Entomb", "Sepultar"), Grab, 7, L("Ice creeps up from the floor toward your knees.", "El hielo trepa desde el suelo hacia tus rodillas.")),
];
static IMP: [Attack; 4] = [
    a(L("Fire Spit", "Escupitajo de Fuego"), Swift, 4, L("Its cheeks puff out, glowing orange through the skin.", "Sus mejillas se hinchan, brillando naranja bajo la piel.")),
    a(L("Ember Hex", "Maleficio de Brasas"), Hex, 4, L("It scratches a burning sigil in the air and giggles.", "Traza un sello ardiente en el aire y suelta una risita.")),
    a(L("Trick Hop", "Salto Tramposo"), Feint, 3, L("It bounces from rock to rock, never where you look.", "Salta de roca en roca, nunca donde miras.")),
    a(L("Cling", "Aferrarse"), Grab, 4, L("It leaps for your face, tiny claws spread wide.", "Salta a tu cara, con las garritas abiertas.")),
];
static CRAWLER: [Attack; 4] = [
    a(L("Slag Ram", "Embestida de Escoria"), Heavy, 7, L("Its plates lock together and it lowers its head to charge.", "Sus placas se cierran y baja la cabeza para embestir.")),
    a(L("Lava Spray", "Rocío de Lava"), Hex, 5, L("The cracks along its back brighten white-hot.", "Las grietas de su lomo se vuelven blancas de calor.")),
    a(L("Tail Whip", "Coletazo"), Swift, 4, L("Its tail curls up behind it like a scorpion's.", "Su cola se curva detrás como la de un escorpión.")),
    a(L("Pincer", "Pinza"), Grab, 5, L("Two glowing mandibles open wide toward your waist.", "Dos mandíbulas incandescentes se abren hacia tu cintura.")),
];
static COLOSSUS: [Attack; 5] = [
    a(L("Hammerfall", "Martillazo"), Heavy, 9, L("It lifts both fused fists high. Molten drops rain from them.", "Alza ambos puños fundidos. Gotas de lava llueven de ellos.")),
    a(L("Slag Hurl", "Lanzamiento de Escoria"), Swift, 5, L("It scoops a glowing lump from its own chest and draws back.", "Saca un trozo incandescente de su propio pecho y echa el brazo atrás.")),
    a(L("Forge Breath", "Aliento de Forja"), Hex, 6, L("Its jaw unhinges. The heat makes the air ripple.", "Desencaja la mandíbula. El calor hace temblar el aire.")),
    a(L("Crucible Grip", "Agarre de Crisol"), Grab, 7, L("One enormous hand opens, palm glowing like a crucible.", "Una mano enorme se abre, con la palma brillante como un crisol.")),
    a(L("Cooling Crust", "Costra Fría"), Feint, 5, L("It goes dark and still, crust hardening. Something stirs beneath.", "Se oscurece y se queda quieto, la costra endureciéndose. Algo se mueve debajo.")),
];
static ASP: [Attack; 4] = [
    a(L("Strike", "Ataque"), Swift, 5, L("Its head draws back into an S, mouth opening white.", "Su cabeza se recoge en una S, con la boca abierta y blanca.")),
    a(L("Venom Spit", "Escupir Veneno"), Hex, 4, L("Its hood flares. Its throat pulses.", "Despliega la capucha. Su garganta palpita.")),
    a(L("Coil", "Enroscarse"), Grab, 5, L("Loops of its body slide around behind you.", "Anillos de su cuerpo se deslizan a tu espalda.")),
    a(L("Sway", "Vaivén"), Feint, 3, L("It sways from side to side, slow and hypnotic.", "Se balancea de lado a lado, lento e hipnótico.")),
];
static JADE: [Attack; 4] = [
    a(L("Spear Thrust", "Estocada de Lanza"), Swift, 5, L("The jade spear levels at your chest.", "La lanza de jade apunta a tu pecho.")),
    a(L("Shield Crush", "Aplastar con Escudo"), Heavy, 7, L("It raises its round stone shield high over its head.", "Alza su escudo redondo de piedra sobre la cabeza.")),
    a(L("Temple Ward", "Guarda del Templo"), Hex, 4, L("The glyphs on its chest begin to glow green.", "Los glifos de su pecho empiezan a brillar en verde.")),
    a(L("Stone Lock", "Llave de Piedra"), Grab, 5, L("It drops the spear and reaches with both hands.", "Suelta la lanza y alarga ambas manos.")),
];
static GOD: [Attack; 5] = [
    a(L("Temple Crush", "Aplastar el Templo"), Heavy, 9, L("The great head rises to the ceiling, ready to fall.", "La gran cabeza se eleva hasta el techo, lista para caer.")),
    a(L("Fang Lunge", "Embestida de Colmillos"), Swift, 6, L("Fangs the length of swords flash out of the dark.", "Colmillos largos como espadas destellan en la oscuridad.")),
    a(L("Hypnotic Gaze", "Mirada Hipnótica"), Hex, 6, L("Its emerald eye opens wide and fills your vision.", "Su ojo esmeralda se abre y llena tu vista.")),
    a(L("Crushing Coils", "Anillos Aplastantes"), Grab, 8, L("The floor moves. It is all coils, closing in.", "El suelo se mueve. Todo son anillos que se cierran.")),
    a(L("Shed Skin", "Mudar la Piel"), Feint, 5, L("It sheds its skin in a rush. Which one is it?", "Muda la piel de golpe. ¿Cuál de las dos es?")),
];
