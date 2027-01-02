cbuffer C : register(b0) {
  float2 res;     // render window, px
  float2 c;       // island centre, px
  float2 h;       // island half size, px
  float r;        // corner radius, px
  float s;        // px per dip
  float glass;    // 0 solid .. 1 liquid glass
  float light;    // 0 dark glass .. 1 light glass
  float hasbg;    // 1 when the desktop behind is available
  float tint;     // extra tint for text-heavy layouts
  float2 dir;     // blur direction, uv
  float fillet;   // px, rounds the corner between an attached island and the screen edge
  float blend;    // px, how far the two shapes flow into each other
  float2 c2;      // small island beside it: centre, half size and radius; no size hides it
  float2 h2;
  float r2;
  float mirror;   // 1 when the second shape is also on the other side of the first
  float over;     // 1 lets the content reach outside the glass
  float fade;     // 0 visible .. 1 gone
  float4 pour;    // a colour poured into the first shape, and how much of it
  float2 c3;      // another small island on the other side, as above
  float2 h3;
  float r3;
  float blend3;
  float low;      // 1 when only a strip of it is in sight, which needs hardly any shadow
  float orbr;     // px, corner radius of more shapes around it, 0 when there are none
  float4 orb[5];  // their centre and half size
};
Texture2D bg : register(t0);
Texture2D blurred : register(t1);
Texture2D content : register(t2);
SamplerState smp : register(s0);

struct V { float4 p : SV_Position; float2 uv : TEXCOORD0; };
V vs(uint i : SV_VertexID) {
  V o; o.uv = float2((i << 1) & 2, i & 2);
  o.p = float4(o.uv * float2(2, -2) + float2(-1, 1), 0, 1); return o;
}

float4 blur(V i) : SV_Target {
  float3 a = 0; float w = 0;
  for (int k = -8; k <= 8; k++) {
    float g = exp(-k * k / 28.0);
    a += bg.SampleLevel(smp, i.uv + dir * k, 0).rgb * g; w += g;
  }
  return float4(a / w, 1);
}

float box(float2 p, float2 h, float r) {
  float2 q = abs(p) - h + r;
  return min(max(q.x, q.y), 0) + length(max(q, 0)) - r;
}

// The island and the small ones, joined by a neck while they are close.
float sd(float2 px) {
  float a = box(px - c, h, r);
  if (h3.x >= 0.5) {
    float e = box(px - c3, h3, r3);
    float j = max(blend3, 1e-3), w = max(j - abs(a - e), 0) / j;
    a = min(a, e) - w * w * j * 0.25;
  }
  if (orbr > 0.5) {
    // They flow into the island on their way, never into each other at rest.
    float j = max(blend, 1e-3);
    [loop] for (int n = 0; n < 5; n++) {
      if (orb[n].z < 0.5) continue;
      float e = box(px - orb[n].xy, orb[n].zw, min(orbr, min(orb[n].z, orb[n].w)));
      float w = max(j - abs(a - e), 0) / j;
      a = min(a, e) - w * w * j * 0.25;
    }
  }
  if (h2.x < 0.5) return a;
  float2 q = px;
  if (mirror > 0.5) q.x = c.x + abs(px.x - c.x);
  float b = box(q - c2, h2, r2);
  float k = max(blend, 1e-3), u = max(k - abs(a - b), 0) / k;
  return min(a, b) - u * u * k * 0.25;
}

// The same joined with the screen edge above.
float shape(float2 px) {
  float d = sd(px);
  float2 u = max(fillet - float2(d, px.y), 0);
  return max(fillet, min(d, px.y)) - length(u);
}

float3 behind(float2 px, float sharp) {
  float2 uv = px / res;
  float3 soft = blurred.SampleLevel(smp, uv, 0).rgb;
  // Colours and shapes come through; writing, which differs much from what is around it, only
  // faintly, or it would mix with ours.
  float3 fine = (bg.SampleLevel(smp, uv, 0).rgb - soft) * sharp;
  return soft + fine / (1 + 9 * abs(fine));
}

