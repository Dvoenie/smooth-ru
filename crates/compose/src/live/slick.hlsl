float slick_day(float speed) { return round(speed * 13750.987) / 13750.987; }
float2 slick_roam(float speed, float reach, float start) { float a = time * slick_day(speed / reach) + start; return reach * float2(cos(a), sin(a)); }
static const float2 slick_eddy[6] = { float2(.30, -.22), float2(.62, .20), float2(.05, .28), float2(-.30, -.08), float2(.85, -.35), float2(-.62, .34) };
float3 slick_rise(float2 p) {
    float2 i = floor(p), f = p - i, d = 6 * f * (1 - f);
    f = f * f * (3 - 2 * f);
    float2 x = 50 * frac(float2(i.x, i.x + 1) * .3183099 + .713), y = 50 * frac(float2(i.y, i.y + 1) * .3678794 + .113);
    float4 h = float4(x, x), k = y.xxyy;
    h = frac(h * k * (h + k));
    float2 s = lerp(h.xz, h.yw, f.x), w = h.yw - h.xz;
    return float3(lerp(s.x, s.y, f.y), lerp(w.x, w.y, f.y) * d.x, (s.y - s.x) * d.y);
}
float2 slick_silk(float2 uv, float2 full, out float2x2 bend) {
    float2 x = lerp(6, full - 6, uv), i = floor(x), f = x - i;
    float2 w[3] = { .5 * (1 - f) * (1 - f), .5 + f * (1 - f), .5 * f * f }, k[3] = { f - 1, 1 - 2 * f, f }, s = 0, along = 0, up = 0;
    [unroll] for (int n = 0; n < 9; n++) {
        float4 c = dye.Load(int3(int2(i) + int2(n % 3, n / 3) - 1, 0));
        float2 d = c.xy + c.zw;
        s += d * w[n % 3].x * w[n / 3].y;
        along += d * k[n % 3].x * w[n / 3].y;
        up += d * w[n % 3].x * k[n / 3].y;
    }
    along *= (full.x - 12) * size.y / size.x;
    up *= full.y - 12;
    bend = float2x2(1 + along.x, up.x, along.y, 1 + up.y);
    return s;
}
float4 slick_crisp(Texture2D<float4> t, float2 uv, float2 full) {
    float2 x = clamp(uv * full, 2.5, full - 2.5) - .5, i = floor(x), f = x - i;
    float2 w0 = f * (-.5 + f * (1 - .5 * f)), w1 = 1 + f * f * (-2.5 + 1.5 * f), w2 = f * (.5 + f * (2 - 1.5 * f)), w3 = f * f * (-.5 + .5 * f), w = w1 + w2;
    float2 m = (i + .5 + w2 / w) / full, a = (i - .5) / full, b = (i + 2.5) / full;
    float4 s = float4(t.SampleLevel(soft, float2(m.x, a.y), 0).xyzw) * w.x * w0.y + t.SampleLevel(soft, float2(a.x, m.y), 0) * w0.x * w.y + t.SampleLevel(soft, m, 0) * w.x * w.y + t.SampleLevel(soft, float2(b.x, m.y), 0) * w3.x * w.y + t.SampleLevel(soft, float2(m.x, b.y), 0) * w.x * w3.y;
    return s / (w.x * w.y + w.x * (w0.y + w3.y) + w.y * (w0.x + w3.x));
}
float2 slick_exact(float2 uv, float2 full) {
    float2 x = clamp(uv * full, 2.5, full - 2.5) - .5, i = floor(x), f = x - i;
    float2 w[4] = { f * (-.5 + f * (1 - .5 * f)), 1 + f * f * (-2.5 + 1.5 * f), f * (.5 + f * (2 - 1.5 * f)), f * f * (-.5 + .5 * f) };
    float2 wide[4] = { (1 - f) * (1 - f) * (1 - f) / 6, (4 + f * f * (3 * f - 6)) / 6, (1 + 3 * f * (1 + f * (1 - f))) / 6, f * f * f / 6 };
    float2 s = 0, calm = 0;
    [unroll] for (int n = 0; n < 16; n++) {
        float4 c = dye.Load(int3(int2(i) + int2(n & 3, n >> 2) - 1, 0));
        s += (c.xy + c.zw) * w[n & 3].x * w[n >> 2].y;
        calm += (c.xy + c.zw) * wide[n & 3].x * wide[n >> 2].y;
    }
    return lerp(s, calm, smoothstep(.0006, .006, length(s - calm)));
}
float2 slick_drive(float2 p, float t, out float4 bend) {
    float2 v = 0;
    bend = 0;
    [unroll] for (int i = 0; i < 6; i++) {
        float2 q = p - slick_eddy[i] - .13 * float2(sin(t * slick_day(.050 + .011 * i) + i * 2.1), cos(t * slick_day(.043 + .009 * i) + i * 1.3));
        float wide = .20 + .05 * sin(i * 2.4), tight = 1 / (wide * wide);
        float force = .042 * exp(.5 - .5 * dot(q, q) * tight) * ((i & 1) * 2 - 1.0) * (.75 + .25 * sin(t * slick_day(.037 + .0074 * i) + i)) / wide;
        float2 spun = float2(-q.y, q.x) * force;
        v += spun;
        bend += float4(0, force, -force, 0) - spun.xyxy * q.xxyy * tight;
    }
    return v;
}
float2 slick_drive(float2 p, float t) { float4 bend; return slick_drive(p, t, bend); }
void slick_fluid(float2 p, float2 uv, out float4 a, out float4 b) {
    float2 e = 1 / size, shape = float2(size.y / size.x, 1), wide = 5.5 * e;
    [branch] if (age <= 0) {
        float2 x = p, sum = 0;
        float left = 1;
        [loop] for (int i = 0; i < 110 + int(age); i++) {
            float2 mid = x - .25 * slick_drive(x, time - i * .5);
            x -= .5 * slick_drive(mid, time - i * .5 - .25);
            float now = left * exp(-.5 / 26.0);
            sum += (left - now) * x;
            left = now;
        }
        a = 0;
        x = sum + left * x - p;
        b.xy = f16tof32(f32tof16(x));
        b.zw = x - b.xy;
        return;
    }
    float4 c = past.SampleLevel(soft, uv, 0), ring = 0;
    float2 slope = 0;
    float spread = 0;
    [unroll] for (int i = 0; i < 8; i++) {
        float2 way;
        sincos(i * PI / 4 + .2, way.y, way.x);
        float4 s = past.SampleLevel(soft, clamp(uv + way * wide, 2.5 * e, 1 - 2.5 * e), 0);
        ring += s;
        slope += way * s.z;
        spread += dot(way, s.xy);
    }
    ring /= 8;
    float2 safe = clamp(uv, 4.5 * e, 1 - 4.5 * e);
    float4 tight = .25 * (past.SampleLevel(soft, safe + float2(2, .5) * e, 0) + past.SampleLevel(soft, safe + float2(-.5, 2) * e, 0) + past.SampleLevel(soft, safe - float2(2, .5) * e, 0) + past.SampleLevel(soft, safe - float2(-.5, 2) * e, 0));
    float4 bend;
    float2 here = slick_drive(p, time, bend) * (1 + .7 * bands.x), go = c.xy + here;
    a = slick_crisp(past, uv - go * lapse * shape, size);
    a.xy -= lapse * (bend.xy * go.x + bend.zw * go.y);
    float step = lapse * 135 / 5.5 * .25;
    a.z = lerp(a.z, ring.z, .85) * exp(-lapse * 3) - step * spread;
    a.xy -= step * slope;
    a.xy = lerp(lerp(a.xy, tight.xy, 1 - exp(-lapse * 12)), ring.xy, 1 - exp(-lapse * 6.0));
    a.xy *= exp(-lapse * .25);
    float2 m = p - pointer;
    float touch = exp(-dot(m, m) / .014);
    a.xy += (1 - exp(-lapse * 5 * touch * saturate(length(stir) * 3))) * (stir * .36 - here - a.xy);
    a.xy = clamp(a.xy, -.7, .7);
    go = a.xy + here;
    float2 moved = (slick_exact(uv - go * lapse * shape, size) - go * lapse) * exp(-lapse / 26.0);
    b.xy = f16tof32(f32tof16(moved));
    b.zw = moved - b.xy;
}
static const int slick_drops = 18;
float slick_size(int i, out float turn) {
    float n = time / (46 + 3 * (i % 7)) + frac(i * .618) * 9, f = n - floor(n);
    turn = floor(n) % 97;
    return f < .03 ? 0 : (.0045 + .014 * pow(frac(turn * .7548 + i * .5698), 3)) * smoothstep(.03, .16, f) * smoothstep(1, .88, f);
}
void flow(float2 p, float2 uv, out float4 a, out float4 b) {
    int2 cell = int2(uv * size);
    [branch] if (cell.y == 0 && cell.x < slick_drops) {
        float round, r = slick_size(cell.x, round);
        a = past.Load(int3(cell, 0));
        float2 at = a.xy + dye.Load(int3(cell, 0)).xy;
        if (age <= 0 || r <= 0) at = float2(lerp(-.30, .5 * size.x / size.y, sqrt(hash1(round * 1.7 + cell.x * 5.3))), hash1(round * 2.9 + cell.x * 3.1) - .5);
        float2 v = slick_drive(at, time) + past.SampleLevel(soft, at * float2(size.y / size.x, 1) + .5, 0).xy;
        at += lapse * (v * .55 + .006 * float2(sin(cell.x * 2.4), cos(cell.x * 2.4)));
        a = float4(f16tof32(f32tof16(at)), r, 0);
        b = float4(at - a.xy, 0, 0);
        return;
    }
    slick_fluid(p, uv, a, b);
    a.w = age <= 0 ? 0 : min(a.w, 1) * exp(-lapse / 7);
    float nearest = 1.8;
    [loop] for (int i = 0; i < slick_drops; i++) {
        float3 s = past.Load(int3(i, 0, 0)).xyz;
        nearest = min(nearest, length(p - s.xy) / max(s.z, 1e-4));
    }
    a.w = max(a.w, 2 * smoothstep(1.8, .3, nearest));
}
float slick_fade(float reach) { return smoothstep(.55, .12, reach); }
float3 scene(float2 p, float2 uv) {
    float2 full;
    dye.GetDimensions(full.x, full.y);
    float trace = past.SampleLevel(soft, lerp(6, full - 6, uv) / full, 0).w;
    float2 bead = 0;
    [branch] if (trace > .01) {
        float3 all = 0;
        float2 x = lerp(6, full - 6, uv), i = floor(x), f = x - i;
        float2 w[3] = { .5 * (1 - f) * (1 - f), .5 + f * (1 - f), .5 * f * f }, k[3] = { f - 1, 1 - 2 * f, f };
        [unroll] for (int n = 0; n < 9; n++) all += past.Load(int3(int2(i) + int2(n % 3, n / 3) - 1, 0)).w * float3(w[n % 3].x * w[n / 3].y, k[n % 3].x * w[n / 3].y, w[n % 3].x * k[n / 3].y);
        trace = all.x;
        bead = all.yz * full.y / size.y;
    }
    float2 slow = slick_roam(.013, 3, 1), quick = slick_roam(.020, 3, 4);
    float2x2 bend;
    float2 m = slick_silk(uv, full, bend), q = p + m;
    float reach = sqrt(dot(bend[0], bend[0]) + dot(bend[1], bend[1])) / full.y;
    float2 k = float2(.8 * q.x - .6 * q.y, .6 * q.x + .8 * q.y), o = float2(.5 * q.x + .866 * q.y, -.866 * q.x + .5 * q.y);
    float2x2 kb = mul(float2x2(.8, -.6, .6, .8), bend), ob = mul(float2x2(.5, .866, -.866, .5), bend);
    float3 vein = slick_rise(k.yx * 6.1 + quick), one = slick_rise(k * 2.2 + slow), two = slick_rise(o * 3.7 + quick.yx);
    float2 veinward = mul(vein.zy, kb) * 6.1, fineward = 0;
    float body = one.x * .5 + two.x * .3 + vein.x * .2, coast = saturate((q.x + .25 * q.y + .50) / .85);
    float mass = (body - .5) * 1.75 - .22 + .53 * coast * coast * (3 - 2 * coast), fine = 0;
    float2 massward = 1.75 * (mul(one.yz, kb) * 1.1 + mul(two.yz, ob) * 1.11 + veinward * .2) + .53 * 6 * coast * (1 - coast) / .85 * mul(float2(1, .25), bend);
    [branch] if (mass > -.06) {
        float3 g = slick_rise(o * 13 + slow.yx) * .5 * slick_fade(reach * 13);
        fine = g.x - .25 * slick_fade(reach * 13);
        fineward = mul(g.yz, ob) * 13;
        [branch] if (reach < .02) {
            float keep = .32 * slick_fade(reach * 27);
            g = slick_rise(k * 27 + quick) * keep;
            fine += g.x - .5 * keep;
            fineward += mul(g.yz, kb) * 27;
        }
        [branch] if (reach < .0072 && mass > 0) {
            float keep = .22 * slick_fade(reach * 76) * saturate(mass * 20);
            g = slick_rise(o * 58 + quick.yx) * keep;
            fine += g.x - .5 * keep;
            fineward += mul(g.yz, ob) * 58;
        }
    }
    float mote = 0;
    [branch] if (mass < .02 && abs(reach - .0064) < .0056) {
        float2 g = q * 64, h = floor(g);
        float seed = frac(52.9829189 * frac(dot(h, float2(.06711056, .00583715))));
        [branch] if (seed > .982) mote = smoothstep(.982, 1, seed) * smoothstep(.22, .05, length(g - h - .3 - .4 * frac(seed * float2(711, 1931)))) * slick_fade(reach * 40) * smoothstep(.0008, .0016, reach);
    }
    mass += .16 * fine;
    massward += .16 * fineward;
    float px = 1 / size.y, wide = length(massward) * px * 1.5;
    float2 low = float2(-.03, -.02) - wide, span = float2(.53, .08) + 2 * wide, part = saturate((mass - low) / span), rise = part * part * (3 - 2 * part), steep = 6 * part * (1 - part) / span;
    float deep = 0;
    float2 slope = 0;
    [branch] if (part.y > 0) {
        float gap = vein.x - .47 + .05 * fine, thin = dot(veinward, veinward) * px * px;
        float shade = lerp(1, lerp(.25, 1, smoothstep(.005, .10, sqrt(gap * gap + thin))), slick_fade(reach * 13)) * smoothstep(.085, .035, reach);
        deep = (180 * rise.x * (1 + 1.2 * fine) + 60 * rise.y) * shade;
        slope = ((180 * steep.x * (1 + 1.2 * fine) + 60 * steep.y) * massward + 216 * rise.x * fineward) * shade;
    }
    float trail = min(trace, 1), hole = smoothstep(1.08, 1.60, trace), swell = 0;
    [branch] if (bands.x > 0) swell = (24 + 32 * sin(body * 26 - time * slick_day(1.1))) * bands.x;
    slope *= 1 + swell / 160 * step(deep, 160);
    deep += 105 * trail * trail * (1 - hole) + swell * smoothstep(0, 160, deep);
    float touch = near(p, .15);
    deep += touch * lerp(13, 75, smoothstep(20, 160, deep));
    deep = min(deep, 250 + (deep - 250) * .6);
    bead *= hole;
    slope /= 9000;
    float sheen = .72, lit = 0;
    [branch] if (deep > .5 || light > .5) {
        float2 sky = sin(p * float2(2.3, 3.1) + 1.4 * p.yx + m.yx + 1.2 * slow);
        sheen += .46 * sky.x * sky.y;
        slope *= smoothstep(1.1, .8, trace);
        lit = dot(slope, float2(-.6, -.8)) / sqrt(1 + dot(slope, slope)) * (1 + .8 * bands.z);
    }
    sheen += .35 * touch + .30 * beat * smoothstep(-.2, .5, p.x);
    float gleam = saturate(-dot(bead, float2(.6, .8)) * 6);
    float3 c = 0;
    float glint = 0;
    [branch] if (deep > .5) {
        float3 turn = 4 * PI * 1.46 * deep / float3(645, 545, 450);
        float blur = length(slope) * px * .048;
        float3 film = .5 - .5 * cos(turn) * exp(-deep * deep / 7e5 - blur * blur);
        c = film * film * (1.15 - .15 * film);
        float moss = max(c.g - max(c.r, c.b), 0), lemon = max(min(c.r, c.g) - c.b, 0);
        c += moss * float3(0, -.55, .30) + lemon * float3(.06, -.30, -.02);
        c.g += .05 * c.b;
        c = lerp(c, dot(c, float3(.3, .55, .15)), .15);
        glint = saturate(lit) * saturate(lit) * smoothstep(8, 90, deep);
        glint *= glint * glint * (1 + 3 * bands.z);
    }
    [branch] if (light > .5) {
        float3 water = float3(.60, .68, .74) * (.80 + .35 * sheen);
        c = water * lerp(1, .30 + 1.05 * c, smoothstep(15, 150, deep) * (1 - hole)) * (1 + .30 * lit);
        c += .25 * glint + gleam * gleam * .5;
    } else {
        c *= sheen * lerp(.16, 1, smoothstep(50, 200, deep)) * (1 - hole) * (1 + .55 * lit);
        c += .10 * glint * float3(1, .93, .82) + gleam * gleam * .25 * float3(.8, .9, 1);
        c += float3(.00062, .00092, .00138) * (1 + .5 * touch) + mote * float3(.10, .12, .15) * (1 + 2 * bands.z);
    }
    return sqrt(c);
}
