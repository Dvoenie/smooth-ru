#define VIVID .5
float rainBlob(float2 p, float2 c, float2 r) { float2 d = (p - c) / r; return exp(-dot(d, d)); }
float3 rainMix(float3 dawn, float3 day, float3 dusk, float3 night) {
    float up = smoothstep(4.5, 6.8, hour) * (1 - smoothstep(20, 21.8, hour));
    float full = smoothstep(7, 10, hour) * (1 - smoothstep(15.5, 18.3, hour));
    return lerp(night, lerp(hour < 12.5 ? dawn : dusk, day, full), up);
}
struct RainAir { float3 top, mid, low, sun, lamp; };
RainAir rainAir() {
    RainAir a;
    a.top = rainMix(float3(.10, .17, .30), float3(.23, .36, .45), float3(.10, .11, .26), float3(.012, .026, .055));
    a.mid = rainMix(float3(.62, .40, .36), float3(.52, .64, .68), float3(.72, .27, .19), float3(.025, .060, .095));
    a.low = rainMix(float3(.10, .13, .19), float3(.17, .27, .29), float3(.09, .06, .13), float3(.008, .016, .030));
    a.sun = rainMix(float3(1.1, .62, .36), float3(.55, .60, .56), float3(1.5, .50, .16), float3(.03, .10, .13));
    a.lamp = rainMix(float3(.35, .16, .05), float3(0, 0, 0), float3(.75, .30, .07), float3(1.05, .42, .10)) * (1 + 1.4 * bands.x) + float3(.42, .20, .07) * (2 * bands.x + beat);
    a.sun += float3(.10, .20, .26) * bands.y;
    return a;
}
float3 rainField(float2 p, RainAir a) {
    float sway = .02 * sin(time * .05);
    float y = p.y + .05 * sin(p.x * 1.7 + .6) + sway * .4;
    float3 c = lerp(a.top, a.mid, smoothstep(-.62, .02, y));
    c = lerp(c, a.low, smoothstep(.02, .42, y));
    c += a.sun * rainBlob(p, float2(.34 + sway, -.03), float2(.42, .20));
    c += a.lamp * (rainBlob(p, float2(.60, .17), float2(.17, .15)) * .8 + rainBlob(p, float2(-.10, .20), float2(.13, .10)) * .28 + rainBlob(p, float2(.20, .13), float2(.08, .06)) * .22);
    return c;
}
float3 rainTone(float3 c) {
    c = c * (2.51 * c + .03) / (c * (2.43 * c + .59) + .14);
    return pow(saturate(c), 1 / 2.2);
}
void rainAdd(inout float3 best, float2 d, float r, float keep) {
    float l = length(d) / max(r, 1e-5);
    float h = 1 - l;
    if (h * r > best.z && keep > 0) best = float3(d / max(r, 1e-5), h * r);
}
float rainCalm(float2 p) {
    float half = .5 * size.x / size.y;
    return smoothstep(-half + .10, -half + .85, p.x) * (1 - smoothstep(.34, .44, p.y));
}
struct RainSlide { float cx, y, r, s, cyc, id, h0, h2; };
static const float rainCol = .155;
bool rainSlide(float x, int k, out RainSlide v) {
    float id = floor(x / rainCol + k * .5);
    float h0 = hash1(id * 1.7 + k * 31.1), h1 = hash1(id * 2.3 + 5.1 + k * 11.7), h2 = hash1(id * 3.1 + 9.4 + k * 7.3);
    float phase = time / (15 + 22 * h0) + h1;
    float cyc = fmod(floor(phase), 256), s = frac(phase);
    float e0 = hash1(id + cyc * 3.7 + k * 13.0), e1 = hash1(id * 1.3 + cyc * 5.9 + k * 3.0);
    float run = saturate(s / .72);
    float fall = run + .035 * sin(run * 31 + h2 * 6) * smoothstep(0, .1, run);
    v.cx = (id + .5 - k * .5 + (e0 - .5) * .35) * rainCol;
    v.y = lerp(-.62, .70, fall);
    v.r = .0125 + .0085 * e0;
    v.s = s;
    v.cyc = cyc;
    v.id = id;
    v.h0 = h0;
    v.h2 = h2;
    return e1 <= lerp(.10, .58, rainCalm(float2((id + .5 - k * .5) * rainCol, 0)));
}
float rainPath(RainSlide v, float y) {
    return v.cx + .010 * sin(y * 9 + v.h2 * 6) + .005 * sin(y * 23 + v.h0 * 6);
}
float rainKept(float2 o, float r) {
    float kept = 1;
    for (int k = 0; k < 2; k++) for (int n = -1; n <= 1; n += 2) {
        RainSlide v;
        if (!rainSlide(o.x + n * .03, k, v)) continue;
        float touch = 1 - smoothstep(v.r * .75 + r * .8, v.r * .85 + r, abs(o.x - rainPath(v, o.y)));
        float passed = smoothstep(-v.r - r, -v.r * .3, v.y - o.y);
        kept *= 1 - touch * passed * (1 - smoothstep(.80, .99, v.s));
    }
    return kept;
}
void rainStill(inout float3 best, inout float size0, float2 p, float2x2 m, float cell, float seed, float amount) {
    float2 g = mul(m, p) / cell;
    g.y += hash1(floor(g.x) + seed) * 7;
    float2 i = floor(g), f = frac(g) - .5;
    amount *= .08 + .92 * rainCalm(p - mul(f, m) * cell);
    float a = hash2(i + seed), b = hash2(i + seed + 17.3), c = hash2(i + seed + 41.9);
    float period = 40 + 50 * c;
    float phase = time / period + a;
    float life = frac(phase), turnId = fmod(floor(phase), 512);
    float present = step(hash2(i + seed + turnId * 1.37), amount);
    float r = (.10 + .25 * b * b * b) * smoothstep(0, .25, life) * (1 - smoothstep(.93, 1, life)) * present;
    float2 o = (float2(a, c) - .5) * max(1 - 2.5 * r, 0);
    float2 d = f - o;
    d = mul(d, m);
    [branch] if (r <= 0 || dot(d, d) > r * r * 1.7) return;
    r *= rainKept(p - d * cell, r * cell);
    d.x *= 1.06 + .22 * (a - .5) - .10 * d.y / max(r, .01);
    d.y *= .90;
    d += .05 * r * sin(d.yx / max(r, .01) * 2.2 + a * 6);
    float3 was = best;
    rainAdd(best, d * cell, r * cell, r);
    if (best.z != was.z) size0 = r * cell;
}

