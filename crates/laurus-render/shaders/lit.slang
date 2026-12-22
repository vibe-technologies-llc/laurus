import shared.bounce;
import shared.buffered;
import shared.chance;
import shared.fog;
import shared.haze;
import shared.lighting;
import shared.overcast;
import shared.reservoir;
import shared.scattering;
import shared.shape;
import shared.starlit;
import shared.veiled;
import shared.viewed;
import shared.world;

static const uint NEIGHBOURS = 4;
static const float REACH = 24.0;
static const float ALIKE = 0.9;
static const float ON_ONE_PLANE = 0.02;
static const uint NEIGHBOURS_OF_A_BOUNCE = 4;
static const float REACH_OF_A_BOUNCE = 40.0;

[[vk::binding(9, 0)]] StructuredBuffer<Bounce> bounces;
[[vk::binding(15, 0)]] StructuredBuffer<Reservoir> held;
[[vk::binding(16, 0)]] RWTexture2D<float4> scatteredLight;
[[vk::binding(17, 0)]] RWTexture2D<float4> mirroredLight;
[[vk::binding(18, 0)]] Texture2D<float4> freshLight;
[[vk::binding(19, 0)]] Texture2D<float4> freshBounce;
[[vk::binding(20, 0)]] Texture2D<float4> sharpBounce;
[[vk::binding(21, 0)]] RWTexture2D<float4> raw;
[[vk::binding(22, 0)]] RWTexture2D<float4> sunReached;
[[vk::binding(23, 0)]] Texture2D<float4> fogStraight;
[[vk::binding(24, 0)]] Texture2D<float4> fogAround;

static const float PIXELS_TO_ONE_MET = 4.0;

float4 throughWhatIsBefore(uint2 pixel, float3 along, float metres, float3 found)
{
    Fogged fogged = Fogged.notAtAll();
    float3 fog = 0.0;

    if (thereIsFog())
    {
        fogged = foggedBefore(along, metres);
        fog = metsTheFog(pixel)
            ? (fogStraight[pixel / 2].rgb + fogAround[pixel / 2].rgb) * PIXELS_TO_ONE_MET
            : float3(0.0);
    }

    found = frame.clouds.there != 0
        ? throughCloudsAndFog(found, cloudsSeenBy(float2(pixel), away[pixel], along), along, fogged, fog)
        : fogged.over(found, fog);

    return toTheNearestHalf(float4(sound(found, MOST_LIGHT), 1.0));
}

struct Gathered
{
    float3 diffuse;
    float3 specular;

    [mutating]
    void adds(Lobes lobes, float3 toward, float3 light)
    {
        diffuse += light * diffusedToward(lobes, toward);
        specular += light * specularOf(lobes, toward);
    }
};

Surface surfaceSeenAt(uint2 pixel)
{
    return surfaceAt(
        pixel,
        throughPixel(float2(pixel) + 0.5 - frame.jitter) * away[pixel]);
}

bool besides(uint2 pixel, Surface surface, float reach, inout Chance chance, out uint2 at)
{
    float2 two = chance.two();
    float around = 2.0 * PI * two.x;
    float2 aside = float2(cos(around), sin(around)) * (sqrt(two.y) * reach + 1.0);
    int2 there = int2(pixel) + int2(round(aside));

    at = uint2(there);

    if (any(there < 0) || any(there >= int2(frame.size)) || away[at] <= 0.0)
    {
        return false;
    }

    Surface other = surfaceSeenAt(at);

    return dot(other.facing, surface.facing) >= ALIKE
        && abs(dot(other.place - surface.place, surface.facing)) <= ON_ONE_PLANE * away[pixel];
}

