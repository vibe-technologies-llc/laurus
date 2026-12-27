module weathering;

import shared.overhead;
import shared.shape;
import shared.tracked;
import shared.viewed;
import shared.world;

[vk::constant_id(1)] const bool KNOWS_NO_WEATHER = false;

static const int METRES_OF_A_ROUND = 256;
static const float HELD_BY_A_WALL = 0.75;
static const float GONE_BENEATH = 0.5;
static const float POROUS_FROM = 0.25;
static const float POROUS_WHOLLY_FROM = 0.75;
static const float WET_AND_DENSE_GIVES_BACK = 0.88;
static const float WET_AND_POROUS_GIVES_BACK = 0.48;
static const float WET_IS_AS_ROUGH_BY = 0.38;
static const float LEAST_ROUGH_WET = 0.07;
static const float WET_LEVELS_RELIEF = 0.35;
static const float REFLECTED_BY_WATER = 0.02;
static const float A_PUDDLE_IS_AS_ROUGH_AS = 0.03;
static const float A_PUDDLE_GIVES_BACK = 0.6;
static const float FLAT_FROM = 0.97;
static const float FLAT_WHOLLY_FROM = 0.992;
static const float OPEN_ENOUGH_FOR_A_PUDDLE = 0.5;
static const float LOWEST_THAT_FILLS = 0.24;
static const float HIGHEST_THAT_FILLS = 0.78;
static const float SHORE_OF_A_PUDDLE = 0.025;
static const float SHORE_WIDENS_BY = 0.15;
static const uint RINGS_LAID_OVER = 3;
static const int RINGS_A_METRE = 4;
static const float SECONDS_OF_ALL_RINGS = 64.0;
static const float RINGS_OF_ALL_SECONDS = 96.0;
static const float A_RING_REACHES = 0.46;
static const float A_RING_IS_AS_WIDE_AS = 0.1;
static const float A_RING_LEANS_BY = 0.22;
static const float RINGS_ARE_UNSEEN_FROM = 0.12;
static const float SNOW_LIES_FROM = 0.42;
static const float SNOW_LIES_WHOLLY_FROM = 0.72;
static const float METRES_THAT_COVER = 0.03;
static const float METRES_THAT_LEVEL = 0.05;
static const float SNOW_IS_AS_ROUGH_AS = 0.9;
static const float REFLECTED_BY_SNOW = 0.03;
static const float3 SNOW_GIVES_BACK = float3(0.85, 0.865, 0.88);
static const float TRODDEN_SNOW_GIVES_BACK = 0.8;
static const float SNOW_LEANS_BY = 0.12;
static const float METRES_BETWEEN_LARGE_BEADS = 0.019;
static const float METRES_BETWEEN_SMALL_BEADS = 0.0083;
static const float MOST_LARGE_BEADS = 0.4;
static const float MOST_SMALL_BEADS = 0.32;
static const float2 LARGE_BEADS_ARE_TURNED = float2(0.8829, 0.4695);
static const float2 SMALL_BEADS_ARE_TURNED = float2(0.9801, -0.1987);
static const float NARROWEST_BEAD = 0.08;
static const float WIDEST_BEAD = 0.34;
static const float DARK_AT_THE_FOOT_OF_A_BEAD = 0.25;
static const float METRES_BETWEEN_RUNNELS = 0.045;
static const float METRES_A_RUNNEL_FALLS = 1.6;
static const float LEAST_FALLS_OF_ALL_SECONDS = 9.0;
static const float MORE_FALLS_OF_ALL_SECONDS = 14.0;
static const float METRES_OF_A_DROP_THAT_RUNS = 0.0045;
static const float METRES_ITS_TRAIL_LASTS = 0.35;
static const float METRES_A_RUNNEL_STRAYS = 0.007;
static const float A_BEAD_LEANS_BY = 0.35;
static const float HIDDEN_BY_THE_RIM_OF_A_BEAD = 0.6;
static const float BEADS_ARE_SEEN_WHOLE_WITHIN = 0.0025;
static const float BEADS_ARE_UNSEEN_FROM = 0.008;
static const float RUNS_FROM_AS_STEEP_AS = 0.25;

struct Under
{
    float open;
    float2 at;
    float3 smooth;
    float metresAcross;
};

uint scattered(uint word)
{
    word = (word ^ (word >> 15)) * 2246822519u;
    word = (word ^ (word >> 13)) * 3266489917u;

    return word ^ (word >> 16);
}

