import shared.buffered;
import shared.fog;
import shared.puffs;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

static const uint CORNERS = 6;
static const float2 CORNER[CORNERS] = {
    float2(-1.0, -1.0),
    float2(1.0, -1.0),
    float2(-1.0, 1.0),
    float2(-1.0, 1.0),
    float2(1.0, -1.0),
    float2(1.0, 1.0),
};
static const float LEAST_HALF_IN_PIXELS = 0.75;
static const float LEAST_LET_THROUGH = 1e-4;
static const float KNOTS_ACROSS_A_PUFF = 4.0;
static const float TURNS_OVER = 1.5;
static const float EATS = 2.4;
static const float KEPT_OFF_AN_EDGE = 1e-3;
static const uint OCTAVES = 3;
static const float STRAYS_FROM_ITS_PLANE_BY = 0.15;
static const float STRAYS_BY_AT_LEAST = 0.01;
static const float STRAYS_MORE_A_METRE = 2e-3;

[[vk::binding(9, 0)]] Texture2D<float4> metered;
[[vk::binding(20, 0)]] StructuredBuffer<Emitted> emitters;
[[vk::binding(21, 0)]] StructuredBuffer<Puff> puffs;
[[vk::binding(22, 0)]] StructuredBuffer<uint> line;
[[vk::binding(23, 0)]] StructuredBuffer<Bathed> bathed;

struct Varying
{
    float4 position : SV_Position;
    float3 at : AT;
    nointerpolation uint number : NUMBER;
    nointerpolation float2 axis : AXIS;
    nointerpolation float2 straight : STRAIGHT;
    nointerpolation float3 moved : MOVED;
};

struct Laid
{
    float4 light : SV_Target0;
    float4 motion : SV_Target1;
};

Varying nowhere()
{
    Varying varying = {};

    varying.position = float4(-2.0, -2.0, 0.0, 1.0);

    return varying;
}

float3 besides(float3 along, float3 toward)
{
    return along - toward * dot(along, toward);
}

Varying cornerOfAPuff<let MAY_LIE : bool>(uint vertex)
{
    uint held = line[vertex / CORNERS];

    if (held == DEAD)
    {
        return nowhere();
    }

    uint number = numberInLine(held);
    Puff puff = puffs[number];
    float2 corner = CORNER[vertex % CORNERS];
    float3 middle = puff.place - puff.streak * 0.5;
    float ahead = dot(puff.place, frame.forward);
    float least = max(ahead, 0.0) * frame.angleOfAPixel * LEAST_HALF_IN_PIXELS;
    float half = max(puff.half, least);
    float3 toward = normalize(-middle);
    float3 drawnOut = besides(puff.streak, toward);
    float straight = length(drawnOut) * 0.5;
    float3 right = normalize(besides(rightOfTheView(), toward));
    float3 up = cross(toward, right);
    float3 over = right * cos(puff.turned) + up * sin(puff.turned);

    if (straight > half * 0.01)
    {
        over = drawnOut / (straight * 2.0);
    }
    else
    {
        straight = 0.0;
    }

    if (MAY_LIE && (puff.emitter & LIES) != 0)
    {
        toward = puff.streak;
        across(toward, right, up);
        over = right * cos(puff.turned) + up * sin(puff.turned);
        middle = puff.place;
        straight = 0.0;
    }

    float3 under = cross(toward, over);
    float3 place = middle + over * (corner.x * (half + straight)) + under * (corner.y * half);
    float thinned = puff.half / half;
    float4 now = mul(frame.clipFromWorld, float4(puff.place, 1.0));
    float4 before = mul(frame.clipFromWorldBefore, float4(puff.placeBefore, 1.0));
    Varying varying;

    varying.position = mul(frame.clipFromWorld, float4(place, 1.0));
    varying.at = float3(corner.x * (1.0 + straight / half), corner.y, dot(place, frame.forward));
    varying.number = number;
    varying.axis = float2(dot(over, right), dot(over, up));
    varying.straight = float2(straight / half, thinned * (straight * 2.0 + puff.half) / (straight * 2.0 + half));
    varying.moved = now.w > 0.0 && before.w > 0.0
        ? float3(onScreen(before) - (onScreen(now) - frame.jitter), ahead)
        : float3(0.0, 0.0, ahead);

    return varying;
}

[shader("vertex")]
Varying vertexMain(uint vertex : SV_VertexID)
{
    return cornerOfAPuff<false>(vertex);
}

[shader("vertex")]
Varying lyingVertexMain(uint vertex : SV_VertexID)
{
    return cornerOfAPuff<true>(vertex);
}

uint mixedOf(uint number, uint seed)
{
    return (number * 747796405u) ^ (seed * 2891336453u);
}

float heldAtAKnot(int2 knot, uint seed)
{
    uint word = uint(knot.x) * 1597334677u ^ uint(knot.y) * 3812015801u ^ seed * 2654435769u;

    word = (word ^ (word >> 15)) * 2246822519u;
    word = (word ^ (word >> 13)) * 3266489917u;

    return float(word >> 8) / 16777216.0;
}

float unevenAt(float2 at, uint seed)
{
    int2 corner = int2(floor(at));
    float2 part = at - floor(at);

    part = part * part * (3.0 - 2.0 * part);

    return lerp(
        lerp(heldAtAKnot(corner, seed), heldAtAKnot(corner + int2(1, 0), seed), part.x),
        lerp(heldAtAKnot(corner + int2(0, 1), seed), heldAtAKnot(corner + int2(1, 1), seed), part.x),
        part.y);
}

