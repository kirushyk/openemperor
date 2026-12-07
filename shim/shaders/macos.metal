/* The macOS shim's Metal shaders. build.rs embeds this file in the shim as a string, which
 * the shim compiles at startup: the Command Line Tools ship no offline `metal` compiler. */
#include <metal_stdlib>
using namespace metal;
struct In { packed_float2 pos; packed_float4 color; packed_float2 uv; float layer; };
struct Out { float4 pos [[position]]; float4 color; };
struct OverOut { float4 pos [[position]]; float4 color; float2 uv; float layer [[flat]]; };
vertex OverOut vs(uint id [[vertex_id]], const device In *v [[buffer(0)]],
                  constant float2 &size [[buffer(1)]]) {
  float2 p = float2(v[id].pos) / size * 2.0 - 1.0;
  OverOut o; o.pos = float4(p.x, -p.y, 0.0, 1.0); o.color = float4(v[id].color);
  o.uv = float2(v[id].uv); o.layer = v[id].layer; return o;
}
/* A corner with a picture shows it, its see-through parts letting through what is under. */
fragment float4 fs(OverOut in [[stage_in]], texture2d_array<float> pictures [[texture(2)]],
                   sampler smooth [[sampler(0)]]) {
  if (in.layer < 0.0) return in.color;
  float4 t = pictures.sample(smooth, in.uv, uint(in.layer + 0.5));
  return in.color * float4(t.rgb * t.a, t.a);
}
/* The backdrop: one rectangle, given by its corners in clip space, made of six corners. */
struct ImageOut { float4 pos [[position]]; float2 uv; };
vertex ImageOut vs_image(uint id [[vertex_id]], constant float4 &rect [[buffer(1)]]) {
  float2 corners[6] = {float2(0, 0), float2(1, 0), float2(1, 1), float2(0, 0), float2(1, 1), float2(0, 1)};
  float2 c = corners[id];
  ImageOut o; o.pos = float4(mix(rect.xy, rect.zw, c), 0.0, 1.0); o.uv = c; return o;
}
fragment float4 fs_image(ImageOut in [[stage_in]], texture2d<float> image [[texture(0)]],
                         sampler smooth [[sampler(0)]]) {
  return float4(image.sample(smooth, in.uv).rgb, 1.0);
}
struct EffectIn { packed_float3 pos; packed_float4 color; };
vertex Out vs_effect(uint id [[vertex_id]], const device EffectIn *v [[buffer(0)]],
                     constant float2 &size [[buffer(1)]]) {
  float3 at = float3(v[id].pos); float2 p = at.xy / size * 2.0 - 1.0;
  Out o; o.pos = float4(p.x, -p.y, at.z, 1.0); o.color = float4(v[id].color); return o;
}
fragment float4 fs_effect(Out in [[stage_in]]) { return in.color; }
/* A tile's diagonal, in world units: the original game's coordinates, 32 to a tile's side. */
constant float TILE_DIAGONAL = 45.254834;
struct WorldIn { packed_float3 pos; packed_float3 normal; packed_float3 color; float seen; float level; packed_float3 stain;
                 packed_float3 picture; packed_float3 team; packed_float2 fog; };
struct WorldOut { float4 pos [[position]]; float3 world; float3 normal; float3 color; float seen; float level; float3 stain;
                  float3 picture; float3 team; float2 fog; };
struct PointLight { packed_float3 place; float radius; packed_float3 color; float unused; };
struct Sky { float4x4 view; float4x4 sun_view; float2 size; float time; int material;
             float3 camera; float3 sun; float3 air; float3 sunlight; int mirrored; int light_count;
             float2 wash; float sea; float tint[3]; PointLight lights[16]; };
vertex WorldOut vs_world(uint id [[vertex_id]], const device WorldIn *v [[buffer(0)]],
                         constant Sky &sky [[buffer(1)]]) {
  WorldOut o; o.world = float3(v[id].pos); o.pos = sky.view * float4(o.world, 1.0);
  o.normal = float3(v[id].normal); o.color = float3(v[id].color);
  o.seen = v[id].seen; o.level = v[id].level; o.stain = float3(v[id].stain);
  o.picture = float3(v[id].picture); o.team = float3(v[id].team); o.fog = float2(v[id].fog);
  return o;
}
vertex float4 vs_shadow(uint id [[vertex_id]], const device WorldIn *v [[buffer(0)]],
                        constant Sky &sky [[buffer(1)]]) {
  return sky.sun_view * float4(float3(v[id].pos), 1.0);
}
static float hash(float2 p) {
  p = fract(p * float2(123.34, 456.21)); p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}
