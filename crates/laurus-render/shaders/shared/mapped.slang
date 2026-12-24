module mapped;

import shared.cells;
import shared.chance;
import shared.fog;
import shared.gleam;
import shared.harmonics;
import shared.haze;
import shared.lighting;
import shared.probes;
import shared.scattering;
import shared.shape;
import shared.shedding;
import shared.skied;
import shared.viewed;
import shared.world;

public struct Shining
{
    public Celling celling;
    public uint shadowed;
    public uint starry;
    public float leastLightOfALamp;
};

static const int TEXELS_OF_THE_FILTER = 4;
static const float WEIGHT_OF_THE_FILTER = 9.0;
static const float TEXELS_THE_FILTER_REACHES = 2.0;
static const float TEXELS_LIFTED_STRAIGHT = 0.5;
static const float TEXELS_THE_TENT_NEEDS = 1.5;
static const float TEXELS_ACROSS_THE_LAMPS = 4096.0;
static const float NEAREST_A_LAMP = 1e-4;
static const float COSINE_A_MAP_IS_TOO_COARSE_FOR = 0.1;
static const uint STREAM_OF_THE_PENUMBRAE = 24;
static const float GOLDEN_TURN = 2.39996323;
static const float GOLDEN_PART = 0.618033989;
static const float TEXELS_OF_A_GATHER = 4.0;
static const uint GATHERS_OF_CRESTS = 4;
static const float TEXELS_A_CREST_MAY_BE_ASTRAY = 12.0;
static const uint GATHERS_OF_A_PENUMBRA = 5;
static const float LEAST_SHARE_OF_THE_WAY_TO_WHAT_BLOCKS = 0.2;
static const float WIDEST_PENUMBRA_SOUGHT = 0.25;
public static const uint STEPS_AT_ONCE = 4;
static const float PIXELS_ACROSS_A_SHAFT = 2.0;
static const uint TURNS_OF_WHAT_IS_DIM = 4;
static const uint A_BIT_OF_EVERY_FOUR = 0x11111111;
static const float LEAST_TOGETHER = 1e-30;
static const float TEXELS_BLURRED_BY_THE_TENT = 1.5;
static const float LIGHT_A_PENUMBRA_BEGINS_AT = 0.0005;
static const float LIGHT_A_PENUMBRA_IS_WHOLE_AT = 0.002;
static const float LEAST_FOG_SEEN = 0.004;
static const uint STEPS_THROUGH_MIRRORED_FOG = 2;

[[vk::binding(22, 0)]] StructuredBuffer<Cascade> cascades;
[[vk::binding(23, 0)]] Texture2D<float> nearestCascade;
[[vk::binding(24, 0)]] Texture2D<float> nearCascade;
[[vk::binding(25, 0)]] Texture2D<float> farCascade;
[[vk::binding(26, 0)]] Texture2D<float> farthestCascade;
[[vk::binding(27, 0)]] StructuredBuffer<Gleam> gleams;
[[vk::binding(28, 0)]] StructuredBuffer<Side> sides;
[[vk::binding(29, 0)]] StructuredBuffer<uint> cells;
[[vk::binding(30, 0)]] Texture2D<float> lampward;
[[vk::binding(46, 0)]] SamplerState exact;
[[vk::binding(58, 0)]] Texture2D<float4> sunwardStains;
[[vk::binding(59, 0)]] Texture2D<float4> lampwardStains;
[[vk::binding(64, 0)]] Texture2D<float> crests;
[[vk::push_constant]] public Shining shining;

float heldIn(uint cascade, int2 texel)
{
    switch (cascade)
    {
        case 0:
            return nearestCascade[texel];
        case 1:
            return nearCascade[texel];
        case 2:
            return farCascade[texel];
        default:
            return farthestCascade[texel];
    }
}

float3 litIn<let STAINED : bool>(uint index, float3 place, bool isAPane)
{
    int2 size;

    nearestCascade.GetDimensions(size.x, size.y);

    float4 clip = mul(cascades[index].clipFromWorld, float4(place, 1.0));
    float2 at = (clip.xy * 0.5 + 0.5) * float2(size) - 0.5;
    float2 part = at - floor(at);
    int2 corner = int2(floor(at)) - 1;
    float across[TEXELS_OF_THE_FILTER] = { 1.0 - part.x, 1.0, 1.0, part.x };
    float down[TEXELS_OF_THE_FILTER] = { 1.0 - part.y, 1.0, 1.0, part.y };
    float lit = 0.0;

    for (int row = 0; row < TEXELS_OF_THE_FILTER; row++)
    {
        for (int column = 0; column < TEXELS_OF_THE_FILTER; column++)
        {
            int2 texel = corner + int2(column, row);
            bool within = all(texel >= 0) && all(texel < size);
            float nearer = within ? heldIn(index, texel) : 0.0;

            lit += clip.z >= nearer ? across[column] * down[row] : 0.0;
        }
    }

    lit /= WEIGHT_OF_THE_FILTER;

    return STAINED && !isAPane && lit > 0.0
        ? lit * stainOfTheSun(index, clip.xy * 0.5 + 0.5).rgb
        : float3(lit);
}

