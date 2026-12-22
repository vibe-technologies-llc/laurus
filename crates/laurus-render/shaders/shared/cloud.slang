module cloud;

import shared.fog;
import shared.shape;
import shared.viewed;
import shared.world;

public static const uint SLICES_OF_BILLOWS = 64;
public static const uint SLICES_IN_A_ROW = 8;
public static const uint ACROSS_A_SLICE = 128;
public static const uint ACROSS_A_HELD_SLICE = ACROSS_A_SLICE + 2;
public static const uint TILES_OF_SHADE = 7;
public static const uint SHADES_OF_A_TILE = 3;
public static const uint SHADES_DOWN = TILES_OF_SHADE * SHADES_OF_A_TILE;
public static const float FORWARDNESS_OF_A_CLOUD = 0.85;

static const float ACROSS_ALL_SLICES = float(ACROSS_A_HELD_SLICE * SLICES_IN_A_ROW);
static const float SHARE_OF_A_TEXEL = 0.5;
static const float STEEPNESS_OF_A_LOGISTIC = 1.702;
static const float THINS_TOWARD_ITS_RIM = 0.5;
static const float LOWEST_TOP = 0.3;
static const float ROUNDED_BELOW = 0.1;
static const float ROUNDED_ABOVE = 0.55;
static const float EATEN_BY_BILLOWS = 0.9;
static const float EATEN_BY_WISPS = 0.28;
static const float MEAN_OF_WISPS = 0.5;
static const float THICKENS = 3.0;
static const float METRES_AT_WHICH_WISPS_GO = 12000.0;
static const float LEAST_THAT_PASSES = 1e-3;
static const float DENSITY_FAR_OFF = 0.6;
static const float OPEN_WITHIN = 0.49;
static const float BLENDS_OVER = 0.05;

[[vk::binding(37, 0)]] public Texture2D<float2> billows;
[[vk::binding(38, 0)]] public Texture2D<float2> weather;
[[vk::binding(39, 0)]] public Texture2D<float4> nearShade;
[[vk::binding(40, 0)]] public Texture2D<float4> farShade;
[[vk::binding(41, 0)]] public Texture2D<float4> overall;

public float highIn(float above)
{
    return (above - frame.clouds.base) / frame.clouds.thickness;
}

float2 turnedAslant(float2 at)
{
    float2 by = frame.clouds.aslant;

    return float2(at.x * by.x - at.y * by.y, at.x * by.y + at.y * by.x);
}

public float bodyAt(float2 at)
{
    float one = weather.SampleLevel(
        repeated,
        at * frame.clouds.perMetre.x + frame.clouds.overTheWeather,
        0.0).x;
    float other = weather.SampleLevel(
        repeated,
        turnedAslant(at) * frame.clouds.perMetre.y + frame.clouds.overTheWeatherAslant,
        0.0).y;
    float share = 1.0 / (1.0 + exp(-STEEPNESS_OF_A_LOGISTIC * (one + other) * sqrt(0.5)));

    return saturate((share - frame.clouds.least) / THINS_TOWARD_ITS_RIM);
}

float2 billowsInASlice(float2 at, uint slice)
{
    float2 corner = float2(slice % SLICES_IN_A_ROW, slice / SLICES_IN_A_ROW) * float(ACROSS_A_HELD_SLICE) + 1.0;

    return billows.SampleLevel(repeated, (corner + at * float(ACROSS_A_SLICE)) / ACROSS_ALL_SLICES, 0.0);
}

float2 billowsAt(float2 at, float up)
{
    float2 within = frac(at);
    float slice = frac(up) * float(SLICES_OF_BILLOWS) + float(SLICES_OF_BILLOWS) - SHARE_OF_A_TEXEL;
    uint lower = uint(slice);

    return lerp(
        billowsInASlice(within, lower % SLICES_OF_BILLOWS),
        billowsInASlice(within, (lower + 1) % SLICES_OF_BILLOWS),
        slice - float(lower));
}

float eased(float share)
{
    share = saturate(share);

    return share * share * (3.0 - 2.0 * share);
}

public float topOf(float body)
{
    return lerp(LOWEST_TOP, 1.0, sqrt(body));
}

public float denseAt(float2 at, float high, float body, float far)
{
    float top = topOf(body);

    if (body <= 0.0 || high <= 0.0 || high >= top)
    {
        return 0.0;
    }

    float full = body
        * eased(high / ROUNDED_BELOW)
        * saturate((top - high) / (ROUNDED_ABOVE * top));
    float metresUp = high * frame.clouds.thickness;
    float2 perMetre = frame.clouds.perMetre.zw;
    float left = full
        - (1.0 - billowsAt(at * perMetre.x + frame.clouds.overTheBillows, 2.0 * metresUp * perMetre.x).x)
            * EATEN_BY_BILLOWS;

    if (left <= 0.0)
    {
        return 0.0;
    }

    float gone = saturate(far / METRES_AT_WHICH_WISPS_GO);
    float wisps = gone < 1.0
        ? lerp(
            billowsAt(at * perMetre.y + frame.clouds.overTheWisps, 2.0 * metresUp * perMetre.y).y,
            MEAN_OF_WISPS,
            gone)
        : MEAN_OF_WISPS;

    return saturate((left - wisps * EATEN_BY_WISPS * (1.0 - saturate(left))) * THICKENS);
}

public struct Shade
{
    public float above;
    public float whole;
};

float4 tileOfShade(Texture2D<float4> shades, float2 at, uint tile)
{
    return shades.SampleLevel(repeated, float2(at.x, (at.y + float(tile)) / float(TILES_OF_SHADE)), 0.0);
}

