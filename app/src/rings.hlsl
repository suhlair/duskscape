// The music rings (nrings.rs): nested wobbly rings over the whole screen, made of the owner's "silk" or "chrome".
cbuffer C : register(b0) {
  float2 size; float time; float flow;    // picture size in pixels; seconds; how far the rings have travelled outward
  float beat; float chrome; float lines; float glow;   // the drum hit ringing now, 0..1; which material; bands or lines; whether a hit lights the colour up
  float2 mid_; float round_; float long_;             // where the rings come from (0,0: the middle of the screen; 1: its shorter side's edge)
  float4 deep, mid, shine;                // dark, main and highlight colour
  float4 bars[10];                        // chrome 2, the circle of bars: 40 heights, bass first, 0..1; round_: how far from mid_ they stand; long_: the longest; flow: how far round they have turned, in turns
};
static const float TAU = 6.2831853, RINGS = 5.5;

// which ring a point is on: distance from the middle, bent into lobes. `flow` only ever grows, faster on a drum hit (nrings.rs):
// every ring moves outward at once and a new one comes out of the middle
float ring(float2 p) {
  p -= mid_;
  float r = sqrt(dot(p, p) + .0025), a = atan2(p.y, p.x), g = smoothstep(.05, .55, r); // (never quite 0: a round middle, not a pinched point)
  float bend = .15 * sin(3 * a + .9 + time * .11) + .09 * sin(2 * a - 1.1 - time * .08) + .055 * sin(5 * a + 2 - time * .15);
  return r * (1 + bend * g + .05 * sin(5 * a + 1.5) * (1 - g) * smoothstep(.05, .2, r)) * RINGS - flow;
}
// silk.frag / chrome.frag's folds
float cloth(float2 p) {
  for (float n = 1; n < 5; n++)
    p += float2(.9 / n * sin(n * 1.25 * p.y + time * .5 + n * 1.7), .65 / n * cos(n * 1.1 * p.x - time * .4 + n * 2.3));
  return sin(p.x * 1.3 + p.y * .7) + .3 * sin(p.y * 2.4 - p.x * .6);
}
float2 lay(float2 uv) { return float2(.8 * uv.x - .6 * uv.y, .6 * uv.x + .8 * uv.y) * (chrome > .5 ? float2(1.15, .95) : float2(1.5, .62)); }
// the height of the surface: the folds alone behind Lines, the rings pressed into them for Bands
float height(float2 uv) { float c = cloth(lay(uv)); return lines > .5 ? c : .45 * c + .085 * sin(TAU * ring(uv)); }
// silk.frag / chrome.frag's own light, colour for colour
float3 paint(float2 uv, float h, float2 d, float e) {
  float3 c;
  if (chrome > .5) {
    float3 n = normalize(float3(d, e * 1.9));
    float band = .5 + .5 * sin(n.y * 6.5 + n.x * 3.5 + h * 1.2 + .3);
    c = lerp(deep.rgb, mid.rgb, smoothstep(.15, .8, band));
    c = lerp(c, deep.rgb, smoothstep(0, .5, .5 + .5 * sin(n.x * 9 - n.y * 4)) * .55);
    return lerp(c, shine.rgb, smoothstep(.86, .99, band) * .95);
  }
  float3 n = normalize(float3(d, e * 3.2)), l = normalize(float3((float2(.5, .35) - uv) * .45 + float2(-.25, .55), 1));
  float lit = max(dot(n, l), 0), spot = pow(max(dot(n, normalize(l + float3(0, 0, 1))), 0), 20);
  c = lerp(deep.rgb, mid.rgb, lit * lit * .85);
  return lerp(c, shine.rgb, saturate(spot * spot * .7));
}
// "Bars": 80 straight bars standing out from a circle, the 40 heights twice round, on nothing: whatever the background is shows between them
float4 circle(float2 uv) {
  float px = min(size.x, size.y) / 2;
  float2 p = uv - mid_;
  float n = frac(atan2(p.y, p.x) / TAU + flow) * 80, i = min(floor(n), 79), off = (n - i - .5) * TAU / 80; // (from the right, against the clock)
  float2 b = length(p) * float2(cos(off), abs(sin(off))); // along the bar, and to its side
  uint k = (uint)i % 40;
  float far = long_ * (.05 + .95 * bars[k / 4][k % 4]), t = b.x - round_; // (silence: short stubs)
  float on = saturate(t * px + .5) * saturate((far - t) * px + .5) * saturate((round_ * .8 * TAU / 160 - b.y) * px + .5);
  return float4(lerp(shine.rgb, mid.rgb, saturate(t / far)) * on, on);
}
// (scene: the pixel in the whole picture, wherever Direct2D draws it; put back on the pixel's exact middle, or the grain would shimmer)
float4 ps(float4 on_card : SV_Position, float4 scene : SCENE_POSITION) : SV_Target {
  float2 at = floor(scene.xy) + .5;
  float2 uv = float2(at.x * 2 - size.x, size.y - at.y * 2) / min(size.x, size.y);
  if (chrome > 1.5) return circle(uv);
  float e = .006, on = 1, away = 0;
  float3 c = deep.rgb;
  if (lines > .5) {
    float r = ring(uv), px = min(size.x, size.y) / 2;
    float slope = length(float2(ring(uv + float2(.002, 0)) - r, ring(uv + float2(0, .002)) - r)) / .002; // rings per unit here
    away = abs(frac(r) - .5) / max(slope, .001) * px;       // pixels to the middle of the nearest line
    float wide = px / 540 * (1.5 + 7 * beat);    // half its width: thicker on a hit
    on = 1 - smoothstep(wide - .7, wide + .7, away);
  }
  [branch] if (on > 0) { // (Lines: the cloth is worked out only where a line is, about a tenth of the picture)
    float h = height(uv);
    c = paint(uv, h, float2(h - height(uv + float2(e, 0)), h - height(uv + float2(0, e))), e);
    if (lines > .5) c = lerp(deep.rgb, lerp(mid.rgb, c * 1.25 + mid.rgb * .35, .8), on);
  }
  if (lines > .5) c += mid.rgb * .10 * exp(-away / (min(size.x, size.y) / 2 * .02)); // a faint glow round each line
  c *= 1 + .6 * beat * glow; // (look switch "ringglow")
  c += (frac(sin(dot(at, float2(12.9898, 78.233))) * 43758.5453) - .5) / 100; // hides colour bands
  return float4(saturate(c), 1);
}