float4 stainOfTheSun(uint index, float2 within)
{
    float2 inside = clamp(
        within,
        0.5 / float(STAINS_ACROSS_A_CASCADE),
        1.0 - 0.5 / float(STAINS_ACROSS_A_CASCADE));
    float2 at = (float2(cornerOfTheCascade(index)) + inside) / float(CASCADES_ACROSS_THE_STAINS);

    return sunwardStains.SampleLevel(repeated, at, 0.0);
}

float3 liftedToward(Surface surface, float3 toward, float texel, float strays)
{
    float3 side = dot(surface.facing, toward) >= 0.0 ? surface.facing : -surface.facing;
    float cosine = saturate(dot(side, toward));
    float sine = sqrt(1.0 - cosine * cosine);

    float lifted = texel * (TEXELS_THE_FILTER_REACHES * sine + TEXELS_LIFTED_STRAIGHT);

    return surface.place + side * (lifted + strays + surface.strays);
}

float3 litInCascade<let STAINED : bool>(uint index, Surface surface, float3 toward)
{
    return litIn<STAINED>(
        index,
        liftedToward(surface, toward, cascades[index].texel, cascades[index].strays),
        surface.transmission > 0.0);
}

float3 sunReaching<let STAINED : bool>(Surface surface, float3 toward)
{
    if (shining.shadowed == 0)
    {
        return 1.0;
    }

    uint count;
    uint stride;

    cascades.GetDimensions(count, stride);

    float ahead = dot(surface.place, frame.forward);

    for (uint index = 0; index < count; index++)
    {
        Cascade cascade = cascades[index];

        if (ahead > cascade.reach)
        {
            continue;
        }

        float3 lit = litInCascade<STAINED>(index, surface, toward);

        if (ahead <= cascade.fadesFrom)
        {
            return lit;
        }

        float share = (ahead - cascade.fadesFrom) / (cascade.reach - cascade.fadesFrom);
        float3 beyond = index + 1 < count ? litInCascade<STAINED>(index + 1, surface, toward) : float3(1.0);

        return lerp(lit, beyond, share);
    }

    return 1.0;
}

public bool isGrazedByTheSun(Surface surface)
{
    return shining.shadowed != 0
        && surface.letsThrough <= 0.0
        && dot(surface.facing, frame.towardTheSun) < COSINE_A_MAP_IS_TOO_COARSE_FOR;
}

public float3 fromTheSun<let STAINED : bool>(Surface surface, Lobes lobes)
{
    float3 toward = frame.towardTheSun;

    if (!surface.mayBeLitFrom(toward))
    {
        return 0.0;
    }

    float3 sunlight = sunlightAt(surface.place);

    if (luminance(sunlight) <= 0.0)
    {
        return 0.0;
    }

    return sunlight * scatteredBy(lobes, toward) * sunReaching<STAINED>(surface, toward)
        * clearOver(surface.place, toward, WITHOUT_END);
}

uint sideFacing(Gleam lamp, float3 between)
{
    if (lamp.sides == ONE_SIDE)
    {
        return lamp.firstSide;
    }

    float3 along = abs(between);
    uint axis = along.x >= along.y && along.x >= along.z ? 0 : along.y >= along.z ? 1 : 2;

    return lamp.firstSide + axis * 2 + (between[axis] < 0.0 ? 1 : 0);
}

float4 heldAbout(float2 corner)
{
    return lampward.GatherRed(exact, corner / TEXELS_ACROSS_THE_LAMPS);
}

struct Fallen
{
    float2 at;
    float2 corner;
    float across;
    float depth;
    bool isPastTheNearest;

    static Fallen onto(Side side, float3 place)
    {
        float3 between = place - side.seenFrom;
        float ahead = dot(between, side.toward);
        float2 clip = float2(dot(between, side.right), dot(between, side.up)) / (ahead * side.spread);
        Fallen fallen;

        fallen.at = (clip * 0.5 + 0.5) * side.across;
        fallen.corner = side.corner;
        fallen.across = side.across;
        fallen.depth = side.nearest / ahead;
        fallen.isPastTheNearest = ahead > side.nearest;

        return fallen;
    }

    bool isWithin(float texels)
    {
        return isPastTheNearest && all(at >= texels) && all(at <= across - texels);
    }

    float litOfIt()
    {
        if (!isWithin(TEXELS_THE_TENT_NEEDS))
        {
            return 1.0;
        }

        float2 from = at - 0.5;
        float2 part = from - floor(from);
        float2 first = corner + floor(from);
        float2 before = 1.0 - part;
        float4 above = float4(step(heldAbout(first), depth));
        float4 aboveRight = float4(step(heldAbout(first + float2(2.0, 0.0)), depth));
        float4 below = float4(step(heldAbout(first + float2(0.0, 2.0)), depth));
        float4 belowRight = float4(step(heldAbout(first + 2.0), depth));

        float lit = dot(above, float4(before.x, 1.0, before.y, before.x * before.y))
            + dot(aboveRight, float4(1.0, part.x, part.x * before.y, before.y))
            + dot(below, float4(before.x * part.y, part.y, 1.0, before.x))
            + dot(belowRight, float4(part.y, part.x * part.y, part.x, 1.0));

        return lit / WEIGHT_OF_THE_FILTER;
    }

