use rayon::prelude::*;
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::ttf::Font;
use wgpu::util::DeviceExt;
use wgpu::SurfaceTargetUnsafe;
use std::time::{Instant};
use rand::Rng;

const WIDTH: usize = 800;
const HEIGHT: usize = 600;
const NUM_SEEDS: usize = 500;
const SEED_SIZE: i32 = 3;
const STEP: usize = 4;

#[derive(Clone, Copy)]
struct Seed {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32, 
    color: Color,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuSeed {
    x: f32,
    y: f32,
    _pad0: f32,
    _pad1: f32,
    color: [f32; 4],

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
        .metal_view()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;

    let mut event_pump = sdl_context.event_pump()?;

    let mut rng = rand::thread_rng();

    let base_hue = rng.gen_range(0.0..360.0);
    println!("Base Hue: {base_hue}");

    let mut seeds: Vec<Seed> = (0..NUM_SEEDS)
        .map(|_| Seed {
            x: rng.gen_range(0.0..window_width as f32),
            y: rng.gen_range(0.0..window_height as f32),
            vx: rng.gen_range(-1.5..1.5),
            vy: rng.gen_range(-1.5..1.5),
            color: hsl_to_rgb(
                (base_hue + rng.gen_range(-30.0..30.0)) % 360.0,
                0.7,
                0.5
            ),
        })
        .collect();

    let mut gpu_seeds: Vec<GpuSeed> = seeds
        .iter()
        .map(|seed| GpuSeed {
            x: seed.x as f32,
            y: seed.y as f32,
            color: [
                seed.color.r as f32 / 255.0,
                seed.color.g as f32 / 255.0,
                seed.color.b as f32 / 255.0,
                1.0,
            ],
            _pad0: 0.0,
            _pad1: 0.0,
        })
        .collect();

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all(),
        ..Default::default()
    });

    let surface = unsafe {instance.create_surface_unsafe(
        SurfaceTargetUnsafe::from_window(&window).unwrap()
    )}.expect("Failed to create surface");

    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
    })).expect("No suitable GPU adapters found");

    let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: None,
                ..Default::default()
            },
            None,
    )).unwrap();

    let size = window.drawable_size();
    let surface_format = surface.get_capabilities(&adapter).formats[0];
    surface.configure(
        &device,
        &wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.0,
            height: size.1,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 1,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        },
    );

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Voronoi Shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
    });

    let seed_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Seed Buffer"),
        contents: bytemuck::cast_slice(&gpu_seeds),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Bind Group Layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage {read_only: true},
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Bind Group"),
        layout: &bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: seed_buffer.as_entire_binding(),
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Pipeline Layout"),
        bind_group_layouts: &[&bind_group_layout],
        push_constant_ranges: &[],
    });

    let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Render Pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: "vs_main",
            buffers: &[],
            compilation_options: Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: "fs_main",
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default()
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
    });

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
                    let size = window.drawable_size();
                    surface.configure(
                        &device,
                        &wgpu::SurfaceConfiguration {
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                            format: surface_format,
                            width: size.0,
                            height: size.1,
                            present_mode: wgpu::PresentMode::Fifo,
                            desired_maximum_frame_latency: 1,
                            alpha_mode: wgpu::CompositeAlphaMode::Auto,
                            view_formats: vec![],
                        },
                    );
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

            if seed.x < 0.0 || seed.x >= window_width as f32 {
                seed.vx = -seed.vx;
                seed.x = seed.x.clamp(0.0, (window_width - 1) as f32);
            }
            if seed.y < 0.0 || seed.y >= window_height as f32 {
                seed.vy = -seed.vy;
                seed.y = seed.y.clamp(0.0, (window_height - 1) as f32);
            }
        }
        let mut count = 0;
        for (seed, gpu_seed) in seeds.iter().zip(gpu_seeds.iter_mut()) {
            gpu_seed.x = seed.x as f32;
            gpu_seed.y = seed.y as f32;
            gpu_seed.x = gpu_seed.x.clamp(0.0, window_width as f32);
            gpu_seed.y = gpu_seed.y.clamp(0.0, window_height as f32);
            gpu_seed.color = [
                seed.color.r as f32 / 255.0,
                seed.color.g as f32 / 255.0,
                seed.color.b as f32 / 255.0,
                1.0,
            ];

            count = count + 1;
        }
        count = 0;

        queue.write_buffer(&seed_buffer, 0, bytemuck::cast_slice(&gpu_seeds));
        
        let frame = match surface.get_current_texture() {
            Ok(frame) => frame,
            Err(_) => {
                let size = window.drawable_size();
                surface.configure(
                    &device,
                    &wgpu::SurfaceConfiguration {
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                        format: surface_format,
                        width: size.0,
                        height: size.1,
                        present_mode: wgpu::PresentMode::Fifo,
                        desired_maximum_frame_latency: 1,
                        alpha_mode: wgpu::CompositeAlphaMode::Auto,
                        view_formats: vec![],
                    },
                );
                surface.get_current_texture().unwrap()
            }
        };

        let view = frame.texture.create_view(&Default::default());

        let mut encoder = device.create_command_encoder(&Default::default());

        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Main Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            rpass.set_pipeline(&render_pipeline);
            rpass.set_bind_group(0, &bind_group, &[]);
            rpass.draw(0..3, 0..1);
        }

        // Submit and present
        queue.submit(Some(encoder.finish()));
        frame.present();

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

    let color_tuple = Color::RGB(r, g, b).rgb();
//    println!("Color::RGB: {:?}", color_tuple);

    Color::RGB(r, g, b)
}
