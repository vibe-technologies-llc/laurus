import shared.bounce;
import shared.buffered;
import shared.chance;
import shared.fog;
import shared.haze;
import shared.leaning;
import shared.lighting;
import shared.overcast;
import shared.paned;
import shared.reservoir;
import shared.scattering;
import shared.shape;
import shared.starlit;
import shared.things;
import shared.veiled;
import shared.viewed;
import shared.world;

static const float REACH = 24.0;
static const float ALIKE = 0.9;
static const float ON_ONE_PLANE = 0.02;
static const float REACH_OF_A_BOUNCE = 40.0;
static const float LEAST_SCATTERED = 1e-4;
static const uint TAPS_OF_WHAT_SEEPED = 8;
static const float GOLDEN_TURN = 2.39996323;
static const uint RINGS = 3;
static const float WAYS_ASIDE_FROM_RING[RINGS + 1] = { 0.0, 2.0, 6.0, 1e30 };
static const float SHARE_OF_THE_WAY_ALIKE[RINGS] = { 0.4, 0.8, 1.6 };
static const float NEAREST_TAPS_REACH = 1.5;
static const float FARTHEST_TAPS_REACH = 48.0;
static const float LEAST_STEEPNESS = 0.2;
static const uint PIXELS_OF_A_TILE = 8;
static const uint AT_THE_SUN = 0;
static const uint LIGHT_FROM_THEM = 1;
static const uint BOUNCE_FROM_THEM = 2;
static const uint ASKED_AT_FIRST = 3;
static const uint THE_LIGHT = 0;
static const uint THE_BOUNCE = 1;
static const uint ASKED_AT_LAST = 2;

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

[[vk::binding(25, 0)]] RWStructuredBuffer<Reservoir> lightsKept;
[[vk::binding(26, 0)]] RWStructuredBuffer<Bounce> bouncesKept;
[[vk::binding(27, 0)]] RWTexture2D<float4> leaning;
[[vk::binding(28, 0)]] Texture2D<float4> paneShares;
[[vk::binding(29, 0)]] Texture2D<float4> panePassed;
[[vk::binding(30, 0)]] Texture2D<float4> paneScattered;
[[vk::binding(44, 0)]] Texture2D<float4> paneMirrored;
[[vk::binding(69, 0)]] Texture2D<float4> seepedLight;
[[vk::binding(70, 0)]] Texture2D<uint2> thoseSeen;

float3 throughThePanes(uint2 pixel, float3 found)
{
    if (frame.panes == 0)
    {
        return found;
    }

    return found * panePassed[pixel].rgb
        + freshOnThePanes(pixel, paneShares[pixel], paneScattered[pixel / 2], paneMirrored[pixel / 2]);
}