static float noise(float2 p) {
  float2 i = floor(p), f = fract(p), u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + float2(1, 0)), u.x),
             mix(hash(i + float2(0, 1)), hash(i + float2(1, 1)), u.x), u.y);
}
static float fbm(float2 p) {
  float sum = 0.0, part = 0.5;
  for (int i = 0; i < 4; i++) {
    sum += noise(p) * part; part *= 0.5;
    p = float2(p.x * 1.6 - p.y * 1.2, p.x * 1.2 + p.y * 1.6);
  }
  return sum;
}
/* Wind-laid ripples, dunes and grains, faded out before they get too fine to resolve. */
static float3 sand_pixel(float3 base, float2 p, float pixel) {
  float speck_fade = 1.0 - smoothstep(0.05, 0.2, pixel);
  float2 wind = float2(0.86, 0.5);
  float dune = fbm(p * 0.09 + 3.0);
  float dune_slope = fbm(p * 0.09 + 3.0 + wind * 0.5) - dune;
  float ripple_fade = 1.0 - smoothstep(0.03, 0.11, pixel);
  float ripple = 0.0;
  /* Too far off to show, the ripples are not worth their three layers of noise. */
  if (ripple_fade > 0.0) {
    float bend = fbm(p * 0.22) * 9.0 + fbm(p * 0.9) * 1.3;
    float along = dot(p, wind) * 15.0 + bend * 4.0;
    float strength = smoothstep(0.25, 0.65, fbm(p * 0.13 + 11.0));
    ripple = sin(along + 0.6 * sin(along)) * ripple_fade * (0.25 + 0.75 * strength);
  }
  float grain_fade = 1.0 - smoothstep(0.012, 0.05, pixel);
  float grain = (hash(floor(p * 90.0)) - 0.5) * grain_fade;
  float fleck = smoothstep(0.93, 0.98, hash(floor(p * 45.0) + 7.0)) * grain_fade;
  float speck = (noise(p * 22.0) - 0.5) * speck_fade;
  float light = 1.0 + dune_slope * 1.5 + ripple * 0.075 + grain * 0.13 + speck * 0.12;
  float3 warm = base * float3(1.0, 0.95, 0.86), pale = base * float3(1.02, 1.01, 0.97);
  float3 color = mix(warm, pale, smoothstep(0.35, 0.65, dune));
  /* The lee of each ripple holds darker heavy grains. */
  color *= mix(float3(1.0), float3(0.93, 0.9, 0.84), smoothstep(0.2, 0.9, -ripple));
  color = color * light - fleck * 0.11;
  return color;
}
/* Three numbers from a point, at once. */
static float3 hash3(float2 p) {
  float3 q = fract(float3(p.xyx) * float3(0.1031, 0.1030, 0.0973));
  q += dot(q, q.yxz + 33.33);
  return fract((q.xxy + q.yzz) * q.zyx);
}
/* Two octaves of noise, for broad patches where more would not show. */
static float fbm2(float2 p) {
  return noise(p) * 0.67 + noise(p * 2.03 + 1.7) * 0.33;
}
/* The nearest of points scattered one to each cell of a grid: how far it is, how far the
 * edge to the next nearest is, and a number of its own. */
static float3 cells(float2 p) {
  float2 i = floor(p), f = fract(p);
  float near = 8.0, next = 8.0, id = 0.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    float2 g = float2(x, y);
    float3 h = hash3(i + g);
    float d = length(g + h.xy - f);
    if (d < near) { next = near; near = d; id = h.z; }
    else if (d < next) next = d;
  }
  return float3(near, next - near, id);
}
/* How much of a line `width` wide lies at a distance from it, blurred over a pixel so it
 * does not shimmer, and gone once it is finer than a pixel can show. */
static float line_at(float distance, float width, float pixel) {
  return (1.0 - smoothstep(width, width + pixel * 1.5, distance)) * (1.0 - smoothstep(width * 2.0, width * 6.0, pixel));
}
/* Dried mud: curled plates of earth, each its own shade and pale with dust at its lifted
 * rim, split by dark cracks, with finer cracks inside the bigger plates. */
