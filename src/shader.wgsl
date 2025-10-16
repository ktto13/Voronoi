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
  var nearest_color = vec4<f32>(0.0, 0.0, 0.0, 0.0);
  var min_dist = 1e10;
  let px = pos.x;
  let py = pos.y;

  for (var i = 0u; i < arrayLength(&seeds); i = i + 1u) {
    let seed = seeds[i];
    let dx = px - seed.x;
    let dy = py - seed.y;
    let dist = dx * dx + dy * dy;

    if (dist < min_dist) {
      min_dist = dist;
      nearest_color = seed.color;
    }
  }
  return nearest_color;
}
