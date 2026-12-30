#define VIVID .5
float3 scene(float2 p, float2 uv) {
    float t = time * .115;
    float2 q = p + .16 * float2(sin(p.y * 2.6 + t), sin(p.x * 2.1 - t * .8 + 1));
    q += .07 * float2(sin(q.y * 4.7 - t * .7), sin(q.x * 4.1 + t * .9));
    float3 c = lerp(float3(.10, .07, .24), float3(.93, .91, .95), light);
    float4 spot[5] = { float4(.55, -.35, 3.2, 0), float4(.05, .20, 3.8, 0), float4(.80, .30, 4.2, 0), float4(-.25, -.45, 4.5, 0), float4(.42, .55, 5, 0) };
    float3 day[5] = { float3(1, .66, .52), float3(.99, .52, .62), float3(.58, .50, .98), float3(1, .86, .62), float3(.36, .70, .98) };
    float3 night[5] = { float3(.72, .26, .16), float3(.56, .10, .30), float3(.22, .14, .60), float3(.62, .30, .16), float3(.06, .28, .52) };
    for (int i = 0; i < 5; i++) {
        float2 d = q - spot[i].xy - .17 * float2(sin(t * (1 + i * .3) + i * 2), cos(t * (.8 + i * .2) + i));
        float2 pull = pointer - spot[i].xy;
        d -= .30 * pull * exp(-dot(pull, pull) * 1.6);
        c = blend(c, min(lerp(night[i] * (1 + .30 * bands[i % 3] + .04 * beat), day[i] * (1 + .12 * bands[i % 3]), light), 1), .92 * exp(-dot(d, d) * spot[i].z * (1 - .08 * bands[i % 3]) * (1 + .4 * sin(t * (.7 + i * .17) + i * 1.9))));
    }
    return blend(c, lerp(float3(.86, .38, .46), float3(1, .82, .88), light), .6 * near(q, .34) + .04 * beat * exp(-2.2 * dot(q - float2(.45, 0), q - float2(.45, 0))));
}