// What a piece of glass looks like at a point `d` px from its edge (inside is negative) with the
// outward direction `n`. `up` runs from -1 at its top to 1, `half` is half its height, `clear` how
// much of the sharp picture shows at the edge, `fill` a colour poured into it.
float4 matter(float2 px, float up, float d, float2 n, float half_h, float tnt, float clear, float4 fill) {
  // --- Liquid glass: a convex bezel bends the desktop behind it.
  float bezel = min(18 * s, half_h);
  float t = saturate(-d / bezel);
  float bend = pow(1 - t, 2.4) * 26 * s;
  float sharp = clear * (1 - t);
  float3 g;
  g.r = behind(px - n * bend * 1.10, sharp).r;
  g.g = behind(px - n * bend, sharp).g;
  g.b = behind(px - n * bend * 0.90, sharp).b;
  float lum = dot(g, float3(0.2126, 0.7152, 0.0722));
  g = saturate(lerp(lum.xxx, g, 1.4));
  float k = lerp(0.36, 0.52, tnt) * lerp(0.72, 1, t);
  g = lerp(g, lerp(float3(0.045, 0.05, 0.065), float3(1, 1, 1), light), k);
  // Black writing has to be readable also over the dark parts of a mostly bright picture.
  float now = dot(g, float3(0.2126, 0.7152, 0.0722));
  g = lerp(g, 1, light * saturate((0.70 - now) / (1.0001 - now)));
  float ga = 1;
  if (hasbg < 0.5) { g = float3(0.10, 0.105, 0.125); ga = 0.86; }

  g = lerp(g, fill.rgb, saturate(fill.a * lerp(0.95, 1.15, light)));
  if (hasbg < 0.5) ga = lerp(ga, 1, fill.a);

  float2 L = normalize(float2(-0.45, -0.9));
  float facing = dot(n, L);
  float spec = pow(saturate(facing), 2) + 0.55 * pow(saturate(-facing), 3);
  float rim = smoothstep(-1.5 * s, -0.3 * s, d);
  g += rim * (0.10 + 0.62 * spec);
  g += exp(d / (4.5 * s)) * 0.13 * spec;
  g -= exp(d / (7 * s)) * 0.10 * light * (1 - spec) * (1 - rim);
  g = saturate(g);

  // --- Solid: opaque near-black with a hairline edge.
  float3 so = float3(0.035, 0.035, 0.042) + 0.02 * saturate(-up);
  so = lerp(so, fill.rgb, fill.a);
  so += rim * (0.07 + 0.10 * saturate(facing));

  float3 col = lerp(so, g, glass);
  float a = lerp(1, ga, glass);
  return float4(col * a, a);
}