Reservoir shared(uint2 pixel, Surface surface, Lobes lobes, inout Chance chance)
{
    Choosing choosing = Choosing.nothing();
    Reservoir own = held[pixel.y * frame.size.x + pixel.x];
    float strength = wantedOf(own, surface, lobes).strength;
    uint2 from[NEIGHBOURS];
    float counts[NEIGHBOURS];
    float over = own.count;

    choosing.weighs(own, strength, strength * own.weight * own.count, own.count, chance.one());

    for (uint one = 0; one < NEIGHBOURS; one++)
    {
        counts[one] = 0.0;
        from[one] = pixel;

        uint2 at;

        if (!besides(pixel, surface, REACH, chance, at))
        {
            continue;
        }

        Reservoir theirs = held[at.y * frame.size.x + at.x];
        float theirStrength = wantedOf(theirs, surface, lobes).strength;

        counts[one] = theirs.count;
        from[one] = at;
        choosing.weighs(
            theirs,
            theirStrength,
            theirStrength * theirs.weight * theirs.count,
            theirs.count,
            chance.one());
    }

    for (uint one = 0; one < NEIGHBOURS; one++)
    {
        if (counts[one] <= 0.0)
        {
            continue;
        }

        Surface other = surfaceSeenAt(from[one]);
        Lobes theirs = lobesOf(other, -normalize(other.place));

        over += wantedOf(choosing.chosen, other, theirs).strength > 0.0 ? counts[one] : 0.0;
    }

    return choosing.settledOver(over);
}

Bounce sharedBounce(uint2 pixel, Surface surface, Lobes lobes, inout Chance chance)
{
    Merging merging = Merging.nothing();
    Bounce own = bounces[pixel.y * frame.size.x + pixel.x];
    float over = own.count();
    uint2 from[NEIGHBOURS_OF_A_BOUNCE];
    float counts[NEIGHBOURS_OF_A_BOUNCE];

    merging.weighs(own, strengthOf(own, surface, lobes), 1.0, chance.one());

    for (uint one = 0; one < NEIGHBOURS_OF_A_BOUNCE; one++)
    {
        from[one] = pixel;
        counts[one] = 0.0;

        uint2 at;

        if (!besides(pixel, surface, REACH_OF_A_BOUNCE, chance, at))
        {
            continue;
        }

        Bounce theirs = bounces[at.y * frame.size.x + at.x];
        Surface other = surfaceSeenAt(at);

        from[one] = at;
        counts[one] = theirs.count();
        merging.weighs(
            theirs,
            strengthOf(theirs, surface, lobes),
            stretchedBetween(theirs, other.place, surface.place),
            chance.one());
    }

    for (uint one = 0; one < NEIGHBOURS_OF_A_BOUNCE; one++)
    {
        if (counts[one] <= 0.0)
        {
            continue;
        }

        Surface other = surfaceSeenAt(from[one]);
        Lobes theirs = lobesOf(other, -normalize(other.place));

        bool couldHave = strengthOf(merging.chosen, other, theirs) > 0.0
            && stretchedBetween(merging.chosen, other.place, surface.place) > 0.0;

        over += couldHave ? counts[one] : 0.0;
    }

    return merging.settledOver(over);
}

