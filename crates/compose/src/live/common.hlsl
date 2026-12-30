cbuffer Inputs : register(b0) {
    float2 size;
    float time;
    float hour;
    float3 accent;
    float light;
    float2 pointer;
    float2 stir;
    float3 bands;
    float music;
    float beat;
    float lapse;
    float age;
    float surge;
};
Texture2D<float4> past : register(t0);
Texture2D<float4> dye : register(t1);
SamplerState soft : register(s0);
static const float PI = 3.14159265;
float hash1(float n) { return frac(sin(n * 127.1) * 43758.5453); }
float hash2(float2 p) { float3 q = frac(p.xyx * .1031); q += dot(q, q.yzx + 33.33); return frac((q.x + q.y) * q.z); }
float noise(float2 p) {
    float2 i = floor(p), f = frac(p); f = f * f * (3 - 2 * f);
    return lerp(lerp(hash2(i), hash2(i + float2(1, 0)), f.x), lerp(hash2(i + float2(0, 1)), hash2(i + 1), f.x), f.y);
}
float fbm(float2 p, int n) { float a = .5, s = 0; for (int i = 0; i < n; i++) { s += a * noise(p); p = mul(float2x2(1.6, 1.2, -1.2, 1.6), p); a *= .5; } return s; }
float2x2 turn(float a) { float s, c; sincos(a, s, c); return float2x2(c, -s, s, c); }
float daylight() { return smoothstep(5.5, 8.5, hour) * (1 - smoothstep(17.5, 20.5, hour)); }
float3 blend(float3 a, float3 b, float t) { return sqrt(lerp(a * a, b * b, saturate(t))); }
float near(float2 p, float reach) { p -= pointer; return exp(-dot(p, p) / (reach * reach)); }
float hills(float2 p, float turned) {
    float4 isle[7] = { float4(-.62, -.20, .30, .30), float4(.36, -.08, .34, .34), float4(.80, .36, .26, .28), float4(-.22, .38, .28, .26), float4(-.88, .44, .34, -.24), float4(.02, -.54, .30, -.22), float4(.84, -.48, .30, -.24) };
    float t = time * .10 + turned * 40, h = .44 + .19 * near(p, .20) + .012 * beat;
    p.x *= turned;
    p += .07 * float2(sin(p.y * 3.1 + t), sin(p.x * 2.7 - t * .8 + 2));
    for (int i = 0; i < 7; i++) {
        float swell = .5 + .5 * sin(t * (.9 + .13 * i) + i * 2.4), loud = bands[i % 3], r = isle[i].z * lerp(.65, 1.25, swell) * (1 + .08 * loud);
        float2 d = p - isle[i].xy - .11 * float2(sin(t * (.50 + .07 * i) + i * 2.1), cos(t * (.43 + .06 * i) + i * 1.3));
        h += isle[i].w * (lerp(.45, 1.55, swell) + .16 * loud) * exp(-dot(d, d) / (r * r));
    }
    return h;
}
float3 terraces(float2 p, float turned, float3 tone[6]) {
    float px = 1 / size.y, h = hills(p, turned);
    float2 g = float2(hills(p + float2(.002, 0), turned) - h, hills(p + float2(0, .002), turned) - h) / .002;
    float steep = max(length(g), .12), v = clamp(h, .02, .98) * 5, n = floor(v), f = v - n;
    float up = f / (5 * steep), left = (1 - f) / (5 * steep);
    float lit = .5 + .5 * dot(g / steep, normalize(float2(.75, .66)));
    float across = .5 + .5 * sin(p.x * 1.7 - p.y * 1.3 + n * 1.9 + time * .021);
    float3 here = tone[(int)n], next = tone[min((int)n + 1, 5)];
    float3 c = blend(here, blend(here, next, .75), smoothstep(0, .30, up) * (.35 + .65 * across));
    c = lerp(c, c * c * lerp(.45, .85, light), exp(-left / .075) * (1 - lit) * .85);
    float3 rim = min(here * lerp(1.7, 1.12, light) + lerp(.05, .12, light), 1);
    c = blend(c, rim, exp(-up / (.06 + .05 * bands.y)) * saturate(lerp(.15, .8, lit) + .35 * bands.y + .3 * beat));
    c = blend(c, blend(rim, 1, lerp(.25, .6, light)), exp(-up / .0028) * lit * .8);
    float3 below = tone[max((int)n - 1, 0)];
    below = lerp(below, below * below * lerp(.45, .85, light), (1 - lit) * .85);
    return blend(below, c, n < 1 ? 1 : smoothstep(-px, px, up));
}
float3 shell(float3 c, float2 p, float2 at, float r, float depth, float3 edge, float3 heart) {
    float px = 1 / size.y;
    float2 q = p - at;
    float a0 = atan2(q.y, q.x);
    r *= 1 + .045 * sin(a0 * 2 + time * .14 + depth * 9) + .030 * sin(a0 * 3 - time * .115 + depth * 5);
    float loud = depth > .55 ? bands.x : depth > .48 ? bands.y : bands.z;
    float d = r * (1 + .05 * loud) + .09 * near(p, .24) - length(q);
    float along = .5 + .5 * dot(q, pointer - at) / max(length(q) * length(pointer - at), 1e-4);
    float3 body = blend(edge, heart, smoothstep(0, depth * .8, d));
    body = blend(body, blend(edge, 1, .55), exp(-max(d, 0) / .02) * .5 * along);
    body = blend(body, blend(edge * min(1.75, 1 / max(edge.r, max(edge.g, edge.b))), 1, .12), exp(-max(d, 0) / (.05 + .22 * loud)) * saturate(.8 * loud + .6 * beat));
    float a = smoothstep(-px, px, d) * exp(-max(d, 0) / (depth * lerp(.45, 1, along))) * lerp(.55, 1, along);
    c = lerp(c, c * c, exp(-max(-d, 0) / .06) * step(d, 0) * .22 * along);
    return blend(c, body, a);
}
