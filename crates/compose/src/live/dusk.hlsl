#define VIVID .5
float3 scene(float2 p, float2 uv) {
    float3 day[6] = { float3(.36, .30, .52), float3(.58, .42, .66), float3(.83, .56, .68), float3(.96, .72, .66), float3(.98, .86, .72), float3(.99, .95, .86) };
    float3 night[6] = { float3(.05, .04, .13), float3(.14, .08, .26), float3(.31, .12, .34), float3(.56, .21, .34), float3(.80, .40, .32), float3(.93, .66, .45) };
    float3 tone[6];
    for (int i = 0; i < 6; i++) tone[i] = lerp(night[i], day[i], light);
    return terraces(p, 1, tone);
}
