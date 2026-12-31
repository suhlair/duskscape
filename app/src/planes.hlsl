// A still background (nplanes.rs): its red, its green and its blue are kept as three pictures one below the other, a byte for each pixel; here they are one again
Texture2D kept : register(t0); SamplerState smp : register(s0);
float4 ps(float4 on_card : SV_Position, float4 scene : SCENE_POSITION, float4 uv : TEXCOORD0) : SV_Target {
  return float4(kept.SampleLevel(smp, uv.xy, 0).a, kept.SampleLevel(smp, uv.xy + float2(0, 1 / 3.), 0).a, kept.SampleLevel(smp, uv.xy + float2(0, 2 / 3.), 0).a, 1);
}
