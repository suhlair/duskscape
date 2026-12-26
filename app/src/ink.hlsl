// The moving ink (nink.rs), a background of its own: drops of ink pulled into threads by water, or pools of ink with bubbles.
cbuffer C : register(b0) {                // (the same fields as rings.hlsl's: both are sent the same way)
  float2 size; float time; float fade;    // picture size in pixels; seconds; 0..1, how much of the ink shows
  float beat; float kind; float lines; float glow; // kind: 3 in water, 4 bubbles; the others: not used here
  float2 mid_; float round_; float long_;
  float4 main_, second, none;             // the main ink and the second one
  float4 bars[10];
};
float h1(float2 p) { p = frac(p * float2(123.34, 456.21)); p += dot(p, p + 45.32); return frac(p.x * p.y); }
float2 h2(float2 p) { return float2(h1(p), h1(p + 37.7)); }
float noise(float2 p) { float2 i = floor(p), f = frac(p); f = f * f * f * (f * (f * 6 - 15) + 10); return lerp(lerp(h1(i), h1(i + float2(1, 0)), f.x), lerp(h1(i + float2(0, 1)), h1(i + float2(1, 1)), f.x), f.y); }
float cloud(float2 p) { float a = .5, s = 0; for (int i = 0; i < 4; i++) { s += a * noise(p); p = float2(1.6 * p.x - 1.2 * p.y, 1.2 * p.x + 1.6 * p.y) + 3.1; a *= .5; } return s; }

// ---- in water ----
// the water: slow swirls that never squeeze or spread the ink, only fold it (each a wave moving along its own crests)
float2 swirl(float2 p, float t) {
  float3 a = cos(float3(p.x * 1.7 + p.y * 1.1 + t * .13, p.x * -1.2 + p.y * 2.1 - t * .11 + 1.7, p.x * 2.9 - p.y * .8 + t * .17 + 4)) * float3(.62, .50, .34);
  float3 b = cos(float3(p.x * 1.4 + p.y * 3.6 + t * .15 + 2.2, p.x * 5.1 + p.y * 2.6 - t * .21, p.x * -4.3 + p.y * 5.6 + t * .24 + .8)) * float3(.26, .13, .075);
  return .074 * float2(dot(a, float3(1.1, 2.1, -.8)) + dot(b, float3(3.6, 2.6, 5.6)), dot(a, float3(-1.7, 1.2, -2.9)) + dot(b, float3(-1.4, -5.1, 4.3)));
}
static const float GAP = 5; // seconds between two drops
// drop number n, at the place this ink had when the drop fell: streaks inside it, which the water has pulled into marbling since
float4 fallen(float2 q, float n, float age, float wide) {
  float2 h = h2(float2(n, 3.1)), d = q - float2((frac(n * .618 + .13) * 2 - 1) * wide * .88, (h.y * 2 - 1) * .72);
  float rad = .20 + .15 * h.x; d += .05 * float2(sin(d.y * 17 + n), sin(d.x * 15 + n * 2));
  float r = length(d) / rad, w = fwidth(r) + 1e-4, b = r * 2.3 + 1.5 * noise(d * 6 + n * 7) + .6 * d.x / rad, bw = fwidth(b);
  float in_ = smoothstep(w, -w, r - 1), streak = abs(frac(b) - .5) * 2;
  streak = lerp(smoothstep(.66 - bw * 2, .76 + bw * 2, streak), .28, saturate(bw * 1.3 - .15)); // (thinner than a pixel: their average, or they would sparkle)
  float edge = smoothstep(w * 3 + .05, w * .5, abs(r - 1 + w)); bool gold = frac(n * .382 + .2) > .62;
  float3 lo = gold ? second.rgb * float3(.50, .52, .55) : main_.rgb * .38, hi = gold ? second.rgb * float3(.90, .92, 1.05) : main_.rgb * .92;
  float life = smoothstep(0, 5, age) * smoothstep(35, 23, age);
  return float4(lerp(lo * (.75 + .6 * noise(d * 5 + n)), hi, max(streak * .85, edge * .7)), in_ * life * saturate(1.35 - w * .55));
}
// each point is followed back through the water to where it was when each of the last seven drops fell
float3 water(float2 p, float wide) {
  float n = floor(time / GAP), part = time - n * GAP, t = time, age = 0; float2 q = p; float4 sum = 0;
  [unroll] for (int i = 0; i < 7; i++) {
    float span = i == 0 ? part : GAP, dt = span / 4;
    [unroll] for (int j = 0; j < 4; j++) { float2 k = swirl(q, t); q -= dt * swirl(q - .5 * dt * k, t - .5 * dt); t -= dt; }
    age += span; float4 s = fallen(q, n - i, age, wide);
    sum.rgb += (1 - sum.a) * s.a * s.rgb; sum.a += (1 - sum.a) * s.a;
  }
  sum *= fade; return (.046 + .012 * cloud(p * 1.3 + time * .02)) * (1 - sum.a) + sum.rgb;
}