Shade shadeIn(Texture2D<float4> shades, float2 at, float high)
{
    Shade shade;

    if (high <= 0.0)
    {
        shade.whole = tileOfShade(shades, at, 0).x;
        shade.above = shade.whole;

        return shade;
    }

    float slot = min(high, 1.0) * float(SHADES_DOWN);
    uint tile = min(uint(slot) / SHADES_OF_A_TILE, TILES_OF_SHADE - 1);
    float4 held = tileOfShade(shades, at, tile);
    float within = slot - float(tile * SHADES_OF_A_TILE);

    shade.whole = tile == 0 ? held.x : tileOfShade(shades, at, 0).x;
    shade.above = within < 1.0
        ? lerp(held.x, held.y, within)
        : within < 2.0 ? lerp(held.y, held.z, within - 1.0) : lerp(held.z, held.w, within - 2.0);

    return shade;
}

float rimOf(float2 at)
{
    float2 aside = abs(at - 0.5);

    return max(aside.x, aside.y);
}

Shade shadeWithin(float high, float body)
{
    float top = topOf(body);
    float thick = frame.clouds.lost * frame.clouds.thickness * DENSITY_FAR_OFF / frame.clouds.steepness;
    float left = max(top - high, 0.0);
    Shade shade;

    shade.whole = thick * body * top;
    shade.above = thick * body * left * saturate(left / (ROUNDED_ABOVE * top));

    return shade;
}

Shade blended(Shade one, Shade other, float share)
{
    Shade shade;

    shade.above = lerp(one.above, other.above, share);
    shade.whole = lerp(one.whole, other.whole, share);

    return shade;
}

Shade shadeOver(float2 at, float above, float high, Shade beyond)
{
    float2 under = at - frame.clouds.leans * (above - frame.clouds.base);
    float2 near = under * frame.clouds.shadesPerMetre.x + frame.clouds.overTheNearShade;
    float nearly = saturate((OPEN_WITHIN - rimOf(near)) / BLENDS_OVER);

    if (nearly >= 1.0)
    {
        return shadeIn(nearShade, near, high);
    }

    float2 far = under * frame.clouds.shadesPerMetre.y + frame.clouds.overTheFarShade;
    float farther = saturate((OPEN_WITHIN - rimOf(far)) / BLENDS_OVER);
    Shade shade = farther > 0.0 ? blended(beyond, shadeIn(farShade, far, high), farther) : beyond;

    return nearly > 0.0 ? blended(shade, shadeIn(nearShade, near, high), nearly) : shade;
}

public Shade shadeInACloud(float2 at, float above, float body, float aside)
{
    float high = highIn(above);

    return shadeOver(at, above, high + aside / float(SHADES_DOWN), shadeWithin(high, body));
}

public float passedByTheClouds(float3 place)
{
    float above = aboveTheSea(place);

    if (above >= frame.clouds.base + frame.clouds.thickness)
    {
        return 1.0;
    }

    float high = highIn(above);
    Shade mean;

    mean.whole = -log(max(overall[uint2(0, 0)].x, LEAST_THAT_PASSES));
    mean.above = mean.whole * saturate(1.0 - high);

    float passed = exp(-shadeOver(place.xz, above, high, mean).above);

    return passed < LEAST_THAT_PASSES ? 0.0 : passed;
}

public float lightLeftBeneath()
{
    return overall[uint2(0, 0)].y;
}

public float leftUnderTheClouds(float from, float to)
{
    if (frame.clouds.there == 0)
    {
        return 1.0;
    }

    float lowest = min(from, to);
    float beneath = saturate((frame.clouds.base - lowest) / max(abs(to - from), 1.0));

    return lerp(1.0, lightLeftBeneath(), beneath);
}

public struct Crossing
{
    public float near;
    public float far;
    public float beneathFrom;

    public bool isAny()
    {
        return near < far;
    }
};

struct Between
{
    float first;
    float last;

    static Between under(float above, float climb, float bends)
    {
        Between between;
        float left = climb * climb - 4.0 * bends * above;

        if (left <= 0.0)
        {
            between.first = WITHOUT_END;
            between.last = -WITHOUT_END;

            return between;
        }

        float half = -0.5 * (climb + signed(climb) * sqrt(left));
        float one = half / max(bends, 1e-14);
        float other = half == 0.0 ? 0.0 : above / half;

        between.first = min(one, other);
        between.last = max(one, other);

        return between;
    }
};

public Crossing crossingTheClouds(float3 from, float3 along, float far)
{
    float above = aboveTheSea(from) - frame.clouds.base;
    float climb = along.y + dot(from.xz, along.xz) / frame.radiusOfTheGround;
    float bends = dot(along.xz, along.xz) / (2.0 * frame.radiusOfTheGround);
    Between top = Between.under(above - frame.clouds.thickness, climb, bends);
    Between base = Between.under(above, climb, bends);
    Crossing crossing;

    crossing.near = max(top.first, metresLeftClear(from));
    crossing.far = min(top.last, far);
    crossing.beneathFrom = WITHOUT_END;

    if (base.last > 0.0)
    {
        if (base.first <= 0.0)
        {
            crossing.near = max(crossing.near, base.last);
            crossing.beneathFrom = 0.0;
        }
        else
        {
            crossing.far = min(crossing.far, base.first);
            crossing.beneathFrom = base.first;
        }
    }

    return crossing;
}

public float metresToTheClouds(float3 from, float3 along)
{
    Between under = Between.under(
        aboveTheSea(from) - frame.clouds.base - 0.5 * frame.clouds.thickness,
        along.y + dot(from.xz, along.xz) / frame.radiusOfTheGround,
        dot(along.xz, along.xz) / (2.0 * frame.radiusOfTheGround));

    return under.first > 0.0 ? under.first : max(under.last, 0.0);
}
