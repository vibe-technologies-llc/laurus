module haze;

import shared.cloud;
import shared.dome;
import shared.fog;
import shared.pictured;
import shared.shape;
import shared.viewed;
import shared.world;

static const float METRES_IN_A_KILOMETRE = 1000.0;
static const float METRES_THAT_HARDLY_COUNT = 100.0;
static const float NOT_WORTH_ASKING = 25.0;
static const float MOST_FOLDS = 60.0;
static const float SMALL = 1e-3;

[[vk::binding(8, 0)]] public Texture2D<float4> sky;
[[vk::binding(32, 0)]] public Texture2D<float4> skies;
[[vk::binding(33, 0)]] public Texture2D<float4> aloft;
[[vk::binding(34, 0)]] public Texture2D<float4> hazeLit;
[[vk::binding(35, 0)]] public Texture2D<float4> hazeAhead;
[[vk::binding(36, 0)]] public Texture2D<float4> hazeLost;

public struct Hazed
{
    public float3 passed;
    public float3 light;

    public static Hazed notAtAll()
    {
        Hazed hazed;

        hazed.passed = 1.0;
        hazed.light = 0.0;

        return hazed;
    }

    public float3 over(float3 found)
    {
        return found * passed + light;
    }
};

public float metresOfNothing(float3 from, float3 along)
{
    float above = max(aboveTheSea(from), 0.0);
    float nearest = -(frame.radiusOfTheGround + above) * along.y;
    float squared = above * (2.0 * frame.radiusOfTheGround + above);
    float left = nearest * nearest - squared;

    return nearest > 0.0 && left >= 0.0 ? squared / (nearest + sqrt(left)) : WITHOUT_END;
}

float3 aloftAt(float above, uint row)
{
    uint2 size;

    aloft.GetDimensions(size.x, size.y);

    float share = shareAloft(above / METRES_IN_A_KILOMETRE);
    float2 at = float2(share * float(size.x - 1) + 0.5, float(row) + 0.5) / float2(size);

    return aloft.SampleLevel(repeated, at, 0.0).rgb;
}

public float3 sunlightAboveTheClouds(float3 place)
{
    if (frame.sunIsOfThePicture != 0)
    {
        return frame.sunOfThePicture;
    }

    return frame.sunShines != 0 ? aloftAt(aboveTheSea(place), 0) : float3(0.0);
}

public float3 sunlightAt(float3 place)
{
    return frame.clouds.there != 0
        ? sunlightAboveTheClouds(place) * passedByTheClouds(place)
        : sunlightAboveTheClouds(place);
}

public float4 skyToward(float3 along, float radians)
{
    if (showsAPicture())
    {
        return float4(picturedToward(along, radians), 0.0);
    }

    uint width;
    uint height;

    sky.GetDimensions(width, height);

    float2 at = skyAt(along, frame.towardTheSun, frame.dipOfTheHorizon);

    at.y = besideTheHorizon(at.y, float(height));

    return sky.SampleLevel(repeated, at, 0.0);
}

public float4 skyToward(float3 along)
{
    return skyToward(along, frame.angleOfAPixel);
}

public float3 skyFromAt(float3 place, float3 along, float radians)
{
    if (showsAPicture())
    {
        return picturedToward(along, radians);
    }

    uint width;
    uint height;

    skies.GetDimensions(width, height);

    float kilometres = max(aboveTheSea(place), 0.0) / METRES_IN_A_KILOMETRE;
    float rows = float(height / LAYERS_OF_THE_SKIES);
    float2 at = skyAt(
        along,
        frame.towardTheSun,
        dipOfTheHorizon(kilometres * METRES_IN_A_KILOMETRE / frame.radiusOfTheGround));
    float layer = layerOf(kilometres);
    float lower = min(floor(layer), float(LAYERS_OF_THE_SKIES - 2));

    at.y = besideTheHorizon(at.y, rows);

    float3 under = skies.SampleLevel(repeated, float2(at.x, (lower + at.y) / float(LAYERS_OF_THE_SKIES)), 0.0).rgb;
    float3 over = skies.SampleLevel(repeated, float2(at.x, (lower + 1.0 + at.y) / float(LAYERS_OF_THE_SKIES)), 0.0).rgb;

    return lerp(under, over, layer - lower);
}

float shareThatCounts(float far)
{
    return 1.0 - exp(-far / METRES_THAT_HARDLY_COUNT);
}

float3 sliced(Texture2D<float4> table, float2 at, float slice)
{
    uint2 size;

    table.GetDimensions(size.x, size.y);

    float around = at.x * float(WAYS_AROUND_THE_HAZE - 1) + 0.5;
    float lower = min(floor(slice), float(SLICES_OF_THE_HAZE - 2));
    float2 under = float2((lower * float(WAYS_AROUND_THE_HAZE) + around) / float(size.x), at.y);
    float2 over = under + float2(float(WAYS_AROUND_THE_HAZE) / float(size.x), 0.0);

    return lerp(
        table.SampleLevel(repeated, under, 0.0).rgb,
        table.SampleLevel(repeated, over, 0.0).rgb,
        slice - lower);
}