// ---- bubbles ----
// how far a point is from the nearest crack of dried ink
float crack(float2 x) {
  float2 n = floor(x), f = frac(x), near = 0; float least = 8, e = 8; int i, j;
  [unroll] for (j = -1; j <= 1; j++) [unroll] for (i = -1; i <= 1; i++) { float2 g = float2(i, j), r = g + h2(n + g) - f; float d = dot(r, r); if (d < least) { least = d; near = r; } }
  [unroll] for (j = -1; j <= 1; j++) [unroll] for (i = -1; i <= 1; i++) { float2 g = float2(i, j), r = g + h2(n + g) - f, o = r - near; if (dot(o, o) > 1e-5) e = min(e, dot(.5 * (near + r), normalize(o))); }
  return e;
}
// the ink's height: a pool is wherever it is over a level
float pool(float2 p, float k) {
  float s = time * .028; float2 q = p * .47 + float2(k * 7.3 + s * .5, k * 3.1);
  q += .55 * float2(cloud(q * 1.1 + float2(s, k)), cloud(q * 1.1 + float2(4.2, -s + k))) - .27;
  return cloud(q * 1.25 + float2(0, s * .6)) + .020 * (noise(p * 7 + k * 9 + s) - .5) + .006 * noise(p * 19 + k);
}
// the nearest bubble's edge (x: how far off, less than 0 inside), its own chance number (y) and size (z)
float3 bubble(float2 p, float many, float few, float seed) {
  float2 x = p * many + seed + float2(time * .012, -time * .008); x += .16 * float2(sin(x.y * 2.3 + time * .09), sin(x.x * 2.1 - time * .08));
  float2 n = floor(x), f = frac(x); float3 o = float3(9, 0, 0);
  [unroll] for (int j = -1; j <= 1; j++) [unroll] for (int i = -1; i <= 1; i++) {
    float2 g = float2(i, j), id = n + g, h = h2(id + seed), d = g + .3 + .4 * h - f; float c, s; sincos(h.x * 6.28, s, c);
    float r = (.15 + .17 * h.y) * smoothstep(.05, .5, .5 + .5 * sin(time * .10 + h.x * 40)); // (they swell and shrink away)
    d = float2(c * d.x - s * d.y, s * d.x + c * d.y); d.x *= 1 + .65 * h.x; float a = atan2(d.y, d.x);
    float e = (length(d) - r * (1 + .11 * sin(a * 2 + h.y * 9) + .06 * sin(a * 3 + h.x * 20 + time * .1))) / many;
    if (h1(id * 1.7 + seed) >= few && e < o.x) o = float3(e, h1(id + seed * 2 + 5), r / many);
  }
  return o;
}
float3 pour(float3 c, float2 p, float k, float level, float3 tint) {
  float f = pool(p, k), g = max(length(float2(ddx(f), ddy(f))) * size.y * .5, .22), d = (f - level) / g, px = 2 / size.y;
  if (dot(c, .33) > .06) c *= 1 - .55 * exp(-max(-d, 0) * 22); // (its shadow on the pool under it)
  float grain = noise(p * 1.3 + k * 5 + time * .01) * .7 + noise(p * 3.1 + k * 2) * .3;
  float3 s = tint * (.33 + .26 * grain); s = lerp(s, s * float3(.80, .79, .68), smoothstep(.35, .65, noise(p * 1.6 + k * 3)));
  s *= 1 - .34 * smoothstep(.02, .10, d) * smoothstep(.30, .10, d); s += tint * .42 * exp(-max(d, 0) * 30) * (.55 + .75 * noise(p * 3 + k));
  s = lerp(s, second.rgb * .95, exp(-max(d, 0) * 85) * smoothstep(.74, .84, noise(p * 1.9 + k * 4 + 9)));
  float2 bend = 1.6 * float2(noise(p * 3.3 + k), noise(p * 3.3 + k + 7));
  float dry = smoothstep(.76, .86, noise(p * 2.9 + k * 11 + time * .01 + bend)) * smoothstep(0, .05, d);
  [branch] if (dry > 0) s *= 1 - .45 * dry * smoothstep(.06, .01, crack(p * 24 + k));
  [branch] if (d > 0) [unroll] for (int i = 0; i < 2; i++) {
    float3 b = i == 0 ? bubble(p, 1.55, .36, k * 3 + 1) : bubble(p, 3.1, .62, k * 5 + 8); float e = b.x, ok = smoothstep(.02, .07, d - max(e, 0) * .2) * step(.012, b.z);
    s *= 1 - .82 * ok * exp(-abs(e) * (e > 0 ? 46 : 120)); bool gold = b.y > .84;
    float3 q = gold ? second.rgb * (.80 + .25 * grain) : tint * (.50 + .22 * grain); q *= 1 - .55 * exp(min(e, 0) * 60); q += (gold ? second.rgb : tint) * .10 * smoothstep(0, .10, -e);
    float l = abs(frac(-e * 34 + b.y) - .5); q *= 1 - .16 * smoothstep(.12, .03, l) * smoothstep(.012, .03, -e);
    s = lerp(s, q, smoothstep(px, -px, e + .004) * ok);
  }
  return lerp(c, s, smoothstep(-px, px, d));
}
float4 ps(float4 on_card : SV_Position, float4 scene : SCENE_POSITION) : SV_Target {
  float2 at = floor(scene.xy) + .5, p = float2(at.x * 2 - size.x, size.y - at.y * 2) / size.y; float3 c = .046;
  [branch] if (kind < 3.5) c = water(p, max(size.x / size.y, .62));
  else { float3 dark = c; if (size.x < size.y) p *= 1.25; c = pour(pour(c, p, 1, .525, main_.rgb * float3(.90, .86, .82)), p + .3, 2, .560, main_.rgb * float3(.94, .92, .82)); c = lerp(dark, c, fade); }
  c += (frac(sin(dot(at, float2(12.9898, 78.233))) * 43758.5453) - .5) / 170; // hides colour bands
  return float4(saturate(c), 1);
}
