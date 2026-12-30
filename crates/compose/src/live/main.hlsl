float4 full(uint n : SV_VertexID) : SV_Position { return float4(n == 1 ? 3 : -1, n == 2 ? -3 : 1, 0, 1); }
#ifndef VIVID
#define VIVID 1
#endif
float3 graded(float3 c) {
    c = 1 - pow(1 - c, 1 + .9 * VIVID * (1 - light));
    float pale = 1 - max(c.r, max(c.g, c.b)) + min(c.r, min(c.g, c.b));
    return saturate(lerp(dot(c, float3(.2126, .7152, .0722)), c, 1 + 1.1 * VIVID * pale));
}
float4 pixel(float4 at : SV_Position) : SV_Target {
    float2 uv = at.xy / size;
    float2 p = (at.xy - .5 * size) / size.y;
    float3 c = graded(saturate(scene(p, uv)));
    c += c * (1 - c) * (.12 * beat + .35 * surge);
    float grain = (hash2(at.xy + .5) + hash2(at.xy + 71.5) - 1) / 255;
    return float4(c + grain, 1);
}
#ifdef FLOW
void flowing(float4 at : SV_Position, out float4 a : SV_Target0, out float4 b : SV_Target1) { flow((at.xy - .5 * size) / size.y, at.xy / size, a, b); }
#endif