float raggedAt(float2 at, float share, uint seed)
{
    float found = 0.0;
    float weight = 0.5;

    at *= KNOTS_ACROSS_A_PUFF * 0.5;

    for (uint octave = 0; octave < OCTAVES; octave++)
    {
        found += unevenAt(at + share * TURNS_OVER * float(octave + 1), seed + octave) * weight;
        at *= 2.0;
        weight *= 0.5;
    }

    return found / 0.875;
}

float4 pictured(Emitted emitter, float2 at, float share)
{
    Material material = materials[emitter.material];

    if (emitter.material == NO_PICTURE || material.colourTexture == NO_TEXTURE)
    {
        return float4(1.0);
    }

    float2 pages = float2(emitter.pages);
    uint page = min(uint(share * pages.x * pages.y), emitter.pages.x * emitter.pages.y - 1);
    float2 within = clamp(float2(at.x, -at.y) * 0.5 + 0.5, KEPT_OFF_AN_EDGE, 1.0 - KEPT_OFF_AN_EDGE);
    float2 corner = float2(page % emitter.pages.x, page / emitter.pages.x);
    Reach reach;

    reach.over = ddx(at) * 0.5 / pages;
    reach.under = ddy(at) * 0.5 / pages;
    reach.level = -1.0;

    float4 found = sampled(material.colourTexture, (corner + within) / pages, reach);

    return float4(working(found.rgb, material.flags), found.a);
}

float3 litOn(Bathed bath, float3 normal)
{
    float3 weights = normal * normal;

    return bath.lit[0] * weights.z
        + (normal.x >= 0.0 ? bath.lit[1] : bath.lit[2]) * weights.x
        + (normal.y >= 0.0 ? bath.lit[3] : bath.lit[4]) * weights.y;
}

float3 facingAcrossTheView(Puff puff)
{
    return float3(
        dot(puff.streak, rightOfTheView()),
        dot(puff.streak, upOfTheView()),
        dot(puff.streak, -normalize(puff.place)));
}

float coveringWhatItLiesOn(float half, float ahead, float far)
{
    float strays = half * STRAYS_FROM_ITS_PLANE_BY + STRAYS_BY_AT_LEAST + ahead * STRAYS_MORE_A_METRE;

    return far > 0.0 ? saturate(2.0 - abs(far - ahead) / strays) : 0.0;
}

Laid laidOnAPixel<let MAY_LIE : bool>(Varying varying)
{
    Puff puff = puffs[varying.number];
    bool lies = MAY_LIE && (puff.emitter & LIES) != 0;

    if (MAY_LIE)
    {
        puff.emitter &= ~LIES;
    }

    Bathed bath = bathed[varying.number];
    Emitted emitter = emitters[puff.emitter];
    float along = varying.at.x / (1.0 + varying.straight.x);
    bool hasAPicture = emitter.material != NO_PICTURE;
    float ragged = hasAPicture ? 0.0 : emitter.ragged;
    float narrowed = varying.straight.x > 0.0 ? lerp(1.0, sqrt(max(1.0 - along * along, 1e-6)), ragged) : 1.0;
    float2 at = float2(
        sign(varying.at.x) * max(abs(varying.at.x) - varying.straight.x, 0.0),
        varying.at.y / narrowed);
    float squared = dot(at, at);
    float4 picture = pictured(emitter, float2(along, varying.at.y), puff.share);

    if (squared >= 1.0 && !hasAPicture)
    {
        discard;
    }

    float height = sqrt(max(1.0 - squared, 0.0));
    float thick = height * height * height * height;

    if (ragged > 0.0)
    {
        uint seed = varying.number + emitter.firstBirth - emitter.firstPuff;
        float eaten = raggedAt(varying.at.xy, puff.share, mixedOf(seed, emitter.seed));

        thick = saturate(thick * (1.0 + ragged) - ragged * EATS * eaten * (1.0 - thick * 0.5));
    }

    float opacity = hasAPicture
        ? puff.opacity * picture.a
        : 1.0 - pow(max(1.0 - puff.opacity, LEAST_LET_THROUGH), thick);
    float far = away[uint2(varying.position.xy)];
    float deep = puff.half * max(height, 0.1);
    float unhidden = far > 0.0 ? saturate((far - varying.at.z + deep) / (2.0 * deep)) : 1.0;

    if (lies)
    {
        unhidden = coveringWhatItLiesOn(puff.half, varying.at.z, far);
    }

    opacity *= unhidden * varying.straight.y * smoothstep(0.0, 1.0, varying.at.z / puff.half);

    float2 aside = min(1.0, rsqrt(max(squared, 1e-12))) * at;
    float2 turned = varying.axis * aside.x + float2(-varying.axis.y, varying.axis.x) * aside.y;
    float3 normal = lies ? facingAcrossTheView(puff) : float3(turned, height);
    float3 light = (litOn(bath, normal) + bath.glow) * picture.rgb + bath.before;
    float shines = saturate(luminance(light) * opacity * shownBy(metered[uint2(0, 0)].r));
    float heeded = max(opacity, shines);
    Laid laid;

    laid.light = float4(light * opacity, opacity);
    laid.motion = float4(varying.moved, 1.0) * heeded;

    return laid;
}

[shader("fragment")]
Laid fragmentMain(Varying varying)
{
    return laidOnAPixel<false>(varying);
}

[shader("fragment")]
Laid lyingFragmentMain(Varying varying)
{
    return laidOnAPixel<true>(varying);
}
