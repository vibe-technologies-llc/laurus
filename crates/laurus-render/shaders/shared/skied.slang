module skied;

import shared.fog;
import shared.harmonics;
import shared.haze;
import shared.overcast;
import shared.pictured;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

static const float ALPHA_THAT_SMOOTHS_THE_SKY = 0.3;
static const float SHARE_OF_THE_GRAIN_A_TAP_SMOOTHS = 0.25;
static const float3 UP = float3(0.0, 1.0, 0.0);
static const float LEAST_LEANED = 0.02;
static const float LEAST_CLEAR = 1e-6;
static const float MOST_SCATTERED = 0.999;
static const float LEAST_APART = 1e-3;
static const float SLANT_OF_WHAT_ARRIVES_LEVEL = 0.32;
static const float SLANT_ADDED_OVERHEAD = 0.42;
static const float SHARE_TURNED_FROM_ABOVE = 0.86;
static const float SHARE_AHEAD_ONCE_MORE_SCATTERED = 0.54;
static const float SPREAD_OF_A_LEVEL_SUN = 0.935;
static const float SPREAD_ADDED_BY_A_HIGH_SUN = 0.125;
static const float SLANT_OF_WHAT_IS_UNEVEN = 6.0;
static const float LEAST_MET = 1e-4;
static const uint TAPS_ALONG_A_GRAIN = 5;
static const float LEANS_ALONG_A_GRAIN[TAPS_ALONG_A_GRAIN] = { -1.3333, -0.4364, 0.0, 0.4364, 1.3333 };

[[vk::binding(21, 0)]] public StructuredBuffer<float4> harmonics;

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

public float3 irradianceOn(float3 normal)
{
    return skyBy(normal, float3(cosineOfTheBand(0), cosineOfTheBand(1), cosineOfTheBand(2)));
}

float thicknessToward(float3 place, float3 toward, float reach)
{
    return -log(max(clearOver(place, toward, reach), LEAST_CLEAR));
}

struct Bank
{
    float3 before;
    float3 after;
    float3 scatters;
    float turnsAhead;
    float leaned;
    float slant;
    float straight;
    float3 nearlyStraight;
    float3 fades;
    float3 fromTheTop;
    float3 fromTheGround;
    float3 fromTheSun;

    static Bank about(float3 place, float3 along, float3 colour, float forward)
    {
        float peak = forward * forward;
        float3 whole = min(colour, MOST_SCATTERED);
        float3 counted = 1.0 - whole * peak;
        float above = thicknessToward(place, UP, WITHOUT_END);
        float slanted = thicknessToward(place, frame.towardTheSun, WITHOUT_END);
        Bank bank = {};

        bank.before = counted * above;
        bank.after = counted * thicknessToward(place, -UP, metresOfNothing(place, -UP));
        bank.scatters = whole * (1.0 - peak) / counted;
        bank.turnsAhead = forward / (1.0 + abs(forward));
        bank.leaned = clamp(above / max(slanted, LEAST_CLEAR), LEAST_LEANED, 1.0);
        bank.slant = SLANT_OF_WHAT_ARRIVES_LEVEL + SLANT_ADDED_OVERHEAD * abs(along.y);
        bank.straight = exp(-slanted);
        bank.nearlyStraight = exp(-counted * slanted);

        return bank;
    }

    [mutating]
    void isLitBy(float3 fromAbove, float3 fromBelow, float3 sun)
    {
        float3 lost = 1.0 - scatters;
        float3 hindered = 1.0 - scatters * turnsAhead;
        float3 whole = before + after;

        fades = sqrt(3.0 * lost * hindered);

        float3 flows = 2.0 * sqrt(lost / (3.0 * hindered));
        float3 bent = fades * leaned;
        float spread = SPREAD_OF_A_LEVEL_SUN + SPREAD_ADDED_BY_A_HIGH_SUN * leaned;
        float3 given = 3.0 * spread * scatters * sun * leaned
            / (4.0 * PI * max(1.0 - bent * bent, LEAST_APART));

        fromTheSun = given * leaned * (1.0 + turnsAhead * lost);

        float3 flow = given * (2.0 / 3.0 + 2.0 * turnsAhead * lost * leaned * leaned);
        float3 outward = 1.0 + flows;
        float3 inward = (1.0 - flows) * exp(-fades * whole);
        float3 atTheTop = fromAbove + fromTheSun + flow;
        float3 atTheGround = fromBelow + (fromTheSun - flow) * exp(-whole / leaned);
        float3 over = 1.0 / (outward * outward - inward * inward);

        fromTheTop = (outward * atTheTop - inward * atTheGround) * over;
        fromTheGround = (outward * atTheGround - inward * atTheTop) * over;
    }