    float4 stainOfIt()
    {
        float2 within = clamp(at, TEXELS_OF_A_STAIN * 0.5, across - TEXELS_OF_A_STAIN * 0.5);

        return lampwardStains.SampleLevel(repeated, (corner + within) / TEXELS_ACROSS_THE_LAMPS, 0.0);
    }
};

struct Looked
{
    Side side;
    float2 texel;
    float ahead;
};

struct Tapped
{
    float4 blocked;
    float4 openings;
};

struct Penumbra
{
    Gleam lamp;
    Side side;
    float2 at;
    float2 first;
    float2 second;
    float3 facing;
    float overThePlane;
    float overTheNearest;
    float depth;
    float radius;
    float texelsOverATangent;
    float turn;

    static Penumbra of(Gleam lamp, Side side, float3 between, float3 facing, float3 lampFaces, float radius, float dither)
    {
        float ahead = dot(between, side.toward);
        float3 first;
        float3 second;
        Penumbra penumbra;

        across(lampFaces, first, second);

        penumbra.lamp = lamp;
        penumbra.side = side;
        penumbra.at = float2(dot(between, side.right), dot(between, side.up)) / ahead;
        penumbra.first = float2(dot(first, side.right), dot(first, side.up)) - penumbra.at * dot(first, side.toward);
        penumbra.second = float2(dot(second, side.right), dot(second, side.up)) - penumbra.at * dot(second, side.toward);
        penumbra.facing = facing;
        penumbra.overThePlane = side.nearest / min(dot(facing, between), -1e-6);
        penumbra.overTheNearest = 1.0 / side.nearest;
        penumbra.depth = side.nearest / ahead;
        penumbra.radius = radius;
        penumbra.texelsOverATangent = side.across / (2.0 * side.spread);
        penumbra.turn = dither * 2.0 * PI;

        return penumbra;
    }

    Looked lookedAlong(float2 tangent)
    {
        Looked looked;

        looked.side = side;
        looked.texel = side.across * 0.5 + tangent * texelsOverATangent;
        looked.ahead = 1.0;

        if (lamp.sides == ONE_SIDE || all(looked.texel >= 0.0) && all(looked.texel <= side.across))
        {
            return looked;
        }

        float3 way = side.toward + side.right * tangent.x + side.up * tangent.y;

        looked.side = sides[sideFacing(lamp, way)];
        looked.ahead = dot(way, looked.side.toward);
        looked.texel = looked.side.across * 0.5
            + float2(dot(way, looked.side.right), dot(way, looked.side.up)) * (texelsOverATangent / looked.ahead);

        return looked;
    }

    float2 leaningOver(Side seen)
    {
        return float2(dot(facing, seen.right), dot(facing, seen.up)) * (overThePlane / texelsOverATangent);
    }

    float planeAt(Side seen, float2 texel)
    {
        return dot(facing, seen.toward) * overThePlane + dot(leaningOver(seen), texel - seen.across * 0.5);
    }

    Tapped tappedAt(float2 tangent)
    {
        Looked looked = lookedAlong(tangent);
        float2 corner = clamp(round(looked.texel), 1.0, looked.side.across - 1.0);
        float2 half = leaningOver(looked.side) * 0.5;
        float4 planes = planeAt(looked.side, corner)
            + float4(half.y - half.x, half.x + half.y, half.x - half.y, -half.x - half.y);
        float4 held = heldAbout(looked.side.corner + corner);
        Tapped tapped;

        tapped.blocked = float4(held > max(planes, 0.0));
        tapped.openings = (held * looked.ahead - depth) * (overTheNearest * radius);

        return tapped;
    }

    Tapped tappedOnACrest(float2 tangent)
    {
        Looked looked = lookedAlong(tangent);
        float2 corner = clamp(
            round(looked.texel / TEXELS_OF_A_CREST),
            1.0,
            looked.side.across / TEXELS_OF_A_CREST - 1.0) * TEXELS_OF_A_CREST;
        float2 half = leaningOver(looked.side) * (TEXELS_OF_A_CREST * 0.5);
        float4 planes = planeAt(looked.side, corner)
            + float4(half.y - half.x, half.x + half.y, half.x - half.y, -half.x - half.y)
            + abs(half.x) + abs(half.y);
        float4 held = crests.GatherRed(exact, (looked.side.corner + corner) / TEXELS_ACROSS_THE_LAMPS);
        Tapped tapped;

        tapped.blocked = float4(held > max(planes, 0.0));
        tapped.openings = (held * looked.ahead - depth) * (overTheNearest * radius);

        return tapped;
    }

    float2 onTheLamp(float out, float around, float opened)
    {
        float2 aside = float2(cos(around), sin(around)) * (out * opened);

        return at + first * aside.x + second * aside.y;
    }

