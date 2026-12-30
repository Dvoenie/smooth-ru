#define VIVID .5
float3 scene(float2 p, float2 uv) {
    float3 day[6] = { float3(.10, .40, .46), float3(.24, .60, .60), float3(.48, .76, .68), float3(.74, .88, .74), float3(.93, .93, .78), float3(.98, .80, .68) };
    float3 night[6] = { float3(.01, .07, .11), float3(.02, .16, .21), float3(.04, .30, .32), float3(.12, .46, .40), float3(.42, .64, .44), float3(.90, .55, .40) };
    float3 tone[6];
    for (int i = 0; i < 6; i++) tone[i] = lerp(night[i], day[i], light);
    return terraces(p, -1, tone);
}
