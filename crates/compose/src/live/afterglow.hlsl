static const float3 afterglow_reach[5] = { float3(.50, .62, 9), float3(.85, .85, 6), float3(.90, .90, 2.4), float3(.95, .90, 1.4), float3(2.3, 1.9, .62) };
static const float afterglow_open[5] = { 0, 1.4, 2.2, 1.4, 0 };
static const float afterglow_deep[5] = { 0, .2, .3, .1, 0 };
float4 afterglow_wave(float4 a, float4 b) { return .6 * sin(time * a + b) + .4 * sin(time * a * 1.618 + b * 2.3 + 1.7); }
void afterglow_power(float3 c[5], out float3 m[5]) {
    m[0] = c[0];
    m[1] = 4 * (c[1] - c[0]);
    m[2] = 6 * (c[0] - 2 * c[1] + c[2]);
    m[3] = 4 * (c[3] - 3 * c[2] + 3 * c[1] - c[0]);
    m[4] = c[0] - 4 * c[1] + 6 * c[2] - 4 * c[3] + c[4];
}
float3 afterglow_curve(float3 m[5], float t) { return (((m[4] * t + m[3]) * t + m[2]) * t + m[1]) * t + m[0]; }
float3 afterglow_eye(float2 p) {
    float ratio = size.x / size.y, squeeze = lerp(1, ratio / 1.7778, .7);
    return float3(p.x / squeeze - .296 + ratio / (6 * squeeze), p.y, 1);
}
float afterglow_second() { return smoothstep(-.10, .55, sin(time * .0173 + 1.2) + .35 * sin(time * .041)); }
float4 afterglow_shape(float away, float seed, out float3 u[5], out float3 v[5]) {
    float3 c[5], r[5];
    float4 slow = afterglow_wave(float4(.0190, .0243, .031, .027), seed * float4(1, 1.7, 1, 1) + float4(0, 4.2, 1, 2));
    float leave = .15 + 1.45 * slow.x, turned = 5.1 + 2.3 * slow.y;
    float2 heart = float2(.36, .0) + float2(.16, .13) * slow.zw;
    [loop] for (int i = 0; i < 5; i++) {
        float s, k; sincos(leave + turned * (1 - i * .25), s, k);
        float3 o = afterglow_reach[i];
        r[i] = float3(-k, -s, 0);
        c[i] = float3(heart + o.xy * float2(k, s) * (1 + .26 * afterglow_wave(.057 - .004 * i, i * 2.1 + seed).x), o.z * away);
    }
    float2 last = normalize(c[4].xy - c[3].xy);
    r[4].xy = float2(last.y, -last.x);
    [loop] for (int n = 0; n < 5; n++) {
        float s, k; float2 lean = afterglow_wave(float4(.067, .079, 0, 0), n * float4(.35, .5, 0, 0) + float4(5, 1, 0, 0) + seed).xy;
        sincos(.40 * lean.x, s, k);
        float2 side = r[n].xy;
        r[n] = float3(k * side.x - s * side.y, s * side.x + k * side.y, afterglow_deep[n]) * (n ? .93 : .30) * (1 + .16 * bands.x + .30 * lean.y) * pow(1 / cos(turned * .125), afterglow_open[n]);
        c[n] = float3(c[n].xy * c[n].z, c[n].z) - .5 * r[n];
    }
    afterglow_power(c, u); afterglow_power(r, v);
    float least = 9;
    float2 span = float2(9, -9);
    float4 box = float4(9, 9, -9, -9);
    [loop] for (int h = 0; h <= min(size.y, 40); h++) {
        float3 A = afterglow_curve(u, h / 40.0), B = afterglow_curve(v, h / 40.0);
        float4 z = max(A.z + float4(-.10, .85, -.35, 1.08) * B.z, .05);
        float4 x = (A.x + float4(-.10, .85, -.35, 1.08) * B.x) / z, y = (A.y + float4(-.10, .85, -.35, 1.08) * B.y) / z;
        float2 far = x.xy + 2 * max(abs(y.xy) - .5, 0);
        least = min(least, min(far.x, far.y));
        box = float4(min(box.xy, float2(min(x.z, x.w), min(y.z, y.w))), max(box.zw, float2(max(x.z, x.w), max(y.z, y.w))));
        float3 C = afterglow_curve(u, (h + 10) / 70.0) + .4 * afterglow_curve(v, (h + 10) / 70.0);
        float core = C.y / C.z;
        span = float2(min(span.x, core), max(span.y, core));
    }
    float2 push = float2(max(0, -.26 - least), max(0, -.38 - span.x) - max(0, span.y - .30));
    [loop] for (int w = 0; w < 5; w++) { u[w].xy += push * u[w].z; v[w].xy += push * v[w].z; }
    return clamp(box + push.xyxy + float4(-.03, -.03, .03, .03), -9, 9);
}
float3 afterglow_get(int i) { return past.Load(int3(i, 0, 0)).xyz + dye.Load(int3(i, 0, 0)).xyz; }
float2 afterglow_at(float f[9], float t) {
    float v = f[8], g = 0;
    for (int i = 7; i >= 0; i--) { g = g * t + v; v = v * t + f[i]; }
    return float2(v, g);
}
float3 afterglow_bend(float f[9], float t) {
    float v = f[8], g = 0, h = 0;
    for (int i = 7; i >= 0; i--) { h = h * t + g; g = g * t + v; v = v * t + f[i]; }
    return float3(v, g, 2 * h);
}
float afterglow_run(float t) {
    float4 pulse = past.Load(int3(21, 0, 0));
    float2 d = (t - pulse.xz) / .075;
    return dot(exp(-d * d), pulse.yw);
}
float3 afterglow_noise(float3 x, float3 y) {
    float3 i = floor(x), j = floor(y), f = x - i, g = y - j, sum = 0;
    f = f * f * (3 - 2 * f); g = g * g * (3 - 2 * g);
    [loop] for (int k = 0; k < 4; k++) {
        int2 o = int2(k & 1, k >> 1);
        float3 a = frac((i + o.x) * .1031), b = frac((j + o.y) * .1031), d = a * (b + 33.33) + b * (a + 33.33) + a * (a + 33.33);
        sum += frac((a + b + 2 * d) * (a + d)) * (o.x ? f : 1 - f) * (o.y ? g : 1 - g);
    }
    return sum;
}
void afterglow_sheet(int base, float3 eye, float t, float gain, float paint, inout float3 sum, inout float3 film) {
    float3 A = afterglow_get(base + 14), B = afterglow_get(base + 19);
    [loop] for (int i = 3; i >= 0; i--) { A = A * t + afterglow_get(base + 10 + i); B = B * t + afterglow_get(base + 15 + i); }
    float3 w3 = cross(eye, B);
    float w = -dot(cross(eye, A), w3) / max(dot(w3, w3), 1e-9), z = A.z + w * B.z;
    if (w < -.35 || w > 1.08 || z < .05) return;
    float blur = z / size.y / max(length(w3), 1e-4);
    float swap = .5 + .5 * sin(t * 5 + .6 - time * .05 + base);
    float run = afterglow_run(t);
    float3 wide = afterglow_noise(float3(t * 7 - time * .05, w * 4.5 + time * .03, w * 80), float3(base + 3.5, t * 8 + 3 + base, t * 30 - time * 1.6));
    float swell = wide.x, patch = wide.y;
    float x = w - .40 - .05 * (swell - .5), away = sqrt(x * x + .0009) - .03;
    float3 cold = lerp(float3(.045, .125, .150), float3(.060, .085, .190), swap);
    float3 warm = lerp(lerp(float3(.250, .050, .105), float3(.250, .088, .100), paint), float3(.280, .105, .060), swap);
    float3 c = exp(-away / (lerp(cold, warm, smoothstep(-.03, .03, x)) * (.62 + .95 * swell) * (1.05 + .35 * bands.x + .60 * run) + blur));
    c *= smoothstep(-.35, .05, w) * (1 - smoothstep(.62, 1.08, w));
    float u = w + .16 * (patch - .5) * (.4 + t), comb = smoothstep(.22, .75, patch) * saturate(1 - blur * 25);
    float2 fine = afterglow_noise(float3(u * 23 - time * .09, u * 118 + time * .13, 0), float3(t * 4 + 7, t * 7, 0)).xy;
    float n1 = fine.x, n2 = fine.y;
    float strand = lerp(1, .18 + 1.6 * n1 * n1 + .25 * n1, comb) * lerp(1, .55 + .9 * n2, comb * saturate(1 - blur * 80));
    float wire = pow(n1, 6) * (.5 + n2) * comb;
    float spark = pow(wide.z, 6) * bands.z * 15 * saturate(1 - blur * 40);
    float glow = (.50 + 1.0 * swell) * (1 + .12 * bands.x + .6 * beat);
    float3 o = glow * (c * strand + c * c * lerp(.35, 1.75, n2 * (.4 + 1.2 * n1)) * .75) + c * (wire * 2 + spark + run * 2);
    gain *= smoothstep(0, .30, t) * smoothstep(1, .86, t);
    if (paint < .5) { sum += o * gain; return; }
    float lip = blur * 1.4 + .002, sheet = smoothstep(-lip, lip, w - .03);
    float top = max(c.r, max(c.g, c.b));
    float3 hue = pow(c / max(top, 1e-3), .42);
    hue = lerp(dot(hue, float3(.3, .5, .2)), hue, .84) * lerp(1, .74 + .50 * strand, .75 * (1 - top * top));
    hue *= lerp(lerp(.66, .88, smoothstep(.30, .50, w)), 1, saturate(top * 1.5 - .1));
    film *= lerp(1, hue, sheet * saturate(top * 2.4 + .25 * (1 - smoothstep(.6, 1.05, w))) * .94 * gain);
    film *= 1 - (1 - sheet) * exp(-max(.03 - w, 0) / .085) * float3(.30, .31, .25) * gain;
    sum += (c * c * (1.1 + .8 * n2) + c * (spark + wire + run * 1.6) + .55 * smoothstep(lip * 2 + .006, 0, abs(w - .03 - lip))) * sheet * gain;
}
void afterglow_ribbon(int base, float3 eye, float paint, inout float3 sum, inout float3 film) {
    float4 box = past.Load(int3(base + 20, 0, 0));
    if (any(eye.xy < box.xy) || any(eye.xy > box.zw)) return;
    float f[9];
    for (int i = 0; i < 9; i++) f[i] = dot(eye, afterglow_get(base + i));
    const int N = 6;
    float2 was = float2(f[0], f[1]); float t0 = 0;
    int all_n = min(size.y, N);
    [loop] for (int n = 1; n <= all_n; n++) {
        float t1 = n / (float)N, te = t1, gain = 1, d = 0;
        float2 now = afterglow_at(f, t1);
        int hits = (was.x < 0) != (now.x < 0) ? 1 : 0;
        float t = t0 + (t1 - t0) * was.x / (was.x - now.x);
        if (!hits && was.y * now.y < 0 && was.x * was.y < 0) {
            float low = t0, high = t1;
            float3 v = 0;
            te = t0 + (t1 - t0) * was.y / (was.y - now.y);
            [loop] for (int k = 0; k < 4; k++) {
                v = afterglow_bend(f, te);
                if (v.x * was.x < 0) break;
                if (v.y * was.y > 0) low = te; else high = te;
                float next = te - v.y / v.z;
                te = next > low && next < high ? next : .5 * (low + high);
            }
            if (v.x * was.x < 0) {
                d = sqrt(2 * abs(v.x / v.z));
                hits = 2;
                t = max(te - d, .5 * (t0 + te));
            } else {
                float3 G = 0;
                [loop] for (int m = 8; m >= 0; m--) G = G * te + afterglow_get(base + m);
                gain = 2 * exp(-abs(v.x) / max(length(G.xy), 1e-6) / .004);
                hits = gain > .01 ? 1 : 0;
                t = te;
            }
        }
        [loop] for (int h = 0; h < hits; h++) {
            float low = h ? te : t0, high = h ? t1 : te, side = h ? -was.x : was.x;
            if (h) t = min(te + d, .5 * (t1 + te));
            [loop] for (int i = 0; i < 6 && gain == 1; i++) {
                float2 v = afterglow_at(f, t);
                if (v.x * side > 0) low = t; else high = t;
                float next = t - v.x / v.y;
                bool done = abs(next - t) < 8e-4;
                t = done || (next > low && next < high) ? next : .5 * (low + high);
                if (done) break;
            }
            afterglow_sheet(base, eye, t, gain, paint, sum, film);
        }
        was = now; t0 = t1;
    }
}
float3 afterglow_faint(float3 eye) {
    float4 box = past.Load(int3(52, 0, 0));
    float3 sum = 0, film = 1;
    if (any(eye.xy < box.xy) || any(eye.xy > box.zw)) return 0;
    float f[9], was = 0;
    for (int i = 0; i < 9; i++) f[i] = dot(eye, afterglow_get(32 + i));
    int count = min(size.y, 40);
    [loop] for (int n = 0; n <= count; n++) {
        float t = n / 40.0, now = f[8];
        for (int k = 7; k >= 0; k--) now = now * t + f[k];
        if (n && (was < 0) != (now < 0)) afterglow_sheet(32, eye, t - now / (now - was) / 40, 1, 0, sum, film);
        was = now;
    }
    return sum;
}
float3 afterglow_halo(float3 eye) {
    float3 u[5], v[5], sum = 0;
    for (int i = 0; i < 5; i++) { v[i] = afterglow_get(15 + i); u[i] = afterglow_get(10 + i) + .4 * v[i]; }
    float2 was = u[0].xy / max(u[0].z, .1);
    [loop] for (int n = 1; n <= 10; n++) {
        float t = n / 10.0;
        float3 P = afterglow_curve(u, t); P.z = max(P.z, .1); P.xy /= P.z;
        float2 step = P.xy - was, d = eye.xy - .5 * (P.xy + was);
        float r = .035 + .045 / P.z, reach = length(step);
        float3 tone = lerp(float3(.16, .42, 1), float3(1, .30, .26), smoothstep(-r, r, dot(d, float2(step.y, -step.x)) / max(reach, 1e-4)));
        d /= r;
        sum += tone * min(reach, .3) / (r * pow(1 + dot(d, d), 1.5)) * smoothstep(.05, .3, t) * (1 + 1.6 * afterglow_run(t));
        was = P.xy;
    }
    return sum;
}
void flow(float2 p, float2 uv, out float4 a, out float4 b) {
    int2 at = int2(uv * size);
    a = b = 0;
    if (at.y > 0) {
        if (age <= 0) return;
        float here = afterglow_second();
        if (here > 0) a.rgb = min(afterglow_faint(afterglow_eye(p)), 8) * here;
        if (all(uv < .3334)) b.rgb = afterglow_halo(afterglow_eye((uv * 3 - .5) * float2(size.x / size.y, 1)));
        return;
    }
    if (at.x > 52 || (at.x > 23 && at.x < 32)) return;
    float dt = min(lapse, .034);
    if (at.x == 21) {
        a = age <= 0 ? float4(2, 0, 2, 0) : past.Load(int3(21, 0, 0));
        if (beat > .45 && min(a.x, a.z) > .34) { if (a.x > a.z) a.xy = float2(.08, beat); else a.zw = float2(.08, beat); }
        a.xz = min(a.xz + dt * (.24 + .75 * a.xz), 2);
        return;
    }
    if (at.x > 21 && at.x < 24) {
        float4 s = age <= 0 ? float4(pointer, 0, 0) : past.Load(int3(22, 0, 0));
        float grown = age <= 0 ? 0 : past.Load(int3(23, 0, 0)).x;
        bool here = pointer.x < 1.9;
        if (here && grown < .02) s = float4(pointer, 0, 0);
        if (here) s.zw += dt * (70 * (pointer - s.xy) - 11 * s.zw); else s.zw *= exp(-3 * dt);
        s.zw = clamp(s.zw, -3, 3); s.xy = clamp(s.xy + dt * s.zw, -3, 3);
        a = at.x == 22 ? s : lerp(grown, here ? 1 : 0, 1 - exp(-dt * (here ? 4 : 1.5)));
        return;
    }
    float3 u[5], v[5], x = 0;
    bool main = at.x < 32;
    float4 box = afterglow_shape(main ? 1 : 1.7, main ? 0 : 5, u, v);
    int i = at.x & 31;
    if (i == 20) { a = box; return; }
    if (i < 9) { [loop] for (int j = max(0, i - 4); j <= min(i, 4); j++) x += cross(u[j], v[i - j]); }
    else if (i < 20) x = i < 15 ? u[i - 10] : v[i - 15];
    float3 high = f16tof32(f32tof16(x));
    a.xyz = high; b.xyz = x - high;
}
float3 scene(float2 p, float2 uv) {
    float4 hand = past.Load(int3(22, 0, 0)); float held = past.Load(int3(23, 0, 0)).x;
    float2 m = p - hand.xy;
    float close = held * exp(-dot(m, m) / .022);
    float2 q = p - m * close * .62 - hand.zw * close * .07;
    float2 low = float2(q.x * size.y / size.x, q.y) + .5; low.y = max(low.y, .004);
    float3 second = past.Sample(soft, low).rgb * .42, halo = dye.Sample(soft, clamp(low, .006, .996) / 3).rgb;
    float3 sum = 0, film = 1;
    afterglow_ribbon(0, afterglow_eye(q), light, sum, film);
    float grain = hash2(uv * size + 17.5) + hash2(uv * size + 131.5) - 1;
    if (light < .5) {
        float calm = lerp(.10, 1, max(smoothstep(-.36, -.08, p.x * size.y / size.x), close));
        float3 lit = calm * (1 + .4 * close) * (sum + second + halo * .010 * (1 + .5 * bands.x));
        float peak = max(lit.r, max(lit.g, max(lit.b, 1e-4)));
        float3 c = pow(lit / peak, 1.6 / 2.2) * pow(.88 * peak / (peak + 1.15), 1 / 2.2);
        return c + grain * .10 * c * (1.15 - c);
    }
    float3 day = lerp(float3(.865, .868, .872), float3(.965, .935, .895), smoothstep(-.9, .7, p.x - .6 * p.y));
    float thick = max(second.r, max(second.g, second.b));
    film *= lerp(1, lerp(.85, 1, pow(second / max(thick, 1e-3), .5)), saturate(thick * 2.2) * .8);
    film *= 1 - (1 - halo / max(max(halo.r, halo.g), max(halo.b, 1e-3))) * saturate(halo * .05).g * .5;
    float3 c = day * film;
    c = lerp(c, 1, saturate((min(sum.r, min(sum.g, sum.b)) - .35) * .75));
    return c + grain * .028;
}
