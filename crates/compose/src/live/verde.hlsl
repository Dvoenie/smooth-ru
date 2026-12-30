float verdeNoise(float2 p, float t) {
    float2 i = floor(p), f = p - i, u = f * f * f * (f * (f * 6 - 15) + 10);
    float4 x = frac((i.x + float4(0, 1, 0, 1)) * .1031), y = frac((i.y + float4(0, 0, 1, 1)) * .1137);
    float4 d = x * (y + 33.33) + y * (x + 17.71) + x * y * 9.7, h = frac((x + y * 1.7 + d) * (d + 3.17));
    float4 g = frac(h + t * (.10 + .13 * frac(h * 7.3))) * 2 - 1, k = frac(g * .5 + .75) * 2 - 1;
    float4 v = 4 * (g * (1 - abs(g)) * (f.x - float4(0, 1, 0, 1)) + k * (1 - abs(k)) * (f.y - float4(0, 0, 1, 1)));
    v.xy = lerp(v.xy, v.zw, u.y);
    return lerp(v.x, v.y, u.x);
}
float2 verdeCurl(float2 q, float2 at, float reach, float bend) {
    float2 d = q - at;
    float s, c, r = dot(d, d) / (reach * reach);
    sincos(bend / (1 + r + r * r), s, c);
    return at + float2(c * d.x - s * d.y, s * d.x + c * d.y);
}
float2 verdeField(float2 p, float t) {
    float2 q = p + .05 * float2(sin(p.y * 3.3 + p.x * 1.2 + t * .7), sin(p.x * 2.7 - p.y * 1.9 + t * .9 + 2));
    q = verdeCurl(q, float2(.44 + .07 * sin(t * .7), -.16 + .06 * cos(t * .9)), .30, 2.6 + .5 * sin(t * .8));
    q = verdeCurl(q, float2(-.10 + .08 * sin(t * .6 + 2), .26 + .06 * cos(t * .8 + 1)), .30, -2.3 + .5 * sin(t * .7 + 4));
    q = verdeCurl(q, float2(.80 + .06 * sin(t * .5 + 4), .34 + .06 * cos(t * .7 + 3)), .26, 2.2 + .6 * sin(t * .9 + 1));
    float2 r = verdeCurl(q, float2(-.62 + .06 * sin(t * .8 + 1), -.22 + .06 * cos(t * .6 + 5)), .36, 1.8 + .5 * sin(t * .6 + 3));
    r = verdeCurl(r, float2(.10 + .06 * sin(t * .9 + 5), -.44), .24, -2 + .5 * sin(t * .8));
    return float2(r.y * .8 + r.x * .45 + .24 * verdeNoise(r * 1.9, t * 1.3), q.y * .95 - q.x * .30 + .22 * verdeNoise(q * 1.4 + 9, t));
}
float4 verdePast(float2 uv, float row) { return past.SampleLevel(soft, float2(uv.x, max(uv.y, 1.5 * row)), 0); }
float4 verdeTape(float ago, float2 cell) { return past.SampleLevel(soft, float2(ago * .2, 0) + .5 * cell, 0); }
void flow(float2 p, float2 uv, out float4 a, out float4 b) {
    float2 e = 1 / size, m = p - pointer;
    float2 l = verdePast(uv - float2(e.x, 0), e.y).xy, r = verdePast(uv + float2(e.x, 0), e.y).xy, u = verdePast(uv - float2(0, e.y), e.y).xy, d = verdePast(uv + float2(0, e.y), e.y).xy;
    float2 c = lerp(verdePast(uv, e.y).xy, .25 * (l + r + u + d), 1 - exp(-lapse * 30));
    if (age <= 0) c = 0;
    c += lapse * (stir * .9 * exp(-dot(m, m) / .014) - c * (.9 + 60 * dot(c, c)));
    c = clamp(c, -.3, .3);
    float t = time * .06;
    float2 q = p - c - m * .50 * exp(-dot(m, m) / .045);
    float2 v = verdeField(q, t), x = ddx_fine(v) * size.y, y = ddy_fine(v) * size.y;
    a = float4(c, v);
    if (uv.y < e.y) {
        float ago = uv.x - lapse * .2;
        float4 last = past.SampleLevel(soft, .5 * e, 0), now = float4(bands.x, beat, bands.x, last.y);
        a = age <= 0 ? now : ago < 0 ? lerp(last, now, 1 - exp(-lapse * float4(12, 16, 2, 16))) : past.SampleLevel(soft, float2(ago, uv.y), 0);
    }
    b = float4(x.x, y.x, x.y, y.y);
}
void verdeSmooth(float2 uv, float2 e, out float4 a, out float4 b) {
    float2 f = float2(e.x, -e.y);
    float row = 2 * e.y;
    a = .25 * (verdePast(uv + e, row) + verdePast(uv - e, row) + verdePast(uv + f, row) + verdePast(uv - f, row));
    b = .5 * (dye.SampleLevel(soft, uv + e, 0) + dye.SampleLevel(soft, uv - e, 0));
}
float2 verdeLean(float2 p) { return float2(p.x * .86 + p.y * .5, p.y * .86 - p.x * .5); }
float3 verdeRoom(float2 p, float t, float3 beam, bool near) {
    float2 q = verdeLean(p), n = verdeLean(pointer);
    float4 x = (q.x - float4(.52, .12, beam.x, n.x)) / float4(.34, .46, .34, .118), y = (q.y - float4(-.42, .46, beam.y, n.y)) / float4(.085, .11, .22, .118);
    float4 l = exp(-x * x - y * y);
    float warm = dot(l, float4(1.7, .2, beam.z, 1.5)), cool = l.y * 1.2;
    if (near) {
        x = (q.x - float4(.30, .74, .50, 1.02)) / float4(.045, .13, .06, .15); y = (q.y - float4(-.10, .20, .52, .12)) / float4(.11, .030, .06, .45);
        l = exp(-x * x - y * y);
        warm += dot(l, float4(3, .4, 2.6, 1));
        cool += l.y * 2.8;
    } else {
        x.x = (q.x - 1.02) / .15; y.x = (q.y - .12) / .45;
        warm += exp(-x.x * x.x - y.x * y.x);
    }
    return warm * lerp(float3(1, .90, .66), float3(.85, .78, .55), light) + cool * lerp(float3(.72, .95, 1), float3(.42, .60, .62), light) + lerp(float3(.030, .046, .043), float3(1.05, 1.06, .99) - float3(.50, .42, .44) * smoothstep(-.8, .9, q.y - q.x * .3), light);
}
float3 verdeRod(float u, float wide, float2 way, float2 p, float phase, float t, float px, float blur, float3 behind, float clear, float melt, float3 beam, float2 tide) {
    float in1 = 1 - abs(u), e = in1 * wide, fade = smoothstep(1.5, 9, wide / px) * (1 - melt);
    u *= 1 - saturate(2 - 2 * fade) * u * u;
    float s = u * rsqrt(1.10 - u * u), side = .5 - .5 * dot(way * sign(u), float2(.5, .86));
    float thick = sqrt(saturate(1 - u * u)) * min(wide, .13);
    float3 glow = verdeRoom(p - way * s * .32, t, beam, blur <= 0);
    float hair = px * 1.2 + blur, vary = tide.x, swell = tide.y;
    float3 tint = exp(-thick * lerp(float3(16, 7.2, 10.5), float3(7.0, 2.6, 4.7) * (blur > 0 ? .75 : 1), light) - lerp(0, float3(.42, .16, .28), light) * u * u * u * u) * lerp(float3(.90, 1, .90), 1, light);
    float3 line3 = (e - float3(.0030, .015 + .008 * vary, .0085)) / float3(.0010 + hair, .0014 + hair, .0048);
    line3 = exp(-line3 * line3) * saturate(wide * 70 - .3) * fade * float3(.15 + 2.2 * side * side, 1.1 * (1 - side) * vary, lerp(.90, .62, light));
    float comb = in1 * 27 + phase * 4 + vary * 3, thin = saturate(1.3 - 60 * px / max(wide, 1e-3)) * exp(-in1 * 1.8) * vary * vary;
    float fine = 0;
    if (blur <= 0) {
        fine = cos(comb) * cos(comb * 1.63 + vary * 2);
        fine *= fine;
        fine *= fine * fine * thin * lerp(1, .6, light);
    }
    float3 c = (behind * clear * smoothstep(0, .012, e + .012 * melt) + glow * (1 - clear * .55)) * tint * lerp(1, lerp(float3(.02, .05, .04), float3(.20, .42, .32), light), line3.z) * (1 + 1.8 * fine);
    float2 n = way * u;
    float2 hot = float2(dot(n, float2(-.5, -.86)) - .66, dot(n, float2(.86, -.3)) - .62) / float2(.008 + .036 * swell * swell, .012 + .05 * swell);
    float gate = smoothstep(.30, .85, vary * .6 + swell * .4);
    float2 halo = exp(-abs(hot) * .22);
    hot = exp(-hot * hot);
    float2 pick = float2(gate * 2.6, (1 - gate) * (1 - gate) * .9) * (.25 + swell) * lerp(1, .6, light) * (1 + bands.z) * (blur > 0 ? .3 : 1) * lerp(.35, 1, smoothstep(-.75, -.2, p.x)) * saturate(1 - 3 * melt);
    if (blur > 0) pick.y = 0;
    c += dot(hot, pick) * float3(1, 1, .88) + dot(halo, pick) * .10 * float3(.35, .85, .60);
    c += (line3.x + line3.y) * (float3(.05, .08, .07) + glow * lerp(.9, .3, light));
    return blur > 0 ? c * lerp(1, smoothstep(0, 2 * px + blur, e), saturate(2 * fade)) : lerp(behind * lerp(lerp(.07, float3(.58, .70, .64), light), 1, melt), c, smoothstep(0, 2 * px + .05 * melt, e));
}
float3 verdeAir(float2 p, float3 c, float t, float px, float held, float drift) {
    if (drift <= 0) return c;
    held *= saturate(drift * 5);
    float2 g, i, f;
    float n;
    [branch] if (held > 0) {
        g = p * 7 + float2(sin(t * .7) * .4, t * .9); i = floor(g); f = g - i - .5;
        n = hash2(i + 3);
        float m = frac(n * 191.7), r = lerp(.03, .11, m * m * m);
        f -= (float2(frac(n * 57.3), frac(m * 91.1)) - .5) * (1 - 2.4 * r);
        [branch] if (n < .30 && dot(f, f) < r * r * 1.3) {
            float2 q = f / r, h = q - float2(-.32, -.48);
            float d = length(q), edge = 7 * px / r, face = dot(q, float2(-.5, -.86)), ring = (d - .86) / .10;
            ring = exp(-ring * ring);
            c = lerp(c, c * (1 - .75 * ring) + ring * float3(.7, 1, .85) * (saturate(face) * 1.3 + saturate(-face - .3) * .5) * (.25 + c), held * (1 - smoothstep(1 - edge, 1 + edge, d)));
            c += exp(-dot(h, h) / .018) * .9 * held;
        }
    }
    g = p * 46 + float2(3 * sin(t * .5), t * 4); i = floor(g); f = g - i - .5;
    n = hash2(i);
    [branch] if (n < .22) {
        f -= (float2(frac(n * 37.7), frac(n * 71.3)) - .5) * .7;
        c += exp(-dot(f, f) / lerp(.002, .012, frac(n * 13.7))) * (c * 2.4 + .03) * drift * (.6 + .4 * sin(time * .6 + n * 300)) * (1 + 2 * bands.z) * lerp(1, .25, light);
    }
    return c;
}
float3 scene(float2 p, float2 uv) {
    float t = time * .06, px = 1 / size.y;
    float2 e, shape = float2(size.y / size.x, 1);
    past.GetDimensions(e.x, e.y);
    e = .5 / e;
    float4 a, b, a2, b2;
    verdeSmooth(uv, e, a, b);
    float melt = sin(p.x * 3.3 + 1.6 * sin(p.y * 2.9 + t * .9) + t * .7 + a.w * 2);
    float2 bay = saturate(float2(melt, -melt) * 1.8 - .1);
    float2 tide = .5 + .5 * sin(float2(p.x * 5 - p.y * 4 + a.w * 3, p.x * 6.1 - p.y * 5.3 - t * 1.3));
    float4 heard = verdeTape(max(1 - p.x + .45 * a.w + .06 * melt, 0) * .75, 2 * e);
    float3 beam = float3(verdeLean(float2(.42 + .25 * sin(t * .8) - .10 * heard.z, .80 - .28 * heard.z)), lerp(1.5, .7, light) * heard.z);
    float steep = max(length(b.zw), .12), x = a.w * 2.7 + t * .10, k = floor(x), share = lerp(lerp(.21, .40, hash1(k + 7.7)), .485, saturate(.40 * heard.x));
    float u = ((x - k) - .5) / share, wide = share / (2.7 * steep);
    float2 way = b.zw * rsqrt(dot(b.zw, b.zw) + .10), bend = 0;
    float haze = px;
    bool front = abs(u) < 1;
    a2 = a; b2 = b;
    [branch] if (front) {
        bend = way * u * rsqrt(1.10 - u * u) * min(.06, wide) * smoothstep(0, .011 + .05 * bay.x, (1 - abs(u)) * wide);
        haze += min(1.6 * px * length(bend) / max((1 - abs(u)) * wide, px), .015);
        verdeSmooth(uv - bend * shape, e, a2, b2);
    }
    float steep2 = max(length(b2.xy), .12), x2 = a2.z * 4.2 - t * .19, k2 = floor(x2), u2 = ((x2 - k2) - .5) * 2;
    float3 c = verdeRod(u2, .5 / (4.2 * steep2), b2.xy * rsqrt(dot(b2.xy, b2.xy) + .10), p - bend, k2, t, haze, .003, 0, 0, bay.y, beam, tide) * lerp(.75, 1.1, light);
    [branch] if (front) {
        c = verdeRod(u, wide, way, p, k + 5, t, px, 0, c, .8, bay.x, beam, tide);
        c += lerp(1.2, 2.2, light) * heard.w / (1 + 2.5 * heard.w) * (1 - u * u) * (c * lerp(3.5, 1, light) + (1 - light) * float3(.05, .20, .12));
    }
    else c *= 1 - (1 - bay.x) * lerp(.93, float3(.42, .30, .36), light) * exp(-(abs(u) - 1) * wide / .016) * smoothstep(.5, share, abs(u) * share);
    c = verdeAir(p - a.xy, c, t, px, front ? saturate(5 - 5 * abs(u)) : 0, saturate(-1.8 * melt - .3));
    float loud = saturate(1.4 * heard.x) * (1 - light);
    c *= lerp(lerp(.45 - .36 * loud, .85, light), 1, smoothstep(.05, .5, uv.x - .07 * loud));
    c = max(lerp(dot(c, float3(.3, .55, .15)), c, lerp(.88, .8, light)), 0);
    float3 dark = 1 - exp(-c * lerp(1.5, 1.6, light));
    return lerp(pow(dark, .75), dark, light);
}
