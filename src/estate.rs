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
}

pub fn biz(b: Biz) -> BizDef {
    match b {
        Biz::Bakery => BizDef { name: L("Bakery", "Panadería"), perk: L("A free Travel Ration every time you descend.", "Una Ración de Viaje gratis cada vez que desciendes."), cost: 120 },
        Biz::Apothecary => BizDef { name: L("Apothecary", "Botica"), perk: L("A free Healing Draught every descent. Herbs sell for 30% more.", "Un Tónico Curativo gratis en cada descenso. Las hierbas se venden un 30% más caras."), cost: 200 },
        Biz::Smithy => BizDef { name: L("Smithy", "Herrería"), perk: L("Gear upgrades cost 30% less.", "Las mejoras de equipo cuestan un 30% menos."), cost: 260 },
        Biz::TradingHouse => BizDef { name: L("Trading House", "Casa de Comercio"), perk: L("Your own market: sell for 20% more, buy for 15% less.", "Tu propio mercado: vendes un 20% más caro y compras un 15% más barato."), cost: 320 },
        Biz::Tavern => BizDef { name: L("Tavern", "Taberna"), perk: L("The best income in the village.", "Los mejores ingresos de la aldea."), cost: 180 },
    }
}

pub struct FurnDef {
    pub name: L,
    pub perk: L,
    pub cost: u32,
    /// Home level needed (1 hut, 2 cottage, 3 manor).
    pub needs: u8,
}