struct Above
{
    float thin;
    float low;
    float climbing;

    static Above along(float above, float climb)
    {
        Above found;

        found.thin = exp(-above * frame.airThinning);
        found.low = exp(-above * frame.hazeThinning);
        found.climbing = climb;

        return found;
    }

    float share(float thinning, float far)
    {
        float folds = clamp(climbing * thinning * far, -MOST_FOLDS, MOST_FOLDS);

        return abs(folds) < SMALL ? 1.0 - 0.5 * folds : (1.0 - exp(-folds)) / folds;
    }

    float3 thickOver(float far)
    {
        return far * (frame.airLost * (thin * share(frame.airThinning, far))
            + frame.hazeLost * (low * share(frame.hazeThinning, far)));
    }
};

public float3 passedOverTheAir(float3 from, float3 along, float far)
{
    return far < NOT_WORTH_ASKING
        ? float3(1.0)
        : exp(-shareThatCounts(far) * Above.along(aboveTheSea(from), along.y).thickOver(far));
}

Hazed hazedByThePicture(float3 from, float3 along, float far)
{
    Hazed hazed;

    hazed.passed = passedOverTheAir(from, along, far);
    hazed.light = hazeOfThePicture(along) * (1.0 - hazed.passed);

    return hazed;
}

public Hazed hazedByTheAirBefore(float3 along, float metresAway)
{
    float far = max(metresAway - frame.metresUnhazed, 0.0);

    if (far < NOT_WORTH_ASKING)
    {
        return Hazed.notAtAll();
    }

    uint width;
    uint rows;

    hazeLost.GetDimensions(width, rows);

    float kilometres = far / METRES_IN_A_KILOMETRE;
    float slice = sliceOf(kilometres);
    float2 at = skyAt(along, frame.towardTheSun, frame.dipOfTheHorizon);

    at.y = clamp(at.y, 0.5 / float(rows), 1.0 - 0.5 / float(rows));

    float counts = shareThatCounts(far);
    float3 lost = sliced(hazeLost, at, slice) * counts;
    float3 lit = sliced(hazeLit, at, slice)
        + sliced(hazeAhead, at, slice) * hazePhase(frame.forwardnessOfTheHaze, dot(along, frame.towardTheSun));
    Hazed hazed;

    hazed.passed = exp(-lost * kilometres);
    hazed.light = lit * counts * countedOver(lost, kilometres)
        * leftUnderTheClouds(frame.aboveTheSea, frame.aboveTheSea + along.y * far);

    return hazed;
}

public Hazed hazedBefore(float3 along, float metresAway)
{
    return showsAPicture()
        ? hazedByThePicture(0.0, along, max(metresAway - frame.metresUnhazed, 0.0))
        : hazedByTheAirBefore(along, metresAway);
}

public Hazed hazedByTheAirAlong(float3 from, float3 along, float far)
{
    if (far < NOT_WORTH_ASKING)
    {
        return Hazed.notAtAll();
    }

    float start = aboveTheSea(from);
    float middle = start + along.y * far * 0.5;
    float cosine = dot(along, frame.towardTheSun);
    float thin = exp(-middle * frame.airThinning);
    float low = exp(-middle * frame.hazeThinning);
    float3 lit = thin * (aloftAt(middle, 1) * airPhase(cosine) + aloftAt(middle, 2))
        + low * (aloftAt(middle, 0) * (hazePhase(frame.forwardnessOfTheHaze, cosine) * frame.hazeGivesBack)
            + aloftAt(middle, 3));
    float3 lost = thin * frame.airLost + low * frame.hazeLost;
    Hazed hazed;

    hazed.passed = exp(-shareThatCounts(far) * Above.along(start, along.y).thickOver(far));
    hazed.light = lit * (1.0 - hazed.passed) / max(lost, 1e-20)
        * leftUnderTheClouds(start, start + along.y * far);

    return hazed;
}

public Hazed hazedAlong(float3 from, float3 along, float far)
{
    return showsAPicture() ? hazedByThePicture(from, along, far) : hazedByTheAirAlong(from, along, far);
}

public struct Fogged
{
    public float share;
    public float far;
    public Hazed air;

    public static Fogged notAtAll()
    {
        Fogged fogged;

        fogged.share = 0.0;
        fogged.far = 0.0;
        fogged.air = Hazed.notAtAll();

        return fogged;
    }

    public float3 over(float3 found, float3 fog)
    {
        return found * (1.0 - share) + air.over(fog) * share;
    }
};

public Fogged foggedBefore(float3 along, float far)
{
    Met middle = metInTheMiddle(0.0, along, far);
    Fogged fogged;

    fogged.share = middle.share;
    fogged.far = middle.far;
    fogged.air = hazedBefore(along, middle.far);

    return fogged;
}