float3 scene(float2 p, float2 uv) {
    float px = 1 / size.y;
    RainAir air = rainAir();
    float3 drop = float3(0, 0, 0);
    float dropR = 1;
    float clear = .95 * near(p, .11);

    for (int k = 0; k < 2; k++) {
        RainSlide v;
        if (!rainSlide(p.x, k, v)) continue;
        float y = v.y, r = v.r;
        float2 d = p - float2(rainPath(v, y), y);
        float2 q = d;
        q.y *= q.y < 0 ? .62 : 1.0;
        q.x *= q.y < 0 ? 1 + .9 * saturate(-q.y / r) * .5 : 1;
        rainAdd(drop, q, r, 1);
        if (drop.z > 0 && length(q) < r) dropR = r;
        float back = y - p.y;
        float age = 1 - smoothstep(.74, .98, v.s);
        float width = r * lerp(.78, .50, saturate(back * 2.5));
        float tx = p.x - rainPath(v, p.y);
        float inTrail = smoothstep(width, width * .55, abs(tx)) * smoothstep(-.004, .012, back) * (1 - smoothstep(.25, .95, back)) * age;
        clear = max(clear, inTrail);
        float bg = p.y / .034;
        float bi = floor(bg);
        float bh = hash2(float2(bi, v.id + v.cyc * 7 + k * 91));
        float by = (bi + .3 + .4 * bh) * .034;
        float bb = y - by;
        float br = r * (.16 + .34 * bh * bh) * smoothstep(.02, .06, bb) * (1 - smoothstep(.3, .9, bb)) * age * step(.35, bh);
        float2 bd = p - float2(rainPath(v, by) + (bh - .5) * r * .5, by);
        if (br > px && length(bd) < br) { rainAdd(drop, bd, br, 1); dropR = br; }
    }

    if (drop.z <= 0) {
        rainStill(drop, dropR, p, turn(.21), .088, 3, .50);
        rainStill(drop, dropR, p, turn(.9), .031, 11, .42);
    }

    float mist = 1 - clear;
    float3 back = rainField(p, air);
    float3 haze = lerp(air.top, air.mid, .55) * .55 + back * .35;
    float speck = noise(p * 210) * saturate(1.5 - 500 * px);
    float3 c = lerp(back * 1.06, haze + back * .25, .42 * mist * (.93 + .14 * speck));

    if (drop.z > 0) {
        float2 u = drop.xy;
        float l = length(u);
        float cover = saturate(drop.z / (1.4 * px));
        float bend = l * l;
        float2 n = u * bend;
        float2 at = float2(p.x, 0) * .75 + float2(0, -.02) - n * float2(.52, .50) - u * float2(.10, .16);
        float3 inside = rainField(at, air);
        float rim = smoothstep(.62, 1, l);
        inside *= 1 - rim * lerp(.75, .10, saturate(u.y * .5 + .5));
        float bright = saturate(dot(u, float2(.55, .83)));
        inside += (air.mid + air.sun * .4) * .55 * smoothstep(.45, .95, bright) * (1 - smoothstep(.90, 1, l));
        float2 hl = u - float2(-.34, -.42);
        inside += (air.mid + .15) * 1.6 * exp(-dot(hl, hl) * 42) * saturate(dropR / (6 * px));
        c = lerp(c, inside, cover);
    }
    c *= lerp(rainMix(.34, .34, .36, .95).x, rainMix(1.6, 1.6, 1.5, 2.3).x, light);
    c = lerp(c, c + .05 * air.mid, light);
    c = rainTone(c);
    return lerp(c, pow(c, 1.6) * .95, rainMix(1, 1, 1, 0).x * (1 - light));
}