static float3 cracked_earth(float3 base, float2 p, float pixel) {
  float2 q = p * 1.8 + (float2(noise(p * 2.2), noise(p * 2.2 + 5.2)) - 0.5) * 0.35;
  float3 plate = cells(q);
  float scale = pixel * 2.0;
  float crack = line_at(plate.y, 0.06, scale);
  float fine = 0.0;
  if (pixel < 0.05) fine = line_at(cells(q * 2.6 + 3.1).y, 0.03, scale * 2.6) * 0.5;
  float rim = smoothstep(0.3, 0.07, plate.y) * (1.0 - crack);
  /* Each plate's edge breaks down into its crack, shaded on its way down. */
  float wall = smoothstep(0.14, 0.06, plate.y) * (1.0 - smoothstep(0.03, 0.15, pixel));
  float dust = fbm2(p * 3.5);
  float3 color = base * (0.84 + plate.z * 0.24) * (0.88 + dust * 0.26);
  color = mix(color, base * float3(1.12, 1.07, 0.98), smoothstep(0.55, 0.8, fbm2(p * 0.6 + 9.0)) * 0.45);
  color *= (1.0 + rim * 0.16) * (1.0 - wall * 0.35);
  color *= 1.0 - fine * 0.4;
  if (pixel < 0.08) color *= 1.0 + (noise(p * 40.0) - 0.5) * 0.12 * (1.0 - smoothstep(0.02, 0.08, pixel));
  /* From far off the cracks are too fine to show, but they still darken it. */
  color *= 1.0 - smoothstep(0.03, 0.15, pixel) * 0.1;
  return mix(color, base * 0.2, crack * 0.92);
}
/* Grass: clumps and blades, drier yellow patches, darker lush ones, bare earth showing
 * through here and there, and a few flowers. */
static float3 grass(float3 base, float2 p, float pixel) {
  float fade = 1.0 - smoothstep(0.015, 0.06, pixel);
  float clumps = fbm2(p * 0.9);
  float patch = fbm2(p * 0.16 + 2.0);
  float3 color = base * (0.78 + clumps * 0.44);
  color = mix(color, base * float3(1.3, 1.12, 0.55), smoothstep(0.55, 0.78, patch) * 0.55);
  color = mix(color, base * float3(0.62, 0.78, 0.6), smoothstep(0.42, 0.22, patch) * 0.5);
  float2 r = float2(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8);
  float blades = (noise(r * float2(70.0, 22.0)) - 0.5) + (noise(r * float2(130.0, 40.0) + 3.0) - 0.5) * 0.7;
  color *= 1.0 + blades * 0.38 * fade;
  float bare = smoothstep(0.7, 0.82, fbm2(p * 0.45 + 20.0));
  color = mix(color, float3(0.34, 0.27, 0.17) * (0.8 + fbm2(p * 6.0) * 0.4), bare * 0.75);
  float flower = smoothstep(0.985, 0.995, hash3(floor(p * 28.0) + 3.0).x) * fade * (1.0 - bare);
  float3 bloom = hash3(floor(p * 28.0) + 3.0).y > 0.5 ? float3(0.95, 0.9, 0.4) : float3(0.95, 0.95, 0.95);
  return mix(color, bloom, flower * 0.8);
}
/* Sea ice: clear deeper patches, white pressure ridges along the floes' edges, fine
 * scratches and frost. */
static float3 ice(float3 base, float2 p, float pixel) {
  float3 color = base * (0.86 + fbm2(p * 0.3) * 0.28);
  color = mix(color, base * float3(0.55, 0.76, 0.98), smoothstep(0.5, 0.75, fbm2(p * 0.45 + 4.0)) * 0.55);
  float2 q = p * 0.55 + (float2(fbm2(p * 0.9), fbm(p * 0.9 + 3.3)) - 0.5) * 0.6;
  float3 floe = cells(q);
  float ridge = line_at(floe.y, 0.03, pixel * 0.55);
  color = mix(color, float3(0.93, 0.97, 1.0), ridge * 0.75);
  float fade = 1.0 - smoothstep(0.02, 0.08, pixel);
  float2 r = float2(p.x * 0.9 + p.y * 0.4, p.y * 0.9 - p.x * 0.4);
  float scratch = line_at(abs(noise(r * float2(3.0, 40.0)) - 0.5), 0.02, pixel * 20.0) * 0.25;
  float frost = (noise(p * 35.0) - 0.5) * fade;
  return color * (1.0 + frost * 0.1) + scratch * float3(0.3, 0.35, 0.4);
}
/* Snow: soft drifts lit along their windward sides, blue in their hollows, with wind
 * streaks and glints of sun on crystals. */
