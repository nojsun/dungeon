//! Lineage Below: a choice-driven dungeon roguelite where every death advances the world one generation.

mod data;
mod estate;
mod game;
mod i18n;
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
    let seed = (miniquad::date::now() * 1000.0) as u64;
    let mut game = game::Game::new(seed);
    let mut renderer = render::Renderer::new();
    let mut ui = ui::Ui::new();
    loop {
        let dt = get_frame_time().min(0.1);
        clear_background(ui::BACKDROP);
        let l = ui::layout();
        renderer.draw(&game.card.scene, l.view, l.px, &game.fx, dt);
        ui.update(&mut game, &l, dt);
        let fx = &mut game.fx;
        fx.hurt = (fx.hurt - dt * 2.5).max(0.0);
        fx.hit = (fx.hit - dt * 4.0).max(0.0);
        fx.lunge = (fx.lunge - dt * 3.0).max(0.0);
        next_frame().await
    }
}