    float openingFound()
    {
        float texelsOpened = texelsOverATangent
            * min(
                radius * depth * overTheNearest * (1.0 / LEAST_SHARE_OF_THE_WAY_TO_WHAT_BLOCKS - 1.0),
                WIDEST_PENUMBRA_SOUGHT);
        float opened = texelsOpened / texelsOverATangent;
        uint gathers = texelsOpened > TEXELS_OF_A_CREST ? GATHERS_OF_CRESTS : 1;
        float part = frac(turn * GOLDEN_PART);
        Tapped straight = tappedAt(at);
        float together = dot(straight.blocked, 1.0);
        float openings = dot(straight.blocked, max(straight.openings, 0.0));

        for (uint one = 0; one < gathers; one++)
        {
            float out = one > 0 ? (float(one) - part) / float(GATHERS_OF_CRESTS - 1) : 0.0;
            Tapped tapped = tappedOnACrest(onTheLamp(out, turn + GOLDEN_TURN * float(one), opened));

            tapped.blocked *= float4(
                tapped.openings * texelsOverATangent >= out * texelsOpened - TEXELS_A_CREST_MAY_BE_ASTRAY);
            together += dot(tapped.blocked, 1.0);
            openings += dot(tapped.blocked, max(tapped.openings, 0.0));
        }

        return together > 0.0 ? min(openings / together, opened) : -1.0;
    }

    float litOfTheTent()
    {
        float2 texel = side.across * 0.5 + at * texelsOverATangent - 0.5;
        float2 part = texel - floor(texel);
        float2 before = 1.0 - part;
        float2 corner = floor(texel) - side.across * 0.5;
        float over = 1.0 / texelsOverATangent;
        float4 above = tappedAt(corner * over).blocked;
        float4 aboveRight = tappedAt((corner + float2(2.0, 0.0)) * over).blocked;
        float4 below = tappedAt((corner + float2(0.0, 2.0)) * over).blocked;
        float4 belowRight = tappedAt((corner + 2.0) * over).blocked;

        float blocked = dot(above, float4(before.x, 1.0, before.y, before.x * before.y))
            + dot(aboveRight, float4(1.0, part.x, part.x * before.y, before.y))
            + dot(below, float4(before.x * part.y, part.y, 1.0, before.x))
            + dot(belowRight, float4(part.y, part.x * part.y, part.x, 1.0));

        return 1.0 - blocked / WEIGHT_OF_THE_FILTER;
    }

    float litOfIt()
    {
        float opening = openingFound();

        if (opening < 0.0)
        {
            return 1.0;
        }

        if (opening * texelsOverATangent <= TEXELS_BLURRED_BY_THE_TENT)
        {
            return litOfTheTent();
        }

        float part = frac(turn * GOLDEN_PART);
        float together = 0.0;

        for (uint one = 0; one < GATHERS_OF_A_PENUMBRA; one++)
        {
            float up = (float(one) + part) / float(GATHERS_OF_A_PENUMBRA);
            float out = sqrt(1.0 - up * up);
            Tapped tapped = tappedAt(onTheLamp(out, turn + GOLDEN_TURN * float(one), opening));

            together += dot(tapped.blocked, float4(tapped.openings > 0.0));
        }

        return 1.0 - together / (float(GATHERS_OF_A_PENUMBRA) * TEXELS_OF_A_GATHER);
    }
};

float3 lampReaching<let STAINED : bool>(
    Gleam lamp,
    Surface surface,
    float3 toward,
    float3 lampFaces,
    float radius,
    float dither,
    float3 passedUnmapped)
{
    if (lamp.sides == NO_SIDES)
    {
        return passedUnmapped;
    }

    float3 between = surface.place - sides[lamp.firstSide].seenFrom;
    Side side = sides[sideFacing(lamp, between)];
    float texel = 2.0 * side.spread * max(dot(between, side.toward), 0.0) / side.across;
    float3 facing = dot(surface.facing, toward) >= 0.0 ? surface.facing : -surface.facing;
    float leaning = abs(dot(facing, side.right)) + abs(dot(facing, side.up));
    float straight = TEXELS_LIFTED_STRAIGHT + side.texelsAstray;
    bool isSoft = radius > 0.0;
    float liftedBy = isSoft ? straight : TEXELS_THE_FILTER_REACHES * leaning + straight;
    float3 lifted = surface.place + facing * (texel * liftedBy + surface.strays);
    Side fallenOn = sides[sideFacing(lamp, lifted - side.seenFrom)];
    Fallen fallen = Fallen.onto(fallenOn, lifted);
    float lit = isSoft && fallen.isWithin(TEXELS_THE_TENT_NEEDS)
        ? Penumbra.of(lamp, fallenOn, lifted - side.seenFrom, facing, lampFaces, radius, dither).litOfIt()
        : fallen.litOfIt();

    return STAINED && lit > 0.0 && surface.transmission <= 0.0
        ? lit * fallen.stainOfIt().rgb
        : float3(lit);
}

struct Shed
{
    float3 light;
    float3 toward;
    float far;