static float3 snow(float3 base, float2 p, float pixel, float3 sun) {
  float e = 0.3;
  float h = fbm(p * 0.35);
  float2 slope = float2(fbm((p + float2(e, 0)) * 0.35) - h, fbm((p + float2(0, e)) * 0.35) - h) / e;
  float lit = clamp(1.0 + dot(slope, -sun.xz) * 0.7, 0.85, 1.12);
  float3 color = mix(base * float3(0.84, 0.9, 1.0), base, smoothstep(0.3, 0.65, h)) * lit;
  float streak = sin(dot(p, float2(0.8, 0.6)) * 9.0 + fbm2(p * 0.7) * 8.0);
  color *= 1.0 + streak * 0.03 * (1.0 - smoothstep(0.03, 0.1, pixel));
  float glint = smoothstep(0.996, 1.0, hash3(floor(p * 110.0)).x) * (1.0 - smoothstep(0.006, 0.02, pixel));
  return color + glint * 0.45;
}
/* Gravel: pebbles of many shades packed close, dark between them. */
static float3 gravel(float3 base, float2 p, float pixel) {
  float3 pebble = cells(p * 6.0);
  float3 big = cells(p * 1.7 + 7.0);
  float fade = 1.0 - smoothstep(0.012, 0.05, pixel);
  float3 stone = base * (0.7 + pebble.z * 0.55 * fade + (1.0 - fade) * 0.27);
  stone *= 0.9 + big.z * 0.2;
  stone *= 1.0 + (0.5 - smoothstep(0.0, 0.45, pebble.x)) * 0.25 * fade;
  float gap = (1.0 - smoothstep(0.02, 0.1, pebble.y)) * fade;
  float3 color = mix(stone, base * 0.35, gap * 0.8);
  return color * (0.88 + fbm2(p * 0.4) * 0.24);
}
/* Slate: slabs split along straight fractures, each its own shade, laid in faint layers
 * and mottled. */
static float3 slate(float3 base, float2 p, float pixel) {
  float2 q = float2(p.x * 0.55 + p.y * 0.3, p.y * 0.9 - p.x * 0.2);
  float3 slab = cells(q);
  float layers = sin(dot(p, float2(0.6, 0.8)) * 9.0 + fbm2(p * 0.5) * 5.0);
  float3 color = base * (0.82 + slab.z * 0.3) * (0.92 + layers * 0.05) * (0.86 + fbm2(p * 3.0) * 0.28);
  float crack = line_at(slab.y, 0.025, pixel * 0.7);
  float flake = (noise(p * 25.0) - 0.5) * (1.0 - smoothstep(0.02, 0.08, pixel));
  return color * (1.0 + flake * 0.15) * (1.0 - crack * 0.55);
}
/* Moss and lichen: soft patches of several greens, pale crusts, and rusty spots. */
static float3 moss(float3 base, float2 p, float pixel) {
  float fade = 1.0 - smoothstep(0.015, 0.06, pixel);
  float patch = fbm2(p * 1.1);
  float3 color = mix(base * float3(0.7, 0.8, 0.62), base * float3(1.18, 1.22, 0.85), smoothstep(0.35, 0.7, patch));
  float crust = smoothstep(0.62, 0.7, fbm2(p * 2.4 + 6.0));
  color = mix(color, base * float3(1.5, 1.45, 1.15), crust * 0.5);
  float3 spot = cells(p * 3.0);
  float rust = (1.0 - smoothstep(0.12, 0.2, spot.x)) * step(0.82, spot.z) * fade;
  color = mix(color, float3(0.62, 0.36, 0.14), rust * 0.7);
  float tuft = (noise(p * 45.0) - 0.5) * fade;
  return color * (1.0 + tuft * 0.3);
}
/* Bare rock on mountainsides and pit walls: layered, mottled and cracked. */
static float3 rock(float3 base, float2 p, float level, float pixel) {
  float layers = sin(level * 14.0 + fbm2(p * 0.8) * 4.0);
  float3 block = cells(p * float2(0.9, 1.3));
  float crack = line_at(block.y, 0.03, pixel * 1.1);
  float mottle = 0.8 + fbm2(p * 5.0) * 0.38 + (noise(p * 30.0) - 0.5) * 0.14 * (1.0 - smoothstep(0.05, 0.2, pixel));
  return base * 0.85 * mottle * (0.88 + block.z * 0.2) * (0.92 + layers * 0.08) * (1.0 - crack * 0.5);
}
/* The gentle side of an island: contours of packed scree running across the slope. */
static float3 scree(float3 base, float2 p, float level, float pixel) {
  float contour = 0.5 + 0.5 * sin(level * 70.0 + (fbm2(p * 1.5) - 0.5) * 3.0);
  float grit = (noise(p * 18.0) - 0.5) * (1.0 - smoothstep(0.05, 0.2, pixel));
  float pebbles = smoothstep(0.62, 0.72, fbm2(p * 4.0));
  return base * (0.84 + contour * 0.24 + grit * 0.3) * (1.0 - pebbles * 0.25);
}
/* The land of each planet: what lies low, what lies on the raised ground above it, broken
 * up where they meet, and rock wherever it is steep or high. */
