//! Lineage Below: a choice-driven dungeon roguelite where every death advances the world one generation.

mod audio;
mod data;
mod estate;
mod game;
mod i18n;
mod maps;
mod naming;
mod party;
mod icons;
mod render;
mod rng;
mod rooms;
mod state;
mod storage;
mod ui;

use macroquad::prelude::*;

fn conf() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: miniquad::conf::Conf {
            window_title: "Lineage Below".to_owned(),
            window_width: 1280,
            window_height: 720,
            // Render at CSS resolution: the art is pixelated anyway, phones draw 4x fewer pixels,
            // and the page upscales the canvas with `image-rendering: pixelated`.
            high_dpi: false,
            sample_count: 1,
            window_resizable: true,
            ..Default::default()
        },
        draw_call_vertex_capacity: 16000,
        draw_call_index_capacity: 24000,
        ..Default::default()
    }
}

#[macroquad::main(conf)]
async fn main() {
    i18n::load();
    audio::init();
    let seed = (miniquad::date::now() * 1000.0) as u64;
    let mut game = game::Game::new(seed);
    let mut renderer = render::Renderer::new();
    let mut ui = ui::Ui::new();
    loop {
        let dt = get_frame_time().min(0.1);
        clear_background(ui::BACKDROP);
        let l = ui::layout();
        renderer.draw(&game.card.scene, l.view, l.px, &game.fx, dt);
        let before = Snapshot::of(&game);
        ui.update(&mut game, &l, dt);
        sounds(&mut game, &before);
        if game.combat.is_none() {
            game.fx.tell = 0;
        }
        let fx = &mut game.fx;
        fx.hurt = (fx.hurt - dt * 2.5).max(0.0);
        fx.hit = (fx.hit - dt * 4.0).max(0.0);
        fx.lunge = (fx.lunge - dt * 3.0).max(0.0);
        next_frame().await
    }
}

/// What the frame's sounds are inferred from: most effects come from watching the game change,
/// so the rules code only flags the few events it alone knows about.
struct Snapshot {
    card: u64,
    gold: u32,
    hunger: i32,
    pack: usize,
    hurt: f32,
    hit: f32,
}

impl Snapshot {
    fn of(g: &game::Game) -> Self {
        let (gold, hunger, pack) = g.hero.as_ref().map(|h| (h.gold, h.hunger, h.pack.len())).unwrap_or((0, 0, 0));
        Snapshot { card: g.card_id, gold, hunger, pack, hurt: g.fx.hurt, hit: g.fx.hit }
    }
}

fn sounds(g: &mut game::Game, b: &Snapshot) {
    use audio::Sfx;
    let now = Snapshot::of(g);
    let mut played = std::mem::take(&mut g.sfx);
    if now.hurt > b.hurt {
        played.push(Sfx::Hurt);
    }
    if now.hit > b.hit {
        played.push(Sfx::Hit);
    }
    if now.card == b.card {
        // same card: a market or pack action
        if now.gold != b.gold {
            played.push(Sfx::Coin);
        } else if now.hunger > b.hunger {
            played.push(Sfx::Eat);
        }
    } else {
        if now.gold > b.gold {
            played.push(Sfx::Coin);
        }
        if now.pack > b.pack {
            played.push(Sfx::Pickup);
        }
        if now.hunger > b.hunger {
            played.push(Sfx::Eat);
        }
        if played.is_empty() {
            played.push(match g.card.scene.kind {
                game::SceneKind::Door if g.combat.is_none() => Sfx::Door,
                _ => Sfx::Page,
            });
        }
    }
    played.dedup();
    for s in played {
        audio::play(s);
    }
    audio::set_mood(if g.combat.is_some() {
        audio::Mood::Combat
    } else {
        match g.card.scene.kind {
            game::SceneKind::Title => audio::Mood::Title,
            game::SceneKind::Village | game::SceneKind::Home => audio::Mood::Village,
            _ => match g.card.scene.biome {
                0 => audio::Mood::Crypt,
                1 => audio::Mood::Grotto,
                2 => audio::Mood::Vault,
                3 => audio::Mood::Frost,
                4 => audio::Mood::Forge,
                _ => audio::Mood::Temple,
            },
        }
    });
}
