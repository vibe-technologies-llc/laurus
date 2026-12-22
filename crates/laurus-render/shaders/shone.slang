import shared.buffered;
import shared.cells;
import shared.fog;
import shared.gleam;
import shared.harmonics;
import shared.haze;
import shared.lighting;
import shared.overcast;
import shared.probes;
import shared.scattering;
import shared.shape;
import shared.starlit;
import shared.veiled;
import shared.viewed;
import shared.world;

public struct Cascade
{
    public float4x4 clipFromWorld;
    public float texel;
    public float reach;
    public float fadesFrom;
    public float strays;
};

public struct Shining
{
    public Celling celling;
    public uint shadowed;
    public uint starry;
};

static const int TEXELS_OF_THE_FILTER = 4;
static const float WEIGHT_OF_THE_FILTER = 9.0;
static const float TEXELS_THE_FILTER_REACHES = 2.0;
static const float TEXELS_LIFTED_STRAIGHT = 0.5;
static const float NEAREST_A_LAMP = 1e-4;

[[vk::binding(20, 0)]] RWTexture2D<float4> light;
[[vk::binding(21, 0)]] StructuredBuffer<float4> harmonics;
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
[[vk::push_constant]] Shining shining;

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

float litIn(uint index, float3 place)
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

    return lit / WEIGHT_OF_THE_FILTER;
}

float3 liftedToward(Surface surface, float3 toward, float texel, float strays)
{
    float3 side = dot(surface.facing, toward) >= 0.0 ? surface.facing : -surface.facing;
    float cosine = saturate(dot(side, toward));
    float sine = sqrt(1.0 - cosine * cosine);

    float lifted = texel * (TEXELS_THE_FILTER_REACHES * sine + TEXELS_LIFTED_STRAIGHT);

    return surface.place + side * (lifted + strays + surface.strays);
}

float litInCascade(uint index, Surface surface, float3 toward)
{
    return litIn(index, liftedToward(surface, toward, cascades[index].texel, cascades[index].strays));
}

float sunReaching(Surface surface, float3 toward)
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

        float lit = litInCascade(index, surface, toward);

        if (ahead <= cascade.fadesFrom)
        {
            return lit;
        }

        float share = (ahead - cascade.fadesFrom) / (cascade.reach - cascade.fadesFrom);
        float beyond = index + 1 < count ? litInCascade(index + 1, surface, toward) : 1.0;

        return lerp(lit, beyond, share);
    }

    return 1.0;
}

float3 fromTheSun(Surface surface, Lobes lobes)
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

    return sunlight * scatteredBy(lobes, toward) * sunReaching(surface, toward);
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
    float2 size;

    lampward.GetDimensions(size.x, size.y);

    return lampward.GatherRed(exact, corner / size);
}

float litFrom(Side side, float3 place)
{
    float3 between = place - side.seenFrom;
    float ahead = dot(between, side.toward);

    if (ahead <= side.nearest)
    {
        return 1.0;
    }

    float2 clip = float2(dot(between, side.right), dot(between, side.up)) / (ahead * side.spread);
    float2 at = (clip * 0.5 + 0.5) * side.across - 0.5;

    if (any(at < 1.0) || any(at >= side.across - 2.0))
    {
        return 1.0;
    }

    float2 part = at - floor(at);
    float2 corner = side.corner + floor(at);
    float depth = side.nearest / ahead;
    float2 before = 1.0 - part;
    float4 above = float4(step(heldAbout(corner), depth));
    float4 aboveRight = float4(step(heldAbout(corner + float2(2.0, 0.0)), depth));
    float4 below = float4(step(heldAbout(corner + float2(0.0, 2.0)), depth));
    float4 belowRight = float4(step(heldAbout(corner + 2.0), depth));

    float lit = dot(above, float4(before.x, 1.0, before.y, before.x * before.y))
        + dot(aboveRight, float4(1.0, part.x, part.x * before.y, before.y))
        + dot(below, float4(before.x * part.y, part.y, 1.0, before.x))
        + dot(belowRight, float4(part.y, part.x * part.y, part.x, 1.0));

    return lit / WEIGHT_OF_THE_FILTER;
}

float lampReaching(Gleam lamp, Surface surface, float3 toward)
{
    if (lamp.sides == NO_SIDES)
    {
        return 1.0;
    }

    float3 between = surface.place - sides[lamp.firstSide].seenFrom;
    Side side = sides[sideFacing(lamp, between)];
    float texel = 2.0 * side.spread * max(dot(between, side.toward), 0.0) / side.across;
    float3 facing = dot(surface.facing, toward) >= 0.0 ? surface.facing : -surface.facing;
    float leaning = abs(dot(facing, side.right)) + abs(dot(facing, side.up));
    float straight = TEXELS_LIFTED_STRAIGHT + side.texelsAstray;
    float3 lifted = surface.place
        + facing * (texel * (TEXELS_THE_FILTER_REACHES * leaning + straight) + surface.strays);

    return litFrom(sides[sideFacing(lamp, lifted - side.seenFrom)], lifted);
}

