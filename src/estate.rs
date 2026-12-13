//! Life above ground: aging, home, businesses, marriage, children and choosing an heir.
//! Everything here is owned by the family, so it carries over to the next generation.

use crate::data::*;
use crate::game::*;
use crate::i18n::L;
use crate::state::*;
use crate::{bi, tr};

pub const DECISIONS_PER_YEAR: u32 = 12;
pub const OLD_AGE: u32 = 55;

pub struct BizDef {
    pub name: L,
    pub perk: L,
    pub cost: u32,
    pub income: u32,
}

pub fn biz(b: Biz) -> BizDef {
    match b {
        Biz::Bakery => BizDef { name: L("Bakery", "Panadería"), perk: L("A free Travel Ration every time you descend.", "Una Ración de Viaje gratis cada vez que desciendes."), cost: 120, income: 4 },
        Biz::Apothecary => BizDef { name: L("Apothecary", "Botica"), perk: L("A free Healing Draught every descent. Herbs sell for 30% more.", "Un Tónico Curativo gratis en cada descenso. Las hierbas se venden un 30% más caras."), cost: 200, income: 5 },
        Biz::Smithy => BizDef { name: L("Smithy", "Herrería"), perk: L("Gear upgrades cost 30% less.", "Las mejoras de equipo cuestan un 30% menos."), cost: 260, income: 6 },
        Biz::TradingHouse => BizDef { name: L("Trading House", "Casa de Comercio"), perk: L("Your own market: sell for 20% more, buy for 15% less.", "Tu propio mercado: vendes un 20% más caro y compras un 15% más barato."), cost: 320, income: 8 },
        Biz::Tavern => BizDef { name: L("Tavern", "Taberna"), perk: L("The best income in the village.", "Los mejores ingresos de la aldea."), cost: 180, income: 12 },
    }
}

pub fn home_name(level: u8) -> &'static str {
    match level {
        0 => L("no home", "sin hogar"),
        1 => L("a hut", "una choza"),
        2 => L("a cottage", "una casa de campo"),
        _ => L("a manor", "una mansión"),
    }
    .t()
}

pub fn home_cost(level: u8) -> Option<u32> {
    match level {
        0 => Some(40),
        1 => Some(160),
        2 => Some(500),
        _ => None,
    }
}

pub fn home_perk(level: u8) -> &'static str {
    match level {
        1 => L("Free rest at home. You can start a family.", "Descanso gratis en casa. Puedes formar una familia."),
        2 => L("Rest also fills your belly. Heirs are born with +2 health.", "El descanso también llena el estómago. Los herederos nacen con +2 de salud."),
        _ => L("Heirs get +1 to every stat. Rents bring 10 gold a year.", "Los herederos tienen +1 en todo. Las rentas dan 10 de oro al año."),
    }
    .t()
}

impl Game {
    /// Called once per decision while a hero lives: every 12 decisions is a year.
    pub fn life_tick(&mut self) {
        let Some(h) = self.hero.as_mut() else { return };
        h.life_decisions += 1;
        if h.life_decisions % DECISIONS_PER_YEAR == 0 {
            self.year_tick();
        }
    }

    pub fn year_income(&self) -> u32 {
        let mut g: u32 = self.world.businesses.iter().map(|b| biz(*b).income).sum();
        if self.world.home >= 3 {
            g += 10;
        }
        g
    }

    fn year_tick(&mut self) {
        let income = self.year_income();
        let has_spouse = self.world.spouse.is_some();
        let kids = self.world.children.len();
        let h = self.h();
        h.age += 1;
        h.gold += income;
        h.earned += income;
        let age = h.age;
        if income > 0 {
            self.note(tr!("A year passes. Your holdings bring in {} gold.", "Pasa un año. Tus negocios rinden {} de oro.", income));
        }
        if has_spouse && kids < 4 && age < 50 && self.rng.chance(0.3) {
            let female = self.rng.chance(0.5);
            let name = given_name(&mut self.rng, female);
            let talent = *self.rng.pick(&ALL_TRAITS);
            self.world.children.push(Child { name: name.clone(), born_at: age, talent, female });
            self.note(tr!("News from home: your child {} is born.", "Noticias de casa: ha nacido tu hijo {}.", name));
        }
        if age >= OLD_AGE {
            let p = (age - OLD_AGE + 1) as f32 * 0.03;
            if self.rng.chance(p) {
                self.h().hp = 0;
                self.cause = bi!("died of old age", "murió de viejo");
            } else if age == OLD_AGE {
                self.note(tr!("Your joints ache. You are getting old.", "Te duelen las articulaciones. Te estás haciendo viejo."));
            }
        }
    }