    static Shed by(uint index, Catching catching)
    {
        Lamp lamp = lamps[index];
        float3 place = catching.place;
        float3 to = lamp.position - place;
        float squared = dot(to, to);
        float past = squared * gleams[index].overItsReachSquared;
        Shed shed;

        shed.light = 0.0;
        shed.toward = to * rsqrt(max(squared, 1e-12));
        shed.far = sqrt(squared);

        if (past >= 1.0 || lamp.glows == 0 && squared <= lamp.radius * lamp.radius)
        {
            return shed;
        }

        float aimed = lamp.rootOfWhatIsSentToward(shed.toward);
        float left = 1.0 - past * past;

        shed.light = lamp.candela
            * (left * left * aimed * aimed / max(squared + lamp.spanned, NEAREST_A_LAMP));

        if (lamp.hasAPattern() && aimed > 0.0)
        {
            shed.light *= lamp.patternOn(catching);
        }

        return shed;
    }
};

interface ILitByALamp
{
    [mutating]
    void isReachedBy(uint index);
}

void asksTheLampsOfTheCell<T : ILitByALamp>(uint2 pixel, float ahead, inout T lit)
{
    Celling celling = shining.celling;
    uint tile = cellOfTheTile(pixel);
    uint slice = cellOfTheSlice(celling.sliceAt(ahead));

    for (uint some = 0; some < celling.wordsOfWords(); some++)
    {
        uint words = cells[celling.firstWordOfWordsOf(tile) + some]
            & cells[celling.firstWordOfWordsOf(slice) + some];

        while (words != 0)
        {
            uint word = some * WORDS_OF_A_WORD + firstbitlow(words);
            uint held = cells[celling.firstWordOf(tile) + word] & cells[celling.firstWordOf(slice) + word];

            words &= words - 1;

            while (held != 0)
            {
                lit.isReachedBy(word * LAMPS_OF_A_WORD + firstbitlow(held));
                held &= held - 1;
            }
        }
    }
}

struct OnASurface<let STAINED : bool> : ILitByALamp
{
    Surface surface;
    Lobes lobes;
    float3 passedUnmapped;
    float dither;
    float3 found;

    [mutating]
    void isReachedBy(uint index)
    {
        Shed shed = Shed.by(index, Catching.onAPixel(surface.place, surface.facing));

        if (all(shed.light <= 0.0) || !surface.mayBeLitFrom(shed.toward))
        {
            return;
        }

        Lamp lamp = lamps[index];
        float3 light = shed.light
            * (lamp.glows != 0 ? softOf(lobes, shed.toward) : scatteredBy(lobes, shed.toward));
        float strength = luminance(light);

        if (strength <= 0.0)
        {
            return;
        }

        float told = frame.isSeenStraightOn != 0
            ? 0.0
            : smoothstep(LIGHT_A_PENUMBRA_BEGINS_AT, LIGHT_A_PENUMBRA_IS_WHOLE_AT, strength);

        found += light
            * (lampReaching<STAINED>(
                    gleams[index],
                    surface,
                    shed.toward,
                    lamp.facesAlong(shed.toward),
                    lamp.radius * told,
                    frac(dither + GOLDEN_PART * float(index)),
                    passedUnmapped)
                * clearOver(surface.place, shed.toward, shed.far));
    }
};

public float3 fromTheLamps<let STAINED : bool>(uint2 pixel, float ahead, Surface surface, Lobes lobes)
{
    return fromTheLampsPast<STAINED>(1.0, pixel, ahead, surface, lobes);
}

public float3 fromTheLampsPast<let STAINED : bool>(
    float3 passedUnmapped,
    uint2 pixel,
    float ahead,
    Surface surface,
    Lobes lobes)
{
    Chance chance = Chance.of(pixel, frame.index, STREAM_OF_THE_PENUMBRAE);
    OnASurface<STAINED> lit;

    lit.surface = surface;
    lit.lobes = lobes;
    lit.passedUnmapped = passedUnmapped;
    lit.dither = chance.one();
    lit.found = 0.0;

    asksTheLampsOfTheCell(pixel, ahead, lit);

    return lit.found;
}

float3 sunSeenFrom<let STAINED : bool>(float3 place)
{
    if (shining.shadowed == 0)
    {
        return 1.0;
    }

    uint count;
    uint stride;

    cascades.GetDimensions(count, stride);

    float ahead = dot(place, frame.forward);

    for (uint index = 0; index < count; index++)
    {
        if (ahead > cascades[index].reach)
        {
            continue;
        }

        int2 size;

        nearestCascade.GetDimensions(size.x, size.y);

        float4 clip = mul(cascades[index].clipFromWorld, float4(place, 1.0));
        int2 texel = int2(floor((clip.xy * 0.5 + 0.5) * float2(size)));

        if (any(texel < 0) || any(texel >= size))
        {
            return 1.0;
        }

        float held = heldIn(index, texel);

        if (clip.z < held)
        {
            return 0.0;
        }

        if (!STAINED)
        {
            return 1.0;
        }

        float4 stain = stainOfTheSun(index, clip.xy * 0.5 + 0.5);
        float metresUp = (clip.z - held) * cascades[index].metresDeep();

        return metresUp < stain.a ? stain.rgb : float3(1.0);
    }

    return 1.0;
}

