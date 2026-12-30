static const float lacquerWide = 1.08, lacquerPace = .5, lacquerHold = 13, lacquerFine = 1024, lacquerThick = 4e-5;
float2 lacquerDrift(float2 p, float t) {
    static const float4 wave[5] = { float4(1.7, 1.6, .0150, .027), float4(-1.5, 3.0, .0110, -.039), float4(4.1, -1.4, .0080, .047), float4(2.4, 4.6, .0046, -.055), float4(-5.6, 3.1, .0030, .063) };
    float2 v = 0;
    for (int i = 0; i < 5; i++) v += wave[i].z * cos(dot(wave[i].xy, p) + t * wave[i].w * 2 + i * 1.7 + 4 + 1.1 * sin(t * .021 + i)) * float2(wave[i].y, -wave[i].x);
    return v;
}
float4 lacquerPack(float2 d) { float2 whole = round(d * lacquerFine) / lacquerFine; return float4(whole, (d - whole) * lacquerFine); }
float2 lacquerOpen(float4 s) { return s.xy + s.zw / lacquerFine; }
float4 lacquerWeights(float f, float melt) {
    float f2 = f * f, f3 = f2 * f;
    float4 round4 = float4(1 - 3 * f + 3 * f2 - f3, 4 - 6 * f2 + 3 * f3, 1 + 3 * f + 3 * f2 - 3 * f3, f3) / 6;
    float4 crisp = float4(-f + 2 * f2 - f3, 2 - 5 * f2 + 3 * f3, f + 4 * f2 - 3 * f3, f3 - f2) / 2;
    return lerp(crisp, round4, melt);
}
float2 lacquerRead(float2 uv, float2 cells, float melt) {
    float2 at = uv * cells - .5, f = frac(at), sum = 0; int2 base = int2(floor(at)) - 1, last = int2(cells) - 1;
    float4 wx = lacquerWeights(f.x, melt), wy = lacquerWeights(f.y, melt);
    [unroll] for (int y = 0; y < 4; y++) {
        float2 row = 0;
        [unroll] for (int x = 0; x < 4; x++) row += wx[x] * lacquerOpen(past.Load(int3(clamp(base + int2(x, y), 0, last), 0)));
        sum += wy[y] * row;
    }
    return sum;
}
void flow(float2 p, float2 uv, out float4 a, out float4 b) {
    float2 shape = float2(size.y / size.x, 1) / lacquerWide;
    p *= lacquerWide;
    float now = time * lacquerPace, rush = lacquerPace * (1 + .8 * bands.x), slow = lapse * rush;
    if (age <= 0) {
        float2 x = p, sum = 0; float left = 1;
        for (int i = 0; i < 48; i++) { float2 v = lacquerDrift(x, now - i); x -= lacquerDrift(x - .5 * v, now - i - .5); left *= exp(-1 / lacquerHold); sum += (x - p) * left / lacquerHold; }
        a = lacquerPack(sum); b = 0; return;
    }
    float4 push = dye.Sample(soft, uv);
    float2 v = lacquerDrift(p, now) * rush + push.xy, step = v * lapse;
    float2 from = uv - step * shape;
    float2 d = lacquerRead(from, size, min(6 * slow * lacquerThick * size.y * size.y / (lacquerWide * lacquerWide) + 40 * length(push.xy), 1)) - step;
    a = lacquerPack(clamp(d * exp(-slow * (1 + 3 * dot(d, d)) / lacquerHold - lapse * length(push.xy) / .12), -2, 2));
    b = dye.Sample(soft, uv - step * shape);
    b.xy = (b.xy + lapse * 3.2 * stir * near(p, .065)) * exp(-lapse * 2);
    b.xy *= .10 / max(length(b.xy), .10);
}
float2 lacquerLook(float2 uv, float2 cells, out float2 dx, out float2 dy) {
    float2 at = uv * cells, f = frac(at) - .5, sum = 0; int2 base = int2(floor(at)) - 1;
    float3 wx = float3(.5 * (.5 - f.x) * (.5 - f.x), .75 - f.x * f.x, .5 * (.5 + f.x) * (.5 + f.x)), wy = float3(.5 * (.5 - f.y) * (.5 - f.y), .75 - f.y * f.y, .5 * (.5 + f.y) * (.5 + f.y));
    float3 gx = float3(f.x - .5, -2 * f.x, f.x + .5), gy = float3(f.y - .5, -2 * f.y, f.y + .5);
    dx = 0; dy = 0;
    [unroll] for (int y = 0; y < 3; y++) {
        float2 row = 0, lean = 0;
        [unroll] for (int x = 0; x < 3; x++) { float2 d = lacquerOpen(past.Load(int3(base + int2(x, y), 0))); row += wx[x] * d; lean += gx[x] * d; }
        sum += wy[y] * row; dx += wy[y] * lean; dy += gy[y] * row;
    }
    dx *= cells.y / lacquerWide; dy *= cells.y / lacquerWide;
    return sum;
}
float3 lacquerWaves(float2 q, float2 dx, float2 dy) {
    static const float4 wave[5] = { float4(2.6, 4.4, .120, .043), float4(-3.9, 3.4, .080, -.057), float4(4.7, 7.3, .042, .071), float4(-7.6, 6.1, .020, -.083), float4(3.0, 14.0, .009, .10) };
    float3 h = 0;
    for (int i = 0; i < 5; i++) { float s, c; sincos(dot(wave[i].xy, q) + time * wave[i].w * .6 + i * 2.3, s, c); float2 k = float2(dot(wave[i].xy, dx), dot(wave[i].xy, dy)); h += wave[i].z / (1 + .009 * wave[i].z * dot(k, k)) * float3(s, c * k); }
    return h;
}
float lacquerEdge(float x, float soft, float w) { return smoothstep(-soft - w, soft + w, x); }
float lacquerCard(float2 e, float2 at, float lean, float2 half, float2 sharp, float2 fade, float w) {
    float s, c; sincos(lean, s, c); e -= at; e = float2(c * e.x + s * e.y, c * e.y - s * e.x);
    float x = e.x / half.x, y = (half.y - e.y) / (2 * half.y);
    return lacquerEdge(half.y - e.y, sharp.x, w) * lacquerEdge(half.y + e.y, sharp.y, w) * exp(-x * x * x * x) * lerp(fade.x, fade.y, saturate(y));
}
float2 lacquerBubble(float2 p, float cell, float seed) {
    p += time * float2(.0011, -.0019) * seed;
    float2 id = floor(p / cell), f = p / cell - id;
    float n = hash2(id + seed * 17), m = hash2(id * 1.7 + seed * 31), r = lerp(.035, .15, m * m * m);
    float2 d = f - lerp(.2, .8, float2(hash2(id + 5.1 * seed), hash2(id + 9.7 * seed)));
    float l = length(d) / r, px = 1 / (size.y * cell * r);
    float on = step(.66, n) * smoothstep(.0, .25, (n - .66)) * smoothstep(1 + px, 1 - px, l);
    float shine = smoothstep(.45, .95, l) * (.25 + .75 * smoothstep(.1, .9, dot(d / r, float2(-.5, -.75)))) + smoothstep(.24, .1, length(d / r - float2(.3, .38))) * .5;
    return float2(on, on * shine);
}
float lacquerFold(float x, float w, float foot) { float wide = sqrt(w * w + foot * foot * 16), s = 1 / (1 + .5 * x * x / (wide * wide)); return s * s * w / wide; }
float3 lacquerStudio(float2 e, float w, float calm) {
    float rim = length(e), key = dot(e, float2(-.55, -.83));
    float window = lacquerCard(e, float2(-.12, -.50), .30, float2(.36, .12), float2(.008, .06), float2(1, .12), w);
    window *= 1 - .93 * lacquerCard(e, float2(.10, -.47), 1.75, float2(.40, .018), float2(.004, .004), 1, w);
    float strip = lacquerCard(e, float2(.26, .54), -.35, float2(.40, .045), float2(.006, .07), float2(1.3, .1), w) * smoothstep(-.35, .35, e.x);
    float side = lacquerCard(e, float2(.62, -.12), 1.35, float2(.46, .15), float2(.16, .010), float2(0, 1), w);
    float ring = lacquerEdge(rim - .855, .012, w) * lacquerEdge(.93 - rim, .03, w) * smoothstep(-.7, .8, key);
    float3 c = float3(.026, .0035, .006) * smoothstep(.35, -.75, e.y + .35 * e.x) * (1 + .5 * sin(e.x * 5 + 2 * sin(e.y * 4)));
    c += float3(1, .68, .58) * lerp(.05, 1.3, calm) * window + float3(1, .34, .50) * lerp(.12, .75, calm) * strip + float3(1, .42, .12) * .26 * side;
    return c + float3(1, .62, .58) * lerp(.22, .7, calm) * ring;
}
float3 scene(float2 p, float2 uv) {
    float2 dx, dy, q = p + lacquerLook(.5 + (uv - .5) / lacquerWide, float2(round(540 * size.x / size.y), 540), dx, dy);
    dx.x += 1; dy.y += 1;
    float3 h = lacquerWaves(q, dx, dy);
    float calm = lerp(smoothstep(-.36, .0, p.x * min(size.y / size.x * 1.78, 1.2)), 1, light);
    float2 g = h.yz;
    float px = 1 / size.y, steep = max(length(g), .12), foot = length(g) * .001, loose = 1 - smoothstep(.006, .022, foot);
    float level = h.x - .03 + .006 * bands.x, x = saturate(level / .10), on = smoothstep(-px, px, level / steep);
    float far = max(-level / steep, 0), brim = 1 - x;
    float dome = loose * brim * brim * brim / sqrt(max(1 - brim * brim, .004));
    float gentle = lerp(.35, 1, calm);
    float inner = .50 + 1.0 * lacquerFold(h.x - .125, .022, foot) - .55 * lacquerFold(h.x - .17, .02, foot);
    float2 above = g * (inner * gentle + dome), below = g * gentle * (.32 + 1.15 * lacquerFold(h.x + .10, .020, foot)) + g / steep * .9 * loose * exp(-far / .018);
    float2 slope = lerp(below, above, on) * (1 + .12 * bands.x) + near(p, .19) * (p - pointer) * 5;
    float2 n = slope / sqrt(1 + dot(slope, slope)), e = n + p * float2(.07, .10);
    float w = .8 * length(abs(ddx_fine(n)) + abs(ddy_fine(n)));
    float zone = smoothstep(5, 2.2, abs(level / steep) / px);
    w *= 1 - zone;
    float3 lamp = lerp(lacquerStudio(e, min(w, .2), calm), float3(.026, .0035, .006), max(max(smoothstep(.25, .70, w), zone), smoothstep(400, 2500, dot(dx, dx) + dot(dy, dy)))) * (1 + .6 * beat + .4 * bands.z), c;
    float seam = smoothstep(.2 * px, 2.2 * px, abs(level / steep) + 3 * px * (1 - loose)), hush = lerp(1 - .85 * exp(-far / .022), 1, on);
    float2 bubble = 0;
    [branch] if (far > .03 && steep < .9) bubble = lacquerBubble(p, .050, 1) * smoothstep(.03, .06, far) * smoothstep(.52, .72, noise(p * 3.4 + time * .004 + 3)) * smoothstep(.9, .4, steep);
    [branch] if (light < .5) {
        float thin = brim * on * smoothstep(1.2, .2, steep) * (.45 + .45 * sin(p.x * 3.1 + time * .017 + 2 * sin(p.y * 2.3 - time * .013)));
        float glow = saturate(lerp(.55 + 2.6 * h.x, .36 + 1.1 * h.x, on) + .9 * dot(n, float2(.55, .65)) + .26 * sin(p.x * 2.1 - p.y * 1.4 + time * .012));
        float3 body = lerp(float3(.009, .0002, .0010), float3(.27, .0035, .011), glow * glow * glow * lerp(.40, 1, calm)) + float3(.36, .020, .008) * thin * thin;
        c = lamp * hush + body * hush * hush;
        c = c * (1 - .5 * bubble.x) + float3(.95, .45, .42) * bubble.y * .55;
    } else {
        float sun = saturate(.66 + .95 * dot(n, float2(-.50, -.72))), deep = lerp(.40 * exp(-far / .06) + .62 * smoothstep(.02, -.24, h.x), .45 * brim * brim * brim, on) + .30 * smoothstep(-.6, 1, sin(p.x * 2.1 - p.y * 1.4 + time * .012));
        float3 glaze = lerp(float3(.97, .56, .45), float3(.80, .17, .29), saturate(deep));
        c = glaze * lerp(float3(.56, .21, .36), float3(1.03, 1.0, .97), sun) * lerp(.55 + .45 * hush, 1, on);
        c = lerp(c, float3(1, .93, .88), saturate(dot(lamp, .40)));
        c = lerp(c, c * .8 + .25 * bubble.y, bubble.x);
    }
    c *= lerp(lerp(.12, .55, light), 1, seam);
    c = c / (1 + (lerp(.3, 0, light) + .1 * bands.z) * c);
    return sqrt(max(c, 0));
}
