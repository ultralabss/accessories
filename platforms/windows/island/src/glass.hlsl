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

// The island and the small one, joined by a neck while they are close.
float sd(float2 px) {
  float a = box(px - c, h, r);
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
  return lerp(blurred.SampleLevel(smp, uv, 0).rgb, bg.SampleLevel(smp, uv, 0).rgb, sharp);
}

float4 ps(V i) : SV_Target {
  float2 p = i.p.xy - c;
  float d = fillet > 0.5 ? shape(i.p.xy) : sd(i.p.xy);
  float inside = saturate(0.5 - d);

  // Soft drop shadow, only outside the shape.
  float ds = max(sd(i.p.xy - float2(0, 5 * s)), 0) / (13 * s);
  float sh = 0.30 * exp(-ds * ds * 2.2);

  float2 e = float2(1, 0);
  float2 q = i.p.xy;
  float2 n = fillet > 0.5
    ? float2(shape(q + e.xy) - shape(q - e.xy), shape(q + e.yx) - shape(q - e.yx))
    : float2(sd(q + e.xy) - sd(q - e.xy), sd(q + e.yx) - sd(q - e.yx));
  n /= max(length(n), 1e-3);

  // --- Liquid glass: a convex bezel bends the desktop behind it.
  float bezel = min(18 * s, h.y);
  float t = saturate(-d / bezel);
  float bend = pow(1 - t, 2.4) * 26 * s;
  float sharp = 0.75 * (1 - t);
  float3 g;
  g.r = behind(i.p.xy - n * bend * 1.10, sharp).r;
  g.g = behind(i.p.xy - n * bend, sharp).g;
  g.b = behind(i.p.xy - n * bend * 0.90, sharp).b;
  float lum = dot(g, float3(0.2126, 0.7152, 0.0722));
  g = saturate(lerp(lum.xxx, g, 1.4));
  float k = lerp(0.36, 0.52, tint) * lerp(0.72, 1, t);
  g = lerp(g, lerp(float3(0.045, 0.05, 0.065), float3(1, 1, 1), light), k);
  float ga = 1;
  if (hasbg < 0.5) { g = float3(0.10, 0.105, 0.125); ga = 0.86; }

  float2 L = normalize(float2(-0.45, -0.9));
  float facing = dot(n, L);
  float spec = pow(saturate(facing), 2) + 0.55 * pow(saturate(-facing), 3);
  float rim = smoothstep(-1.5 * s, -0.3 * s, d);
  g += rim * (0.10 + 0.62 * spec);
  g += exp(d / (4.5 * s)) * 0.13 * spec;
  g -= exp(d / (7 * s)) * 0.10 * light * (1 - spec) * (1 - rim);
  g = saturate(g);

  // --- Solid: opaque near-black with a hairline edge.
  float3 so = float3(0.035, 0.035, 0.042) + 0.02 * saturate(-p.y / h.y);
  so += rim * (0.07 + 0.10 * saturate(facing));

  float3 col = lerp(so, g, glass);
  float a = lerp(1, ga, glass);
  float4 body = float4(col * a, a);

  float4 ct = content.Load(int3(i.p.xy, 0));
  float4 glassy = ct + body * (1 - ct.a);
  float4 outside = float4(0, 0, 0, sh);
  outside = lerp(outside, ct + outside * (1 - ct.a), over);

  return (glassy * inside + outside * (1 - inside)) * (1 - fade);
}