float3 lampSeenFrom<let STAINED : bool>(Gleam lamp, float3 place)
{
    if (lamp.sides == NO_SIDES)
    {
        return 1.0;
    }

    Fallen fallen = Fallen.onto(sides[sideFacing(lamp, place - sides[lamp.firstSide].seenFrom)], place);

    if (!fallen.isWithin(0.0))
    {
        return 1.0;
    }

    if (fallen.depth < lampward[int2(fallen.corner + fallen.at)])
    {
        return 0.0;
    }

    if (!STAINED)
    {
        return 1.0;
    }

    float4 stain = fallen.stainOfIt();

    return fallen.depth < stain.a ? stain.rgb : float3(1.0);
}

struct StepsOfTheEye
{
    Met mets[STEPS_AT_ONCE];
    float3 along;
    float4 fars;
    float4 forwards;
    float4 reds;
    float4 greens;
    float4 blues;
    float4 together;
    float4 turns;
    uint4 chosen;

    static StepsOfTheEye of(Met mets[STEPS_AT_ONCE], float3 along, inout Chance chance)
    {
        StepsOfTheEye steps;

        steps.mets = mets;
        steps.along = along;
        steps.reds = 0.0;
        steps.greens = 0.0;
        steps.blues = 0.0;
        steps.together = 0.0;
        steps.chosen = 0;

        [unroll]
        for (uint one = 0; one < STEPS_AT_ONCE; one++)
        {
            steps.fars[one] = mets[one].far;
            steps.forwards[one] = mets[one].forward();
            steps.turns[one] = chance.one();
        }

        return steps;
    }

    [mutating]
    void isReachedBy(uint index, float heeded)
    {
        Lamp lamp = lamps[index];
        float ahead = dot(lamp.position, along);
        float3 aside = lamp.position - along * ahead;
        float4 left = ahead - fars;
        float4 squared = dot(aside, aside) + left * left;
        float4 overFar = rsqrt(max(squared, 1e-12));
        float4 past = squared * gleams[index].overItsReachSquared;
        float4 eased = saturate(1.0 - past * past);
        float4 aimed = lamp.rootsOfWhatIsSentAt(
            -(dot(aside, lamp.toward) + left * dot(along, lamp.toward)) * overFar);
        float squaredWithin = lamp.glows != 0 ? 0.0 : lamp.radius * lamp.radius;
        float4 shares = eased * eased * aimed * aimed / max(squared + lamp.spanned, NEAREST_A_LAMP)
            * phasesOf(forwards, left * overFar)
            * float4(squared > squaredWithin)
            * heeded;
        float4 weights = shares * luminance(lamp.candela);
        float4 redly = shares * lamp.candela.r;
        float4 greenly = shares * lamp.candela.g;
        float4 bluely = shares * lamp.candela.b;

        if (lamp.hasAPattern())
        {
            float3x4 light = throughItsPattern(lamp, shares);

            redly = light[0];
            greenly = light[1];
            bluely = light[2];
            weights = float4(
                luminance(float3(redly.x, greenly.x, bluely.x)),
                luminance(float3(redly.y, greenly.y, bluely.y)),
                luminance(float3(redly.z, greenly.z, bluely.z)),
                luminance(float3(redly.w, greenly.w, bluely.w)));
        }

        reds += redly;
        greens += greenly;
        blues += bluely;
        together += weights;

        float4 drawn = turns * together;
        bool4 takes = drawn < weights;
        float4 turned = select(
            takes,
            drawn / max(weights, LEAST_TOGETHER),
            (drawn - weights) / max(together - weights, LEAST_TOGETHER));

        chosen = select(takes, uint4(index), chosen);
        turns = select(weights > 0.0, min(turned, JUST_BELOW_ONE), turns);
    }

    float3x4 throughItsPattern(Lamp lamp, float4 shares)
    {
        float3x4 light = 0.0;

        [loop]
        for (uint one = 0; one < STEPS_AT_ONCE; one++)
        {
            if (shares[one] <= 0.0)
            {
                continue;
            }

            float wide = PIXELS_ACROSS_A_SHAFT * frame.angleOfAPixel * fars[one];
            float3 passed = lamp.patternOn(Catching.inTheAir(along * fars[one], wide)) * lamp.candela * shares[one];

            light[0][one] = passed.r;
            light[1][one] = passed.g;
            light[2][one] = passed.b;
        }

        return light;
    }

    uint heldNear(uint tile, uint4 slices, uint word)
    {
        Celling celling = shining.celling;

        return cells[celling.firstWordOfTheNearOf(tile) + word]
            & (cells[celling.firstWordOfTheNearOf(slices.x) + word]
                | cells[celling.firstWordOfTheNearOf(slices.y) + word]
                | cells[celling.firstWordOfTheNearOf(slices.z) + word]
                | cells[celling.firstWordOfTheNearOf(slices.w) + word]);
    }