    float3 scatteredAt(float3 depth)
    {
        return scatters * (fromTheTop * exp(-fades * depth)
            + fromTheGround * exp(-fades * max(before + after - depth, 0.0))
            - fromTheSun * exp(-depth / leaned));
    }

    float3 arrivingFromAbove(float3 light, float3 sun, float turned)
    {
        float3 clear = exp(-before / slant);
        float3 met = 1.0 - clear;
        float3 off = slant - before * clear / max(met, LEAST_MET);
        float apart = 1.0 / slant - 1.0 / leaned;
        float3 crossed = abs(apart) < LEAST_APART
            ? before * clear
            : (exp(-before / leaned) - clear) / apart;

        return light * clear
            + met * scatteredAt(max(before - off, 0.0))
            + scatters * sun * crossed * (turned / slant);
    }

    float3 arrivingFromBelow(float3 light, float3 sun, float turned)
    {
        float3 clear = exp(-after / slant);
        float3 met = 1.0 - clear;
        float3 off = slant - after * clear / max(met, LEAST_MET);
        float apart = 1.0 / slant + 1.0 / leaned;
        float3 crossed = (1.0 - exp(-after * apart)) / apart;

        return light * clear
            + met * scatteredAt(before + max(off, 0.0))
            + scatters * sun * nearlyStraight * crossed * (turned / slant);
    }
};

public float3 skyInTheFogBy(float3 place, float3 along, float3 colour, float forward)
{
    float3 sun = sunlightAt(place);
    float3 fromAbove = harmonics[TERM_FROM_ABOVE].rgb / PI;
    float3 fromBelow = harmonics[TERM_FROM_BELOW].rgb / PI;
    float share = saturate(0.5 + SHARE_TURNED_FROM_ABOVE * forward * along.y);
    float3 uneven = skyBy(along, float3(1.0, forward, forward * forward))
        - lerp(fromBelow, fromAbove, share);
    float cosine = dot(along, frame.towardTheSun);
    Bank bank = Bank.about(place, along, colour, forward);
    float2 turned = phasesOf(
        float4(SHARE_AHEAD_ONCE_MORE_SCATTERED * forward, forward * forward, 0.0, 0.0),
        float4(cosine)).xy;

    bank.isLitBy(fromAbove, fromBelow, sun);

    float3 arriving = lerp(
        bank.arrivingFromBelow(fromBelow, sun, turned.x),
        bank.arrivingFromAbove(fromAbove, sun, turned.x),
        share);

    return max(
        arriving
            + uneven * exp(-SLANT_OF_WHAT_IS_UNEVEN * bank.before)
            + sun * max(bank.nearlyStraight - bank.straight, 0.0) * turned.y,
        0.0);
}

public float3 skyMirrored(float3 mirrored, float alpha)
{
    float smoothed = saturate(alpha / ALPHA_THAT_SMOOTHS_THE_SKY);
    float3 sharp = 0.0;

    if (smoothed < 1.0)
    {
        sharp = skyToward(mirrored, max(frame.angleOfAPixel, alpha * RADIANS_MIRRORED_FOR_AN_ALPHA)).rgb;
        sharp = frame.clouds.there != 0 ? skyThroughTheClouds(0.0, mirrored, sharp, false, 0.5) : sharp;
    }

    float3 spread = lerp(
        float3(1.0),
        float3(cosineOfTheBand(0), cosineOfTheBand(1), cosineOfTheBand(2)) / PI,
        saturate(alpha));

    return lerp(sharp, skyBy(mirrored, spread), smoothed);
}

public float3 skyMirroredBy(Lobes lobes, float3 mirrored)
{
    if (!lobes.hasAGrain())
    {
        return skyMirrored(mirrored, lobes.alpha);
    }

    float narrowed = max(lobes.alpha, lobes.alphaAlong * SHARE_OF_THE_GRAIN_A_TAP_SMOOTHS);
    float3 sum = 0.0;
    float together = 0.0;

    for (uint tap = 0; tap < TAPS_ALONG_A_GRAIN; tap++)
    {
        float3 leaned = lobes.normal + lobes.along * (lobes.alphaAlong * LEANS_ALONG_A_GRAIN[tap]);
        float3 toward = reflect(-lobes.from, normalize(leaned));
        float leaves = max(dot(lobes.from, leaned), 0.0) * passedAmongFacets(lobes, toward);

        if (leaves > 0.0)
        {
            sum += skyMirrored(toward, narrowed) * leaves;
            together += leaves;
        }
    }

    return together > 0.0 ? sum / together : skyMirrored(mirrored, narrowed);
}

public float3 mirroringOf(Surface surface, Lobes lobes)
{
    if (surface.isPolished())
    {
        return lobes.whole;
    }

    return surface.transmission > 0.0 ? float3(lobes.reflected) : specularShareOf(surface, lobes.from);
}