static float3 ground_pixel(int material, float3 base, float2 p, float level, float3 normal, float3 sun) {
  float pixel = max(fwidth(p.x), fwidth(p.y));
  float up = 1.0;
  if (level < 0.5) {
    float edge = 0.32 + (fbm2(p * 2.4) - 0.5) * 0.35;
    up = level > 0.1 ? smoothstep(edge - 0.06, edge + 0.06, level) : 0.0;
  }
  /* Snow lies on the tops; only the steep shows rock there. */
  float steep = smoothstep(0.82, 0.62, normal.y);
  float high = material == 4 ? 0.0 : smoothstep(0.95, 1.2, level);
  float bare = max(steep, high);
  if (bare >= 1.0) return rock(base, p, level, pixel);
  float3 color;
  switch (material) {
    case 1: color = up >= 1.0 ? grass(base, p, pixel) : up <= 0.0 ? sand_pixel(base, p, pixel)
                   : mix(sand_pixel(base, p, pixel), grass(base, p, pixel), up); break;
    case 3: color = up >= 1.0 ? cracked_earth(base, p, pixel) : up <= 0.0 ? sand_pixel(base, p, pixel)
                   : mix(sand_pixel(base, p, pixel), cracked_earth(base, p, pixel), up); break;
    case 2: color = up >= 1.0 ? cracked_earth(base, p, pixel) : up <= 0.0 ? sand_pixel(base, p, pixel)
                   : mix(sand_pixel(base, p, pixel), cracked_earth(base, p, pixel), up); break;
    case 4: color = up >= 1.0 ? snow(base, p, pixel, sun) : up <= 0.0 ? ice(base, p, pixel)
                   : mix(ice(base, p, pixel), snow(base, p, pixel, sun), up); break;
    case 5: color = up >= 1.0 ? slate(base, p, pixel) : up <= 0.0 ? gravel(base, p, pixel)
                   : mix(gravel(base, p, pixel), slate(base, p, pixel), up); break;
    case 6: color = up >= 1.0 ? slate(base, p, pixel) : up <= 0.0 ? moss(base, p, pixel)
                   : mix(moss(base, p, pixel), slate(base, p, pixel), up); break;
    default: return base;
  }
  /* Flat land has an upright normal: only a slope leans a little, and rock takes the steep. */
  float gentle = smoothstep(0.9985, 0.985, normal.y) * (1.0 - smoothstep(0.75, 0.95, level));
  if (gentle > 0.0) color = mix(color, scree(base, p, level, pixel), gentle);
  return bare > 0.0 ? mix(color, rock(base, p, level, pixel), bare) : color;
}
/* The surface's height at a point, in small waves running several ways. */
static float waves(float2 p, float t) {
  return fbm(p * 0.55 + float2(t * 0.09, t * 0.05)) * 1.0
       + fbm(p * 1.6 + float2(-t * 0.17, t * 0.12)) * 0.42
       + fbm(p * 4.5 + float2(t * 0.28, -t * 0.34)) * 0.14;
}
static float3 sky_in(float3 ray, float3 sun) {
  float3 sky = mix(float3(0.74, 0.84, 0.92), float3(0.26, 0.46, 0.74), pow(max(ray.y, 0.0), 0.55));
  float toward = max(dot(ray, sun), 0.0);
  return sky + float3(1.0, 0.92, 0.75) * pow(toward, 24.0) * 0.28;
}
/* The sea: what is under it bent by the waves and dimmed by how deep it is, and over that
 * the mirror image of the world and the sky, more so the flatter it is looked across. */
