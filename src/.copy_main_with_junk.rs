use rayon::prelude::*;
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::ttf::Font;
use std::time::{Instant};
use rand::Rng;

const WIDTH: usize = 800;
const HEIGHT: usize = 600;
const NUM_SEEDS: usize = 100;
const SEED_SIZE: i32 = 3;
const STEP: usize = 4;

#[derive(Clone, Copy)]
struct Seed {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64, 
    color: Color,
}

fn main() -> Result<(), String> {
    let mut window_width = WIDTH as u32;
    let mut window_height = HEIGHT as u32;
    let sdl_context = sdl2::init()?;
    let video_subsystem = sdl_context.video()?;
    let ttf_context = sdl2::ttf::init().map_err(|e| e.to_string())?;

    let window = video_subsystem
        .window("My SDL Window", window_width, window_height)
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;

    let mut event_pump = sdl_context.event_pump()?;
    let mut canvas = window.into_canvas().present_vsync().build().map_err(|e| e.to_string())?;

    let texture_creator = canvas.texture_creator();
    let mut voronoi_texture = texture_creator
        .create_texture_streaming(sdl2::pixels::PixelFormatEnum::RGB24, window_width, window_height)
        .map_err(|e| e.to_string())?;

    let font: Font = ttf_context.load_font("src/assets/Helvetica.ttc", 24)?;

    let mut rng = rand::thread_rng();

    let base_hue = rng.gen_range(0.0..360.0);
    println!("Base Hue: {base_hue}");

    let mut seeds: Vec<Seed> = (0..NUM_SEEDS)
        .map(|_| Seed {
            x: rng.gen_range(0.0..window_width as f64),
            y: rng.gen_range(0.0..window_height as f64),
            vx: rng.gen_range(-1.5..1.5),
            vy: rng.gen_range(-1.5..1.5),
            color: hsl_to_rgb(
                (base_hue + rng.gen_range(-30.0..30.0)) % 360.0,
                0.7,
                0.5
            ),
        })
        .collect();

    let mut last_frame = Instant::now();
    let mut fps = 0.0;
    let mut last_fps_rounded = 0;
    let mut fps_texture_opt: Option<sdl2::render::Texture> = None;

    // --- Compute Voronoi cells ---
    //for y in 0..HEIGHT as i32 {
    //    for x in 0..WIDTH as i32 {
    //        let mut nearest_color = Color::RGB(0, 0, 0);
    //        let mut min_dist = i32::MAX;

    //        for seed in &seeds {
    //            let dx = x - seed.x;
    //            let dy = y - seed.y;
    //            let dist = dx * dx + dy * dy;

    //            if dist < min_dist {
    //                min_dist = dist;
    //                nearest_color = seed.color;
    //            }
    //        }

    //        canvas.set_draw_color(nearest_color);
    //        canvas.draw_point((x, y))?;
    //    }
    //}
    
    //for seed in &seeds {
    //    canvas.set_draw_color(Color::RGB(0, 0, 0)); // black outline
    //    for dy in -2..=2 {
    //        for dx in -2..=2 {
    //            let x = seed.x + dx;
    //            let y = seed.y + dy;
    //            if x >= 0 && x < WIDTH as i32 && y >= 0 && y < HEIGHT as i32 {
    //                canvas.draw_point((x, y))?;
    //            }
    //        }
    //    }
    //}
    //canvas.set_draw_color(color);
    //for _ in 0..100 {
    //    let x = rng.gen_range(0..800);
    //    let y = rng.gen_range(0..600);
    //    canvas.draw_point((x, y))?;
    //}

    //canvas.present();
    
    'running: loop {
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => break 'running, // Quit on window close or Escape key
                Event::Window {
                    win_event: sdl2::event::WindowEvent::Resized(w, h),
                    ..
                } => {
                    voronoi_texture = texture_creator
                        .create_texture_streaming(sdl2::pixels::PixelFormatEnum::RGB24, w as u32, h as u32)
                        .map_err(|e| e.to_string())?;
                    window_width = w as u32;
                    window_height = h as u32;
                },
                _ => {}
            }
        }
        
        // --- Update seed positions and bounce off edges ---
        for seed in &mut seeds {
            seed.x += seed.vx;
            seed.y += seed.vy;

            if seed.x < 0.0 || seed.x >= window_width as f64 {
                seed.vx = -seed.vx;
                seed.x = seed.x.clamp(0.0, (window_width - 1) as f64);
            }
            if seed.y < 0.0 || seed.y >= window_height as f64 {
                seed.vy = -seed.vy;
                seed.y = seed.y.clamp(0.0, (window_height - 1) as f64);
            }
        }

        // Update the texture (write pixels)
        voronoi_texture.with_lock(None, |buffer: &mut [u8], pitch: usize| {
            let render_width = window_width as usize;
            //let render_height = window_height as usize;

            buffer.par_chunks_mut(pitch * STEP)
                .enumerate()
                .for_each(|(y_step, row_block)| {
                    let y = y_step * STEP;

                    for x in (0..render_width).step_by(STEP) {
                        let mut nearest_color = Color::RGB(0,0,0);
                        let mut min_dist = f32::MAX;
    
                        for seed in &seeds {
                            let dx = x as f32 - seed.x as f32;
                            let dy = y as f32 - seed.y as f32;
                            let dist = dx*dx + dy*dy;
                            if dist < min_dist {
                                min_dist = dist;
                                nearest_color = seed.color;
                            }
                        }
    
                        for dy in 0..STEP {
                            let row_index = dy * pitch;
                            if row_index >= row_block.len() { break; }

                            for dx in 0..STEP {
                                let offset = row_index + (x + dx) * 3;
                                if offset + 2 < row_block.len() {
                                    row_block[offset] = nearest_color.r;
                                    row_block[offset + 1] = nearest_color.g;
                                    row_block[offset + 2] = nearest_color.b;
                                }
                            }
                        }
                    }
                    
               
                    //    let offset = x * 3;
                    //    if offset + 2 < row.len() {
                    //        row[offset] = nearest_color.r;
                    //        row[offset + 1] = nearest_color.g;
                    //        row[offset + 2] = nearest_color.b;
                    //    }
                    //}

            });
        })?;
            //(0..render_height).into_par_iter().for_each(|y| {
            //});

        // --- Compute Voronoi diagram ---
        //canvas.set_draw_color(Color::RGB(0, 0, 0));
        //canvas.clear();

        //for y in 0..HEIGHT as i32 {
        //    for x in 0..WIDTH as i32 {
        //        let mut nearest_color = Color::RGB(0, 0, 0);
        //        let mut min_dist = f64::MAX;

        //        for seed in &seeds {
        //            let dx = x as f64 - seed.x;
        //            let dy = y as f64 - seed.y;
        //            let dist = dx*dx + dy*dy;

        //            if dist < min_dist {
        //                min_dist = dist;
        //                nearest_color = seed.color;
        //            }
        //        }

        //        canvas.set_draw_color(nearest_color);
        //        canvas.draw_point((x, y))?;
        //    }
        //}

        //compute fps
        let now = Instant::now();
        let delta = now - last_frame;
        last_frame = now;
        fps = 1.0 / delta.as_secs_f64();
        let fps_rounded = fps.round() as i32;

        // update FPS texture only when the value has changed
        if fps_rounded != last_fps_rounded {
            last_fps_rounded = fps_rounded;
            let fps_text = format!("FPS: {:.1}", fps);
            let surface = font.render(&fps_text).blended(Color::WHITE).map_err(|e| e.to_string())?;
            fps_texture_opt = Some(texture_creator.create_texture_from_surface(&surface).map_err(|e| e.to_string())?);
        }

        //Render Frame
        canvas.clear();
        canvas.copy(&voronoi_texture, None, Some(Rect::new(0,0, window_width, window_height)))?;
        
        // Optional: draw seeds as black dots on top
        canvas.set_draw_color(Color::BLACK);
        for seed in &seeds {
            let rect = Rect::new(
                (seed.x as i32) - SEED_SIZE / 2,
                (seed.y as i32) - SEED_SIZE / 2,
                SEED_SIZE as u32,
                SEED_SIZE as u32,
            );
            canvas.fill_rect(rect)?;
        }


        //Render fps text
        if let Some(ref fps_texture) = fps_texture_opt {
            let query = fps_texture.query();
            let target = Rect::new(
                window_width as i32 - query.width as i32 - 10,
                10,
                query.width,
                query.height,
            );
            canvas.copy(fps_texture, None, Some(target))?;
        }

        canvas.present();

        //std::thread::sleep(Duration::new(0, 1_000_000_000u32 / 60)); // ~60 FPS
    }

    Ok(())
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> Color {
    let c = (1.0 - (2.0*l - 1.0).abs()) * s;
    let h_prime = h / 60.0;
    let x = c * (1.0 - ((h_prime % 2.0) - 1.0).abs());
    
    let (r1, g1, b1) = match h_prime as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        5 | 6 => (c, 0.0, x),
        _ => (0.0, 0.0, 0.0),
    };
    
    let m = l - c/2.0;
    let r = ((r1 + m) * 255.0).round() as u8;
    let g = ((g1 + m) * 255.0).round() as u8;
    let b = ((b1 + m) * 255.0).round() as u8;

    Color::RGB(r, g, b)
}