    uint heldAtAll(uint tile, uint4 slices, uint word)
    {
        Celling celling = shining.celling;

        return cells[celling.firstWordOf(tile) + word]
            & (cells[celling.firstWordOf(slices.x) + word]
                | cells[celling.firstWordOf(slices.y) + word]
                | cells[celling.firstWordOf(slices.z) + word]
                | cells[celling.firstWordOf(slices.w) + word]);
    }

    [mutating]
    void asksTheLamps(uint2 pixel, uint turn)
    {
        Celling celling = shining.celling;
        uint tile = cellOfTheTile(pixel);
        uint inTurn = A_BIT_OF_EVERY_FOUR << (turn % TURNS_OF_WHAT_IS_DIM);
        float ahead = dot(along, frame.forward);
        uint4 slices = uint4(
            cellOfTheSlice(celling.sliceAt(fars.x * ahead)),
            cellOfTheSlice(celling.sliceAt(fars.y * ahead)),
            cellOfTheSlice(celling.sliceAt(fars.z * ahead)),
            cellOfTheSlice(celling.sliceAt(fars.w * ahead)));

        for (uint some = 0; some < celling.wordsOfWords(); some++)
        {
            uint words = cells[celling.firstWordOfWordsOf(tile) + some];

            while (words != 0)
            {
                uint word = some * WORDS_OF_A_WORD + firstbitlow(words);
                uint near = heldNear(tile, slices, word);
                uint held = near | heldAtAll(tile, slices, word) & inTurn;

                words &= words - 1;

                while (held != 0)
                {
                    uint bit = held & -held;

                    isReachedBy(
                        word * LAMPS_OF_A_WORD + firstbitlow(held),
                        (near & bit) != 0 ? 1.0 : float(TURNS_OF_WHAT_IS_DIM));
                    held ^= bit;
                }
            }
        }
    }

    float3 scatteredAt<let STAINED : bool>(uint one)
    {
        if (together[one] <= 0.0)
        {
            return 0.0;
        }

        uint index = chosen[one];
        float3 place = along * mets[one].far;
        float3 seen = lampSeenFrom<STAINED>(gleams[index], place);

        if (all(seen <= 0.0))
        {
            return 0.0;
        }

        float3 to = lamps[index].position - place;
        float far = max(length(to), 1e-4);

        return float3(reds[one], greens[one], blues[one]) * seen * clearOver(place, to / far, far);
    }
};

struct InTheAir : ILitByALamp
{
    Met met;
    float3 along;
    Catching catching;
    float3 light;
    float together;
    float turn;
    uint chosen;

    static InTheAir at(Met met, float3 place, float3 along, float wide, float turn)
    {
        InTheAir lit;

        lit.met = met;
        lit.along = along;
        lit.catching = Catching.inTheAir(place, wide);
        lit.light = 0.0;
        lit.together = 0.0;
        lit.turn = turn;
        lit.chosen = 0;

        return lit;
    }

    [mutating]
    void isReachedBy(uint index)
    {
        Shed shed = Shed.by(index, catching);
        float3 arriving = shed.light * met.phase(dot(along, shed.toward));
        float weight = luminance(arriving);

        if (weight <= 0.0)
        {
            return;
        }

        light += arriving;
        together += weight;

        float drawn = turn * together;
        bool isTaken = drawn < weight;

        chosen = isTaken ? index : chosen;
        turn = min(isTaken ? drawn / weight : (drawn - weight) / (together - weight), JUST_BELOW_ONE);
    }

    float3 scattered()
    {
        if (together <= 0.0)
        {
            return 0.0;
        }

        float3 place = catching.place;
        float3 to = lamps[chosen].position - place;
        float far = max(length(to), 1e-4);

        return light
            * met.colour()
            * met.weight
            * lampSeenFrom<false>(gleams[chosen], place)
            * clearOver(place, to / far, far);
    }
};

public float3 fogOfTheLampsOnTheScreen(float3 from, float3 along, float reach, inout Chance chance)
{
    if (!thereIsFog() || !thereAreLamps())
    {
        return 0.0;
    }

    float offset = chance.one();
    float3 found = 0.0;
    float share = 0.0;

    for (uint step = 0; step < STEPS_THROUGH_MIRRORED_FOG; step++)
    {
        Met met = metInTurn(
            from,
            along,
            reach,
            (float(step) + offset) / float(STEPS_THROUGH_MIRRORED_FOG),
            chance);

        share = met.share;

        if (share <= LEAST_FOG_SEEN)
        {
            return 0.0;
        }

        float3 place = from + along * met.far;
        float3 seen = onTheScreen(place);
        float wide = PIXELS_ACROSS_A_SHAFT * frame.angleOfAPixel * (length(from) + met.far);
        InTheAir lit = InTheAir.at(met, place, along, wide, chance.one());

        asksTheLampsOfTheCell(uint2(clamp(seen.xy, 0.0, float2(frame.size) - 1.0)), 1.0 / seen.z, lit);
        found += lit.scattered();
    }

    return found * share / float(STEPS_THROUGH_MIRRORED_FOG);
}