pub fn furn(f: Furn) -> FurnDef {
    match f {
        Furn::Hearth => FurnDef { name: L("Stone hearth", "Hogar de piedra"), perk: L("A hot meal before every descent: you set out with a full belly.", "Una comida caliente antes de cada descenso: sales con el estómago lleno."), cost: 35, needs: 1 },
        Furn::Cradle => FurnDef { name: L("Carved cradle", "Cuna tallada"), perk: L("Children come more often.", "Los hijos llegan más a menudo."), cost: 40, needs: 1 },
        Furn::Shrine => FurnDef { name: L("Family shrine", "Altar familiar"), perk: L("Heirs grow up devout: +2 Faith (curses hurt less).", "Los herederos crecen devotos: +2 Fe (las maldiciones duelen menos)."), cost: 50, needs: 1 },
        Furn::Larder => FurnDef { name: L("Stocked larder", "Despensa surtida"), perk: L("Dried Meat in your pack on every descent.", "Carne Seca en la mochila en cada descenso."), cost: 60, needs: 2 },
        Furn::Bookshelf => FurnDef { name: L("Bookshelf", "Estantería"), perk: L("Heirs grow up reading: +2 Wits (they read attacks better).", "Los herederos crecen leyendo: +2 Ingenio (leen mejor los ataques)."), cost: 80, needs: 2 },
        Furn::WeaponRack => FurnDef { name: L("Weapon rack", "Armero"), perk: L("Heirs start with an Iron Sword instead of a rusty one.", "Los herederos empiezan con una Espada de Hierro en vez de una oxidada."), cost: 90, needs: 2 },
        Furn::Strongbox => FurnDef { name: L("Iron strongbox", "Cofre de hierro"), perk: L("If you die below, the family keeps all your gold, not half.", "Si mueres abajo, la familia conserva todo tu oro, no la mitad."), cost: 140, needs: 3 },
        Furn::Portraits => FurnDef { name: L("Ancestor portraits", "Retratos de los ancestros"), perk: L("The ancestors watch over every heir: +2 Luck.", "Los ancestros velan por cada heredero: +2 Suerte."), cost: 120, needs: 3 },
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

    /// A rough yearly income for the cards: shops at their current setup, plus manor rents.
    pub fn year_income(&self) -> u32 {
        let mut g: i32 = self.world.businesses.iter().map(|b| self.shop_forecast(*b)).sum();
        if self.world.home >= 3 {
            g += 10;
        }
        g.max(0) as u32
    }

    fn shop_state(&self, b: Biz) -> Shop {
        self.world.shops.iter().find(|s| s.biz == b).copied().unwrap_or(Shop { biz: b, level: 1, staff: 0, price: 1, goods: 0, earned: 0 })
    }

    /// Goods made in a year, how much of the stock sells, and the price of one unit.
    fn shop_numbers(&self, s: &Shop) -> (u32, f32, f32) {
        let (base, unit) = product(s.biz);
        let made = base * s.level as u32 + base * s.staff as u32 / 2;
        let sell_frac = [1.0, 0.75, 0.45][s.price as usize % 3];
        let mut p = unit * [0.7, 1.0, 1.5][s.price as usize % 3] * self.world.product_demand(s.biz);
        if self.world.has_event(WorldEventKind::GuildTax) {
            p *= 0.8;
        }
        (made, sell_frac, p)
    }

    pub fn shop_forecast(&self, b: Biz) -> i32 {
        let s = self.shop_state(b);
        let (made, frac, p) = self.shop_numbers(&s);
        ((made as f32 * frac * p) as i32) - wage(&s) as i32
    }

    /// One year of trade: returns (sold, net gold).
    fn shop_year(&mut self, b: Biz) -> (u32, i32) {
        let s = self.shop_state(b);
        let (made, frac, p) = self.shop_numbers(&s);
        let stock = s.goods + made;
        let sold = (stock as f32 * frac).round() as u32;
        let left = stock - sold;
        // bread and ale go stale; tools and tonics keep
        let keep = if matches!(b, Biz::Bakery | Biz::Tavern) { left / 3 } else { left.min(30) };
        let net = (sold as f32 * p) as i32 - wage(&s) as i32;
        let sh = self.world.shop(b);
        sh.goods = keep;
        sh.earned += net.max(0) as u32;
        (sold, net)
    }

    pub fn shop_rows(&self) -> Vec<Row> {
        let gold = self.hero.as_ref().map(|h| h.gold).unwrap_or(0);
        let mut rows = vec![];
        if self.world.businesses.is_empty() {
            rows.push(Row { head: false, icon: None, label: tr!("No businesses yet", "Aún no tienes negocios"), sub: tr!("Buy one in the Property tab, then run it from here.", "Compra uno en la pestaña Propiedades y dirígelo desde aquí."), buttons: vec![] });
            return rows;
        }
        for (i, b) in self.world.businesses.iter().enumerate() {
            let s = self.shop_state(*b);
            let d = biz(*b);
            let (made, _, p) = self.shop_numbers(&s);
            let (pname, _) = product_name(*b);
            rows.push(Row { head: false,
                icon: Some(Item::new(product_icon(*b))),
                label: tr!("{} (level {}, {} workers)", "{} (nivel {}, {} empleados)", d.name.t(), s.level, s.staff),
                sub: tr!(
                    "Makes {} {} a year, {} in stock. About {} gold a year after wages. Earned so far: {}.",
                    "Produce {} {} al año, {} en almacén. Unos {} de oro al año tras salarios. Ganado hasta ahora: {}.",
                    made,
                    pname,
                    s.goods,
                    self.shop_forecast(*b),
                    s.earned
                ),
                buttons: vec![(tr!("Work a shift", "Trabajar"), true, RowAct::ShopWork(i))],
            });
            let price_names = [tr!("Cheap", "Barato"), tr!("Fair", "Justo"), tr!("Dear", "Caro")];
            rows.push(Row { head: false,
                icon: None,
                label: tr!("   Prices: {} ({:.1} gold each)", "   Precios: {} ({:.1} de oro cada uno)", price_names[s.price as usize % 3], p),
                sub: tr!("Cheap sells everything, dear sells less but for more.", "Barato lo vende todo; caro vende menos pero por más."),
                buttons: vec![("<".into(), s.price > 0, RowAct::ShopPrice(i, false)), (">".into(), s.price < 2, RowAct::ShopPrice(i, true))],
            });
            let mut b2 = vec![];
            if s.level < 3 {
                let c = upgrade_cost(*b, s.level);
                b2.push((tr!("Expand: {}", "Ampliar: {}", c), gold >= c, RowAct::ShopUpgrade(i)));
            }
            if s.staff < s.level + 1 {
                let c = hire_cost(&s);
                b2.push((tr!("Hire: {}", "Contratar: {}", c), gold >= c, RowAct::ShopHire(i)));
            }
            rows.push(Row { head: false,
                icon: None,
                label: tr!("   Grow the {}", "   Hacer crecer: {}", d.name.t()),
                sub: tr!("Expanding doubles what you make. Each worker adds half and costs {} gold a year.", "Ampliar duplica la producción. Cada empleado añade la mitad y cuesta {} de oro al año.", WAGE),
                buttons: b2,
            });
        }
        rows
    }

    pub fn shop_act(&mut self, act: RowAct) {
        match act {
            RowAct::ShopWork(i) => {
                let Some(&b) = self.world.businesses.get(i) else { return };
                let h = self.hero.as_ref().unwrap();
                let skill = match b {
                    Biz::Bakery | Biz::Smithy => h.might,
                    Biz::Apothecary => h.wits,
                    Biz::TradingHouse => (h.wits + h.luck) / 2,
                    Biz::Tavern => h.luck,
                };
                let s = self.shop_state(b);
                let (base, _) = product(b);
                let (_, _, p) = self.shop_numbers(&Shop { price: 1, ..s });
                let made = (base * s.level as u32).div_ceil(2) + (skill.max(0) as u32) / 2;
                let gold = ((made as f32 * p) * (1.0 + skill as f32 * 0.05)).round() as u32;
                // a shift takes a season and a meal
                for _ in 0..3 {
                    self.life_tick();
                }
                let h = self.h();
                h.hunger = (h.hunger - 1).max(0);
                h.gold += gold;
                h.earned += gold;
                self.world.shop(b).earned += gold;
                let (pname, _) = product_name(b);
                self.notice = tr!("You work a long shift: {} {} sold for {} gold.", "Trabajas un turno largo: vendes {} {} por {} de oro.", made, pname, gold);
            }
            RowAct::ShopPrice(i, up) => {
                if let Some(&b) = self.world.businesses.get(i) {
                    let s = self.world.shop(b);
                    s.price = if up { (s.price + 1).min(2) } else { s.price.saturating_sub(1) };
                }
            }
            RowAct::ShopUpgrade(i) => {
                if let Some(&b) = self.world.businesses.get(i) {
                    let lvl = self.shop_state(b).level;
                    let c = upgrade_cost(b, lvl);
                    if lvl < 3 && self.h().gold >= c {
                        self.h().gold -= c;
                        self.world.shop(b).level += 1;
                        self.notice = tr!("Builders extend the {}.", "Los albañiles amplían: {}.", biz(b).name.t());
                    }
                }
            }
            RowAct::ShopHire(i) => {
                if let Some(&b) = self.world.businesses.get(i) {
                    let s = self.shop_state(b);
                    let c = hire_cost(&s);
                    if s.staff < s.level + 1 && self.h().gold >= c {
                        self.h().gold -= c;
                        self.world.shop(b).staff += 1;
                        let female = self.rng.chance(0.5);
                        let n = given_name(&mut self.rng, female);
                        self.notice = tr!("{} joins the {}.", "{} entra a trabajar: {}.", n, biz(b).name.t());
                    }
                }
            }
            _ => {}
        }
    }

    fn year_tick(&mut self) {
        let mut income: i32 = if self.world.home >= 3 { 10 } else { 0 };
        let owned = self.world.businesses.clone();
        for b in owned {
            income += self.shop_year(b).1;
        }
        let income = income.max(0) as u32;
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
        let birth = if self.world.has_furn(Furn::Cradle) { 0.5 } else { 0.3 };
        if has_spouse && kids < 4 && age < 50 && self.rng.chance(birth) {
            let female = self.rng.chance(0.5);
            let name = given_name(&mut self.rng, female);
            let talent = *self.rng.pick(&ALL_TRAITS);
            let parent = self.hero.as_ref().map(|h| h.look).unwrap_or_default();
            let look = Appearance::inherit(&parent, &mut self.rng, female);
            self.world.children.push(Child { name: name.clone(), born_at: age, talent, female, look });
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
        if self.world.has_furn(Furn::Hearth) {
            let h = self.h();
            h.hunger = HUNGER_MAX;
            self.note(tr!("A hot meal by the family hearth fills you up.", "Una comida caliente junto al hogar familiar te llena."));
        }
        if self.world.has_furn(Furn::Larder) {
            let t = self.give_id(ItemId::DriedMeat);
            self.note(tr!("From the larder: {}", "De la despensa: {}", t));
        }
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
                    let birth = if g.world.has_furn(Furn::Cradle) { 0.55 } else { 0.35 };
                    if kids < 4 && g.rng.chance(birth) && g.h().age < 50 {
                        let female = g.rng.chance(0.5);
                        let name = given_name(&mut g.rng, female);
                        let talent = *g.rng.pick(&ALL_TRAITS);
                        let age = g.h().age;
                        let parent = g.h().look;
                        let look = Appearance::inherit(&parent, &mut g.rng, female);
                        g.world.children.push(Child { name: name.clone(), born_at: age, talent, female, look });
                        g.note(tr!("Your child {} is born.", "Nace tu hijo {}.", name));
                    }
                    g.estate_card();
                }));
            }
        }
        if self.world.children.len() >= 2 && !self.world.will {
            let fee = 15;
            choices.push(ch_req(
                tr!("Write a will at the notary", "Redactar testamento ante notario"),
                tr!("{} gold: your children will not fight over the inheritance", "{} de oro: tus hijos no pelearán por la herencia", fee),
                gold >= fee,
                move |g| {
                    g.h().gold -= fee;
                    g.world.will = true;
                    g.estate_card();
                    g.card.body = tr!("The notary seals your will with red wax. Your children will abide by it.\n\n{}", "El notario sella tu testamento con lacre rojo. Tus hijos lo respetarán.\n\n{}", g.card.body);
                },
            ));
        }
        choices.push(ch(tr!("Back to the village square", "Volver a la plaza"), |g| g.town_card()));
        choices.truncate(5);
        let scene = self.home_scene();
        self.show(Card { title: tr!("Home and family", "Hogar y familia"), body, scene, choices, tone: Tone::Calm, tick: false });
    }

    /// The Property page: what you can buy now first, then what needs a bigger home, then a
    /// compact summary of what the family already owns.
    pub fn estate_rows(&self) -> Vec<Row> {
        let gold = self.hero.as_ref().map(|h| h.gold).unwrap_or(0);
        let home = self.world.home;
        let mut buy: Vec<(u32, Row)> = vec![];
        let mut locked = vec![];
        let mut owned: Vec<String> = vec![];
        match home_cost(home) {
            Some(c) => buy.push((c, Row {
                head: false,
                icon: None,
                label: tr!("Upgrade home: {} -> {}", "Mejorar hogar: {} -> {}", home_name(home), home_name(home + 1)),
                sub: home_perk(home + 1).to_string(),
                buttons: vec![(tr!("Buy: {} gold", "Comprar: {} oro", c), gold >= c, RowAct::BuyHome)],
            })),
            None => {}
        }
        if home > 0 {
            owned.push(home_name(home).to_string());
        }
        for (i, f) in ALL_FURN.iter().enumerate() {
            let d = furn(*f);
            if self.world.has_furn(*f) {
                owned.push(d.name.t().to_string());
            } else if home < d.needs {
                locked.push(Row {
                    head: false,
                    icon: None,
                    label: d.name.t().to_string(),
                    sub: tr!("Needs {}. {}", "Requiere {}. {}", home_name(d.needs), d.perk.t()),
                    buttons: vec![],
                });
            } else {
                buy.push((d.cost, Row {
                    head: false,
                    icon: None,
                    label: d.name.t().to_string(),
                    sub: d.perk.t().to_string(),
                    buttons: vec![(tr!("Buy: {} gold", "Comprar: {} oro", d.cost), gold >= d.cost, RowAct::BuyFurn(i))],
                }));
            }
        }
        for (i, b) in ALL_BIZ.iter().enumerate() {
            let d = biz(*b);
            if self.world.has_biz(*b) {
                owned.push(d.name.t().to_string());
                continue;
            }
            buy.push((d.cost, Row {
                head: false,
                icon: None,
                label: tr!("{} (business)", "{} (negocio)", d.name.t()),
                sub: tr!("{} About {} gold a year to start.", "{} Unos {} de oro al año al empezar.", d.perk.t(), self.shop_forecast(*b)),
                buttons: vec![(tr!("Buy: {} gold", "Comprar: {} oro", d.cost), gold >= d.cost, RowAct::BuyBiz(i))],
            }));
        }
        // affordable first, then cheapest
        buy.sort_by_key(|(c, _)| (*c > gold, *c));
        let mut rows = vec![];
        if !buy.is_empty() {
            rows.push(Row::heading(tr!("Buy now ({})", "Comprar ahora ({})", buy.len())));
            rows.extend(buy.into_iter().map(|(_, r)| r));
        }
        if !locked.is_empty() {
            rows.push(Row::heading(tr!("Needs a bigger home ({})", "Requiere un hogar mayor ({})", locked.len())));
            rows.extend(locked);
        }
        rows.push(Row::heading(tr!("Your family", "Tu familia")));
        rows.push(Row {
            head: false,
            icon: None,
            label: tr!("Dynasty: the {} family", "Dinastía: la familia {}", self.world.family),
            sub: if owned.is_empty() { tr!("You own nothing yet.", "Aún no posees nada.") } else { tr!("Owned: {}.", "En propiedad: {}.", owned.join(", ")) },
            buttons: vec![(tr!("Rename", "Renombrar"), true, RowAct::Rename(crate::naming::RenameTarget::Family))],
        });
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
            RowAct::BuyFurn(i) => {
                let f = ALL_FURN[i];
                let d = furn(f);
                if self.h().gold >= d.cost && !self.world.has_furn(f) && self.world.home >= d.needs {
                    self.h().gold -= d.cost;
                    self.world.furnish.push(f);
                    self.world.log(crate::i18n::both(format!("Gen {gen}: {me} added a {} to the home.", d.name.0), format!("Gen {gen}: {me} añadió: {} al hogar.", d.name.1)));
                    self.notice = tr!("The {} now stands in your home.", "{}: ya está en tu hogar.", d.name.t());
                    // show it off
                    if self.card.scene.kind == SceneKind::Home {
                        self.card.scene = self.home_scene();
                    }
                }
            }
            _ => {}
        }
    }

    /// Open the character creator with a close-up of the hero.
    pub fn open_creator(&mut self) {
        self.overlay = Overlay::Look;
        self.card.scene = self.mirror_scene();
    }

    pub fn mirror_scene(&mut self) -> Scene {
        let mut s = self.home_scene();
        s.count = 1;
        s
    }

    /// The home as the 3D view should show it, with whoever lives there now.
    pub fn home_scene(&mut self) -> Scene {
        let mut s = self.scene(SceneKind::Home);
        let mut hv = HomeView { level: self.world.home, ..Default::default() };
        for (i, f) in ALL_FURN.iter().enumerate() {
            if self.world.has_furn(*f) {
                hv.furn |= 1 << i;
            }
        }
        let code = |age: u32, female: bool| (age.clamp(1, 127) as u8) | if female { 0x80 } else { 0 };
        if let Some(h) = &self.hero {
            hv.people[0] = code(h.age, h.female);
            hv.looks[0] = h.look;
            hv.n = 1;
            hv.people[1] = code(h.age.saturating_sub(1), !h.female);
            if let Some(sp) = &self.world.spouse {
                hv.looks[1] = Appearance::from_seed(sp.bytes().fold(7u64, |a, b| a.wrapping_mul(31) ^ b as u64), !h.female);
            }
            if self.world.spouse.is_some() {
                hv.n = 2;
            }
            for c in self.world.children.iter().take(4) {
                if hv.n == 1 {
                    // keep slot 1 for a spouse: children start at 2
                    hv.n = 2;
                    hv.people[1] = 0;
                }
                hv.people[hv.n as usize] = code(h.age.saturating_sub(c.born_at), c.female);
                hv.looks[hv.n as usize] = if c.look.set { c.look } else { Appearance::from_seed(c.name.len() as u64 * 977 + c.born_at as u64, c.female) };
                hv.n += 1;
            }
        }
        s.seed = 0x40_4E ^ self.world.generation as u64;
        s.home = hv;
        s
    }

    /// After a death: with several children and no will, they may fight over the inheritance.
    pub fn heir_card(&mut self) {
        let n = self.world.children.len();
        if n == 0 {
            return self.new_hero(None);
        }
        let mut p = 0.25 + 0.15 * (n as f32 - 2.0);
        if self.world.businesses.len() >= 2 || self.world.home >= 3 {
            p += 0.1;
        }
        if n >= 2 && !self.world.will && self.rng.chance(p) {
            return self.feud_card();
        }
        self.heir_pick();
    }

    pub(crate) fn feud_card(&mut self) {
        let kids = self.world.children.clone();
        let eldest = (0..kids.len()).max_by_key(|&i| kids[i].born_at).unwrap_or(0);
        let gold = self.world.family_gold;
        let names: Vec<String> = kids.iter().map(|c| c.name.clone()).collect();
        let mut body = tr!(
            "No will was left. At the graveside {} start to quarrel over the {} gold",
            "No hubo testamento. Junto a la tumba, {} empiezan a discutir por los {} de oro",
            names.join(", "),
            gold
        );
        if !self.world.businesses.is_empty() {
            body.push_str(&tr!(" and the family businesses", " y los negocios familiares"));
        }
        body.push_str(&tr!(". Old grudges come out. Someone has to decide.", ". Salen viejos rencores. Alguien tiene que decidir."));
        let gen = self.world.generation;
        let choices = vec![
            ch_req(
                tr!("Split everything evenly", "Repartirlo todo a partes iguales"),
                tr!("peace, but each child takes a share (and maybe a business)", "paz, pero cada hijo se lleva su parte (y quizá un negocio)"),
                true,
                move |g| {
                    let n = g.world.children.len() as u32;
                    g.world.family_gold /= n.max(1);
                    let mut lost = String::new();
                    if g.world.businesses.len() >= 2 {
                        let i = g.rng.range(0, g.world.businesses.len() as i32 - 1) as usize;
                        let b = g.world.businesses.remove(i);
                        g.world.shops.retain(|s| s.biz != b);
                        lost = tr!(" One sibling takes the {} as their share.", " Un hermano se queda la {} como su parte.", biz(b).name.t());
                    }
                    g.world.log(bi!("Gen {}: the children split the inheritance evenly.", "Gen {}: los hijos repartieron la herencia a partes iguales.", gen));
                    g.heir_pick();
                    g.card.body = tr!("The estate is divided in fair shares.{}\n\n{}", "La herencia se divide en partes justas.{}\n\n{}", lost, g.card.body);
                },
            ),
            ch_req(
                tr!("Back the eldest, {}", "Apoyar al mayor, {}", kids[eldest].name),
                tr!("keeps everything; the others leave in anger", "lo conserva todo; los demás se marchan con rencor"),
                true,
                move |g| {
                    let heir = g.world.children[eldest].clone();
                    let rest: Vec<String> = g.world.children.iter().enumerate().filter(|(i, _)| *i != eldest).map(|(_, c)| c.name.clone()).collect();
                    g.exile(&rest);
                    g.new_hero(Some(heir));
                },
            ),
            ch_req(
                tr!("Let them settle it themselves", "Que lo resuelvan entre ellos"),
                tr!("the strongest wins, the lawyers take 40%, the house may suffer", "gana el más fuerte, los abogados se quedan un 40% y la casa puede sufrir"),
                true,
                move |g| {
                    let w = g.rng.range(0, g.world.children.len() as i32 - 1) as usize;
                    let heir = g.world.children[w].clone();
                    let hn = heir.name.clone();
                    let rest: Vec<String> = g.world.children.iter().enumerate().filter(|(i, _)| *i != w).map(|(_, c)| c.name.clone()).collect();
                    g.world.family_gold = g.world.family_gold * 6 / 10;
                    let mut broken = String::new();
                    if !g.world.furnish.is_empty() && g.rng.chance(0.4) {
                        let i = g.rng.range(0, g.world.furnish.len() as i32 - 1) as usize;
                        let f = g.world.furnish.remove(i);
                        broken = tr!(" In the brawl the {} is smashed.", " En la pelea se rompe: {}.", furn(f).name.t());
                    }
                    g.exile(&rest);
                    g.new_hero(Some(heir));
                    g.card.body = tr!("Fists, lawyers and slammed doors. {} comes out on top.{}\n\n{}", "Puñetazos, abogados y portazos. {} sale vencedor.{}\n\n{}", hn, broken, g.card.body);
                },
            ),
        ];
        let scene = self.home_scene();
        self.show(Card { title: tr!("The inheritance feud", "La disputa por la herencia"), body, scene, choices, tone: Tone::Grim, tick: false });
    }

    /// Siblings who lost a feud leave the village and hold a grudge.
    fn exile(&mut self, names: &[String]) {
        if names.is_empty() {
            return;
        }
        let gen = self.world.generation;
        let fam = self.world.family.clone();
        let full: Vec<String> = names.iter().map(|n| format!("{n} {fam}")).collect();
        self.world.log(crate::i18n::both(
            format!("Gen {gen}: {} left Glutbach, swearing to take back what is theirs.", full.join(", ")),
            format!("Gen {gen}: {} se marcharon de Glutbach jurando recuperar lo suyo.", full.join(", ")),
        ));
        self.world.rivals.extend(full);
        if self.world.rivals.len() > 6 {
            self.world.rivals.remove(0);
        }
    }

    /// Pick which child carries on the name.
    pub fn heir_pick(&mut self) {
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
            self.world.shops.retain(|s| s.biz != b);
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


pub const WAGE: u32 = 5;

fn wage(s: &Shop) -> u32 {
    s.staff as u32 * WAGE
}

/// Yearly units made per level, and the fair price of one unit.
fn product(b: Biz) -> (u32, f32) {
    match b {
        Biz::Bakery => (16, 1.2),
        Biz::Apothecary => (5, 4.0),
        Biz::Smithy => (3, 7.0),
        Biz::TradingHouse => (6, 4.5),
        Biz::Tavern => (18, 1.3),
    }
}

fn product_name(b: Biz) -> (&'static str, ()) {
    (
        match b {
            Biz::Bakery => L("loaves", "hogazas"),
            Biz::Apothecary => L("tonics", "tónicos"),
            Biz::Smithy => L("tools", "herramientas"),
            Biz::TradingHouse => L("bales of goods", "fardos de mercancía"),
            Biz::Tavern => L("tankards", "jarras"),
        }
        .t(),
        (),
    )
}

fn product_icon(b: Biz) -> ItemId {
    match b {
        Biz::Bakery => ItemId::StaleBread,
        Biz::Apothecary => ItemId::Draught,
        Biz::Smithy => ItemId::IronSword,
        Biz::TradingHouse => ItemId::TravelRation,
        Biz::Tavern => ItemId::Honeycomb,
    }
}

fn upgrade_cost(b: Biz, level: u8) -> u32 {
    biz(b).cost * 6 / 10 * level as u32
}

fn hire_cost(s: &Shop) -> u32 {
    20 + 15 * s.staff as u32
}
