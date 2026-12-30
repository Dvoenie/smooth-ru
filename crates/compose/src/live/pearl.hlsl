float pearl_day(float speed) { return round(speed * 13750.987) / 13750.987; }
float2 pearl_roam(float speed, float reach, float start) { float a = time * pearl_day(speed / reach) + start; return reach * float2(cos(a), sin(a)); }
static const float2 pearl_eddy[6] = { float2(-.55, .22), float2(.12, .30), float2(.60, .26), float2(-.16, -.24), float2(.44, -.30), float2(-.78, -.34) };
float3 pearl_rise(float2 p) {
    float2 i = floor(p), f = p - i, d = 6 * f * (1 - f);
    f = f * f * (3 - 2 * f);
    float2 x = 50 * frac(float2(i.x, i.x + 1) * .3183099 + .713), y = 50 * frac(float2(i.y, i.y + 1) * .3678794 + .113);
    float4 h = float4(x, x), k = y.xxyy;
    h = frac(h * k * (h + k));
    float2 s = lerp(h.xz, h.yw, f.x), w = h.yw - h.xz;
    return float3(lerp(s.x, s.y, f.y), lerp(w.x, w.y, f.y) * d.x, (s.y - s.x) * d.y);
}
float2 pearl_silk(float2 uv, float2 full, out float2x2 bend) {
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
float4 pearl_crisp(Texture2D<float4> t, float2 uv, float2 full) {
    float2 x = clamp(uv * full, 2.5, full - 2.5) - .5, i = floor(x), f = x - i;
    float2 w0 = f * (-.5 + f * (1 - .5 * f)), w1 = 1 + f * f * (-2.5 + 1.5 * f), w2 = f * (.5 + f * (2 - 1.5 * f)), w3 = f * f * (-.5 + .5 * f), w = w1 + w2;
    float2 m = (i + .5 + w2 / w) / full, a = (i - .5) / full, b = (i + 2.5) / full;
    float4 s = float4(t.SampleLevel(soft, float2(m.x, a.y), 0).xyzw) * w.x * w0.y + t.SampleLevel(soft, float2(a.x, m.y), 0) * w0.x * w.y + t.SampleLevel(soft, m, 0) * w.x * w.y + t.SampleLevel(soft, float2(b.x, m.y), 0) * w3.x * w.y + t.SampleLevel(soft, float2(m.x, b.y), 0) * w.x * w3.y;
    return s / (w.x * w.y + w.x * (w0.y + w3.y) + w.y * (w0.x + w3.x));
}
float2 pearl_exact(float2 uv, float2 full) {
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
float2 pearl_drive(float2 p, float t, out float4 bend) {
    float2 v = 0;
    bend = 0;
    [unroll] for (int i = 0; i < 6; i++) {
        float2 q = p - pearl_eddy[i] - .13 * float2(sin(t * pearl_day(.050 + .011 * i) + i * 2.1), cos(t * pearl_day(.043 + .009 * i) + i * 1.3));
        float wide = .20 + .05 * sin(i * 2.4), tight = 1 / (wide * wide);
        float force = .038 * exp(.5 - .5 * dot(q, q) * tight) * ((i & 1) * 2 - 1.0) * (.75 + .25 * sin(t * pearl_day(.037 + .0074 * i) + i)) / wide;
        float2 spun = float2(-q.y, q.x) * force;
        v += spun;
        bend += float4(0, force, -force, 0) - spun.xyxy * q.xxyy * tight;
    }
    return v;
}
float2 pearl_drive(float2 p, float t) { float4 bend; return pearl_drive(p, t, bend); }
void pearl_fluid(float2 p, float2 uv, out float4 a, out float4 b) {
    float2 e = 1 / size, shape = float2(size.y / size.x, 1), wide = 5.5 * e;
    [branch] if (age <= 0) {
        float2 x = p, sum = 0;
        float left = 1;
        [loop] for (int i = 0; i < 110 + int(age); i++) {
            float2 mid = x - .25 * pearl_drive(x, time - i * .5);
            x -= .5 * pearl_drive(mid, time - i * .5 - .25);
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
    float2 here = pearl_drive(p, time, bend) * (1 + .7 * bands.x), go = c.xy + here;
    a = pearl_crisp(past, uv - go * lapse * shape, size);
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
    float2 moved = (pearl_exact(uv - go * lapse * shape, size) - go * lapse) * exp(-lapse / 26.0);
    b.xy = f16tof32(f32tof16(moved));
    b.zw = moved - b.xy;
}
void flow(float2 p, float2 uv, out float4 a, out float4 b) {
    pearl_fluid(p, uv, a, b);
}
float pearl_fade(float reach) { return smoothstep(.55, .12, reach); }
float3 scene(float2 p, float2 uv) {
    float2 full;
    dye.GetDimensions(full.x, full.y);
    float2x2 bend;
    float2 q = p + pearl_silk(uv, full, bend), slow = pearl_roam(.010, 3, 1), quick = pearl_roam(.016, 3, 4);
    float reach = sqrt(dot(bend[0], bend[0]) + dot(bend[1], bend[1])) / full.y, px = 1 / size.y;
    float2x2 kb = mul(float2x2(.8, -.6, .6, .8), bend), ob = mul(float2x2(.5, .866, -.866, .5), bend);
    float2 k = float2(.8 * q.x - .6 * q.y, .6 * q.x + .8 * q.y), o = float2(.5 * q.x + .866 * q.y, -.866 * q.x + .5 * q.y);
    float3 low = pearl_rise(k * 1.7 + slow), mid = pearl_rise(o * 3.6 + quick), bed = pearl_rise(o * 2.1 + slow.yx), skin = pearl_rise(k * 9 + quick.yx);
    float2 lowward = mul(low.yz, kb) * 1.7, midward = mul(mid.yz, ob) * 3.6, bedward = mul(bed.yz, ob) * 2.1;
    float keep = pearl_fade(reach * 9);
    float h = low.x * .62 + mid.x * .38, river = bed.x * .72 + mid.x * .28;
    float2 riverward = bedward * .72 + midward * .28, g = lowward * .62 + midward * .30 + mul(skin.yz, kb) * 9 * .035 * keep;
    float slope = max(length(riverward), 1e-3);
    float side = smoothstep(.50, -.80, p.x + .2 * p.y);
    float gap = (abs(river - .5) - .012 - .045 * side) / slope, shore = smoothstep(-.6 * px, 1.2 * px, gap);
    float steps = river * 17 + h * 3, level = floor(steps), rank = hash1(level * 7.31 + 2.2), part = steps - level;
    float rate = length(riverward * 17 + (lowward * .62 + midward * .38) * 3), dense = rate * px, crush = 1 / (1 + 160 * dense * dense);
    float after = (part - .25 - .5 * rank) / rate, spare = frac(level * .5) * 2;
    float mask = smoothstep(.20, .46, low.x + .3 * (rank - .5)) * smoothstep(.0002, .0010, slope * px) * smoothstep(lerp(.165, .050, spare), lerp(.075, .018, spare), dense);
    float lip = exp(-after * after / (px * px * 1.4 + 2e-7)) * mask, fall = after > 0 ? exp(-after / .016) * mask * saturate(4 - 4 * part) : 0;
    float touch = near(p, .17);
    g += riverward / slope * .9 * exp(-max(gap, 0) / .012) * clamp((river - .5) / .012, -1, 1);
    g *= crush / (1 + .22 * length(g));
    shore = lerp(.8, shore, crush);
    float3 n = normalize(float3(-g * .55, 1)), toward = normalize(float3(.55, -.62, .56));
    float diffuse = saturate(dot(n, toward)), shine = saturate(dot(n, normalize(toward + float3(0, 0, 1))));
    float2 far = (p - float2(.42, -.08)) * float2(.8, 1);
    float pool = exp(-dot(far, far) * (1.7 - .3 * bands.x)) * (1 + .20 * beat) + .45 * touch;
    float satin = pow(shine, 9), hot = pow(shine, 90);
    float phase = 6.2832 * (h * 2.2 + river * .8 + n.x * .62 - n.y * .44 + p.x * .36 - p.y * .24 + time * pearl_day(.094) / 6.2832 + .22 * touch + .05 * bands.x);
    float2 wheel;
    sincos(phase + .5 * cos(phase), wheel.y, wheel.x);
    float4 lobe = float4(max(wheel, 0), max(-wheel, 0));
    lobe *= lobe;
    float3 rainbow = lobe.x * float3(.90, .17, .42) + lobe.y * float3(.34, .21, .92) + lobe.z * float3(.07, .60, .60) + lobe.w * lerp(float3(.70, .20, .46), float3(.98, .62, .27), smoothstep(.20, .60, satin));
    float rich = saturate(.58 + .40 * smoothstep(.25, .60, mid.x) + .15 * bands.y);
    float tone = diffuse * diffuse * lerp(.6, 1.15, h);
    float spark = 0;
    [branch] if (reach < .012 && shine > .55) {
        float2 cell = q * 70, id = floor(cell);
        float seed = hash2(id);
        spark = smoothstep(.955, 1, seed) * smoothstep(.20, .02, length(cell - id - .3 - .4 * frac(seed * float2(711, 1931)))) * smoothstep(.0008, .0016, reach) * pearl_fade(reach * 40) * satin * (.5 + .5 * sin(time * pearl_day(.9) + seed * 900)) * (1 + 3 * bands.z) * shore;
    }
    float3 c;
    [branch] if (light > .5) {
        c = lerp(float3(.93, .92, .94), 1 - .56 * (1 - rainbow), .50 + .42 * rich) * lerp(.62, 1.10, saturate(tone * 1.5));
        c += float3(1, .95, .88) * (.10 * satin + .22 * hot);
        c *= (1 - .22 * fall) * (1 - .30 * lip);
        c = lerp(lerp(float3(.030, .085, .110), float3(.095, .040, .190), saturate(.5 + .5 * wheel.y)) * (.7 + 1.6 * satin), c, shore);
    } else {
        c = lerp(float3(.30, .29, .38), rainbow, rich) * (.035 + .20 * tone + .46 * satin * lerp(.5, 1, h));
        c += float3(.30, .27, .28) * satin * satin;
        c += float3(1, .78, .54) * .5 * hot * smoothstep(.5, .7, mid.x);
        c *= (.17 + 1.3 * pool) * (1 - .5 * fall);
        c += lip * (.03 + .26 * pool) * float3(1, .93, .88) * (.25 + satin);
        c += spark * float3(1, .72, .42) * (.15 + pool);
        c /= 1 + 1.1 * dot(c, float3(.3, .5, .2));
        c = lerp(float3(.0022, .0016, .0055) + rainbow * .05 * satin * pool, c, shore);
    }
    return sqrt(c);
}