float3 fromTheLamp(uint index, Surface surface, Lobes lobes)
{
    Gleam reach = gleams[index];
    Lamp lamp = lamps[index];
    float3 to = lamp.position - surface.place;
    float squared = dot(to, to);
    float past = squared * reach.overItsReachSquared;

    if (past >= 1.0 || squared <= lamp.radius * lamp.radius)
    {
        return 0.0;
    }

    float3 toward = to * rsqrt(squared);
    float aimed = saturate((dot(-toward, lamp.toward) - lamp.cosineOfTheEdge) * lamp.sharpness);

    if (aimed <= 0.0 || !surface.mayBeLitFrom(toward))
    {
        return 0.0;
    }

    float left = 1.0 - past * past;
    float3 light = lamp.candela * (left * left * aimed * aimed / max(squared, NEAREST_A_LAMP))
        * scatteredBy(lobes, toward);

    return luminance(light) > 0.0 ? light * lampReaching(reach, surface, toward) : 0.0;
}

float3 fromTheLamps(uint2 pixel, float ahead, Surface surface, Lobes lobes)
{
    Celling celling = shining.celling;
    uint tile = cellOfTheTile(pixel);
    uint slice = cellOfTheSlice(celling.sliceAt(ahead));
    float3 found = 0.0;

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
                found += fromTheLamp(word * LAMPS_OF_A_WORD + firstbitlow(held), surface, lobes);
                held &= held - 1;
            }
        }
    }

    return found;
}

float3 skyBy(float3 along, float3 weights)
{
    Terms terms = Terms.toward(along);
    float3 found = 0.0;

    for (uint term = 0; term < TERMS; term++)
    {
        found += harmonics[term].rgb * (terms.of[term] * weights[bandOf(term)]);
    }

    return max(found, 0.0);
}

float3 irradianceOn(float3 normal)
{
    return skyBy(normal, float3(cosineOfTheBand(0), cosineOfTheBand(1), cosineOfTheBand(2)));
}

float3 fromAround(Surface surface, Lobes lobes)
{
    float3 mirrored = reflect(-lobes.from, lobes.normal);
    Asked asked;

    asked.place = surface.place;
    asked.facing = surface.facing;
    asked.normal = lobes.normal;
    asked.mirrored = mirrored;
    asked.from = lobes.from;
    asked.looksBehind = lobes.letsThrough > 0.0;
    asked.looksAhead = true;

    Heard heard = heardAround(asked, frame.exposure);
    float3 around = heard.around + heard.beyond * irradianceOn(lobes.normal) / PI;
    float3 behind = heard.behind + heard.beyond * irradianceOn(-lobes.normal) / PI;
    float3 diffused = lobes.diffuse * lerp(around, behind, lobes.letsThrough);
    float3 spread = lerp(float3(1.0), float3(cosineOfTheBand(0), cosineOfTheBand(1), cosineOfTheBand(2)) / PI, saturate(lobes.alpha));
    float3 ahead = heard.ahead + (heard.skyAhead + heard.beyond) * skyBy(mirrored, spread);
    float3 mirroring = surface.transmission > 0.0 ? float3(lobes.reflected) : specularShareOf(surface, lobes.from);

    return diffused + mirroring * ahead;
}

float3 foggedLight(Met met, float3 along)
{
    float3 sun = sunlightAt(along * met.far) * met.phase(dot(along, frame.towardTheSun));

    return met.colour() * (sun + meanGivenTheFirst(harmonics[0].rgb));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    float far = away[pixel];
    float3 found;

    if (far <= 0.0)
    {
        found = skyToward(along).rgb + sunToward(0.0, along);
        found = frame.clouds.there != 0 ? skyPastTheClouds(along, found) : found;
        found += shining.starry != 0 ? starsSeen(along, frame.angleOfAPixel) : float3(0.0);
    }
    else
    {
        Surface surface = surfaceAt(pixel, through * far);
        Lobes lobes = lobesOf(surface, -along);

        found = surface.glow + fromTheSun(surface, lobes) + fromTheLamps(pixel, far, surface, lobes) + fromAround(surface, lobes);
        found = hazedBefore(along, far * length(through)).over(found);
    }

    Fogged fogged = Fogged.notAtAll();
    float3 fog = 0.0;

    if (thereIsFog())
    {
        Met met = metInTheMiddle(0.0, along, metresTo(pixel, through));

        fogged.share = met.share;
        fogged.far = met.far;
        fogged.air = hazedBefore(along, met.far);
        fog = foggedLight(met, along);
    }

    found = frame.clouds.there != 0
        ? throughCloudsAndFog(found, cloudsSeenBy(float2(pixel), far, along), along, fogged, fog)
        : fogged.over(found, fog);

    float4 whole = float4(sound(found, MOST_LIGHT), 1.0);

    light[pixel] = shining.starry != 0 ? whole : toTheNearestHalf(whole);
}
