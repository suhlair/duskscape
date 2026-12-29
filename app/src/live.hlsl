// duskscape.'s own live wallpapers (nglow.rs), backgrounds of their own: Tide, Veil, Lantern, Dune, Mist and Orbit, drawn from nothing but sums.
cbuffer C : register(b0) {                // (the same fields as rings.hlsl's: all are sent the same way)
  float2 size; float time; float unused;  // picture size in pixels; seconds, starting over after 1000 pi
  float turn; float kind; float2 more;    // turn: how far the colours go round the colour wheel; kind: 12 to 17, which picture
  float2 seat; float2 rest; float4 cols[3]; float4 bars[10];
};
// every speed is a whole number of these, so nothing jumps where the time starts over
static const float W = .002;
float2 circle(float n, float at) { float a = time * W * n + at; return float2(cos(a), sin(a)); }
float h1(float2 p) { p = frac(p * float2(123.34, 456.21)); p += dot(p, p + 45.32); return frac(p.x * p.y); }
float noise(float2 p) { float2 i = floor(p), f = frac(p); f = f * f * f * (f * (f * 6 - 15) + 10); return lerp(lerp(h1(i), h1(i + float2(1, 0)), f.x), lerp(h1(i + float2(0, 1)), h1(i + 1), f.x), f.y); }
float cloud(float2 p) { float a = .5, s = 0; for (int i = 0; i < 4; i++) { s += a * noise(p); p = float2(1.6 * p.x - 1.2 * p.y, 1.2 * p.x + 1.6 * p.y) + 5.7; a *= .5; } return s; }