    /// Free supplies from family businesses at the start of each descent.
    pub fn descend_perks(&mut self) {
        if self.world.has_biz(Biz::Bakery) {
            let t = self.give_id(ItemId::TravelRation);
            self.note(tr!("From the family bakery: {}", "De la panadería familiar: {}", t));
        }
        if self.world.has_biz(Biz::Apothecary) {
            let t = self.give_id(ItemId::Draught);
            self.note(tr!("From the family apothecary: {}", "De la botica familiar: {}", t));
        }
    }

    pub fn estate_card(&mut self) {
        let home = self.world.home;
        let gold = self.h().gold;
        let married = self.world.spouse.clone();
        let kids: Vec<String> = self.world.children.iter().map(|c| c.name.clone()).collect();
        let owned: Vec<&str> = self.world.businesses.iter().map(|b| biz(*b).name.t()).collect();
        let mut body = tr!("Your family owns {}.", "Tu familia posee {}.", home_name(home));
        if !owned.is_empty() {
            body.push_str(&tr!(" Businesses: {}.", " Negocios: {}.", owned.join(", ")));
        }
        match &married {
            Some(s) => body.push_str(&tr!(" You are married to {}.", " Tu cónyuge es {}.", s)),
            None => body.push_str(&tr!(" You are unmarried.", " No tienes pareja.")),
        }
        if !kids.is_empty() {
            body.push_str(&tr!(" Children: {}.", " Hijos: {}.", kids.join(", ")));
        }
        let income = self.year_income();
        if income > 0 {
            body.push_str(&tr!("\n\nIncome: {} gold a year.", "\n\nIngresos: {} de oro al año.", income));
        }
        let inn = 6;
        let mut choices = vec![];
        if home >= 1 {
            choices.push(ch(tr!("Rest at home", "Descansar en casa"), move |g| {
                let h = g.h();
                h.hp = h.max_hp;
                if home >= 2 {
                    h.hunger = HUNGER_MAX;
                }
                g.estate_card();
                g.card.body = tr!("You sleep under your own roof.\n\n{}", "Duermes bajo tu propio techo.\n\n{}", g.card.body);
            }));
        } else {
            choices.push(ch_req(tr!("Eat and sleep at the inn", "Comer y dormir en la posada"), tr!("{} gold: full health and belly", "{} de oro: salud y estómago llenos", inn), gold >= inn, move |g| {
                let h = g.h();
                h.gold -= inn;
                h.hp = h.max_hp;
                h.hunger = HUNGER_MAX;
                g.estate_card();
                g.card.body = tr!("You sleep in a real bed and wake to hot porridge.\n\n{}", "Duermes en una cama de verdad y despiertas con gachas calientes.\n\n{}", g.card.body);
            }));
        }
        choices.push(ch(tr!("Buy property and businesses", "Comprar propiedades y negocios"), |g| g.overlay = Overlay::Estate));
        match married {
            None => {
                let cost = 25;
                choices.push(ch_req(
                    tr!("Court someone in the village", "Cortejar a alguien de la aldea"),
                    if home == 0 { tr!("you need a home first", "primero necesitas un hogar") } else { tr!("{} gold for the wedding", "{} de oro para la boda", cost) },
                    home >= 1 && gold >= cost,
                    move |g| {
                        g.h().gold -= cost;
                        let female = !g.h().female;
                        let name = format!("{} {}", given_name(&mut g.rng, female), g.rng.pick(&FAMILY));
                        g.world.spouse = Some(name.clone());
                        let me = g.h().name.clone();
                        let gen = g.world.generation;
                        g.world.log(bi!("Gen {}: {} married {}.", "Gen {}: {} se casó con {}.", gen, me, name));
                        g.estate_card();
                        g.card.body = tr!("The whole village dances at your wedding to {}.\n\n{}", "Toda la aldea baila en tu boda con {}.\n\n{}", name, g.card.body);
                    },
                ));
            }
            Some(_) => {
                choices.push(ch(tr!("Spend a season with your family", "Pasar una temporada con tu familia"), |g| {
                    // a season is a few months of decisions
                    for _ in 0..4 {
                        g.life_tick();
                    }
                    g.heal(4);
                    let kids = g.world.children.len();
                    if kids < 4 && g.rng.chance(0.35) && g.h().age < 50 {
                        let female = g.rng.chance(0.5);
                        let name = given_name(&mut g.rng, female);
                        let talent = *g.rng.pick(&ALL_TRAITS);
                        let age = g.h().age;
                        g.world.children.push(Child { name: name.clone(), born_at: age, talent, female });
                        g.note(tr!("Your child {} is born.", "Nace tu hijo {}.", name));
                    }
                    g.estate_card();
                }));
            }
        }
        choices.push(ch(tr!("Back to the village square", "Volver a la plaza"), |g| g.town_card()));
        let scene = self.scene(SceneKind::Village);
        self.show(Card { title: tr!("Home and family", "Hogar y familia"), body, scene, choices, tone: Tone::Calm, tick: false });
    }

