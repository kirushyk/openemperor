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
struct WorldIn { packed_float3 pos; packed_float3 normal; packed_float3 color; float seen; float level;
                 packed_float3 picture; packed_float3 team; packed_float2 fog; };
struct WorldOut { float4 pos [[position]]; float3 world; float3 normal; float3 color; float seen; float level;
                  float3 picture; float3 team; float2 fog; };
struct PointLight { packed_float3 place; float radius; packed_float3 color; float blast; };
struct Sky { float4x4 view; float4x4 sun_view; float2 size; float time; int material;
             float3 camera; float3 sun; float3 air; float3 sunlight; int mirrored; int light_count;
             float2 wash; float sea; float tint[3]; PointLight lights[16]; };
vertex WorldOut vs_world(uint id [[vertex_id]], const device WorldIn *v [[buffer(0)]],
                         constant Sky &sky [[buffer(1)]]) {
  WorldOut o; o.world = float3(v[id].pos); o.pos = sky.view * float4(o.world, 1.0);
  o.normal = float3(v[id].normal); o.color = float3(v[id].color);
  o.seen = v[id].seen; o.level = v[id].level;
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
  float3 light = float3(0.0), blasts = float3(0.0);
  for (int i = 0; i < sky.light_count; i++) {
    float3 to = float3(sky.lights[i].place) - world;
    float away = length(to), radius = sky.lights[i].radius;
    if (sky.lights[i].blast > 0.0) {
      /* An explosion's falls off as GAME.EXE has it (0x4acbc0): to a 33rd where it ends. */
      float squared = (33.3333 - 0.001 * radius) / (radius * radius);
      float strength = away < radius ? 1.0 / (0.00001 + 0.001 * away + squared * away * away) : 0.0;
      blasts += float3(sky.lights[i].color) * strength * max(dot(normal, to / away), 0.0);
      continue;
    }
    float reach = away / radius;
    float fall = max(1.0 - reach * reach, 0.0);
    float side = max(dot(normal, normalize(to)) * 0.75 + 0.25, 0.0);
    light += float3(sky.lights[i].color) * fall * fall * side;
  }
  /* However many there are, they light it no brighter than it is, as Direct3D has them. */
  return light + min(blasts, 1.0);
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
  /* The sea's waves are laid out in tile diagonals. */
  float2 p = in.world.xz / TILE_DIAGONAL;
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
  if (sky.material == 1 && in.level < 0.0) {
    color = water_pixel(color, p, -in.level / TILE_DIAGONAL, in_sun, in.pos.xy / sky.size, sky, mirror, smooth);
    return float4(color * in.seen, 1.0);
  }
  /* An object whose level is below 0, a projector's replica, shows at its own brightness. */
  if (sky.material == 8 && in.level < 0.0) return float4(color * in.seen, 1.0);
  float3 lit = light_on(color, in.world, normal, in_sun, sky);
  /* The ground's color as much its wash's as the wash's alpha says, the wash being the
   * colors of the map's sand and rock with no light in them; and then lit as all the ground
   * is, by the map's light, blue on a map lit blue, and by what burns on it. */
  if (sky.material == 0 && sky.wash.x > 0.0) {
    float4 over = wash.sample(smooth, in.world.xz / sky.wash);
    lit = light_on(mix(color, over.rgb, over.a), in.world, normal, in_sun, sky);
  }
  /* Objects, drawn as material 8, say how much they shine in their level. */
  if (sky.material == 8 && in.level > 0.0)
    lit = shine_on(lit, color, in.world, normal, in_sun, in.level, sky);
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
