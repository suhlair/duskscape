// The background drawn in letters (nascii.rs): each small cell of the screen becomes one letter, a fuller one where the picture is brighter, in the picture's own colour.
cbuffer C : register(b0) {
  float2 at; float2 size;         // where this window's piece starts on the screen (the taskbar's is lower down: the cells must line up); this piece in pixels
  float2 cell; float many; float turn; // one letter's cell in pixels; how many letters the sheet has, emptiest first; a number that changes as letters are swapped
  float amount; float3 none;      // how many of the cells show another letter for a moment, 0..1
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
  float light = lerp(dot(c, float3(.3, .59, .11)), top, .15), n = floor(saturate(light * 1.04) * (many - 1) + .5); // (a thin bright line in a dark cell still shows)
  float3 h = h3(float3(id, turn)); if (h.x < amount && light > .03) n = floor(h.y * (many - 1) + .5);
  float2 g = float2(n * cell.x, 0) + (p - id * cell) + .5;
  float ink = sheet.SampleLevel(ss, uv1.xy + (g - scene.xy) * uv1.zw, 0).a;
  float high = max(c.r, max(c.g, c.b)); float3 bright = c / max(high, .02) * pow(high, .55); // (letters cover only part of their cell: drawn brighter, so the whole keeps the picture's light)
  return float4(lerp(c * .3, bright, ink), 1);
}