    pub fn estate_rows(&self) -> Vec<Row> {
        let gold = self.hero.as_ref().map(|h| h.gold).unwrap_or(0);
        let mut rows = vec![];
        let home = self.world.home;
        match home_cost(home) {
            Some(c) => rows.push(Row {
                label: tr!("Home: {} -> {}", "Hogar: {} -> {}", home_name(home), home_name(home + 1)),
                sub: home_perk(home + 1).to_string(),
                buttons: vec![(tr!("Buy: {} gold", "Comprar: {} oro", c), gold >= c, RowAct::BuyHome)],
            }),
            None => rows.push(Row { label: tr!("Home: {}", "Hogar: {}", home_name(home)), sub: home_perk(home).to_string(), buttons: vec![] }),
        }
        for (i, b) in ALL_BIZ.iter().enumerate() {
            let d = biz(*b);
            let owned = self.world.has_biz(*b);
            rows.push(Row {
                label: if owned { tr!("{} (yours)", "{} (tuya)", d.name.t()) } else { d.name.t().to_string() },
                sub: tr!("{} +{} gold a year.", "{} +{} de oro al año.", d.perk.t(), d.income),
                buttons: if owned { vec![] } else { vec![(tr!("Buy: {} gold", "Comprar: {} oro", d.cost), gold >= d.cost, RowAct::BuyBiz(i))] },
            });
        }
        rows
    }

    pub fn estate_act(&mut self, act: RowAct) {
        let gen = self.world.generation;
        let me = self.hero.as_ref().map(|h| h.name.clone()).unwrap_or_default();
        match act {
            RowAct::BuyHome => {
                if let Some(c) = home_cost(self.world.home) {
                    if self.h().gold >= c {
                        self.h().gold -= c;
                        self.world.home += 1;
                        let (en, es) = (home_name_l(self.world.home).0, home_name_l(self.world.home).1);
                        self.world.log(crate::i18n::both(format!("Gen {gen}: {me} bought {en}."), format!("Gen {gen}: {me} compró {es}.")));
                        self.notice = tr!("Your family now owns {}.", "Tu familia ahora posee {}.", home_name(self.world.home));
                    }
                }
            }
            RowAct::BuyBiz(i) => {
                let b = ALL_BIZ[i];
                let d = biz(b);
                if self.h().gold >= d.cost && !self.world.has_biz(b) {
                    self.h().gold -= d.cost;
                    self.world.businesses.push(b);
                    self.world.log(crate::i18n::both(format!("Gen {gen}: {me} opened a {}.", d.name.0), format!("Gen {gen}: {me} abrió una {}.", d.name.1)));
                    self.notice = tr!("The {} is yours. It stays in the family.", "La {} es tuya. Seguirá en la familia.", d.name.t());
                }
            }
            _ => {}
        }
    }

    /// After a death: pick which child carries on the name.
    pub fn heir_card(&mut self) {
        let kids = self.world.children.clone();
        if kids.is_empty() {
            return self.new_hero(None);
        }
        let mut choices = vec![];
        for (i, c) in kids.iter().enumerate().take(4) {
            let label = format!("{} ({}: {})", c.name, c.talent.name(), c.talent.desc());
            choices.push(ch(label, move |g| {
                let child = g.world.children[i].clone();
                g.new_hero(Some(child));
            }));
        }
        let scene = self.scene(SceneKind::Village);
        self.show(Card {
            title: tr!("Choose your heir", "Elige a tu heredero"),
            body: tr!(
                "Your children gather at the graveside. One of them will carry the family name into the dark.",
                "Tus hijos se reúnen junto a la tumba. Uno de ellos llevará el apellido a la oscuridad."
            ),
            scene,
            choices,
            tone: Tone::Calm,
            tick: false,
        });
    }

    /// Between generations: raids can burn family businesses.
    pub fn estate_generation(&mut self, out: &mut Vec<String>) {
        if self.world.has_event(WorldEventKind::WarlordRaids) && !self.world.businesses.is_empty() && self.rng.chance(0.35) {
            let i = self.rng.range(0, self.world.businesses.len() as i32 - 1) as usize;
            let b = self.world.businesses.remove(i);
            out.push(tr!("Raiders burned the family {} to the ground.", "Los saqueadores quemaron la {} familiar hasta los cimientos.", biz(b).name.t()));
        }
        let income = self.year_income() * 5;
        if income > 0 {
            self.world.family_gold += income;
            out.push(tr!("While the heir grew up, the family holdings earned {} gold.", "Mientras el heredero crecía, los negocios familiares ganaron {} de oro.", income));
        }
    }
}

fn home_name_l(level: u8) -> L {
    match level {
        0 => L("no home", "sin hogar"),
        1 => L("a hut", "una choza"),
        2 => L("a cottage", "una casa de campo"),
        _ => L("a manor", "una mansión"),
    }
}
