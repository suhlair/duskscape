// The background drawn in letters (nascii.rs): each small cell of the screen becomes one letter, a fuller one where the picture is brighter, in the picture's own colour.
cbuffer C : register(b0) {
  float2 at; float2 size;         // where this window's piece starts on the screen (the taskbar's is lower down: the cells must line up); this piece in pixels
  float2 cell; float many; float turn; // one letter's cell in pixels; how many letters the sheet has, emptiest first; a number that changes as letters are swapped
  float amount; float vivid; float2 first; // how many of the cells show another letter for a moment, 0..1; how strong the colours are, 1 = as they come; the first cell this piece touches
};
Texture2D back : register(t0); SamplerState sb : register(s0);   // the background as drawn so far, exactly this piece
Texture2D sheet : register(t1); SamplerState ss : register(s1);  // the letters side by side, white, how much of each pixel is covered in alpha
Texture2D list : register(t2); SamplerState sl : register(s2);   // what is the same all over a cell, worked out once for each (`cells`, below) and not again for each of its pixels
float3 h3(float3 p) { p = frac(p * float3(.1031, .1030, .0973)); p += dot(p, p.yxz + 33.33); return frac((p.xxy + p.yxx) * p.zyx); }
static const float3 grey = float3(.3, .59, .11);
float3 pic(float2 uv, float2 d, float2 pos, float2 px) { return back.SampleLevel(sb, uv + (clamp(pos + d, .5, size - .5) - pos) * px, 0).rgb; }
// For each cell: which letter, how bright it is, how dark it counts as
float4 cells(float4 on_card : SV_Position, float4 scene : SCENE_POSITION, float4 uv0 : TEXCOORD0) : SV_Target {
  float2 id = first + floor(scene.xy), corner = id * cell - at;
  float3 c = 0; float top = 0;
  [unroll] for (int y = 0; y < 4; y++) [unroll] for (int x = 0; x < 2; x++) { // 8 looks
    float3 s = pic(uv0.xy, corner + (float2(x, y) + .5) * cell / float2(2, 4) - scene.xy, scene.xy, uv0.zw); c += s / 8; top = max(top, dot(s, grey));
  }
  float cl = dot(c, grey);
  float ch = max(c.r, max(c.g, c.b)), cs = saturate((1 - min(c.r, min(c.g, c.b)) / max(ch, .02)) * 1.4 * vivid);
  float light = lerp(lerp(cl, top, .15), ch, .65 * cs), dim = saturate(1 - light / .3); light = lerp(light, sqrt(light * .3), dim);
  float n = floor(saturate(light * 1.04) * (many - 1) + .5);
  float3 h = h3(float3(id, turn)); if (h.x < amount && light > .03) n = floor(h.y * (many - 1) + .5);
  return float4(n, cl, dim, 0);
}
float4 ps(float4 on_card : SV_Position, float4 scene : SCENE_POSITION, float4 uv0 : TEXCOORD0, float4 uv1 : TEXCOORD1, float4 uv2 : TEXCOORD2) : SV_Target {
  float2 p = floor(scene.xy) + at, id = floor(p / cell);
  float3 its = list.SampleLevel(sl, uv2.xy + (id - first + .5 - scene.xy) * uv2.zw, 0).xyz; float n = its.x, cl = its.y, dim = its.z;
  float3 here = pic(uv0.xy, 0, scene.xy, uv0.zw), far = 0; float least = dot(here, grey), l0 = least; // 9 looks: this very pixel, four close by (the darkest of them: lines get thicker), four further (what is round it)
  [unroll] for (int k = 0; k < 4; k++) {
    float2 d = k < 2 ? float2(k * 2 - 1, 0) : float2(0, k * 2 - 5), e = float2(k & 1 ? 1 : -1, k & 2 ? 1 : -1);
    least = min(least, dot(pic(uv0.xy, d * 1.3, scene.xy, uv0.zw), grey)); far += pic(uv0.xy, e * 3.2, scene.xy, uv0.zw) / 4;
  }
  float about = dot(far, grey), rel = (l0 + .015) / (about + .015);
  float mine = lerp(l0, least, saturate((1.25 - rel) * 4));                       // (not for a small light: that would shrink)
  float edge = clamp(pow((mine + .012) / (about + .012), 1.7), .12, 1.5);         // under 1: a line or a dark side, drawn darker still
  float3 col = lerp(here, far, .25);                                              // the colour of the picture right here
  float high = max(col.r, max(col.g, col.b)), l = dot(col, grey);
  float3 pure = col / max(high, .02); float deep = 1 - smoothstep(.6, 1, high); // (deep: the shadows keep their own colour, so brown and purple don't all turn blue)
  float push = 1.4 * (min(vivid, 1) + max(vivid - 1, 0) * smoothstep(.2, .7, 1 - min(pure.r, min(pure.g, pure.b)))); // (stronger colours: what is nearly white or grey keeps its own)
  float3 hue = saturate(1 - (1 - pure) * lerp(push, 1 + .25 * max(vivid - 1, 0), deep * smoothstep(.3, .8, pure.b))); float sat = 1 - min(hue.r, min(hue.g, hue.b));
  float over = max(vivid - 1, 0); hue.g = max(hue.g, .5 * over * sat * hue.b * (1 - hue.r) * (1 - smoothstep(.1, .4, pure.r)));
  float2 g = p - id * cell + .5; float2 a = uv1.xy + (float2(n * cell.x, 0) + g - scene.xy) * uv1.zw;
  float ink = sheet.SampleLevel(ss, a, 0).a; ink = saturate(ink * (1.5 - .5 * ink)); // (each stroke a little wider)
  float lit = lerp(cl, l, .5), lift = 1 + 1.1 * smoothstep(.07, .16, lit) * (1 - smoothstep(.2, .5, lit));  // skin and clothes in the dark, not the sky and not black
  hue = lerp(hue, sqrt(hue), .45 * (lift - 1) * smoothstep(0, .25, pure.r));   // (lifted skin keeps its red)
  float3 bright = hue * pow(high, .55 - .15 * sat * vivid) * lerp(1, lift, .5) + .3 * over * sat * ink;
  float3 under = hue * high * (lerp(.3, .55 + .3 * over, sat) + .15 * dim + .12 * (1 - dim) * deep) * lerp(1, lift, .75);
  return float4(edge * lerp(under, bright, ink), 1);
}
