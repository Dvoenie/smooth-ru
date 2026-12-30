#define VIVID .5
static const float2 magnetLamp = float2(-.5547, .8320);

void magnetLayer(inout float3 c, float2 p, float2x2 m, float cell, float seed, float2 core, float2 swirl, float near, float glow, float px, float depth) {
    float2 g = mul(m, p) / cell, base = floor(g - .5);
    float half = .5 * size.x * px;
    float fit = lerp(.62, 1, saturate((half - .28) / .5));
    float3 dark = lerp(float3(.020, .027, .034), float3(.030, .045, .058), light);
    float3 shine = lerp(float3(.50, .66, .72), float3(.36, .43, .46), light);
    [loop] for (int n = 0; n < 4; n++) {
        float2 i = base + float2(n & 1, n >> 1);
        float h = hash2(i + seed), k = frac(h * 57.31), q = frac(h * 913.7);
        float2 o = mul((i + .5 + (float2(h, k) - .5) * .5) * cell, m);
        float2 r = o - core;
        float rr = dot(r, r), rl = sqrt(rr);
        float ring = (rl / fit - .33) / (rl < .33 * fit ? .17 : .30);
        float bed = exp(-ring * ring * 1.3) * smoothstep(-half + .10, -half + min(.60, half * .7), o.x) * (1 - smoothstep(.35, .455, o.y));
        float size0 = saturate((bed * 1.25 + .02 - q) * 5);
        [branch] if (size0 <= 0) continue;
        float len = cell * (.34 + .38 * h) * size0;
        float2 d = p - o;
        float reach = len + .0052;
        [branch] if (dot(d, d) > reach * reach) continue;
        float2 dir = r / max(rl, .001);
        float bend = (.75 - rl * 1.5);
        dir = dir * swirl.x + float2(-dir.y, dir.x) * (swirl.y + bend);
        float2 to = pointer - o;
        float tt = dot(to, to);
        float pull = near * exp(-tt * 9);
        float2 twice = lerp(float2(dir.x * dir.x - dir.y * dir.y, 2 * dir.x * dir.y) / (dot(dir, dir) + 1e-6), float2(to.x * to.x - to.y * to.y, 2 * to.x * to.y) / (tt + 1e-7), smoothstep(0, .8, pull));
        twice /= length(twice) + 1e-5;
        dir = float2(sqrt(saturate(.5 + .5 * twice.x)), (twice.y < 0 ? -1 : 1) * sqrt(saturate(.5 - .5 * twice.x)));
        dir += (k - .5) * .55 * float2(-dir.y, dir.x);
        dir /= length(dir) + 1e-4;
        float2 side = float2(-dir.y, dir.x);
        float wide = cell * .092 * (.6 + .4 * size0);
        float along = dot(d, dir), across = dot(d, side);
        float2 off = float2(.0009, .0021);
        float sa = along - dot(off, dir), sc = across - dot(off, side);
        float se = max(abs(sa) - len, 0);
        float shade = sqrt(se * se + sc * sc) - wide * .6;
        c *= 1 - lerp(.55, .30, light) * depth * smoothstep(.0026, -.0010, shade) * size0;
        float ae = max(abs(along) - len, 0);
        float s = sqrt(ae * ae + across * across) - wide * (1 - .6 * abs(along) / len);
        float cover = saturate(.5 - s / px) * saturate(size0 * 2);
        float f = dot(dir, magnetLamp);
        float gloss = saturate(1 - f * f);
        gloss *= gloss; gloss *= gloss;
        float round0 = .72 + .28 * saturate(-across * sign(side.y) / wide);
        float3 metal = dark * (.8 + .6 * h) + shine * (gloss * gloss * (.18 + glow) + gloss * .08) * round0;
        metal += float3(1.0, .36, .10) * pull * pull * pull * (lerp(.10, .30, light) + .75 * gloss);
        c = lerp(c, metal * depth + (1 - depth) * c, cover);
    }
}

float3 scene(float2 p, float2 uv) {
    float px = 1 / size.y;
    float half = .5 * size.x * px;
    float2 core = float2(clamp(half - .60, 0, .36) + .05 * sin(time * .13), -.03 + .04 * cos(time * .10));
    float turnAngle = .55 * sin(time * .066) + .25 * sin(time * .10 + 1) + .22 * bands.x;
    float2 swirl = float2(cos(turnAngle), sin(turnAngle));
    float near = 1 - smoothstep(half + .02, half + .25, abs(pointer.x));

    float2 lamp = p - float2(half * .1, -.62);
    float glow = (1 + .18 * bands.z + .10 * beat) / (1 + dot(lamp, lamp) * 1.7);
    float3 plate = lerp(float3(.020, .034, .044), float3(.62, .69, .70), light);
    float3 c = plate * lerp(.35 + 2.1 * glow * glow, .62 + .60 * glow, light);

    magnetLayer(c, p, turn(.37), .0104, 7, core, swirl, near, glow * .7, px, lerp(.75, .55, light));
    magnetLayer(c, p, turn(1.21), .0118, 131, core, swirl, near, glow * 1.4, px, 1);

    c = c * (2.51 * c + .03) / (c * (2.43 * c + .59) + .14);
    return pow(saturate(c), 1 / 2.2);
}
