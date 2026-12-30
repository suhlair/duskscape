// Rain on the glass (nrain.rs): drops land, sit, and now and then one runs down and leaves a wet trail; the background shows bent through each.
cbuffer C : register(b0) {
  float2 screen; float2 at;       // the whole screen in pixels; where this window's piece starts on it (the taskbar's is lower down: a drop must be whole across both)
  float2 size; float time; float amount; // this piece in pixels; seconds, 0..14400; how hard it rains, 0 (dry) .. 1, changing slowly with the music
  float k; float lane0; float2 many; // how big things are drawn: 1 on a 1080p screen, 1.33 on 1440p; the first lane in the list below; how many columns and rows the list has
  float4 grid[4];                 // for each of the four sizes of drop: its first square in the list (x, y), and the row and column it starts on
};
Texture2D back : register(t0); SamplerState smp : register(s0); // the background as drawn so far, exactly this piece
Texture2D list : register(t1); SamplerState sl : register(s1);  // every drop there may be here, worked out once (`table`, below) and not again for each pixel near it
float3 h3(float2 p) { float3 q = frac(p.xyx * float3(.1031, .1030, .0973)); q += dot(q, q.yxz + 33.33); return frac((q.xxy + q.yzz) * q.zyx); }
static float2 uvs;                                          // one pixel, in the texture's own measure
float3 seen(float2 q) { float2 a = clamp(q * k - at, .5, size - .5); return back.SampleLevel(smp, a * uvs, 0).rgb; }
static const float W = 160, LAP = 45;   // running drops: one lane each this wide, a new one every LAP seconds (all periods divide 14400, so the clock starting over shows nothing)
struct Run { float3 h; float u, n, top; };                 // one lane now: its dice, seconds into its lap, a number of its own, where its drop starts
Run lane(float x) {
  Run l; float c = floor(x / W), t = time + h3(float2(c, 7)).x * LAP, g = floor(t / LAP);
  l.u = t - g * LAP - 3; l.n = c + 41 * fmod(g, 320); l.h = h3(float2(l.n, 3)); l.top = h3(float2(l.n, 5)).x * 620 - 120; return l;
}
float path(Run l, float x, float y) {                      // the wobbly way down
  return (floor(x / W) + .5) * W + (l.h.x - .5) * 74 + 11 * sin(y * .017 + l.h.y * 6.3 + 1.5 * sin(y * .011 + l.h.z * 6.3)) + 3 * sin(y * .061 + l.h.z * 40);
}
float3 stop_at(Run l, float i) { float3 h = h3(float2(i + 11, l.n)); return i < .5 ? float3(0, 0, .3) : float3((i + .7 * h.x) * 130, (i + .6 * h.y) * 1.5, h.z * .6); } // where it rests, from when, for how much of the time
float since(Run l, float y) {                              // seconds since the drop passed here (below 0: not yet)
  y -= l.top; if (y < 0) return -1;
  float i = floor(y / 130); float3 a = stop_at(l, i); if (y < a.x) { i -= 1; a = stop_at(l, i); }
  float3 b = stop_at(l, i + 1); float s = .5 - sin(asin(1 - 2 * saturate((y - a.x) / (b.x - a.x))) / 3); // (smoothstep backwards)
  return l.u - lerp(lerp(a.y, b.y, a.z), b.y, s);
}
float2 head(Run l) {                                       // where the drop is now, and how fast
  float i = floor(max(l.u, 0) / 1.5); float3 a = stop_at(l, i); if (l.u < a.y) { i -= 1; a = stop_at(l, max(i, 0)); }
  float3 b = stop_at(l, i + 1); float s = saturate((max(l.u, 0) - lerp(a.y, b.y, a.z)) / ((b.y - a.y) * (1 - a.z)));
  return float2(l.top + lerp(a.x, b.x, s * s * (3 - 2 * s)), 4 * s * (1 - s));
}
struct Drop { float deep; float2 n, mid; float r; };       // how far inside its edge we are, the slope there (-1..1), its middle, its size
void put(inout Drop b, float2 f, float2 mid, float r, float3 h) { // an uneven round drop, a little heavier at the bottom
  float l = length(f) + .001; float2 e = f / l;
  float R = r * (1 + .13 * (e.x * e.x - e.y * e.y) * (h.x * 2 - 1.3) + .16 * e.x * e.y * (h.y * 2 - 1) + .07 * e.y + .09 * e.x * (4 * e.x * e.x - 3) * (h.z * 2 - 1)), deep = R - l;
  if (deep > b.deep) { b.deep = deep; b.n = f / max(R, .01); b.mid = mid; b.r = r; }
}
// the drops that sit: four sizes, each strewn over its own tilted squares so no pattern shows
static const float4 kind[4] = { float4(118, 7, 17, 40), float4(52, 2.8, 9, 30), float4(27, 1.3, 3.4, 24), float4(14, .6, 1.5, 20) }; // square, smallest, biggest, seconds it stays
static const float2 tilt[4] = { float2(.940, .342), float2(.819, -.574), float2(.530, .848), float2(.970, -.242) }; // (nrain.rs has both too: TILT)
float full(Run l) { return lerp(9.5, 14, l.h.y) * smoothstep(l.h.z * .6, l.h.z * .6 + .25, amount); } // how big a lane's running drop is
// The list, a pixel for each square: the middle of its drop, its size, how much of that a running drop left (1: all). The last three rows have the lanes: their dice and how big their drops are; the rest of `Run`; where their drops are (`head`)
float4 table(float4 on_card : SV_Position, float4 scene : SCENE_POSITION) : SV_Target {
  float2 n = floor(scene.xy); if (n.y >= many.y - 3) { Run l = lane((lane0 + n.x + .5) * W); return n.y >= many.y - 1 ? float4(head(l), 0, 0) : n.y >= many.y - 2 ? float4(l.u, l.n, l.top, 0) : float4(l.h, full(l)); }
  float4 it = 0; int which = n.y < grid[2].z ? 3 : n.x < grid[1].w ? 2 : n.y < grid[0].z ? 1 : 0;
  [unroll] for (int i = 0; i < 4; i++) [branch] if (i == which) { // (each size with its numbers written in, not looked up: the dice fall as the numbers are rounded)
  float4 K = kind[i]; float2 T = tilt[i], at_ = grid[i].xy + n - grid[i].wz, id = at_ + 90 * i + 40;
  float t = time + h3(id).y * K.w, g = floor(t / K.w), s = t - g * K.w; g = fmod(g, 14400 / K.w);
  float3 h = h3(id + g * float2(3, 7)), o = h3(id.yx + g * float2(5, 2) + 300);
  float2 c = (id - 90 * i - 40 + .5) * K.x + (h.xy * 2 - 1) * (K.x * .5 - K.z * 1.5); c = c.x * T + c.y * float2(-T.y, T.x);
  float r = lerp(K.y, K.z, h.z * h.z * h.z);
  float few = saturate(o.z * .8 + .22 + .3 * sin(c.x * .013 + 2 * sin(c.y * .007)) * sin(c.y * .017 + 1.7 * sin(c.x * .009))); // some patches of glass hold more water
  r *= smoothstep(few, few + .2, amount * 1.2);
  r *= smoothstep(0, .09, s) * (1 + .35 * exp(-s * 8)) * smoothstep(0, K.w * .3, K.w - s);   // lands, settles, dries
  Run w = lane(c.x); float gone = since(w, c.y), on = smoothstep(w.h.z * .6, w.h.z * .6 + .25, amount), left = 1;
  if (abs(c.x - path(w, c.x, c.y)) < 9 + r) left = 1 - on * smoothstep(-.03, .08, gone) * (1 - smoothstep(9, 18, gone)); // wiped by a running drop, slowly comes back
  it = float4(c, r, left); }
  return it;
}
float4 ps(float4 on_card : SV_Position, float4 scene : SCENE_POSITION, float4 uv : TEXCOORD0, float4 uv1 : TEXCOORD1) : SV_Target {
  float2 px = scene.xy, p = (px + at) / k;                 // p: the place on the screen, in 1080p pixels
  Drop b = (Drop)0; b.deep = -.6 / k;
  // the drops that sit
  [unroll] for (int i = 0; i < 4; i++) {
    float4 K = kind[i]; float2 T = tilt[i], at_ = floor(float2(dot(p, T), dot(p, float2(-T.y, T.x))) / K.x);
    float4 one = list.SampleLevel(sl, uv1.xy + (at_ - grid[i].xy + grid[i].wz + .5 - scene.xy) * uv1.zw, 0); float2 f = p - one.xy; float r = one.z;
    [branch] if (dot(f, f) <= r * r * 1.8 + .5) {          // (too far from this square's drop, as most of the screen)
    float2 id = at_ + 90 * i + 40; float g = fmod(floor((time + h3(id).y * K.w) / K.w), 14400 / K.w);
    put(b, f, one.xy, r * one.w, h3(id.yx + g * float2(5, 2) + 300)); }
  }
  // the running drop of this lane, the film right behind it and the beads the film breaks into
  float2 row_ = uv1.xy + (float2(floor(p.x / W) - lane0, many.y - 3) + .5 - scene.xy) * uv1.zw; float4 its = list.SampleLevel(sl, row_, 0); float R = its.w;
  [branch] if (R > .1 && abs(p.x - (floor(p.x / W) + .5) * W - (its.x - .5) * 74) < 34.5) { // (it wobbles 14 at most either way: further off none of the rest is worked out)
  float3 more = list.SampleLevel(sl, row_ + float2(0, uv1.w), 0).xyz; Run l; l.h = its.xyz; l.u = more.x; l.n = more.y; l.top = more.z; float x = p.x - path(l, p.x, p.y);
  [branch] if (abs(x) < 20) {
    float2 y = list.SampleLevel(sl, row_ + float2(0, 2 * uv1.w), 0).xy; float dy = p.y - y.x, up = saturate(-dy / (R * 2.6)), r = R * smoothstep(-3, -.5, l.u);
    float2 n = float2(x / (r * (1 - .62 * up) + .01), dy / (r * (dy < 0 ? 1.5 + .9 * y.y : 1.05) + .01)); float deep = (1 - length(n)) * r;
    if (deep > b.deep) { b.deep = deep; b.n = n; b.mid = float2(p.x - x, y.x); b.r = r; }
    [branch] if (abs(x) < R * .5 + 1.3) {                  // (the film is never wider than half the drop)
    float ago = since(l, p.y), a = p.y * .13 + 2.7 * sin(p.y * .029 + l.h.x * 9) + l.h.z * 20;
    float wet = ago < 0 ? 0 : saturate(.42 + .5 * sin(a) * saturate(ago * .7) - ago * .17), half_w = R * .5 * pow(wet, .4); deep = half_w - abs(x); // (the root rounds the ends)
    if (deep > b.deep && half_w > .3) { b.deep = deep; b.n = float2(x / half_w, -.7 * cos(a) * saturate(ago * .7)); b.mid = float2(p.x - x, p.y); b.r = half_w; } }
    float row = floor(p.y / 18); float3 h = h3(float2(row, l.n + 9)); float by = (row + .3 + .4 * h.x) * 18, big = step(frac(h.x * 7), .7) * (1 + 4 * h.z * h.z * h.z) * R * .1;
    float2 c = float2(path(l, p.x, by) + (h.y - .5) * 9, by);
    [branch] if (length(p - c) < big * 1.4 + 1.3) { float ago = since(l, by); put(b, p - c, c, big * smoothstep(.1, .5, ago) * (1 - smoothstep(3, 8 + 9 * h.y, ago)), h); }
  } }
  float see = saturate(b.deep * k + .5); if (see <= 0 || b.r < .05) return 0; // nothing here: the background stays as it is
  // the light round this drop: look far out in nine directions; each bright place lights the rim across from it in its own colour
  uvs = uv.zw; float3 rim = 0, glow = 0; float2 to = 0; float d = saturate(length(b.n)), sum = .004;
  static const float2 far[9] = { float2(-60, -120), float2(150, -90), float2(-190, 40), float2(80, 170), float2(330, -260), float2(-300, -330), float2(480, 130), float2(-520, 90), float2(-60, 420) };
  [unroll] for (int j = 0; j < 9; j++) {
    float3 c = seen(b.mid + far[j]); float w = dot(c, float3(.35, .45, .2)); float2 way = normalize(far[j]); w *= w * (.65 - .35 * way.y); float s = saturate(-dot(b.n, way));
    glow += c * w; to += way * w; sum += w; rim += c * w * s * s;
  }
  float3 hue = glow / sum; float top = max(hue.r, max(hue.g, hue.b)), lift = (.45 + .55 * top) / max(top, .06); // dim surroundings still give a sparkle
  to = to / sum + float2(0, -.45); to /= max(length(to), .3);
  float2 v = b.mid - b.n * (40 + 210 * d * d + 6 * b.r), o1 = float2(7, 3), o2 = float2(-3, 7);
  float3 col = (seen(v + o1) + seen(v - o1) + seen(v + o2) + seen(v - o2)) / 4; // the lens: the background upside down, squeezed most at the rim (four reads, or fine detail turns to grit)
  col *= 1.15 - .95 * smoothstep(.4, 1, d) * saturate(.6 + dot(b.n, to)); // dark at the rim facing the light
  col += rim / sum * lift * 1.6 * smoothstep(1.05, .85, d) * (.45 + .55 * saturate(.5 + b.n.y));
  float2 g = (b.n - to * .52) * float2(1, 1.25); col += (hue * lift * .8 + .25 * top) * smoothstep(.27, .1, length(g)) * saturate(b.r * .35); // the glint
  return float4(saturate(col) * see, see);                  // (colour times see-through, as Direct2D wants)
}
