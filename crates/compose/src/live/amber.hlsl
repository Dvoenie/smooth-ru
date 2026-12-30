#define VIVID .5
float3 scene(float2 p, float2 uv) {
    float t = time * .10;
    float3 c = blend(lerp(float3(.05, .08, .08), float3(.88, .92, .86), light), lerp(float3(.10, .13, .10), float3(.96, .94, .84), light), smoothstep(-.7, .9, p.x * .7 - p.y * .5));
    c = shell(c, p, float2(1.02 + .10 * sin(t), -.62 + .07 * sin(t * .8)), 1.02 + .13 * sin(t * 1.1 + 4), .62, lerp(float3(.86, .52, .12), float3(.98, .74, .30), light), lerp(float3(.36, .20, .08), float3(.99, .88, .62), light));
    c = shell(c, p, float2(1.30, .62 + .09 * sin(t * .7 + 1)), .86 + .12 * sin(t * .9 + 2), .50, lerp(float3(.62, .24, .10), float3(.92, .52, .30), light), lerp(float3(.24, .11, .09), float3(.98, .80, .62), light));
    c = shell(c, p, float2(-.02 + .14 * sin(t * .6 + 2), 1.12), .84 + .13 * sin(t * .8), .46, lerp(float3(.16, .40, .34), float3(.44, .70, .60), light), lerp(float3(.05, .17, .17), float3(.80, .90, .78), light));
    return c;
}