uint wordOfAKnot(int2 knot, int round, uint seed)
{
    uint2 within = uint2(knot) & uint(round - 1);

    return scattered(within.x * 1597334677u ^ within.y * 3812015801u ^ seed * 2654435769u);
}

float heldAtAKnot(int2 knot, int round, uint seed)
{
    return float(wordOfAKnot(knot, round, seed) >> 8) / 16777216.0;
}

float3 unevenAt(float2 at, int knotsOfFourMetres, uint seed)
{
    float knots = float(knotsOfFourMetres) / 4.0;
    int round = METRES_OF_A_ROUND / 4 * knotsOfFourMetres;
    float2 where = at * knots;
    int2 corner = int2(floor(where));
    float2 part = where - floor(where);
    float2 eased = part * part * (3.0 - 2.0 * part);
    float2 steep = 6.0 * part * (1.0 - part) * knots;
    float a = heldAtAKnot(corner, round, seed);
    float b = heldAtAKnot(corner + int2(1, 0), round, seed);
    float c = heldAtAKnot(corner + int2(0, 1), round, seed);
    float d = heldAtAKnot(corner + int2(1, 1), round, seed);

    return float3(
        lerp(lerp(a, b, eased.x), lerp(c, d, eased.x), eased.y),
        lerp(b - a, d - c, eased.y) * steep.x,
        lerp(c - a, d - b, eased.x) * steep.y);
}

float hollowAt(float2 at)
{
    return unevenAt(at, 2, 1).x * 0.55 + unevenAt(at, 4, 2).x * 0.3 + unevenAt(at, 16, 3).x * 0.15;
}

struct Weathering
{
    float wet;
    float pools;
    float lies;
    float fills;
    float open;
    bool isPatched;

    [mutating]
    void isPatchedAt(float3 place)
    {
        for (uint index = 0; index < frame.weather.patches; index++)
        {
            float3x4 within = frame.weather.patch[index].withinFromWorld;
            float3 local = mul(within, float4(place, 1.0));

            if (any(abs(local) >= 1.0))
            {
                continue;
            }

            Patch patch = frame.weather.patch[index];
            float3 comes = smoothstep(0.0, 1.0, (1.0 - abs(local)) / patch.comesIn);
            float share = comes.x * comes.y * comes.z;

            isPatched = true;

            if (patch.wet >= 0.0)
            {
                wet = lerp(wet, patch.wet, share);
                open = lerp(open, 1.0, share);
            }

            if (patch.pools >= 0.0)
            {
                pools = lerp(pools, patch.pools, share);
                fills = lerp(fills, 1.0, share);
            }

            if (patch.lies >= 0.0)
            {
                lies = lerp(lies, patch.lies, share);
            }
        }
    }

    bool isBare()
    {
        return wet <= 0.0 && pools <= 0.0 && lies <= 0.0;
    }
};

float filledAt(Under under, float pools)
{
    float covers = pools * frame.weather.puddles;

    if (covers <= 0.0)
    {
        return 0.0;
    }

    float fills = lerp(LOWEST_THAT_FILLS, HIGHEST_THAT_FILLS, covers);
    float shore = min(SHORE_OF_A_PUDDLE + under.metresAcross * SHORE_WIDENS_BY, 0.4);

    return 1.0 - smoothstep(fills - shore, fills + shore, hollowAt(under.at));
}

float2 leansByRingsLaid(float2 at, uint laid)
{
    int round = METRES_OF_A_ROUND * RINGS_A_METRE;
    float2 where = at * float(RINGS_A_METRE) + float2(0.37, 0.71) * float(laid);
    int2 cell = int2(floor(where));
    uint word = wordOfAKnot(cell, round, 11 + laid);
    float turn = frame.weather.seconds * (RINGS_OF_ALL_SECONDS / SECONDS_OF_ALL_RINGS)
        + float(word & 0xff) / 256.0;
    uint ring = uint(floor(turn)) % uint(RINGS_OF_ALL_SECONDS);
    float share = frac(turn);
    uint fell = scattered(word ^ ring * 2891336453u);

    if (float(fell & 0xff) / 256.0 >= frame.weather.rain)
    {
        return 0.0;
    }

    float2 middle = 0.5 + (float2((fell >> 8) & 0xff, (fell >> 16) & 0xff) / 255.0 - 0.5) * 0.3;
    float2 from = where - floor(where) - middle;
    float away = length(from);
    float past = (away - share * A_RING_REACHES) / A_RING_IS_AS_WIDE_AS;
    float within = saturate(1.0 - past * past) * smoothstep(0.5, 0.35, away);

    return from / max(away, 1e-4) * (sin(past * PI) * within * within * (1.0 - share) * A_RING_LEANS_BY);
}

