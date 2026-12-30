float prismNoise(float2 p, float t) {
    float2 i = floor(p), f = p - i, u = f * f * f * (f * (f * 6 - 15) + 10);
    float4 x = frac((i.x + float4(0, 1, 0, 1)) * .1031), y = frac((i.y + float4(0, 0, 1, 1)) * .1137);
    float4 d = x * (y + 33.33) + y * (x + 17.71) + x * y * 9.7, h = frac((x + y * 1.7 + d) * (d + 3.17));
    float4 g = frac(h + t * (.10 + .13 * frac(h * 7.3))) * 2 - 1, k = frac(g * .5 + .75) * 2 - 1;
    float4 v = 4 * (g * (1 - abs(g)) * (f.x - float4(0, 1, 0, 1)) + k * (1 - abs(k)) * (f.y - float4(0, 0, 1, 1)));
    v.xy = lerp(v.xy, v.zw, u.y);
    return lerp(v.x, v.y, u.x);
}
float3 prismWave(float3 x) { x = frac(x) * 2 - 1; return 4 * x * (1 - abs(x)); }
float3 prismGather(float3 s, float3 mid, float wide, float2 rib) {
    s += rib.x * (prismWave(s * 3.7 + rib.y) * .043 + prismWave(s * 9.7 - rib.y * 2.3) * .018);
    s -= mid;
    return s * rsqrt(1 + s * s / (wide * wide));
}
float3 prismCount(float3 x, float3 k, float3 mid, float wide, float2 rib) {
    float3 h = .5 * x, y = abs(h), d = h * h + k * k * k, way = h < 0 ? -1 : 1;
    float3 u = pow(y + sqrt(max(d, 0)) + 1e-6, 1 / 3.);
    float3 s = way * (u - k / u);
    if (all(d >= 0)) return prismGather(s, mid, wide, rib);
    float3 m = sqrt(max(-k, 1e-6)), v = min(y / (m * m * m), 1);
    float3 o = sqrt(1 - v) * (1.5707288 + v * (-.2121144 + v * (.074261 - v * .0187293))) / 3, z = o * o;
    float3 c = 1 - z * (.5 - z * (.0416666 - z * .00138)), n = 1.7320508 * o * (1 - z * (.1666666 - z * .00833));
    float3 hi = d < 0 ? 2 * m * way * c : s;
    return prismGather(hi, mid, wide, rib) + (d < 0 ? prismGather(-m * way * (c + n), mid, wide, rib) - prismGather(-m * way * (c - n), mid, wide, rib) : 0);
}
float3 prismFold(float2 q, float fringe, float blur, float3 mid, float wide, float2 rib) {
    float3 l = float3(-1, 0, 1), x = q.x + l * fringe, k = (q.y - l * fringe * .8) / 3;
    float w = blur + fringe * .75;
    return max(prismCount(x + w, k, mid, wide, rib) - prismCount(x - w, k, mid, wide, rib), 0) / (2 * w);
}
float3 prismMass(float3 x, float3 k) {
    float3 h = .5 * x, y = abs(h), d = h * h + k * k * k;
    float3 u = pow(y + sqrt(max(d, 0)) + 1e-6, 1 / 3.);
    float3 one = u - k / u, m = sqrt(max(-k, 1e-6)), v = min(y / (m * m * m), 1);
    float3 o = sqrt(1 - v) * (1.5707288 + v * (-.2121144 + v * (.074261 - v * .0187293))) / 3, z = o * o;
    float3 c = 1 - z * (.5 - z * (.0416666 - z * .00138)), n = 1.7320508 * o * (1 - z * (.1666666 - z * .00833));
    float3 p = d < 0 ? 2 * m * c : one, q = m * (c + n), r = m * (c - n);
    p *= p; q *= q; r *= r;
    float3 e = 1.5 * k;
    return p * (.75 * p + e) + (d < 0 ? q * (.75 * q + e) - r * (.75 * r + e) : 0);
}
float3 prismMist(float2 q, float fringe, float w) {
    float3 l = float3(-1, 0, 1), x = q.x + l * fringe, k = (q.y - l * fringe * .8) / 3;
    return max(prismMass(x + w, k) + prismMass(x - w, k) - 2 * prismMass(x, k), 0) / (w * w);
}
float4 prismTape(float ago) {
    float2 e;
    past.GetDimensions(e.x, e.y);
    return past.SampleLevel(soft, float2(ago * .2 + .5 / e.x, .5 / e.y), 0);
}
float4 prismPast(float2 uv, float row) { return past.SampleLevel(soft, float2(uv.x, max(uv.y, 1.5 * row)), 0); }
struct PrismGlass { float2 at; float fringe, blur; float3 mid; float wide; float2 rib; float gain; };
PrismGlass prismPane(int n, float2 q, float2 w, float fine, float t) {
    PrismGlass g;
    float2 r;
    float4 heard;
    if (n == 0) {
        r = mul(q - float2(.34 + .16 * sin(t * .31 + .4), .02 + .14 * sin(t * .23)) + w * .36, turn(.42 + t * .20));
        heard = prismTape(abs(r.x) * .9);
        r.y /= 1 + .10 * heard.x;
        float open = saturate(-r.x);
        g.at = float2(r.y * 3.4 + r.x * r.x * .8, r.x * 2.6 + .25 * sin(t * 1.3) - heard.x * .07 + fine * .35);
        g.fringe = .022 + .15 * open; g.blur = .003 + .04 * open; g.mid = float3(.45, .1, -.35); g.wide = .5; g.rib = float2(.4, r.x * .8);
        g.gain = .62 * exp(-pow(r.x + .1, 2) * 1.6);
    } else if (n == 1) {
        r = mul(q - float2(.22 + .20 * sin(t * .27 + 5.5), .30 + .12 * sin(t * .37 + 1)) + w.yx * .42, turn(-2.5 - t * .15));
        heard = prismTape(.25 + abs(r.x) * .9);
        r.y /= 1 + .10 * heard.x;
        g.at = float2(r.y * 3 - r.x * r.x * .9, r.x * 2.2 + .3 * sin(t * 1.7 + 2) - heard.x * .06 - fine * .4);
        g.fringe = .04; g.blur = .006; g.mid = float3(-.4, 0, .4); g.wide = .4; g.rib = float2(.35, r.x * .6);
        g.gain = .42 * exp(-pow(r.x + .2, 2) * 2.4);
    } else {
        r = mul(q - float2(.66 + .12 * sin(t * .19 + 1), -.30 + .16 * sin(t * .29 + 5)) + w * float2(-.3, .36), turn(1.25 + t * .11));
        heard = prismTape(.45 + abs(r.x) * .7);
        r.y /= 1 + .12 * heard.x;
        g.at = float2(r.y * 7 + r.x * r.x * 2, r.x * 2.4 - .4 + .3 * sin(t * 1.1 + 4) + fine * .5);
        g.fringe = .022; g.blur = .006; g.mid = float3(.2, .05, -.1); g.wide = .5; g.rib = float2(.7, r.x);
        g.gain = .24 * exp(-r.x * r.x * 1.5 - r.y * r.y * 3);
    }
    g.gain *= 1 + .35 * heard.x + 4 * heard.w / (1 + 3 * heard.w);
    return g;
}
void prismWarp(float2 q, float t, out float2 w, out float fine) {
    w = float2(prismNoise(q * 1.3 + float2(3.1, t * .5), t), prismNoise(q * 1.3 + float2(-7.7, 5.2 - t * .4), t * 1.1));
    fine = prismNoise(q * 3.1 + w * 1.5, t * 1.7);
}
float2 prismLens(float2 p, float2 uv, float2 e) {
    float2 m = p - pointer;
    float2 s = .5 * (prismPast(uv + e, 2 * e.y).xy + prismPast(uv - e, 2 * e.y).xy);
    return p - s - m * exp(-dot(m, m) / .035) * .42;
}
bool prismEdge(PrismGlass g) {
    float2 k = max(-(g.at.y + float2(1, -1) * g.fringe * .8) / 3, 0), d = 2 * k * sqrt(k) - abs(g.at.x);
    float w = g.blur + .004 + g.fringe * .75, reach = g.fringe + .04;
    return g.gain > .004 && k.x > .01 && max(d.x, d.y) > -w - reach && min(d.x, d.y) < 4 * w + reach;
}
float3 prismCore(PrismGlass g) {
    float3 l = float3(-1, 0, 1), k = max(-(g.at.y - l * g.fringe * .8) / 3, 1e-4), s = sqrt(k), x = g.at.x + l * g.fringe, d = 2 * k * s - abs(x);
    float w = g.blur + .004 + g.fringe * .75;
    float n = w * .2;
    float3 z = (s * (x < 0 ? 1 : -1) - g.mid) / g.wide, y = rsqrt(1 + z * z);
    float3 sharp = (sqrt(max(d + n, 0)) - sqrt(max(d - n, 0))) / n - (sqrt(max(d + w, 0)) - sqrt(max(d - w, 0))) / w;
    return g.gain * .5 * sharp * rsqrt(3 * s) * y * y * y * smoothstep(.02, .12, k) * saturate(g.gain * 60 - .3) * saturate(4 - d / w);
}
void flow(float2 p, float2 uv, out float4 a, out float4 b) {
    float2 e = 1 / size, far = e * 1.5;
    float4 c = prismPast(uv, e.y);
    float4 m = .25 * (prismPast(uv + float2(far.x, 0), e.y) + prismPast(uv - float2(far.x, 0), e.y) + prismPast(uv + float2(0, far.y), e.y) + prismPast(uv - float2(0, far.y), e.y));
    if (age <= 0) c = m = 0;
    c = lerp(c, m, 1 - exp(-lapse * 26));
    float2 q = p - pointer;
    c.zw += lapse * (stir * 5.5 * exp(-dot(q, q) / .016) - c.xy * (5 + 900 * dot(c.xy, c.xy)));
    c.zw *= exp(-lapse * 3.2);
    c.xy += c.zw * lapse;
    a = clamp(c, -.3, .3);
    if (uv.y < e.y) {
        float ago = uv.x - lapse * .2;
        float4 last = past.SampleLevel(soft, .5 * e, 0), now = float4(bands.x, beat, bands.z, last.y);
        a = age <= 0 ? now : ago < 0 ? lerp(last, now, 1 - exp(-lapse * float4(9, 15, 9, 15))) : past.SampleLevel(soft, float2(ago, uv.y), 0);
    }
    float t = time * .038, fine, deep = prismTape(.6).x;
    float2 w;
    q = prismLens(p, uv, .5 * e);
    prismWarp(q, t, w, fine);
    float2 r = mul(q - float2(-.50, .22) + w * .6, turn(2.9));
    float mark = 0;
    float3 veil = (1 + .5 * deep) * .17 * exp(-dot(r, r) * 1.8) * prismMist(float2(r.y * 2.6 + r.x * r.x, r.x * 2 - .7 - .12 * deep + .4 * sin(t * .9 + 1) + fine * .3), .13, .24) * (.5 + .5 * smoothstep(float3(-.5, -.8, -1), float3(.6, .4, .1), r.x));
    r = mul(q - float2(.78, .30) + w.yx * .5, turn(.25));
    veil += (1 + .5 * deep) * .20 * exp(-dot(r, r) * 3) * prismMist(float2(r.y * 3 - r.x * r.x, r.x * 2 - .6 - .12 * deep + .4 * sin(t * 1.2 + 5)), .10, .16);
    [unroll] for (int i = 0; i < 3; i++) {
        PrismGlass g = prismPane(i, q, w, fine, t);
        [branch] if (g.gain > .006) veil += g.gain * prismFold(g.at, g.fringe, g.blur + .004, g.mid, g.wide, g.rib);
        if (prismEdge(g)) mark += 1u << i;
    }
    b = float4(max(veil - .012, 0), mark + .9 * smoothstep(-.25, .35, fine));
}
float3 prismSparks(float2 p, float2 lean, float scale, float seed, float share) {
    float2 g = float2(.8 * p.x - .6 * p.y, .6 * p.x + .8 * p.y) * scale + seed * 7.3 + time * .012 * float2(1, -.6), i = floor(g), f = g - i - .5;
    float n = hash2(i + seed);
    float3 lit = 0;
    [branch] if (n < share) {
        float m = hash2(i + 17.3 + seed);
        float4 h = frac(float4(n, n, m, m) * float4(91.7, 337.1, 57.3, 123.1));
        f -= (float2(m, h.z) - .5) * .6;
        lean = float2(.8 * lean.x - .6 * lean.y, .6 * lean.x + .8 * lean.y);
        float2 q = float2(dot(f, lean), dot(f, float2(-lean.y, lean.x)));
        q.y += q.x * (h.y - .5) * .6 + q.x * q.x * (h.x - .5) * 1.5;
        float thin = lerp(.012, .035, h.w * h.w), len = thin * (1 + 9 * h.x * h.x);
        float3 u = q.y / thin + float3(-.45, 0, .45), r = q.x * q.x / (len * len) + u * u;
        float3 tint = h.z < .35 ? float3(1, .42, .16) : h.z < .65 ? float3(.16, .75, .80) : float3(1, .92, .80);
        float2 rim = saturate(4 - 8 * abs(g - i - .5));
        lit = saturate((share - n) * 12) * (saturate(1.6 - r) + .10 * rcp(1 + r * (.05 + r * .004)) * rim.x * rim.y) * tint * lerp(.12, 2.6, h.y * h.y * h.y) * (.55 + .45 * sin(time * (.25 + .5 * m) + n * 90));
    }
    return lit;
}
float3 scene(float2 p, float2 uv) {
    float t = time * .038;
    float2 e, m = p - pointer;
    past.GetDimensions(e.x, e.y);
    float mark = dye.Load(int3(uv * e, 0)).a, flock = frac(mark) / .9;
    e = .5 / e;
    float2 q = prismLens(p, uv, e);
    float3 c = .25 * (dye.SampleLevel(soft, uv + e, 0).rgb + dye.SampleLevel(soft, uv - e, 0).rgb + dye.SampleLevel(soft, uv + float2(e.x, -e.y), 0).rgb + dye.SampleLevel(soft, uv + float2(-e.x, e.y), 0).rgb);
    uint edges = (uint)mark;
    [branch] if (edges) {
        float2 w;
        float fine;
        prismWarp(q, t, w, fine);
        [unroll] for (int i = 0; i < 3; i++) [branch] if (edges >> i & 1) c += prismCore(prismPane(i, q, w, fine, t));
    }
    c = max(mul(c, float3x3(1.08, .40, .08, .24, .74, .44, -.02, .42, .90)), 0);
    float glow = dot(c, float3(.3, .5, .2));
    c = max(lerp(glow, c, 1.15), 0);
    float2 lean = normalize(float2(1, .3 + prismWave(q.x * .366 - q.y * .493 + t * .159).x));
    c += (prismSparks(q, lean, 7, 1, .46 + .4 * bands.z) * 1.5 + prismSparks(q, lean, 17, 2, .44 + .5 * bands.z)) * (.12 + .5 * bands.z + 2.2 * glow / (1 + glow * 1.5 * bands.z)) * lerp(flock, 1, .7 * bands.z) * (1 + 2.5 * bands.z);
    c *= lerp(.5, 1, smoothstep(.05, .5, uv.x));
    float far = length(m), touch = exp(-far * far / .035);
    float3 rim = (far - .15 + float3(.012, 0, -.012)) / .020;
    c += exp(-rim * rim) * .16 * pow(saturate(.5 + .5 * dot(m, float2(.8, .6)) / max(far, 1e-4)), 3);
    float loud = .35 * prismTape(.2).x;
    c *= (1 + touch * .8) * (1 - .50 * loud) * lerp(1, .74, smoothstep(.62, 1, uv.x));
    float top = max(c.r, max(c.g, c.b));
    float3 dark = 1 - exp(-c * 1.6);
    dark *= lerp(.6, 1, dark);
    dark *= 1 - (.10 + .04 * loud) * smoothstep(.45, .95, dot(dark, float3(.21, .72, .07)));
    [branch] if (light > 0) {
        float3 day = lerp(float3(.91, .90, .875), float3(.66, .70, .75), smoothstep(-.6, 1.1, q.x * .5 + q.y + .3 * flock));
        day = day * lerp(.66, 1, smoothstep(.05, .65, uv.x)) * exp(-(top - c) * float3(.85, .80, .70)) + c * .22;
        dark = lerp(dark, min(day, 1), light);
    }
    return dark;
}