public bool thereAreLamps()
{
    return shining.celling.lamps > 0;
}

public float3 scatteredOfTheLamps<let STAINED : bool>(
    uint2 pixel,
    uint turn,
    Met mets[STEPS_AT_ONCE],
    float3 along,
    inout Chance chance)
{
    StepsOfTheEye steps = StepsOfTheEye.of(mets, along, chance);
    float3 found = 0.0;

    steps.asksTheLamps(pixel, turn);

    [unroll]
    for (uint one = 0; one < STEPS_AT_ONCE; one++)
    {
        found += steps.scatteredAt<STAINED>(one) * mets[one].colour() * mets[one].weight;
    }

    return found;
}

public float3 scatteredOfTheSun<let STAINED : bool>(Met met, float3 place, float3 along)
{
    float3 toward = frame.towardTheSun;
    float3 sun = sunlightAt(place) * met.phase(dot(along, toward));

    if (luminance(sun) <= 0.0)
    {
        return 0.0;
    }

    float3 seen = sunSeenFrom<STAINED>(place);

    return any(seen > 0.0) ? sun * seen * clearOver(place, toward, WITHOUT_END) : float3(0.0);
}

public float3 arrivingAround(Met met, float3 place, float3 along)
{
    Heard heard = heardAround(Asked.inTheAir(place, along), frame.exposure);
    float forward = met.forward();

    return heard.turnedBy(forward) + (heard.beyond > 0.0 ? heard.beyond * skyInTheFogBy(place, along, met.colour(), forward) : float3(0.0));
}

public float3 scatteredWithoutLamps<let STAINED : bool>(Met met, float3 place, float3 along)
{
    return scatteredOfTheSun<STAINED>(met, place, along) + arrivingAround(met, place, along);
}

float3 fogSeenFrom<let STAINED : bool>(float3 from, float3 along, float reach)
{
    if (!thereIsFog())
    {
        return 0.0;
    }

    Met met = metInTheMiddle(from, along, reach);

    if (met.share <= LEAST_FOG_SEEN)
    {
        return 0.0;
    }

    return met.colour() * scatteredWithoutLamps<STAINED>(met, from + along * met.far, along) * met.share;
}

public struct Before
{
    public float3 light;
    public float3 passes;

    public static Before along<let STAINED : bool>(float3 from, float3 along, float reach, bool isBeforeTheSky)
    {
        Before before;
        Hazed air = Hazed.notAtAll();

        if (!isBeforeTheSky)
        {
            air = hazedAlong(from, along, reach);
        }

        before.light = air.light + fogSeenFrom<STAINED>(from, along, reach);
        before.passes = air.passed * clearOver(from, along, reach);

        return before;
    }

    public float3 over(float3 found)
    {
        return found * passes + light;
    }
};

float3 skyMirroredThroughTheFog(Heard heard, Lobes lobes, float3 place, float3 mirrored)
{
    float3 sky = (heard.skyAhead + heard.beyond) * skyMirroredBy(lobes, mirrored);

    if (!thereIsFog())
    {
        return sky;
    }

    float reach = metresOfNothing(place, mirrored);

    sky *= clearOver(place, mirrored, reach);

    return heard.beyond > 0.0 ? sky + heard.beyond * fogSeenFrom<false>(place, mirrored, reach) : sky;
}

public struct Surrounded
{
    public float3 light;
    public float3 ahead;
};

public Surrounded fromAround(Surface surface, Lobes lobes, float metresClear)
{
    float3 mirrored = reflect(-lobes.from, lobes.normal);
    Asked asked;

    asked.place = surface.place;
    asked.facing = surface.facing;
    asked.normal = lobes.normal;
    asked.mirrored = mirrored;
    asked.from = lobes.from;
    asked.metresClear = metresClear;
    asked.looksBehind = lobes.letsThrough > 0.0;
    asked.looksAhead = true;
    asked.isInTheAir = false;

    Heard heard = heardAround(asked, frame.exposure);
    float3 around = heard.around + heard.beyond * irradianceOn(lobes.normal) / PI;
    float3 behind = heard.behind + heard.beyond * irradianceOn(-lobes.normal) / PI;
    Surrounded found;

    found.ahead = heard.ahead + skyMirroredThroughTheFog(heard, lobes, surface.place, mirrored);
    found.light = lobes.diffuse * lerp(around, behind, lobes.letsThrough)
        + lobes.sheen * around
        + mirroringOf(surface, lobes) * found.ahead;

    if (lobes.isCoated())
    {
        Lobes coat = lobes.asItsCoat();

        asked.normal = coat.normal;
        asked.mirrored = reflect(-lobes.from, coat.normal);

        Heard above = heardAround(asked, frame.exposure);
        float3 mirroredAbove = above.ahead
            + skyMirroredThroughTheFog(above, coat, surface.place, asked.mirrored);

        found.light += lobes.coatWhole * mirroredAbove;
        found.ahead = surface.hidesUnderASmootherCoat() ? mirroredAbove : found.ahead;
    }

    return found;
}