void partsTheWater(
    uint2 pixel,
    Surface surface,
    Lobes lobes,
    Gathered gathered,
    float4 sharp,
    bool isSeenThrough)
{
    bool isMostlyLitFromAbove = luminance(lobes.diffuse) > lobes.through;
    float3 beneath = isMostlyLitFromAbove
        ? (isSeenThrough ? sharp.rgb : float3(0.0)) + gathered.diffuse * lobes.diffuse
        : sharp.rgb * lobes.oftenThrough + gathered.diffuse * lobes.diffuse;
    bool isTold = isSeenThrough || isMostlyLitFromAbove;
    bool isMirrored = sharp.a >= 0.0 || surface.roughness >= SMOOTH_AS_A_MIRROR;

    scatteredLight[pixel] = toTheNearestHalf(float4(
        sound(isTold ? beneath / diffuseShareOf(surface, lobes.from) : float3(0.0), MOST_LIGHT),
        isTold ? 1.0 : NOT_TRACED));
    mirroredLight[pixel] = toTheNearestHalf(float4(
        sound(isMirrored ? gathered.specular / specularShareOf(surface, lobes.from) : float3(0.0), MOST_LIGHT),
        isMirrored ? max(sharp.a, 0.0) : NOT_TRACED));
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

    float far = away[pixel];
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);

    if (far <= 0.0)
    {
        scatteredLight[pixel] = 0.0;
        mirroredLight[pixel] = 0.0;
        sunReached[pixel] = 0.0;
        raw[pixel] = throughWhatIsBefore(pixel, along, metresTo(pixel, through), beyondTheAir(along));

        return;
    }

    Chance chance = Chance.of(pixel, frame.index, 3);
    Surface surface = surfaceAt(pixel, through * far);
    Lobes lobes = lobesOf(surface, -along);
    bool traced = hasItsTurn(pixel);
    float4 sharp = traced ? sharpBounce[pixel] : float4(0.0, 0.0, 0.0, NOT_TRACED);
    float3 freshest = traced ? freshBounce[pixel].rgb : float3(0.0);
    float3 sunlight = 0.0;
    float3 reached = 0.0;
    bool isSeenThrough = surface.waved && wentThrough(sharp.a);
    Gathered gathered;

    gathered.diffuse = 0.0;
    gathered.specular = isSeenThrough
        ? float3(0.0)
        : sharp.rgb * (surface.waved ? 1.0 - lobes.oftenThrough : 1.0);

    if (isSunlit(surface.place))
    {
        Sunlit sunlit = sunlightOn(surface, lobes, chance);

        sunlight = sunlit.light * scatteredBy(lobes, sunlit.toward);
        reached = sunlit.reached;
    }

    if (frame.lights > 0)
    {
        Reservoir chosen = shared(pixel, surface, lobes, chance);

        if (chosen.weight > 0.0)
        {
            Wanted wanted = wantedOf(chosen, surface, lobes);
            float3 reached = reachingTheLight(
                surface.leftToward(wanted.toward),
                wanted.toward,
                wanted.far,
                chance);

            gathered.adds(lobes, wanted.toward, wanted.light * chosen.weight * reached);
        }
    }

    Bounce bounce = sharedBounce(pixel, surface, lobes, chance);

    if (bounce.weight > 0.0)
    {
        float3 from = surface.leftToward(bounce.place - surface.place);
        float3 to = bounce.place - from;
        float apart = length(to);
        float3 toward = to / apart;
        float3 reached = reachingThroughNothing(from, toward, apart * SHORT_OF_THE_LIGHT, chance);
        float3 light = bounce.arriving() * bounce.weight * reached;

        gathered.diffuse += light * diffusedToward(lobes, toward);

        if (surface.roughness >= SMOOTH_AS_A_MIRROR)
        {
            gathered.specular += light * specularOf(lobes, toward);
        }
    }

    if (surface.waved)
    {
        partsTheWater(pixel, surface, lobes, gathered, sharp, isSeenThrough);
    }
    else
    {
        scatteredLight[pixel] = toTheNearestHalf(float4(sound(gathered.diffuse, MOST_LIGHT), 1.0));
        mirroredLight[pixel] = toTheNearestHalf(float4(
            sound(gathered.specular / specularShareOf(surface, -along), MOST_LIGHT),
            surface.roughness < SMOOTH_AS_A_MIRROR || surface.transmission > 0.0 ? sharp.a : max(sharp.a, 0.0)));
    }

    sunReached[pixel] = float4(reached, 1.0);
    raw[pixel] = throughWhatIsBefore(
        pixel,
        along,
        far * length(through),
        hazedBefore(along, far * length(through)).over(
            surface.glow + sunlight + freshLight[pixel].rgb + freshest));
    tallysTheRays(pixel);
}