// --- Controls of glass in or on the glass of a window, see `Gfx::piece`.
cbuffer P : register(b2) {
  float4 pat[32];   // centre and half size, px
  float4 plook[32]; // corner radius, share of its colour, visibility, brightness; below 0 a bubble
  float4 ptone[32]; // its colour
  float pieces;
  float3 prest;
};
float2 outward(float2 q, float2 z, float rad) {
  float2 e = float2(1, 0);
  float2 g = float2(box(q + e.xy, z, rad) - box(q - e.xy, z, rad), box(q + e.yx, z, rad) - box(q - e.yx, z, rad));
  return g / max(length(g), 1e-3);
}
// Those that lie under the writing.
float4 under(float2 px, float4 o) {
  [loop] for (int k = 0; k < (int)pieces; k++) {
    float2 q = px - pat[k].xy, z = pat[k].zw;
    float e = box(q, z, plook[k].x);
    if (plook[k].w >= 0 && e < 1) {
      float fill = plook[k].y;
      float4 t = matter(px, q.y / z.y, e, outward(q, z, plook[k].x), min(z.y, 9 * s), 0, 0.4, float4(ptone[k].rgb, fill));
      // Set off from the glass it lies in.
      float lift = lerp(0.075, 0.055 * (1 - light), glass) * (1 - fill) + 0.075 * plook[k].w;
      t.rgb = min(t.rgb + lift * t.a, t.a);
      t.rgb *= 1 - glass * light * 0.07 * (1 - fill);
      t *= saturate(0.5 - e) * plook[k].z;
      o = t + o * (1 - t.a);
    }
  }
  return o;
}
// Bubbles lie on top and bend what is under them, writing included.
float4 bubbles(float2 px, float4 o, float4 all) {
  [loop] for (int k = 0; k < (int)pieces; k++) {
    float2 q = px - pat[k].xy, z = pat[k].zw;
    float e = box(q, z, plook[k].x), a = plook[k].z;
    if (plook[k].w < 0 && e < 9 * s && a > 0.01) {
      float2 n = outward(q, z, plook[k].x);
      float t = saturate(-e / min(z.y, 11 * s));
      float4 ct = content.SampleLevel(smp, (px - n * pow(1 - t, 2) * 5 * s) / res, 0);
      float4 b = ct + o * (1 - ct.a);
      float facing = dot(n, normalize(float2(-0.45, -0.9)));
      float spec = pow(saturate(facing), 2) + 0.7 * pow(saturate(-facing), 3);
      float rim = smoothstep(-1.6 * s, -0.3 * s, e);
      b.rgb += 0.14 + rim * (0.20 + 0.65 * spec) + exp(e / (4 * s)) * 0.22 * spec;
      b.rgb -= light * 0.13 * exp(e / (5 * s)) * (1 - spec) * (1 - rim * 0.4);
      b = float4(saturate(b.rgb), max(b.a, 0.9));
      float d = max(box(q - float2(0, 2 * s), z, plook[k].x), 0) / (6 * s);
      all = lerp(all, float4(0, 0, 0, 1), 0.26 * exp(-d * d * 2.2) * saturate(0.5 + e) * a);
      all = lerp(all, b, saturate(0.5 - e) * a);
    }
  }
  return all;
}

float4 window(V i, bool more) {
  float2 p = i.p.xy - c;
  float d = fillet > 0.5 ? shape(i.p.xy) : sd(i.p.xy);
  float inside = saturate(0.5 - d);

  // Soft drop shadow, only outside the shape.
  float ds = max(sd(i.p.xy - float2(0, 5 * s * (1 - 0.7 * low))), 0) / (13 * s * (1 - 0.6 * low));
  float sh = 0.30 * (1 - 0.7 * low) * exp(-ds * ds * 2.2);

  float2 e = float2(1, 0);
  float2 q = i.p.xy;
  float2 n = fillet > 0.5
    ? float2(shape(q + e.xy) - shape(q - e.xy), shape(q + e.yx) - shape(q - e.yx))
    : float2(sd(q + e.xy) - sd(q - e.xy), sd(q + e.yx) - sd(q - e.yx));
  n /= max(length(n), 1e-3);

  float4 fill = pour;
  if (h2.x >= 0.5 && mirror < 0.5) fill.a *= smoothstep(-6 * s, 6 * s, box(q - c2, h2, r2) - box(p, h, r));
  if (h3.x >= 0.5) fill.a *= smoothstep(-6 * s, 6 * s, box(q - c3, h3, r3) - box(p, h, r));
  float4 body = matter(i.p.xy, p.y / h.y, d, n, h.y, tint, 0.75, fill);
  if (more) body = under(i.p.xy, body);

  float4 ct = content.Load(int3(i.p.xy, 0));
  float4 glassy = ct + body * (1 - ct.a);
  if (more) glassy = bubbles(i.p.xy, body, glassy);
  float4 outside = float4(0, 0, 0, sh);
  outside = lerp(outside, ct + outside * (1 - ct.a), over);

  return (glassy * inside + outside * (1 - inside)) * (1 - fade);
}
float4 ps(V i) : SV_Target { return window(i, false); }
// With controls of glass.
float4 rich(V i) : SV_Target { return window(i, true); }

// --- Many small pieces of glass in one window, see `ui/controls.rs`.
cbuffer T : register(b1) {
  float4 tile[32];  // centre and half size, px
  float4 look[32];  // corner radius, share of the accent colour, visibility, brightness under the pointer
  float3 accent;
  float count;
  float boxed;      // 0 loose pieces over a blur .. 1 one box, as in `ps`
  float3 rest;
};