static float3 water_pixel(float3 beach, float2 p, float depth, float in_sun, float2 uv,
                          constant Sky &sky, texture2d<float> mirror, sampler smooth) {
  float t = sky.time;
  float e = 0.05;
  float h = waves(p, t);
  float2 slope = float2(waves(p + float2(e, 0), t) - h, waves(p + float2(0, e), t) - h) / e;
  float3 normal = normalize(float3(-slope.x * 0.22, 1.0, -slope.y * 0.22));
  float3 to_eye = normalize(sky.camera / TILE_DIAGONAL - float3(p.x, 0.0, p.y));
  float facing = max(dot(normal, to_eye), 0.0);
  float fresnel = 0.05 + 0.95 * pow(1.0 - facing, 4.0);
  /* Refraction: the bottom shows displaced along the slope, the further the deeper. */
  float2 bent = p + normal.xz * (0.9 + depth * 1.4) - to_eye.xz * depth * 0.28;
  float bed = fbm(bent * 1.1) * 0.5 + 0.75 + (noise(bent * 16.0) - 0.5) * 0.08;
  float c1 = abs(fbm(bent * 1.5 + float2(t * 0.16, t * 0.09)) - 0.5);
  float c2 = abs(fbm(bent * 1.9 + float2(-t * 0.12, t * 0.15) + 5.0) - 0.5);
  float caustic = pow(max(1.0 - (c1 + c2) * 7.0, 0.0), 3.0);
  float shallow = exp(-depth * 0.9);
  float3 bottom = beach * bed + float3(0.9, 0.95, 0.8) * caustic * 0.55 * shallow;
  float3 passes = exp(-float3(1.5, 0.42, 0.22) * (depth * 1.3 + 0.1));
  float3 deep = float3(0.015, 0.11, 0.2) + float3(0.0, 0.07, 0.09) * (1.0 - facing);
  float3 below = bottom * passes + deep * (1.0 - passes);
  /* Reflection: the mirror image, wobbled by the waves, with the sky wherever it is empty. */
  float3 ray = reflect(-to_eye, normal);
  float2 wobble = normal.xz * float2(0.018, 0.045);
  float2 blur = float2(0.0016, 0.003);
  float4 image = (mirror.sample(smooth, uv + wobble) * 2.0
    + mirror.sample(smooth, uv + wobble + blur)
    + mirror.sample(smooth, uv + wobble - blur)
    + mirror.sample(smooth, uv + wobble + blur * float2(-1, 1))
    + mirror.sample(smooth, uv + wobble + blur * float2(1, -1))) / 6.0;
  float3 above = image.rgb + sky_in(ray, sky.sun) * (1.0 - image.a);
  /* A mirror image over water that shows it: never less than a hint of it. */
  float reflects = max(fresnel, image.a * 0.55);
  float3 color = mix(below, above, reflects) * mix(0.62, 1.0, in_sun);
  /* The sun's glitter, and foam along the shore. */
  float3 half_way = normalize(sky.sun + to_eye);
  float sharp = pow(max(dot(normal, half_way), 0.0), 900.0);
  color += float3(1.0, 0.95, 0.82) * sharp * 0.9 * (1.0 - image.a) * in_sun;
  float surf = fbm(p * 3.2 + float2(t * 0.2, -t * 0.13));
  float line = 0.5 + 0.5 * sin(depth * 26.0 - t * 1.4 + surf * 7.0);
  float foam = smoothstep(0.26, 0.0, depth) * smoothstep(0.32, 0.68, surf) * (0.45 + 0.55 * line);
  return mix(color, float3(0.95, 0.97, 0.98), foam * 0.85);
}
/* Lava: plates of black crust drifting on what burns underneath, showing through their cracks. */
static float3 lava_pixel(float2 p, float depth, float t) {
  float2 drift = float2(fbm(p * 0.18 + t * 0.015), fbm(p * 0.18 + 7.0 - t * 0.012)) * 2.2;
  float2 q = p + drift + float2(t * 0.06, t * 0.035);
  float plates = fbm(q * 0.55);
  float crack = abs(fbm(q * 1.3 + 3.0) - 0.5);
  float pulse = 0.12 * sin(t * 0.7 + fbm(p * 0.3) * 9.0);
  float heat = smoothstep(0.035, 0.0, crack) * 0.85 + smoothstep(0.42, 0.26, plates) * 0.75 + pulse * 0.5;
  /* It cools and crusts over where it meets the land. */
  heat *= 0.55 + 0.45 * smoothstep(0.0, 0.3, depth);
  float3 crust = float3(0.035, 0.02, 0.018) * (0.7 + fbm(q * 7.0) * 0.8);
  float3 color = mix(crust, float3(0.6, 0.06, 0.01), smoothstep(0.12, 0.5, heat));
  color = mix(color, float3(1.0, 0.36, 0.04), smoothstep(0.5, 0.85, heat));
  return mix(color, float3(1.0, 0.86, 0.38), smoothstep(0.85, 1.2, heat));
}
static float sun_on(float3 world, float3 normal, constant Sky &sky, depth2d<float> map, sampler compare) {
  float4 seen = sky.sun_view * float4(world + normal * 1.81, 1.0);
  float2 uv = float2(seen.x * 0.5 + 0.5, 0.5 - seen.y * 0.5);
  if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0) return 1.0;
  float z = seen.z - 0.0004; float texel = 1.0 / 4096.0; float sum = 0.0;
  for (int i = -1; i <= 1; i++) for (int j = -1; j <= 1; j++)
    sum += map.sample_compare(compare, uv + float2(i, j) * texel * 1.5, z);
  return sum / 9.0;
}
/* What the lights burning on the map give a point: searchlights, fires, explosions. */
static float3 lights_on(float3 world, float3 normal, constant Sky &sky) {
  float3 light = float3(0.0);
  for (int i = 0; i < sky.light_count; i++) {
    float3 to = float3(sky.lights[i].place) - world;
    float reach = length(to) / sky.lights[i].radius;
    float fall = max(1.0 - reach * reach, 0.0);
    float side = max(dot(normal, normalize(to)) * 0.75 + 0.25, 0.0);
    light += float3(sky.lights[i].color) * fall * fall * side;
  }
  return light;
}
static float3 sun_light_on(float3 color, float3 normal, float in_sun, constant Sky &sky) {
  return color * (sky.air + sky.sunlight * max(dot(normal, sky.sun), 0.0) * in_sun);
}
static float3 light_on(float3 color, float3 world, float3 normal, float in_sun, constant Sky &sky) {
  return sun_light_on(color, normal, in_sun, sky) + color * lights_on(world, normal, sky);
}
/* How a machine shines: paint with a soft wide sheen, bare metal with a sharp highlight
 * from the sun and the sky and ground seen in it, stronger at a glancing angle. */
