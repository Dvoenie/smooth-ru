static const float moltenWide = 1.08, moltenPace = .5, moltenHold = 15, moltenFine = 1024, moltenThick = 3.2e-5;
float2 moltenDrift(float2 p, float t) {
    static const float4 wave[7] = { float4(2.1, 1.3, .0130, .031), float4(-1.2, 3.4, .0100, -.043), float4(4.3, -2.2, .0072, .052), float4(3.1, 4.9, .0052, -.061), float4(-6.4, 2.7, .0036, .047), float4(1.7, -7.6, .0030, .071), float4(8.1, 5.2, .0018, -.083) };
    float2 v = 0;
    for (int i = 0; i < 7; i++) v += wave[i].z * cos(dot(wave[i].xy, p) + t * wave[i].w * 2 + i * 2.4 + 1.1 * sin(t * .021 + i)) * float2(wave[i].y, -wave[i].x);
    return v;
}
float4 moltenPack(float2 d) { float2 whole = round(d * moltenFine) / moltenFine; return float4(whole, (d - whole) * moltenFine); }
float2 moltenOpen(float4 s) { return s.xy + s.zw / moltenFine; }
float4 moltenWeights(float f, float melt) {
    float f2 = f * f, f3 = f2 * f;
    float4 round4 = float4(1 - 3 * f + 3 * f2 - f3, 4 - 6 * f2 + 3 * f3, 1 + 3 * f + 3 * f2 - 3 * f3, f3) / 6;
    float4 crisp = float4(-f + 2 * f2 - f3, 2 - 5 * f2 + 3 * f3, f + 4 * f2 - 3 * f3, f3 - f2) / 2;
    return lerp(crisp, round4, melt);
}
float2 moltenRead(float2 uv, float2 cells, float melt) {
    float2 at = uv * cells - .5, f = frac(at), sum = 0; int2 base = int2(floor(at)) - 1, last = int2(cells) - 1;
    float4 wx = moltenWeights(f.x, melt), wy = moltenWeights(f.y, melt);
    [unroll] for (int y = 0; y < 4; y++) {
        float2 row = 0;
        [unroll] for (int x = 0; x < 4; x++) row += wx[x] * moltenOpen(past.Load(int3(clamp(base + int2(x, y), 0, last), 0)));
        sum += wy[y] * row;
    }
    return sum;
}
void flow(float2 p, float2 uv, out float4 a, out float4 b) {
    float2 shape = float2(size.y / size.x, 1) / moltenWide;
    p *= moltenWide;
    float now = time * moltenPace, rush = moltenPace * (1 + .8 * bands.x), slow = lapse * rush;
    if (age <= 0) {
        float2 x = p, sum = 0; float left = 1;
        for (int i = 0; i < 48; i++) { float2 v = moltenDrift(x, now - i); x -= moltenDrift(x - .5 * v, now - i - .5); left *= exp(-1 / moltenHold); sum += (x - p) * left / moltenHold; }
        a = moltenPack(sum); b = 0; return;
    }
    float4 push = dye.Sample(soft, uv);
    float2 v = moltenDrift(p, now) * rush + push.xy, step = v * lapse;
    float2 from = uv - step * shape;
    float2 d = moltenRead(from, size, min(6 * slow * moltenThick * size.y * size.y / (moltenWide * moltenWide) + 40 * length(push.xy), 1)) - step;
    a = moltenPack(clamp(d * exp(-slow * (1 + 3 * dot(d, d)) / moltenHold - lapse * length(push.xy) / .12), -2, 2));
    b = dye.Sample(soft, uv - step * shape);
    b.xy = (b.xy + lapse * 3.2 * stir * near(p, .065)) * exp(-lapse * 2);
    b.xy *= .10 / max(length(b.xy), .10);
}
float2 moltenLook(float2 uv, float2 cells, out float2 dx, out float2 dy) {
    float2 at = uv * cells, f = frac(at) - .5, sum = 0; int2 base = int2(floor(at)) - 1;
    float3 wx = float3(.5 * (.5 - f.x) * (.5 - f.x), .75 - f.x * f.x, .5 * (.5 + f.x) * (.5 + f.x)), wy = float3(.5 * (.5 - f.y) * (.5 - f.y), .75 - f.y * f.y, .5 * (.5 + f.y) * (.5 + f.y));
    float3 gx = float3(f.x - .5, -2 * f.x, f.x + .5), gy = float3(f.y - .5, -2 * f.y, f.y + .5);
    dx = 0; dy = 0;
    [unroll] for (int y = 0; y < 3; y++) {
        float2 row = 0, lean = 0;
        [unroll] for (int x = 0; x < 3; x++) { float2 d = moltenOpen(past.Load(int3(base + int2(x, y), 0))); row += wx[x] * d; lean += gx[x] * d; }
        sum += wy[y] * row; dx += wy[y] * lean; dy += gy[y] * row;
    }
    dx *= cells.y / moltenWide; dy *= cells.y / moltenWide;
    return sum;
}
float3 moltenHeight(float2 q, float2 dx, float2 dy) {
    static const float4 wave[7] = { float4(1.9, 5.2, .100, .050), float4(-3.3, 4.1, .072, -.061), float4(3.6, 8.3, .036, .083), float4(-2.4, 11.7, .022, -.071), float4(8.8, 6.1, .020, .094), float4(-7.7, 14.1, .013, .10), float4(13.0, 15.0, .008, -.12) };
    float3 h = 0;
    for (int i = 0; i < 7; i++) { float s, c; sincos(dot(wave[i].xy, q) + time * wave[i].w * .65 + i * 1.9, s, c); float2 k = float2(dot(wave[i].xy, dx), dot(wave[i].xy, dy)); float steep = wave[i].z * dot(k, k); h += wave[i].z / (1 + .008 * steep + 3e-5 * steep * steep) * float3(s, c * k); }
    return h;
}
float moltenEdge(float x, float soft, float w) { return smoothstep(-soft - w, soft + w, x); }
float moltenCard(float2 e, float2 at, float lean, float2 half, float2 sharp, float2 fade, float w) {
    float s, c; sincos(lean, s, c); e -= at; e = float2(c * e.x + s * e.y, c * e.y - s * e.x);
    float x = e.x / half.x, y = (half.y - e.y) / (2 * half.y);
    return moltenEdge(half.y - e.y, sharp.x, w) * moltenEdge(half.y + e.y, sharp.y, w) * exp(-x * x * x * x) * lerp(fade.x, fade.y, saturate(y));
}
float3 moltenTint(float2 q) {
    float sway = sin(dot(q, float2(1.3, 1.9)) - time * .011 + 2.1), zone = sin(dot(q, float2(2.3, -1.2)) + time * .017 + 1.3 * sway + .5), heat = .5 + .5 * sway;
    float3 warm = lerp(lerp(float3(1.0, .27, .085), float3(1.0, .55, .085), heat), lerp(float3(1.0, .54, .38), float3(1.0, .74, .43), heat), light);
    return lerp(lerp(lerp(float3(.035, .15, .72), float3(.27, .50, .92), light), lerp(.50, .86, light) * float3(.93, .97, 1.06), smoothstep(-.72, -.40, zone)), warm, smoothstep(-.44, -.12, zone));
}
float3 moltenStudio(float2 e, float w, float calm, float3 tint) {
    float up = -e.y, side = e.x;
    float a = smoothstep(-1.0, .15, up + .3 * side), b = smoothstep(-.25, 1.0, up - .45 * side);
    float room = lerp((.003 + .046 * a * a + .36 * b * b) * lerp(.62, 1, calm), .22 + .42 * a + .50 * b * b, light);
    float clutter = .4 * sin(e.x * 3.1 + 2 * sin(e.y * 2.7 + 1)), more = .4 * sin(e.x * 11 + e.y * 7 + 8 * clutter);
    room *= max(1 + lerp(1.9, .9, light) * clutter + lerp(1.1, .45, light) * more / (1 + 900 * w * w), .1);
    float flag = moltenCard(e, float2(-.30, .13), .32, float2(.55, .11), float2(.012, .12), float2(1, .75), w), low = moltenCard(e, float2(.34, .07), -.24, float2(.46, .06), float2(.09, .010), float2(.6, 1), w);
    float3 c = lerp(room * tint * float3(1, lerp(lerp(.48, .68, light), 1, saturate(room * lerp(4, 1.6, light))), 1), lerp(float3(.002, .003, .008), float3(.045, .040, .085), light), max(flag, low) * .96);
    c += lerp(float3(1.0, .40, .065) * lerp(.30, 1, calm), float3(.50, .30, .10), light) * moltenCard(e, float2(.44, .40), -.45, float2(.36, .20), float2(.16, .05), float2(.12, 1), w);
    c += lerp(float3(.030, .15, .80) * lerp(.45, 1, calm), float3(.03, .13, .42), light) * moltenCard(e, float2(-.62, -.06), 1.3, float2(.42, .16), float2(.02, .12), float2(1, .1), w);
    c += lerp(float3(.86, .90, .96) * lerp(.09, 1, calm), .55, light) * lerp(tint, 1, .55) * moltenCard(e, float2(.10, -.52), .20, float2(.44, .12), float2(.012, .10), float2(1.0, .06), w);
    c += lerp(float3(1.3, .72, .28) * lerp(.35, 1.1, calm), float3(.7, .58, .40), light) * moltenCard(e, float2(-.10, .52), .10, float2(.44, .018), float2(.008, .04), 1, w);
    return c;
}
float3 scene(float2 p, float2 uv) {
    float2 dx, dy, q = p + moltenLook(.5 + (uv - .5) / moltenWide, float2(round(540 * size.x / size.y), 540), dx, dy);
    dx.x += 1; dy.y += 1;
    float3 h = moltenHeight(q, dx, dy);
    float calm = lerp(smoothstep(-.42, -.02, p.x * min(size.y / size.x * 1.78, 1.2)), 1, light);
    float3 tint = moltenTint(q);
    float touch = near(p, .27);
    float2 g = h.yz * lerp(.42, .85, calm) * (1 + .12 * bands.x) + touch * touch * (p - pointer) * 4.5;
    float2 e = g / sqrt(1 + dot(g, g)) + p * float2(.10, .16);
    float2 ex = ddx_fine(e), ey = ddy_fine(e);
    float w = .8 * length(abs(ex) + abs(ey) + abs(ddy_fine(ex)));
    float3 c = lerp(moltenStudio(e, w, calm, tint), lerp(.07, .62, light) * tint, max(smoothstep(.25, .70, w), smoothstep(130, 420, dot(dx, dx) + dot(dy, dy)))) * lerp(lerp(.35, .60, light), 1.12, smoothstep(-.17, .12, h.x));
    float bright = dot(c, .333);
    c *= 1 + (lerp(1.1, .12, light) * beat + .4 * bands.x + .5 * bands.z) * smoothstep(.03, .45, bright) + .35 * touch;
    c = c / (1 + (lerp(lerp(1.2, .35, calm), .12, light) + .1 * bands.z) * c);
    return sqrt(max(c, 0));
}