// The pieces run together into one box: they swell, necks form between them, and the whole
// takes the shape of the box.
float fluid(float2 px) {
  float u = 1e5, k = max(34 * s * smoothstep(0, 0.5, boxed), 1e-3);
  [loop] for (int j = 0; j < (int)count; j++) {
    float e = box(px - tile[j].xy, tile[j].zw, look[j].x);
    float w = max(k - abs(u - e), 0) / k;
    u = min(u, e) - w * w * k * 0.25;
  }
  return lerp(u, box(px - c, h, r), count < 0.5 ? 1 : smoothstep(0.1, 1, boxed));
}

float4 tiles(V i) : SV_Target {
  float2 px = i.p.xy, p = px - c;
  float d = box(p, h, r);
  float4 ct = content.Load(int3(px, 0));

  // Loose: only a blur that fades out towards the edge.
  float soft = smoothstep(0, -16 * s, d);
  float3 b = behind(px, 0);
  b = lerp(b, lerp(float3(0.03, 0.03, 0.045), float3(1, 1, 1), light), 0.22);
  float ba = lerp(0.80, hasbg < 0.5 ? 0.45 : 1, glass) * soft;
  if (glass < 0.5 || hasbg < 0.5) b = float3(0.03, 0.03, 0.036);
  float4 o = float4(b * ba, ba);

  float near = 1e5; int m = 0; float sh = 0, pour = 0;
  int n = (int)count;
  [loop] for (int k = 0; k < n; k++) {
    float e = box(px - tile[k].xy, tile[k].zw, look[k].x);
    float q = max(box(px - tile[k].xy - float2(0, 2 * s), tile[k].zw, look[k].x), 0) / (7 * s);
    sh = max(sh, 0.20 * exp(-q * q * 2.2) * look[k].z);
    pour = max(pour, look[k].y * smoothstep(16 * s * saturate(4 * boxed) + 1, 0, e));
    if (e < near) { near = e; m = k; }
  }
  o = float4(0, 0, 0, sh) + o * (1 - sh);
  if (n > 0 && near < 1) {
    float2 q = px - tile[m].xy, e = float2(1, 0), z = tile[m].zw;
    float2 g = float2(box(q + e.xy, z, look[m].x) - box(q - e.xy, z, look[m].x), box(q + e.yx, z, look[m].x) - box(q - e.yx, z, look[m].x));
    g /= max(length(g), 1e-3);
    float4 t = matter(px, q.y / z.y, near, g, min(z.y, 11 * s), 0, 0.5, float4(accent, look[m].y));
    // Solid pieces stand out from the solid ground.
    t.rgb = min(t.rgb + ((1 - glass) * (1 - look[m].y) * 0.075 + look[m].w * 0.07) * t.a, t.a);
    t *= saturate(0.5 - near) * look[m].z;
    o = t + o * (1 - t.a);
  }

  if (boxed > 0.002) {
    float2 e = float2(1, 0);
    float f = fluid(px);
    float2 g = float2(fluid(px + e.xy) - fluid(px - e.xy), fluid(px + e.yx) - fluid(px - e.yx));
    g /= max(length(g), 1e-3);
    float inside = saturate(0.5 - f), t = smoothstep(0, 1, boxed);
    float ds = max(lerp(f, box(p - float2(0, 5 * s), h, r), t), 0) / (13 * s);
    float4 fill = float4(accent, pour * saturate(1 - 2.2 * boxed));
    float4 one = matter(px, p.y / h.y, f, g, lerp(11 * s, h.y, t), tint * t, lerp(0.5, 0.75, t), fill) * inside + float4(0, 0, 0, 0.30 * exp(-ds * ds * 2.2)) * (1 - inside);
    float mixed = smoothstep(0, 0.22, boxed);
    o = lerp(o, one, mixed);
    o = lerp(o, under(px, o), lerp(1, inside, mixed));
    // What is written on it stays on the glass.
    ct *= lerp(1, inside, mixed);
  } else {
    o = under(px, o);
  }
  return bubbles(px, o, ct + o * (1 - ct.a)) * (1 - fade);
}