static float3 shine_on(float3 lit, float3 color, float3 world, float3 normal, float in_sun,
                       float shine, constant Sky &sky) {
  float metal = smoothstep(0.5, 0.9, shine);
  float3 to_eye = normalize(sky.camera - world);
  float3 halfway = normalize(to_eye + normalize(sky.sun));
  float power = mix(12.0, 70.0, metal);
  float spec = pow(max(dot(normal, halfway), 0.0), power) * in_sun * shine * mix(0.3, 1.4, metal);
  float3 bounce = reflect(-to_eye, normal);
  float3 seen = mix(float3(0.2, 0.19, 0.17), float3(0.62, 0.68, 0.78), bounce.y * 0.5 + 0.5);
  float glance = pow(1.0 - max(dot(normal, to_eye), 0.0), 3.0);
  float3 mirrored = color * seen * 1.1 + seen * glance * 0.35;
  return mix(lit, lit * 0.6 + mirrored * 0.7, metal * 0.55) + float3(1.0, 0.96, 0.88) * spec;
}
/* How much the fog of war lets through where a corner's distances into what is seen now and
 * what was ever seen have come to: all of it inside the first, dimmed inside the second, none
 * outside both, each edge a little soft and as round as the sight it follows. */
constant float EXPLORED_SHADE = 0.45;
float fogged(float2 fog) {
  float now = smoothstep(-0.12, 0.12, fog.x), ever = smoothstep(-0.12, 0.12, fog.y);
  return mix(ever * EXPLORED_SHADE, 1.0, now);
}
static float4 world_pixel(WorldOut in, constant Sky &sky, texture2d<float> mirror, depth2d<float> map,
                          sampler smooth, sampler compare, texture2d_array<float> pictures,
                          sampler tiled, texture2d<float> wash) {
  /* What lies under the sea's surface shows nothing in the mirror. */
  if (sky.mirrored != 0 && in.world.y < sky.sea) discard_fragment();
  in.seen *= fogged(in.fog);
  float3 normal = normalize(in.normal);
  float in_sun = sun_on(in.world, normal, sky, map, compare);
  /* The ground's patterns and how high and deep it lies are laid out in tile diagonals. */
  float2 p = in.world.xz / TILE_DIAGONAL; float level = in.level / TILE_DIAGONAL;
  float3 color = in.color;
  /* A painted object: its picture's color, the house color over its house parts, and no
   * surface where the picture has a hole. */
  if (in.picture.z >= 0.0) {
    float4 texel = pictures.sample(tiled, in.picture.xy, uint(in.picture.z + 0.5));
    /* A decal, drawn as material 9, unlit, shows as much of its picture as its level says,
     * tinted by its color; one whose level is below 0, a light's glow, adds its picture to
     * what is behind it, and one at -2, an effect's part added whole, all of its color
     * whatever its alpha; one above 1, a model's part seen through, shows its level less 1
     * and is lit as models are. */
    if (sky.material == 9) {
      bool part = in.level > 1.0;
      float cover = in.level < -1.5 ? 1.0 : texel.a * (part ? in.level - 1.0 : abs(in.level));
      if (cover <= 0.0) discard_fragment();
      float3 shown = (part ? light_on(texel.rgb, in.world, normal, in_sun, sky) : texel.rgb) * color;
      return float4(shown * in.seen * cover, in.level < 0.0 ? 0.0 : cover);
    }
    if (texel.a < 0.25) discard_fragment();
    color = texel.rgb + saturate((1.0 - texel.a) * 2.0) * in.team;
  }
  /* Black stains of what is damaged, spreading the worse it is, with soot around them. */
  float clean = 1.0;
  if (in.stain.z > 0.0) {
    float blot = fbm(in.stain.xy * 3.4);
    float edge = 0.7 - in.stain.z * 0.24;
    clean = mix(1.0, 0.72, smoothstep(edge - 0.1, edge, blot));
    clean *= mix(1.0, 0.1, smoothstep(edge, edge + 0.05, blot));
    color *= clean;
  }
  /* An invisible unit, as its own side sees it: each pixel grey, blue or pink, changing fast. */
  if (in.stain.z < 0.0) {
    float frame = fmod(floor(sky.time * 24.0), 509.0);
    float pick = hash3(floor(in.pos.xy) + frame * float2(5.0, 11.0)).x;
    float3 shimmer = pick < 0.34 ? float3(0.62, 0.62, 0.64)
                   : pick < 0.67 ? float3(0.3, 0.5, 1.0) : float3(1.0, 0.45, 0.75);
    return float4(shimmer * in.seen, 1.0);
  }
  if (sky.material == 1 && in.level < 0.0) {
    color = water_pixel(color, p, -level, in_sun, in.pos.xy / sky.size, sky, mirror, smooth);
    return float4(color * in.seen, 1.0);
  }
  if (sky.material == 3 && in.level < 0.0) {
    return float4(lava_pixel(p, -level, sky.time) * in.seen, 1.0);
  }
  if (sky.material >= 1 && sky.material <= 6) color = ground_pixel(sky.material, color, p, level, normal, sky.sun);
  /* Land still wet from the sea, darker just above it. */
  if (sky.material == 1) color *= mix(0.62, 1.0, smoothstep(0.0, 0.12, level));
  float3 lit = light_on(color, in.world, normal, in_sun, sky);
  /* The ground's color as much its wash's as the wash's alpha says, the wash being the
   * colors of the map's sand and rock with no light in them; and then lit as all the ground
   * is, by the map's light, blue on a map lit blue, and by what burns on it. */
  if (sky.material == 0 && sky.wash.x > 0.0) {
    float4 over = wash.sample(smooth, in.world.xz / sky.wash);
    lit = light_on(mix(color, over.rgb, over.a), in.world, normal, in_sun, sky);
  }
  /* Objects, drawn as material 8, say how much they shine in their level; soot takes it away. */
  if (sky.material == 8 && in.level > 0.0)
    lit = shine_on(lit, color, in.world, normal, in_sun, in.level * clean, sky);
  /* Land beside lava glows from below: its shore and its bed, not the low land above. */
  if (sky.material == 3) {
    float near = smoothstep(0.6, 0.0, in.world.y / TILE_DIAGONAL);
    lit += float3(1.0, 0.3, 0.05) * near * near * (0.55 + 0.1 * sin(sky.time * 1.3 + p.x));
  }
  return float4(lit * in.seen, 1.0);
}
/* A pixel of the world, its color multiplied by the sky's tint: the picture-in-picture's green,
 * and nothing in the main view. */
fragment float4 fs_world(WorldOut in [[stage_in]], constant Sky &sky [[buffer(0)]],
                         texture2d<float> mirror [[texture(0)]], depth2d<float> map [[texture(1)]],
                         sampler smooth [[sampler(0)]], sampler compare [[sampler(1)]],
                         texture2d_array<float> pictures [[texture(2)]], sampler tiled [[sampler(2)]],
                         texture2d<float> wash [[texture(3)]]) {
  float4 pixel = world_pixel(in, sky, mirror, map, smooth, compare, pictures, tiled, wash);
  return float4(pixel.rgb * float3(sky.tint[0], sky.tint[1], sky.tint[2]), pixel.a);
}
