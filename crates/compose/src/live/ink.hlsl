#define VIVID .5
float2 ink_pair(float2 c, float2 f) {
    float2 g = float2(hash2(c), hash2(c + 57.3)) * 2 - 1;
    return float2(dot(g, f), dot(float2(-g.y, g.x), f));
}
float2 ink_curl(float2 p) {
    float2 i = floor(p), f = p - i, u = f * f * f * (f * (f * 6 - 15) + 10);
    return lerp(lerp(ink_pair(i, f), ink_pair(i + float2(1, 0), f - float2(1, 0)), u.x), lerp(ink_pair(i + float2(0, 1), f - float2(0, 1)), ink_pair(i + 1, f - 1), u.x), u.y);
}
float ink_noise(float2 p) { return ink_curl(p).x; }
float3 ink_tone(float3 c) { c = max(c, 0); return pow(c * (1 + c * .08) / (1 + c * .45), 1 / 2.2); }
float3 scene(float2 p, float2 uv) {
    float px = 1 / size.y;
    float2 slow = float2(sin(time * .036), cos(time * .028)) * .22, other = float2(cos(time * .023 + 1), sin(time * .032 + 2)) * .22;
    float breathe = .055 * sin(time * .08) + .07 * bands.x + .02 * beat;
    float2 q = p + .22 * ink_curl(p * 1.5 + slow + 3.4);
    q += .17 * ink_curl(q * 3.1 + other + 31);
    q += .125 * ink_curl(q * 6.7 - slow + 13);
    float feather = smoothstep(-.18, .22, ink_noise(p * 2.1 + 21 + other));
    q += lerp(.022, .085, feather) * ink_curl(q * 15 + 47);
    q += lerp(.005, .034, feather) * ink_curl(q * 39 + 71);
    float2 far_a = (q - float2(.50, -.04)) * float2(.92, 1.06), far_b = lerp(p, q, .55) - float2(-.02, .235);
    float a = .43 + breathe - length(far_a), b = .060 + breathe * .4 - length(far_b);
    float k = saturate(.5 + .5 * (a - b) / .05), v = lerp(b, a, k) + .05 * k * (1 - k);
    float drop = .065 - length(lerp(p, q, .5) - pointer);
    k = saturate(.5 + .5 * (v - drop) / .11);
    v = lerp(drop, v, k) + .11 * k * (1 - k);
    float w = max(fwidth(v), px);

    float keep = saturate(2.2 - px * 1100);
    float2 sheet = mul(turn(.6), p);
    float grain = lerp(0, noise(sheet * 420) * .6 + noise(sheet * 230) * .4 - .5, keep), tooth = noise(sheet * 60) - .5;
    float wet = smoothstep(-.12, .22, ink_noise(p * 2.3 + 60 + slow));
    float i = v + (grain * .018 + tooth * .006) * lerp(.22, .6, wet);
    float soft = lerp(.0025, .030, wet) + w, body = smoothstep(-soft, soft, i), d = max(i, 0);
    float rim = exp(-d / lerp(.011, .040, wet)) * body;
    float veil = exp(-max(-v, 0) / .085) * (1 - body);
    float cloudy = ink_noise(q * 3.2 + other + 90) + .5 * ink_noise(q * 7.5 - slow + 17);
    float core = smoothstep(.03, .36, v + .16 * cloudy);
    float ring = exp(-pow((v + .05 * cloudy - .155) / .030, 2)) * body;

    float pigment = body * (.24 + .16 * cloudy) + rim * .42 + ring * .20 + core * .95 + veil * .05;
    pigment = max(pigment * (1 + grain * (.9 - .4 * core) + tooth * .25), 0);

    float shade = smoothstep(-.9, 1.1, dot(p, float2(.5, .8)));
    float3 page = float3(.74, .715, .67) * lerp(1.10, .84, shade) * (1 + grain * .05 + tooth * .02);
    float3 absorb = lerp(float3(2.7, 1.45, .42), float3(1.9, 1.95, .55), smoothstep(-.25, .3, ink_noise(p * 1.9 + 5) + .3 * p.y));
    float3 day = page * exp(-absorb * pigment * 1.3);

    float3 black = float3(.0030, .0040, .0085) * lerp(1.7, .6, shade) * (1 + grain * .25 + tooth * .12);
    float lamp = lerp(1.25, .55, smoothstep(-.35, .75, dot(p - float2(.40, 0), float2(.62, .75))));
    float3 indigo = float3(.007, .014, .085), marine = float3(.016, .085, .640), rimmed = float3(.11, .30, 1.20);
    float thin = body * (1 - core);
    float3 night = black + indigo * body * (1 + .8 * cloudy) + marine * thin * (.05 + .70 * exp(-d / .055) * saturate(.55 + 1.3 * cloudy)) * (1 + grain * .8);
    night += marine * core * .16 * saturate(.3 + 1.8 * cloudy) * (1 + grain);
    night += rimmed * (rim * (1 - .65 * wet) * .85 + ring * .07) * (1 + grain * .9) + marine * veil * .16;
    night = lerp(black, night, lerp(1, lamp, body)) * (1 + .9 * bands.y * rim + .6 * bands.z * ring);

    float2 rise = float2(ddx(v), ddy(v));
    float facing = saturate(dot(rise, float2(.70, .72)) / max(length(rise), 1e-6)), bead = (i - .003) / (w + .0012);
    float glint = exp(-bead * bead) * facing * facing * (1 - wet) * keep;
    night += float3(.55, .72, 1.0) * glint * .55;
    day += .10 * glint;
    return ink_tone(lerp(night * 1.15, day * 1.35, light));
}
