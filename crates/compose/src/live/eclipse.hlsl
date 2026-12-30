static const int eclipse_many = 5;
static const float4 eclipse_body[5] = { float4(.80, -.40, .47, .25), float4(.36, .66, .62, .30), float4(.21, -.02, .165, .095), float4(.86, .20, .20, .080), float4(-.06, -.60, .17, .12) };
static const float eclipse_lean[5] = { -.62, -.20, 1.0, .25, .4 };
float eclipse_wave(float a, float b) { return .6 * sin(time * a + b) + .4 * sin(time * a * 1.618 + b * 2.3 + 1.7); }
float2 eclipse_home(int i) {
    float ratio = size.x / size.y, squeeze = lerp(1, ratio / 1.7778, .7);
    return float2((eclipse_body[i].x + .296) * squeeze - ratio / 6 + .05 * saturate(1.5 - ratio), eclipse_body[i].y);
}
float eclipse_small() { return lerp(1, saturate(size.x / size.y / 1.7778), .42); }
float eclipse_run(float2 p) {
    float4 pulse = past.Load(int3(6, 0, 0));
    float2 d = (dot(p, float2(-.45, .89)) - pulse.xz) / .10;
    return dot(exp(-d * d), pulse.yw);
}
void flow(float2 p, float2 uv, out float4 a, out float4 b) {
    int2 at = int2(uv * size);
    a = b = 0;
    if (at.y > 0 || at.x > 15) return;
    float step = min(lapse, .034);
    int i = at.x & 7;
    float4 old = past.Load(int3(i, 0, 0)), fast = past.Load(int3(i + 8, 0, 0));
    if (i < eclipse_many) {
        float free = eclipse_body[i].z < .25 ? 1 : .40;
        float2 swim = .17 * free * eclipse_small() * float2(eclipse_wave(.043 + .004 * i, i * 2.3 + 4), eclipse_wave(.037 + .005 * i, i * 1.3 + 2));
        float2 home = eclipse_home(i);
        float2 v = age <= 0 ? 0 : fast.xy, o = age <= 0 ? 0 : old.zw;
        v += step * (stir * 1.6 * free * near(home + swim + o, eclipse_body[i].z + .10) - 2.2 * o - 1.7 * v);
        o = clamp(o + step * v, -.25, .25);
        a = at.x < 8 ? float4(swim, o) : float4(clamp(v, -2, 2), 0, 0);
        b = float4(.17 * eclipse_wave(.051, i * 3.1) + .035 * bands.x, .17 * eclipse_wave(.047, i * 1.7 + 3) + .035 * bands.x, eclipse_lean[i] + .5 * eclipse_wave(.029, i * 2.9 + 1), (i & 1 ? -1 : 1) * (.42 + .22 * eclipse_wave(.039, i * 1.9 + 5)));
    } else if (at.x == 6) {
        a = age <= 0 ? float4(2, 0, 2, 0) : old;
        if (beat > .45 && min(a.x, a.z) > -.15) { if (a.x > a.z) a.xy = float2(-.85, beat); else a.zw = float2(-.85, beat); }
        a.xz = min(a.xz + step * 1.15, 2);
    } else if (i == 7) {
        bool here = pointer.x < 1.9;
        float4 s = age <= 0 ? float4(pointer, 0, 0) : old;
        float grown = age <= 0 ? 0 : dye.Load(int3(7, 0, 0)).x;
        if (here && grown < .02) s = float4(pointer, 0, 0);
        if (here) s.zw += step * (90 * (pointer - s.xy) - 15 * s.zw); else s.zw *= exp(-3 * step);
        s.zw = clamp(s.zw, -3, 3);
        s.xy = clamp(s.xy + step * s.zw, -3, 3);
        a = s;
        b.x = lerp(grown, here ? 1 : 0, 1 - exp(-step * (here ? 5 : 1.6)));
    }
}
float eclipse_field(float2 p, out float2 g, out float2 G, out float D) {
    float small = eclipse_small();
    const float k = .042, K = .13;
    float sum = 0, Sum = 0; g = G = 0;
    for (int i = 0; i < eclipse_many; i++) {
        float4 o = past.Load(int3(i, 0, 0)), t = dye.Load(int3(i, 0, 0));
        float2 r = eclipse_body[i].zw * small * (1 + t.xy);
        float s, c; sincos(t.z, s, c);
        float2 q = p - eclipse_home(i) - o.xy - o.zw; q = float2(c * q.x + s * q.y, c * q.y - s * q.x);
        float bow = t.w * r.y / (r.x * r.x), slope = 2 * bow * q.x;
        q.y += bow * q.x * q.x - .35 * t.w * r.y;
        float2 e = q / r, m = e / r; m.x += slope * m.y;
        float a = length(e), b = max(length(m), 1e-4), l = min(a * (a - 1) / b, 3);
        m = float2(c * m.x - s * m.y, s * m.x + c * m.y) / b;
        float w = exp(-l / k), W = exp(-l / K);
        sum += w; g += w * m; Sum += W; G += W * m;
    }
    float4 o = past.Load(int3(7, 0, 0)); float grown = dye.Load(int3(7, 0, 0)).x;
    float2 q = p - o.xy, tail = -o.zw * .07;
    float h = saturate(dot(q, tail) / max(dot(tail, tail), 1e-5)); q -= tail * h;
    float l = length(q), r = lerp(-.30, lerp(.040, .008, h), grown), w = exp(-min(l - r, 3) / k), W = exp(-min(l - r, 3) / K);
    q /= max(l, .032);
    sum += w; g += w * q; Sum += W; G += W * q;
    g /= sum; G /= Sum;
    D = -K * log(Sum);
    return -k * log(sum);
}
float3 eclipse_split(float x) {
    float3 lo = float3(.66, .40, .0), hi = float3(1.58, 1.19, 1.02);
    float3 c = smoothstep(lo, lo + float3(.50, .55, .55), x) * (1 - smoothstep(hi - .2, hi + float3(.50, .36, .30), x));
    c *= c;
    c.r += .035 * smoothstep(0, .2, x) * (1 - smoothstep(.2, .6, x));
    return float3(c.r + .03 * c.g, c.g * .92 + .05 * c.r + .02 * c.b, c.b + .05 * c.g + .012 * c.r);
}
float3 scene(float2 p, float2 uv) {
    float px = 1 / size.y;
    float2 bent = p + float2(.045 * sin(p.y * 4.3 + p.x * 1.7 + time * .037 + 1), .050 * sin(p.x * 3.7 - p.y * 2.1 - time * .033 + 2));
    float2 g, G; float D, d = eclipse_field(bent, g, G, D);
    float drift = .5 + .5 * sin(p.x * 2.3 - p.y * 3.1 + time * .06 + 1.3 * sin(p.y * 2.1 + p.x * 1.1 - time * .043));
    float hue = .5 + .5 * sin(p.x * 3.9 + p.y * 2.7 - time * .047 + 1.1 * sin(p.y * 3.3 - p.x * 1.3 + time * .035) + 2.6);
    float s, c0; sincos(-2.05 + .35 * sin(time * .031) + .5 * (drift - .5), s, c0);
    float face = dot(G, float2(c0, s)), back = dot(G, float2(-.25, .97));
    float hush = near(p, .30);
    float lit = max(smoothstep(-.05, 1, face), .75 * smoothstep(.35, 1, back));
    float run = eclipse_run(p);
    float W = .128 * lit * (.30 + .80 * drift) * (1 + .5 * bands.x + .8 * beat + 1.5 * run);
    W = .17 * (1 - exp(-W / .17)) + 1e-4;
    float out0 = step(0, d), y = d > 0 ? d / W : -d / (W * 1.6 + .02);
    float3 spec = eclipse_split(y * 1.15 + lerp(-.30, .80, hue)) * smoothstep(0, .25, lit) * (1 - smoothstep(.95, 1.5, y));
    float calm = lerp(max(smoothstep(-.45, -.10, p.x * size.y / size.x), near(p, .16)), 1, light);
    spec *= lerp(.12, 1, calm);
    spec *= 1 + .5 * music + .7 * beat + .5 * hush + 1.3 * run;
    float3 deep = spec * (1 - out0) * exp(-d * d / .0022);
    spec *= smoothstep(0, 3 * px, d - 2.5 * px);
    float sm = d - W * 1.55 - .008;
    float reach = .020 + .022 * drift + .014 * bands.x + .012 * run;
    float haze = calm * smoothstep(.35, 1, .5 + .5 * dot(G, float2(-.45, .89)) + .25 * (.5 - drift));
    float smoke = smoothstep(0, .004 + .035 * hue, sm) * exp(-max(.7 * d + .3 * D, 0) / reach) * haze * (1 + 1.4 * run);
    float rim = smoothstep(px * 1.5, 0, abs(d - px)) * (.10 + .9 * smoothstep(-.5, .9, face + .5 * drift));
    float glint = 0;
    if (bands.z > .01) glint = (pow(.5 + .5 * sin(p.x * 13 - p.y * 9 + time * 1.1), 60) + pow(.5 + .5 * sin(p.x * 7 + p.y * 17 - time * .8), 80)) * bands.z * 1.6 * smoothstep(.55, .9, length(g));
    if (light < .5) {
        float3 mist = lerp(float3(.88, .98, 1.10), float3(1.06, .99, .93), hue), gem = lerp(float3(.30, .75, 1.5), float3(1.5, .70, .28), drift);
        float3 c = spec * 1.7 + smoke * .36 * mist + rim * (.9 + 1.2 * run + 1.5 * glint * gem) + glint * exp(-abs(d) / .0028) * .7 * gem + deep * .006;
        c = 1 - exp(-1.5 * c);
        return pow(c, 1 / 2.2);
    }
    float3 paper = float3(.925, .900, .862) - .05 * (p.y + .3 * p.x);
    float shade = exp(-max(.5 * d + .5 * D, 0) / .085) * (.25 + .75 * smoothstep(-.7, 1, dot(G, float2(.45, .9))));
    float3 base = paper * lerp(1, float3(.60, .59, .65), shade);
    float3 lamp = pow(1 - exp(-2.2 * spec), 1 / 2.2);
    float cover = smoothstep(0, .75, max(lamp.r, max(lamp.g, lamp.b)));
    float3 cast = lerp(base, lamp, cover * .94);
    cast = lerp(cast, 1, saturate(smoke * .7));
    float in0 = max(-d, 0);
    float3 glass = lerp(float3(.885, .880, .885), float3(.965, .955, .935), smoothstep(0, .085, in0));
    glass -= .20 * exp(-in0 / .022) * smoothstep(-.3, 1, dot(g, float2(-.5, -.86)));
    glass = lerp(glass, glass * lerp(1, pow(1 - exp(-3 * deep), .6), .5), .6 * smoothstep(0, .4, dot(deep, 1)) * exp(-in0 / .05));
    float3 c = lerp(glass, cast, smoothstep(-px, px, d));
    c = lerp(c, 1, saturate(smoothstep(px * 1.6, 0, abs(d - px)) * .9 + glint * exp(-abs(d) / .005) * .8));
    return lerp(c, paper * .45, smoothstep(px * 1.4, 0, abs(d + 1.5 * px)) * .35);
}