public float2 leansByTheRain(float2 aside, float metresAcross)
{
    float seen = 1.0 - saturate(metresAcross / RINGS_ARE_UNSEEN_FROM);

    if (frame.weather.rain <= 0.0 || seen <= 0.0)
    {
        return 0.0;
    }

    float2 at = frame.weather.eyeAmongPuddles.xz + aside;
    float2 leans = 0.0;

    for (uint laid = 0; laid < RINGS_LAID_OVER; laid++)
    {
        leans += leansByRingsLaid(at, laid);
    }

    return leans * seen;
}

void soaks(inout Surface surface, Bared bared, Under under, float wet)
{
    float porous = smoothstep(POROUS_FROM, POROUS_WHOLLY_FROM, surface.roughness) * (1.0 - bared.metalness);

    if (surface.isPolished())
    {
        Polish polish = surface.itsPolish();
        float smoothedAbove = max(polish.coatRoughness * WET_IS_AS_ROUGH_BY, LEAST_ROUGH_WET);

        porous *= 1.0 - polish.coat;
        polish.coatRoughness = lerp(polish.coatRoughness, min(smoothedAbove, polish.coatRoughness), wet);
        polish.coatNormal = normalize(lerp(polish.coatNormal, under.smooth, wet * WET_LEVELS_RELIEF));
        polish.grain *= 1.0 - wet;
        surface.isPolishedAs(polish);
    }

    float givesBack = lerp(WET_AND_DENSE_GIVES_BACK, WET_AND_POROUS_GIVES_BACK, porous);
    float smoothed = max(surface.roughness * WET_IS_AS_ROUGH_BY, LEAST_ROUGH_WET);

    surface.diffuse *= lerp(1.0, givesBack, wet);
    surface.showsOfItsSheen(1.0 - wet);
    surface.showsOfWhatSeeps(1.0, lerp(1.0, givesBack, wet));
    surface.roughness = lerp(surface.roughness, min(smoothed, surface.roughness), wet);
    surface.normal = normalize(lerp(surface.normal, under.smooth, wet * WET_LEVELS_RELIEF));
}

void lieUnderWater(inout Surface surface, Under under, float covered)
{
    float2 leans = under.open > OPEN_ENOUGH_FOR_A_PUDDLE
        ? leansByTheRain(surface.place.xz, under.metresAcross)
        : 0.0;

    surface.diffuse *= lerp(1.0, A_PUDDLE_GIVES_BACK, covered);
    surface.showsOfItsSheen(1.0 - covered);
    surface.showsOfItsPolish(1.0 - covered, 1.0 - covered);
    surface.showsOfWhatSeeps(1.0, lerp(1.0, A_PUDDLE_GIVES_BACK, covered));
    surface.specular = lerp(surface.specular, float3(REFLECTED_BY_WATER), covered);
    surface.roughness = lerp(surface.roughness, A_PUDDLE_IS_AS_ROUGH_AS, covered);
    surface.normal = normalize(lerp(surface.normal, normalize(float3(-leans.x, 1.0, -leans.y)), covered));
}

void liesUnderSnow(inout Surface surface, Under under, float metres)
{
    float leaning = lerp(under.smooth.y, surface.normal.y, 0.3);
    float faces = smoothstep(SNOW_LIES_FROM, SNOW_LIES_WHOLLY_FROM, leaning);

    if (faces <= 0.0 || metres <= 0.0)
    {
        return;
    }

    Trodden trodden = troddenAt(surface.place, under.metresAcross);

    metres = max(metres - trodden.metres, 0.0);

    float3 broad = unevenAt(under.at, 4, 5);
    float3 fine = unevenAt(under.at, 32, 6);
    float bared = broad.x * 0.35 + fine.x * 0.35;
    float covered = faces * smoothstep(bared, bared + 0.3, metres / METRES_THAT_COVER);
    float leveled = covered * saturate(metres / METRES_THAT_LEVEL);
    float seen = 1.0 - saturate(under.metresAcross * 4.0);
    float2 leans = (broad.yz + fine.yz * 0.1 * seen) * SNOW_LEANS_BY
        + trodden.leans;
    float3 givesBack = SNOW_GIVES_BACK * lerp(1.0, TRODDEN_SNOW_GIVES_BACK, trodden.share);

    surface.diffuse = lerp(surface.diffuse, givesBack, covered);
    surface.specular = lerp(surface.specular, float3(REFLECTED_BY_SNOW), covered);
    surface.roughness = lerp(surface.roughness, SNOW_IS_AS_ROUGH_AS, covered);
    surface.letsThrough *= 1.0 - covered;
    surface.showsOfItsSheen(1.0 - covered);
    surface.showsOfItsPolish(1.0 - covered, 1.0 - covered);
    surface.showsOfWhatSeeps(1.0 - covered, 1.0);
    surface.normal = normalize(lerp(
        surface.normal,
        normalize(under.smooth - float3(leans.x, 0.0, leans.y)),
        leveled));
}