float4 throughWhatIsBefore(uint2 pixel, float3 along, float metres, float3 found)
{
    found = throughThePanes(pixel, found);

    Fogged fogged = Fogged.notAtAll();
    float3 fog = 0.0;

    if (thereIsFog())
    {
        fogged = foggedBefore(along, metres);
        fog = metsTheFog(pixel)
            ? (fogStraight[pixel / 2].rgb + fogAround[pixel / 2].rgb) * PIXELS_TO_THE_ONE_OF_FOUR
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
    float3 sheen;
    float3 seeped;
    float3 specular;
    float4 leaning;

    [mutating]
    void adds(Lobes lobes, float3 toward, float3 light)
    {
        scatters(lobes, toward, light);
        specular += light * mirroredOf(lobes, toward);
    }

    [mutating]
    void scatters(Lobes lobes, float3 toward, float3 light)
    {
        float3 found = light * diffusedToward(lobes, toward);

        diffuse += found;
        sheen += light * (sheenOf(lobes, toward) + dulledOf(lobes, toward));
        leaning += leaningOf(toward, luminance(found), abs(dot(lobes.normal, toward)));
    }

    float3 scattered(Surface surface, Lobes lobes)
    {
        return surface.sheen == 0 && !surface.letsLightSeep() && !surface.isPolished()
            ? diffuse
            : (diffuse * lobes.diffuse + sheen + seeped) / max(diffuseShareOf(surface, lobes.from), LEAST_SCATTERED);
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

uint2 withItsTurnNear(uint2 pixel)
{
    switch (frame.turns)
    {
        case 1:
            return pixel;
        case 2:
            return pixelWhoseTurnItIs(uint2(pixel.x / 2, pixel.y));
        default:
            return pixelWhoseTurnItIs(pixel / 2);
    }
}

float3 seepedFrom(uint ring, uint2 pixel, Surface surface, float metresOfAPixel, float turned)
{
    float3 alike = max(Seeping.of(surface.seeps).metres * SHARE_OF_THE_WAY_ALIKE[ring], metresOfAPixel);
    float farthest = clamp(
        max(alike.r, max(alike.g, alike.b)) / metresOfAPixel,
        NEAREST_TAPS_REACH,
        FARTHEST_TAPS_REACH);
    float3 sum = 0.0;
    float3 together = 0.0;

    for (uint tap = 0; tap < TAPS_OF_WHAT_SEEPED; tap++)
    {
        float out = sqrt(float(tap) / float(TAPS_OF_WHAT_SEEPED - 1)) * farthest;
        float around = turned + GOLDEN_TURN * float(tap);
        int2 there = int2(pixel) + int2(round(float2(cos(around), sin(around)) * out));
        uint2 at = withItsTurnNear(uint2(clamp(there, int2(0), int2(frame.size) - 1)));

        if (any(at >= frame.size)
            || away[at] <= 0.0
            || !lightSeepsAt(at)
            || !isOfOneThing(thoseSeen[pixel].x - 1, thoseSeen[at].x - 1))
        {
            continue;
        }

        Surface other = surfaceSeenAt(at);
        float4 seeped = seepedLight[at];
        float3 apart = (other.place - surface.place) / alike.r;
        float3 squared = dot(apart, apart) * (alike.r * alike.r) / (alike * alike);
        float3 weight = exp(-squared) * saturate(dot(other.facing, surface.facing)) + LEAST_SCATTERED;
        bool isOfTheRing = seeped.a >= WAYS_ASIDE_FROM_RING[ring] && seeped.a < WAYS_ASIDE_FROM_RING[ring + 1];

        sum += (isOfTheRing ? seeped.rgb : float3(0.0)) * weight;
        together += weight;
    }

    return sum / max(together, 1e-12);
}

float3 seepedAround(uint2 pixel, Surface surface, inout Chance chance)
{
    float metresOfAPixel = frame.angleOfAPixel * length(surface.place)
        / max(abs(dot(surface.facing, normalize(surface.place))), LEAST_STEEPNESS);
    float3 seeped = 0.0;

    for (uint ring = 0; ring < RINGS; ring++)
    {
        seeped += seepedFrom(ring, pixel, surface, metresOfAPixel, 2.0 * PI * chance.one());
    }

    return seeped;
}

bool isAskedAgain(uint2 pixel)
{
    uint2 tile = pixel / PIXELS_OF_A_TILE;

    return ((tile.x + tile.y + frame.index) & 1) == 0;
}

struct Asked
{
    float3 from;
    float3 toward;
    float far;
    bool isAtAll;
    float3 reached;

    static Asked nothing()
    {
        Asked asked;

        asked.from = 0.0;
        asked.toward = float3(0.0, 1.0, 0.0);
        asked.far = 0.0;
        asked.isAtAll = false;
        asked.reached = 0.0;

        return asked;
    }

    static Asked along(Surface surface, float3 toward, float far)
    {
        Asked asked;

        asked.from = surface.leftToward(toward);
        asked.toward = toward;
        asked.far = far;
        asked.isAtAll = true;
        asked.reached = 0.0;

        return asked;
    }

    static Asked upTo(Surface surface, float3 place)
    {
        Asked asked;

        asked.from = surface.leftToward(place - surface.place);

        float3 to = place - asked.from;
        float apart = length(to);

        asked.toward = to / apart;
        asked.far = apart * SHORT_OF_THE_LIGHT;
        asked.isAtAll = true;
        asked.reached = 0.0;

        return asked;
    }

    bool isReached()
    {
        return any(reached > 0.0);
    }
};

void asksInTurn<let COUNT : int>(inout Asked asked[COUNT], inout Chance chance)
{
    [loop]
    for (int turn = 0; turn < COUNT; turn++)
    {
        Asked one = asked[turn];

        if (one.isAtAll)
        {
            asked[turn].reached = reachingThroughNothing(one.from, one.toward, one.far, chance);
        }
    }
}

struct SharedLight
{
    Reservoir own;
    Reservoir theirs;
    float ownStrength;
    float strengthForThem;

    static SharedLight nothing()
    {
        SharedLight shared;

        shared.own = Reservoir.none();
        shared.theirs = Reservoir.none();
        shared.ownStrength = 0.0;
        shared.strengthForThem = 0.0;

        return shared;
    }

    static SharedLight of(uint2 pixel, Surface surface, Lobes lobes, inout Chance chance, out Asked fromThem)
    {
        uint2 at;
        bool isBeside = besides(pixel, surface, REACH, chance, at);
        SharedLight shared;

        shared.own = held[pixel.y * frame.size.x + pixel.x];
        shared.theirs = isBeside ? held[at.y * frame.size.x + at.x] : Reservoir.none();
        shared.ownStrength = shared.own.weight > 0.0 ? shared.own.strength() : 0.0;
        shared.strengthForThem = 0.0;
        fromThem = Asked.nothing();

        if (shared.theirs.count() > 0.0 && shared.ownStrength > 0.0)
        {
            Surface other = surfaceSeenAt(at);
            Wanted wanted = wantedOf(shared.own, other, lobesOf(other, -normalize(other.place)));

            shared.strengthForThem = wanted.strength;

            if (wanted.strength > 0.0)
            {
                fromThem = Asked.along(other, wanted.toward, wanted.far * SHORT_OF_THE_LIGHT);
            }
        }

        return shared;
    }

    Reservoir chosen(Surface surface, Lobes lobes, bool isLitForThem, inout Chance chance, out bool isOwn)
    {
        float ownCount = own.count();
        float theirCount = theirs.count();
        float all = ownCount + theirCount;

        isOwn = false;

        if (all <= 0.0)
        {
            return Reservoir.none();
        }

        Choosing choosing = Choosing.nothing();
        float ownHeed = ownCount / all;
        float theirShare = theirCount / all;

        if (theirs.weight > 0.0)
        {
            float strength = wantedOf(theirs, surface, lobes).strength;
            float heed = theirShare * heeded(theirCount * theirs.strength(), ownCount * strength);

            choosing.weighs(theirs, strength, heed * strength * theirs.weight, chance.one());
        }

        if (theirCount > 0.0 && ownStrength > 0.0)
        {
            ownHeed += theirShare
                * heeded(ownCount * ownStrength, isLitForThem ? theirCount * strengthForThem : 0.0);
        }

        isOwn = choosing.weighs(own, ownStrength, ownHeed * ownStrength * own.weight, chance.one());

        return choosing.settledAs(all);
    }
};

struct SharedBounce
{
    Bounce own;
    Bounce theirs;
    float ownStrength;
    float theirHeed;
    float stretched;

    static SharedBounce of(uint2 pixel, Surface surface, Lobes lobes, inout Chance chance, out Asked fromThem)
    {
        uint2 at;
        bool isBeside = besides(pixel, surface, REACH_OF_A_BOUNCE, chance, at);
        SharedBounce shared;

        shared.own = bounces[pixel.y * frame.size.x + pixel.x];
        shared.theirs = isBeside ? bounces[at.y * frame.size.x + at.x] : Bounce.none();
        shared.ownStrength = strengthOf(shared.own, surface, lobes);
        shared.theirHeed = 0.0;
        shared.stretched = 0.0;
        fromThem = Asked.nothing();

        float ownCount = shared.own.count();
        float theirCount = shared.theirs.count();

        if (theirCount <= 0.0)
        {
            return shared;
        }

        Surface other = surfaceSeenAt(at);
        Lobes theirLobes = lobesOf(other, -normalize(other.place));

        if (shared.theirs.weight > 0.0)
        {
            shared.stretched = stretchedBetween(shared.theirs, other.place, surface.place);
        }

        if (shared.stretched > 0.0)
        {
            shared.theirHeed = heeded(
                theirCount * strengthOf(shared.theirs, other, theirLobes) / shared.stretched,
                ownCount * strengthOf(shared.theirs, surface, lobes));
        }

        if (shared.ownStrength > 0.0)
        {
            float stretched = stretchedBetween(shared.own, other.place, surface.place);
            float byThem = stretched > 0.0
                ? theirCount * strengthOf(shared.own, other, theirLobes) / stretched
                : 0.0;

            if (chance.one() < heeded(byThem, ownCount * shared.ownStrength))
            {
                fromThem = Asked.upTo(other, shared.own.place);
            }
        }

        return shared;
    }

    Bounce chosen(Surface surface, Lobes lobes, bool isLeftToThem, inout Chance chance, out bool isOwn)
    {
        float ownCount = own.count();
        float theirCount = theirs.count();
        float all = ownCount + theirCount;

        isOwn = false;

        if (all <= 0.0)
        {
            return Bounce.none();
        }

        Merging merging = Merging.nothing();
        float theirShare = theirCount / all;
        float ownHeed = ownCount / all + (isLeftToThem ? 0.0 : theirShare);

        if (stretched > 0.0)
        {
            float strength = strengthOf(theirs, surface, lobes);

            merging.weighs(
                theirs,
                strength,
                theirShare * theirHeed * strength * theirs.weight * stretched,
                chance.one());
        }

        isOwn = merging.weighs(own, ownStrength, ownHeed * ownStrength * own.weight, chance.one());

        return merging.settledAs(all);
    }
};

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

    uint index = pixel.y * frame.size.x + pixel.x;
    float far = away[pixel];
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);

    if (far <= 0.0)
    {
        scatteredLight[pixel] = 0.0;
        mirroredLight[pixel] = 0.0;
        sunReached[pixel] = 0.0;
        leaning[pixel] = 0.0;
        raw[pixel] = throughWhatIsBefore(pixel, along, metresTo(pixel, through), beyondTheAir(along));
        lightsKept[index] = Reservoir.none();
        bouncesKept[index] = Bounce.none();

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
    gathered.sheen = 0.0;
    gathered.seeped = 0.0;
    gathered.leaning = 0.0;
    gathered.specular = isSeenThrough
        ? float3(0.0)
        : sharp.rgb * (surface.waved ? 1.0 - lobes.oftenThrough : 1.0);

    float3 seepedFreshly = 0.0;

    if (surface.letsLightSeep())
    {
        float3 shows = Seeping.of(surface.seeps).gives() * passedBeneath(surface, lobes.from);

        gathered.seeped = shows * seepedAround(pixel, surface, chance);
        seepedFreshly = traced ? shows * seepedLight[pixel].rgb * float(frame.turns) : float3(0.0);
    }

    Asked first[ASKED_AT_FIRST];
    Sunward sunward;
    SharedLight sharedLight = SharedLight.nothing();

    first[AT_THE_SUN] = Asked.nothing();
    first[LIGHT_FROM_THEM] = Asked.nothing();
    sunward.toward = frame.towardTheSun;
    sunward.light = 0.0;

    if (isSunlit(surface.place))
    {
        sunward = sunwardOf(surface, lobes, chance);

        if (sunward.mayBeReached)
        {
            first[AT_THE_SUN] = Asked.along(surface, sunward.toward, WITHOUT_END);
        }
    }

    if (frame.lights > 0)
    {
        sharedLight = SharedLight.of(pixel, surface, lobes, chance, first[LIGHT_FROM_THEM]);
    }

    SharedBounce sharedBounce = SharedBounce.of(pixel, surface, lobes, chance, first[BOUNCE_FROM_THEM]);

    asksInTurn(first, chance);

    if (first[AT_THE_SUN].isReached())
    {
        Asked asked = first[AT_THE_SUN];

        reached = asked.reached * clearOver(asked.from, asked.toward, WITHOUT_END);
        sunlight = sunward.light * reached * scatteredBy(lobes, sunward.toward);
    }

    Asked last[ASKED_AT_LAST];
    bool isLightOwn;
    bool isBounceOwn;
    Reservoir chosen = sharedLight.chosen(
        surface,
        lobes,
        first[LIGHT_FROM_THEM].isReached(),
        chance,
        isLightOwn);
    Wanted wanted = Wanted.nothing();

    last[THE_LIGHT] = Asked.nothing();
    last[THE_BOUNCE] = Asked.nothing();

    if (chosen.weight > 0.0)
    {
        wanted = wantedOf(chosen, surface, lobes);
        last[THE_LIGHT] = Asked.along(surface, wanted.toward, wanted.far * SHORT_OF_THE_LIGHT);
    }

    Bounce bounce = sharedBounce.chosen(
        surface,
        lobes,
        first[BOUNCE_FROM_THEM].isReached(),
        chance,
        isBounceOwn);

    if (bounce.weight > 0.0)
    {
        last[THE_BOUNCE] = Asked.upTo(surface, bounce.place);

        if (isBounceOwn && !isAskedAgain(pixel))
        {
            last[THE_BOUNCE].isAtAll = false;
            last[THE_BOUNCE].reached = 1.0;
        }
    }

    asksInTurn(last, chance);

    if (chosen.weight > 0.0)
    {
        Asked asked = last[THE_LIGHT];
        float3 reached = asked.reached
            * clearOver(asked.from, asked.toward, asked.far)
            * passedOverTheAir(asked.from, asked.toward, wanted.far);

        gathered.adds(lobes, wanted.toward, wanted.light * chosen.weight * reached);
        chosen.weight = isLightOwn || any(reached > 0.0) ? chosen.weight : 0.0;
    }

    lightsKept[index] = chosen;

    if (bounce.weight > 0.0)
    {
        Asked asked = last[THE_BOUNCE];
        float3 light = bounce.arriving() * bounce.weight * asked.reached;

        bounce.weight = isBounceOwn || asked.isReached() ? bounce.weight : 0.0;

        gathered.scatters(lobes, asked.toward, light);

        if (!mirrorsSharply(surface))
        {
            gathered.specular += light * mirroredOf(lobes, asked.toward);
        }
    }

    bouncesKept[index] = bounce;

    if (surface.waved)
    {
        partsTheWater(pixel, surface, lobes, gathered, sharp, isSeenThrough);
    }
    else
    {
        bool isTold = bounce.count() > 0.0 || surface.letsLightSeep();

        scatteredLight[pixel] = toTheNearestHalf(float4(
            sound(gathered.scattered(surface, lobes), MOST_LIGHT),
            isTold ? 1.0 : NOT_TRACED));
        mirroredLight[pixel] = toTheNearestHalf(float4(
            sound(gathered.specular / specularShareOf(surface, -along), MOST_LIGHT),
            mirrorsSharply(surface) || surface.transmission > 0.0 || !isTold
                ? sharp.a
                : max(sharp.a, 0.0)));
    }

    sunReached[pixel] = float4(reached, 1.0);
    leaning[pixel] = all(isfinite(gathered.leaning)) ? gathered.leaning : float4(0.0);
    raw[pixel] = throughWhatIsBefore(
        pixel,
        along,
        far * length(through),
        hazedBefore(along, far * length(through)).over(
            surface.glow + sunlight + freshLight[pixel].rgb + freshest + seepedFreshly));
    tallysTheRays(pixel);
}