// Tide: a night sea seen from above the water, long swells one behind the other, moonlight along their tops
float3 tide(float2 p) {
  float3 c = lerp(float3(.035, .085, .16), float3(.10, .25, .38), smoothstep(1, -.1, p.y)); float px = 2 / size.y;
  c += float3(.55, .72, .80) * .34 * exp(-dot(p - float2(.55, .62), p - float2(.55, .62)) * 3.2);
  float3 front = 0; float open = 1; // (from the nearest wave back, until nothing behind it shows)
  [loop] for (int i = 7; i >= 0; i--) {
    float k = i / 7., f = lerp(3.6, 1.1, k), a = lerp(.018, .085, k);
    float top = .20 - 1.12 * k * (.55 + .45 * k) + a * (sin(p.x * f + time * W * (90 + 16 * i) + i * 1.9) + .55 * sin(p.x * f * 1.73 - time * W * (60 + 11 * i) + i * 4.1) + .2 * sin(p.x * f * 4.1 + time * W * (150 + 9 * i) + i));
    float d = top - p.y, in_ = smoothstep(-px, px, d); [branch] if (in_ <= 0) continue;
    float3 body = lerp(float3(.09, .30, .42), float3(.015, .06, .13), saturate(k * .75 + d * 1.5));
    float moon = exp(-pow((p.x - .55) * (1.6 - .7 * k), 2));
    body += float3(.55, .85, .90) * (.10 + .55 * moon) * exp(-max(d, 0) * lerp(70, 26, k)) * (.55 + .45 * sin(p.x * f * 2.3 + i * 2 + time * W * 70));
    front += open * in_ * body; open *= 1 - in_; if (open <= 0) break;
  }
  return front + open * c;
}
// Veil: curtains of northern light over a dark ridge
float3 veil(float2 p) {
  float dark = 0; [branch] if (p.y < -.49) { dark = smoothstep(-.003, .003, -.78 + .22 * noise(float2(p.x * 1.6 + 8, 2)) + .06 * noise(float2(p.x * 7, 5)) - p.y); if (dark >= 1) return float3(.012, .022, .035); } // (the ridge: no higher than this, and nothing shows through)
  float3 c = lerp(float3(.02, .09, .12), float3(.015, .02, .07), smoothstep(-.7, .8, p.y));
  float2 cell = floor((p + 4) * 26), in_c = frac((p + 4) * 26) - .5; float star = h1(cell);
  if (star > .93) c += .55 * smoothstep(.10, .02, length(in_c - (float2(h1(cell + 3), h1(cell + 9)) - .5) * .6)) * (.6 + .4 * sin(time * W * (200 + floor(star * 300)) + star * 90));
  for (int i = 0; i < 3; i++) {
    float n = i, x = p.x * (.8 + .25 * n) + n * 3.7 + .22 * sin(p.y * 1.7 + time * W * (55 + 10 * i) + n * 2);
    float low = -.30 + .26 * n + .17 * sin(x * 1.35 + time * W * (40 + 14 * i)) + .07 * sin(x * 3.1 - time * W * 65 + n);
    float up = p.y - low; [branch] if (up <= -.03) continue;
    float ray = noise(float2(x * 9, n * 7) + 1.6 * circle(30 + 4 * i, n)) * .6 + noise(float2(x * 26, n * 5) + 1.8 * circle(45, n + 2)) * .4;
    float on_ = smoothstep(-.03, .05, up) * exp(-max(up, 0) * lerp(4.4, 1.7, ray)) * (.25 + .95 * ray) * (.45 + .55 * noise(float2(x * 1.1 + 9, n) + circle(35, n * 2)));
    c += lerp(float3(.16, .92, .55), float3(.42, .26, .86), smoothstep(.05, .75, up)) * on_ * (.80 - .16 * n);
  }
  return lerp(c, float3(.012, .022, .035), dark);
}
// Lantern: warm paper lights rising through a blue dusk, the near ones out of focus
float3 lantern(float2 p, float wide) {
  float3 c = lerp(float3(.21, .12, .20), float3(.045, .055, .14), smoothstep(-1, .7, p.y)) + float3(.26, .11, .04) * exp(-(p.y + 1) * 2.2);
  for (int i = 0; i < 26; i++) {
    float a = h1(float2(i, 1.3)), b = h1(float2(i, 7.9)), near = i / 25.; near *= near;
    float up = frac(b + time * W * (6 + floor(a * 7) + floor(near * 9)) / 6.2831853), r = lerp(.014, .105, near);
    float2 at = float2(((frac(i * .618 + a * .2) * 2 - 1) * (wide + .1)) + .07 * sin(time * W * (60 + floor(a * 50)) + a * 40), up * 2.6 - 1.3), d = (p - at) / r; d.y *= .84;
    float l = length(d), soft = lerp(.18, .55, near), body = smoothstep(1 + soft, 1 - soft, l) * lerp(.95, .30, near), flick = .88 + .12 * sin(time * W * (400 + floor(b * 300)) + a * 60);
    float3 hot = lerp(float3(1, .43, .13), float3(1, .80, .45), saturate(.75 - d.y * .45 - l * .35));
    c = lerp(c, hot * flick, body); c += float3(1, .42, .12) * flick * (.10 + .06 * near) * exp(-l * l * .16);
  }
  return c;
}
// Dune: sand ridges at sunset, their lit sides slowly changing
float3 dune(float2 p) {
  float3 c = lerp(float3(.90, .47, .27), float3(.20, .13, .27), smoothstep(-.1, 1, p.y)); float2 s = p - float2(-.42, .27); float px = 2 / size.y;
  c += float3(.9, .45, .16) * .45 * exp(-dot(s, s) * 5); c = lerp(c, float3(1, .83, .58), smoothstep(.135 + px, .135 - px, length(s)));
  float3 front = 0; float open = 1; // (from the nearest ridge back, as Tide)
  [loop] for (int i = 5; i >= 0; i--) {
    float k = i / 5., tall = lerp(.24, .62, k); [branch] if (p.y > .10 - .98 * k + .5 * tall + px) continue; // (above its highest top)
    float f = lerp(1.7, .75, k); float2 q = float2(p.x * f + i * 5.3, i * 2.7) + .55 * circle(18 + 3 * i, i * 1.1);
    float h = noise(q) * .75 + noise(q * 2.1 + 4) * .25, top = .10 - .98 * k + (h - .5) * tall, d = top - p.y; [branch] if (d <= -px) continue;
    float slope = (noise(q + float2(.04, 0)) - noise(q - float2(.04, 0))) * 6;
    float side = saturate(.5 + slope * .55), fine = smoothstep(0, .05, d) * smoothstep(.75, .1, d), ripple = 0;
    [branch] if (fine > 0) ripple = sin(d * lerp(130, 46, k) + 5 * noise(float2(p.x * 3, d * 5 + i))) * .5 + .5;
    float3 sand = lerp(float3(.26, .10, .16), float3(.86, .42, .22), side * (.85 - .35 * saturate(d * 1.4))); sand *= lerp(1, .58, k) * (1 - .13 * ripple * fine * (.3 + .7 * k));
    sand = lerp(sand, float3(.80, .43, .30), (1 - k) * .55); sand += float3(1, .6, .3) * .20 * side * exp(-max(d, 0) * 60);
    float in_ = smoothstep(-px, px, d); front += open * in_ * sand; open *= 1 - in_; if (open <= 0) break;
  }
  return front + open * c;
}
// Mist: folds of coloured fog sliding through each other
float3 mist(float2 p) {
  float2 q = p * .85, a = float2(cloud(q + .9 * circle(22, 0)), cloud(q + float2(4.2, 1.7) + .9 * circle(18, 2)));
  float2 b = q + 1.9 * a + .7 * circle(26, 4); float f = cloud(b * 1.25), g = cloud(b * .8 + 8 + .6 * circle(15, 1));
  float3 c = lerp(float3(.045, .04, .13), float3(.33, .27, .70), smoothstep(.22, .72, f));
  c = lerp(c, float3(.80, .42, .66), smoothstep(.45, .75, g) * .62); c = lerp(c, float3(.78, .80, .98), smoothstep(.52, .80, f * .6 + a.x * .5) * .55);
  return c * (.72 + .5 * a.y);
}
// Orbit: small worlds going round a pale sun, each drawing its path as a thin line
float3 orbit(float2 p) {
  float px = 2 / size.y; float2 q = p - float2(.22, .04); float ca = cos(.42), sa = sin(.42); q = float2(ca * q.x + sa * q.y, ca * q.y - sa * q.x);
  float r0 = length(q); float3 c = float3(.055, .05, .085) + float3(.42, .28, .14) * .42 * exp(-r0 * 1.9) + float3(.10, .09, .20) * cloud(p * 1.4 + 3) * .7;
  float2 e = float2(q.x, q.y / .40);
  for (int i = 0; i < 8; i++) {
    float r = .27 + .185 * i + .012 * i * i, l = length(e), d = abs(l - r) / max(length(float2(q.x, q.y / .16)) / max(l, 1e-3), 1);
    float at = time * W * (62 - 6 * i) + i * 2.4, back = frac((at - atan2(e.y, e.x)) / 6.2831853); // (how far behind the world this point of its path is)
    c += float3(.95, .78, .52) * smoothstep(px * 1.5, 0, d) * (.13 + .75 * exp(-back * 5));
    float2 w = q - r * float2(cos(at), sin(at) * .40); float big = .011 + .016 * h1(float2(i, 4)), lw = length(w);
    float3 own = lerp(float3(.93, .62, .38), float3(.55, .66, .86), h1(float2(i, 9))); float light = saturate(.55 - dot(w, normalize(q + 1e-4)) / big * .5);
    c = lerp(c, own * (.22 + .95 * light), smoothstep(big + px, big - px, lw)); c += own * .10 * exp(-lw * lw / (big * big * 9));
  }
  c = lerp(c, float3(1, .90, .70), smoothstep(.105 + px, .105 - px, r0)); return c + float3(1, .66, .32) * .5 * exp(-max(r0 - .105, 0) * 16);
}
// a colour gone round the wheel by a (OKLab: as light and as strong as before)
float3 around(float3 c, float a) {
  c = pow(max(c, 0), 2.2); float3 m = float3(dot(c, float3(.4122215, .5363325, .0514460)), dot(c, float3(.2119035, .6806995, .1073970)), dot(c, float3(.0883025, .2817188, .6299787))); m = pow(max(m, 0), 1 / 3.);
  float L = dot(m, float3(.2104543, .7936178, -.0040720)); float2 ab = float2(dot(m, float3(1.9779985, -2.4285922, .4505937)), dot(m, float3(.0259040, .7827718, -.8086758)));
  float s, k; sincos(a, s, k); ab = float2(k * ab.x - s * ab.y, s * ab.x + k * ab.y);
  m = L + float3(dot(ab, float2(.3963378, .2158038)), dot(ab, float2(-.1055613, -.0638542)), dot(ab, float2(-.0894842, -1.2914855))); m = m * m * m;
  return pow(max(float3(dot(m, float3(4.0767417, -3.3077116, .2309699)), dot(m, float3(-1.2684380, 2.6097574, -.3413194)), dot(m, float3(-.0041961, -.7034186, 1.7076147))), 0), 1 / 2.2);
}
float4 ps(float4 on_card : SV_Position, float4 scene : SCENE_POSITION) : SV_Target {
  float2 at = floor(scene.xy) + .5, p = float2(at.x * 2 - size.x, size.y - at.y * 2) / size.y; float3 c;
  [branch] if (kind < 12.5) c = tide(p); else [branch] if (kind < 13.5) c = veil(p); else [branch] if (kind < 14.5) c = lantern(p, size.x / size.y);
  else [branch] if (kind < 15.5) c = dune(p); else [branch] if (kind < 16.5) c = mist(p); else c = orbit(p);
  c = 1 - exp(-c * (1 + .45 * c)); // (bright places round off instead of clipping)
  [branch] if (turn != 0) c = around(c, turn);
  c += (frac(sin(dot(at, float2(12.9898, 78.233))) * 43758.5453) - .5) / 170; // hides colour bands
  return float4(saturate(c), 1);
}