struct Beaded
{
    float hides;
    float2 leans;

    [mutating]
    void isUnder(float2 aside, float share)
    {
        float away = length(aside);

        if (away >= 1.0 || share <= 0.0)
        {
            return;
        }

        hides = max(hides, HIDDEN_BY_THE_RIM_OF_A_BEAD * smoothstep(0.2, 1.0, away) * share
            * lerp(DARK_AT_THE_FOOT_OF_A_BEAD, 1.0, 0.5 + 0.5 * aside.y));
        leans += aside * (A_BEAD_LEANS_BY * share);
    }
};

void beadsOver(float2 at, float metresBetween, float2 turned, float most, uint seed, inout Beaded beaded)
{
    float2 where = float2(dot(at, turned), dot(at, float2(-turned.y, turned.x))) / metresBetween;
    int2 cell = int2(floor(where));
    uint word = wordOfAKnot(cell, METRES_OF_A_ROUND * RINGS_A_METRE, seed);

    if (float(word & 0xff) / 256.0 >= most)
    {
        return;
    }

    float size = float(word >> 24) / 255.0;
    float wide = lerp(NARROWEST_BEAD, WIDEST_BEAD, size * size);
    float2 strays = (float2((word >> 8) & 0xff, (word >> 16) & 0xff) / 255.0 - 0.5) * (1.0 - 2.0 * wide);
    float2 from = (where - floor(where) - 0.5 - strays) / wide;

    beaded.isUnder(float2(from.x * turned.x - from.y * turned.y, from.x * turned.y + from.y * turned.x), 1.0);
}

void runnelsOver(float2 at, inout Beaded beaded)
{
    float where = at.x / METRES_BETWEEN_RUNNELS;
    int column = int(floor(where));
    float down = -at.y / METRES_A_RUNNEL_FALLS;
    uint word = wordOfAKnot(int2(column, 0), METRES_OF_A_ROUND * RINGS_A_METRE, 29);
    float falls = LEAST_FALLS_OF_ALL_SECONDS
        + floor(MORE_FALLS_OF_ALL_SECONDS * float((word >> 8) & 0xff) / 256.0);
    float fallen = down - frame.weather.seconds * falls / SECONDS_OF_ALL_RINGS - float(word & 0xff) / 256.0;
    uint own = scattered(word ^ uint(int(floor(fallen))) % uint(falls) * 2891336453u);

    if (float(own & 0xff) / 256.0 >= frame.weather.rain)
    {
        return;
    }

    float behind = (1.0 - (fallen - floor(fallen))) * METRES_A_RUNNEL_FALLS;
    float turned = float((own >> 8) & 0xff) / 256.0 * 2.0 * PI;
    float strays = sin(at.y * 37.0 + turned) * METRES_A_RUNNEL_STRAYS
        + (float((own >> 16) & 0xff) / 255.0 - 0.5) * METRES_BETWEEN_RUNNELS * 0.4;
    float aside = (where - float(column) - 0.5) * METRES_BETWEEN_RUNNELS - strays;
    float head = METRES_OF_A_DROP_THAT_RUNS;

    beaded.isUnder(float2(aside, (behind - head * 1.6) / 1.6) / head, 1.0);

    if (behind > head * 1.6)
    {
        float left = saturate(1.0 - behind / METRES_ITS_TRAIL_LASTS);

        beaded.isUnder(float2(aside / (head * 0.55), 0.0), left);
    }
}

