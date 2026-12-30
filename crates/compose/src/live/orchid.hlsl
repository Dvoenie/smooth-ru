#define VIVID .5
float3 scene(float2 p, float2 uv) {
    float t = time * .10;
    float3 c = blend(lerp(float3(.05, .04, .11), float3(.93, .92, .98), light), lerp(float3(.09, .06, .17), float3(.98, .93, .96), light), smoothstep(-.7, .9, p.x * .7 - p.y * .5));
    c = shell(c, p, float2(1.02 + .10 * sin(t), -.62 + .07 * sin(t * .8)), 1.02 + .13 * sin(t * 1.1 + 4), .62, lerp(float3(.80, .30, .62), float3(.96, .56, .78), light), lerp(float3(.30, .10, .36), float3(.98, .84, .92), light));
    c = shell(c, p, float2(1.30, .62 + .09 * sin(t * .7 + 1)), .86 + .12 * sin(t * .9 + 2), .50, lerp(float3(.42, .24, .80), float3(.64, .52, .98), light), lerp(float3(.14, .09, .36), float3(.88, .84, 1.00), light));
    c = shell(c, p, float2(-.02 + .14 * sin(t * .6 + 2), 1.12), .84 + .13 * sin(t * .8), .46, lerp(float3(.14, .46, .62), float3(.46, .80, .90), light), lerp(float3(.05, .15, .30), float3(.84, .94, .98), light));
    return c;
}
