struct GpuSeed {
  x: f32,
  y: f32,
  _pad0: f32,
  _pad1: f32,
  color: vec4<f32>,
}

@group(0) @binding(0)
var<storage, read> seeds: array<GpuSeed>;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
  var positions = array<vec2<f32>, 3> (
    vec2<f32>(-1.0, -3.0),
    vec2<f32>(3.0, 1.0),
    vec2<f32>(-1.0, 1.0)
  );
  let pos = positions[vertex_index];
  return vec4<f32>(pos, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
//  return seeds[8].color;
  let px = floor(pos.x);
  let py = floor(pos.y);
  

  var color = vec4<f32>(0.0, 0.0, 0.0, 1.0);

  for (var i = 0u; i < arrayLength(&seeds); i = i + 1u) {
    let seed = seeds[i];
    let seed_x_int = floor(seed.x);
    let seed_y_int = floor(seed.y);
    if (px >= seed_x_int && px < seed_x_int + 3f &&
        py >= seed_y_int && py < seed_y_int + 3f) {
      color = seed.color;
      return color;
    }
  }
  return color;
}