void runsWithRain(inout Surface surface, uint instance, float metresAcross, float3 toward)
{
    float seen = 1.0 - smoothstep(BEADS_ARE_SEEN_WHOLE_WITHIN, BEADS_ARE_UNSEEN_FROM, metresAcross);

    if (seen <= 0.0 || (frame.weather.wet <= 0.0 && frame.weather.patches == 0))
    {
        return;
    }

    float open = max(
        opennessOver(instance, surface.place, surface.facing),
        opennessOver(instance, surface.place, -surface.facing));

    Weathering stands = { frame.weather.wet, 0.0, 0.0, 0.0, open, false };

    stands.isPatchedAt(surface.place);

    if (stands.wet <= 0.0 || stands.open <= 0.0)
    {
        return;
    }

    float3x4 rows = instances[instance].worldFromGrid;
    float3 at = surface.place - float3(rows[0].w, rows[1].w, rows[2].w);
    float3 level = cross(float3(0.0, 1.0, 0.0), surface.facing);
    float steep = length(level);
    Beaded beaded = {};

    if (steep > RUNS_FROM_AS_STEEP_AS)
    {
        float3 first = level / steep;
        float3 second = cross(surface.facing, first);
        float2 on = float2(dot(at, first), dot(at, second));

        float large = MOST_LARGE_BEADS * stands.wet;
        float small = MOST_SMALL_BEADS * stands.wet;

        beadsOver(on, METRES_BETWEEN_LARGE_BEADS, LARGE_BEADS_ARE_TURNED, large, 23, beaded);
        beadsOver(on, METRES_BETWEEN_SMALL_BEADS, SMALL_BEADS_ARE_TURNED, small, 31, beaded);

        if (open > 0.0)
        {
            runnelsOver(on, beaded);
        }

        surface.normal = leaningToward(
            normalize(surface.normal + (first * beaded.leans.x + second * beaded.leans.y) * (seen * stands.open)),
            toward);
        surface.diffuse *= 1.0 - beaded.hides * seen * stands.open;
    }
}

void ringsWithRain(inout Surface surface, uint instance, float metresAcross, float3 toward)
{
    if (surface.facing.y <= FLAT_FROM * 0.5)
    {
        return;
    }

    float2 leans = leansByTheRain(surface.place.xz, metresAcross);

    if (any(leans != 0.0))
    {
        leans *= opennessOver(instance, surface.place, surface.facing);
        surface.normal = leaningToward(normalize(surface.normal - float3(leans.x, 0.0, leans.y)), toward);
    }
}

public void wearsTheWeather(
    inout Surface surface,
    Bared bared,
    uint instance,
    float metresAcross,
    float3 toward)
{
    if (KNOWS_NO_WEATHER || frame.weather.there == 0)
    {
        return;
    }

    if (surface.waved)
    {
        ringsWithRain(surface, instance, metresAcross, toward);

        return;
    }

    if (surface.transmission > 0.0)
    {
        runsWithRain(surface, instance, metresAcross, toward);

        return;
    }

    float held = saturate(HELD_BY_A_WALL * (1.0 + surface.facing.y / GONE_BENEATH));

    if (held <= 0.0)
    {
        return;
    }

    Under under;

    under.open = opennessOver(instance, surface.place, surface.facing);

    Weathering stands = {
        frame.weather.wet * under.open,
        frame.weather.pools,
        frame.weather.lies * under.open,
        smoothstep(OPEN_ENOUGH_FOR_A_PUDDLE, 1.0, under.open),
        under.open,
        false };

    stands.isPatchedAt(surface.place);

    if (!stands.isPatched && (under.open <= 0.0 || (frame.weather.patches > 0 && stands.isBare())))
    {
        return;
    }

    under.at = frame.weather.eyeAmongPuddles.xz + surface.place.xz;
    under.smooth = unfolded(unpackSnorm2x16ToFloat(bared.smooth));
    under.metresAcross = metresAcross;

    float flat = smoothstep(FLAT_FROM, FLAT_WHOLLY_FROM, surface.facing.y);
    float filled = flat > 0.0
        ? filledAt(under, stands.pools) * flat * stands.fills
        : 0.0;
    float wet = max(stands.wet * held, filled);

    if (wet > 0.0)
    {
        soaks(surface, bared, under, wet);
    }

    if (filled > 0.0)
    {
        lieUnderWater(surface, under, filled);
    }

    if (stands.lies > 0.0)
    {
        liesUnderSnow(surface, under, stands.lies * snowBorneBy(instance));
    }

    surface.normal = leaningToward(surface.normal, toward);
}
