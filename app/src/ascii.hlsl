// The background drawn in letters (nascii.rs): each small cell of the screen becomes one letter, a fuller one where the picture is brighter, in the picture's own colour.
cbuffer C : register(b0) {
  float2 at; float2 size;         // where this window's piece starts on the screen (the taskbar's is lower down: the cells must line up); this piece in pixels
  float2 cell; float many; float turn; // one letter's cell in pixels; how many letters the sheet has, emptiest first; a number that changes as letters are swapped
  float amount; float vivid; float2 none; // how many of the cells show another letter for a moment, 0..1; how strong the colours are, 1 = as they come
};
Texture2D back : register(t0); SamplerState sb : register(s0);   // the background as drawn so far, exactly this piece
Texture2D sheet : register(t1); SamplerState ss : register(s1);  // the letters side by side, white, how much of each pixel is covered in alpha
float3 h3(float3 p) { p = frac(p * float3(.1031, .1030, .0973)); p += dot(p, p.yxz + 33.33); return frac((p.xxy + p.yxx) * p.zyx); }
float4 ps(float4 on_card : SV_Position, float4 scene : SCENE_POSITION, float4 uv0 : TEXCOORD0, float4 uv1 : TEXCOORD1) : SV_Target {
  float2 p = floor(scene.xy) + at, id = floor(p / cell), corner = id * cell - at;
  float3 c = 0; float top = 0;
  [unroll] for (int y = 0; y < 4; y++) [unroll] for (int x = 0; x < 4; x++) {
    float2 q = clamp(corner + (float2(x, y) + .5) * cell / 4, .5, size - .5);
    float3 s = back.SampleLevel(sb, uv0.xy + (q - scene.xy) * uv0.zw, 0).rgb; c += s / 16; top = max(top, dot(s, float3(.3, .59, .11)));
  }
  float high = max(c.r, max(c.g, c.b)); float3 hue = saturate(1 - (1 - c / max(high, .02)) * 1.4 * vivid); float sat = 1 - min(hue.r, min(hue.g, hue.b)); // (stronger colours: greys and whites stay as they are)
  float over = max(vivid - 1, 0); hue.g = max(hue.g, .5 * over * sat * hue.b * (1 - hue.r)); // (above the usual strength colours that are already pure glow instead: a pure blue is dark to the eye, so it turns electric)
  float light = lerp(lerp(dot(c, float3(.3, .59, .11)), top, .15), high, .65 * sat), n = floor(saturate(light * 1.04) * (many - 1) + .5); // (a thin bright line in a dark cell still shows; a strong red or blue gets fuller letters than its plain brightness would)
  float3 h = h3(float3(id, turn)); if (h.x < amount && light > .03) n = floor(h.y * (many - 1) + .5);
  float2 g = float2(n * cell.x, 0) + (p - id * cell) + .5;
  float ink = sheet.SampleLevel(ss, uv1.xy + (g - scene.xy) * uv1.zw, 0).a;
  float3 bright = hue * pow(high, .55 - .15 * sat * vivid) + .3 * over * sat * ink; // (letters cover only part of their cell: drawn brighter, so the whole keeps the picture's light)
  return float4(lerp(hue * high * lerp(.3, .55 + .3 * over, sat), bright, ink), 1);
}
