module overcast;

import shared.cloud;
import shared.fog;
import shared.haze;
import shared.shape;
import shared.viewed;
import shared.world;

[[vk::binding(42, 0)]] public Texture2D<float4> cloudsAround;

static const uint MOST_STEPS = 128;
static const uint MOST_STEPS_RETRACED = 400;
static const float STEPS_OVER_THE_THICKNESS = 36.0;
static const float STEPS_OVER_THE_THICKNESS_RETRACED = 66.0;
static const float STEP_FOR_EACH_METRE_AWAY = 0.012;
static const float STEP_BESIDE_THE_EYE = 4.0;
static const float STEP_FOR_EACH_METRE_WITHIN = 0.1;
static const float SHARE_OF_THE_STEPS_FAR_OFF = 0.6;
static const float LEAST_LEFT = 0.01;
static const float FORWARDNESS_ONCE_SPREAD = 0.45;
static const float BEYOND_THE_EDGE = 2.0 / 3.0;
static const float MEAN_DENSITY = 0.5;
static const float METRES_A_FLASH_FILLS = 450.0;
static const float METRES_A_FLASH_REACHES = 1800.0;
static const float3 COLOUR_OF_A_FLASH = float3(0.82, 0.88, 1.0);

public struct Clouded
{
    public float3 light;
    public float passed;

    public static Clouded notAtAll()
    {
        Clouded clouded;

        clouded.light = 0.0;
        clouded.passed = 1.0;

        return clouded;
    }

    public float3 over(float3 found)
    {
        return found * passed + light;
    }
};

float phaseOf(float forward, float cosine)
{
    float part = max(1.0 + forward * forward - 2.0 * forward * cosine, 1e-6);

    return (1.0 - forward * forward) / (4.0 * PI * part * sqrt(part));
}

public float slopeOfTheLight()
{
    float covered = saturate(1.0 - frame.clouds.least);

    return lerp(1.0, frame.clouds.steepness, covered * covered);
}

public float shareLetThrough(float whole)
{
    float slope = slopeOfTheLight();
    float thick = whole * slope * (1.0 - FORWARDNESS_OF_A_CLOUD);

    return ((3.0 * slope + 2.0) - (3.0 * slope - 2.0) * exp(-thick / slope)) / (4.0 + 3.0 * thick);
}

struct Lighting
{
    float3 sun;
    float3 sky;
    float3 ground;
    float ahead;
    float spread;
    float slope;

    static Lighting over(float3 along)
    {
        Lighting lighting;
        float cosine = dot(along, frame.towardTheSun);
        float middle = frame.clouds.base + 0.5 * frame.clouds.thickness - frame.aboveTheSea;

        lighting.sun = sunlightAboveTheClouds(float3(0.0, middle, 0.0));
        lighting.sky = overall[uint2(1, 0)].rgb;
        lighting.ground = overall[uint2(2, 0)].rgb * lightLeftBeneath();
        lighting.ahead = phaseOf(FORWARDNESS_OF_A_CLOUD, cosine);
        lighting.spread = phaseOf(FORWARDNESS_ONCE_SPREAD, cosine);
        lighting.slope = slopeOfTheLight();

        return lighting;
    }

    float3 from(Shade shade, float high, float body)
    {
        float turned = 1.0 - FORWARDNESS_OF_A_CLOUD;
        float thick = shade.above * slope * turned;
        float share = shareLetThrough(shade.whole);
        float left = exp(-thick / slope);
        float straight = exp(-shade.above);
        float around = 3.0 * slope * slope + 2.0 * slope
            - slope * share * (2.0 + 3.0 * thick)
            - 3.0 * slope * slope * left;
        float direct = straight * ahead + max(left - straight, 0.0) * spread;
        float metres = frame.clouds.thickness * frame.clouds.lost * MEAN_DENSITY * turned * sqrt(body);
        float over = max(topOf(body) - high, 0.0) * metres;
        float under = high * metres;

        return sun * (direct + max(around, 0.0) / (4.0 * PI))
            + (sky * (under + BEYOND_THE_EDGE) + ground * (over + BEYOND_THE_EDGE))
                / (over + under + 2.0 * BEYOND_THE_EDGE);
    }
};

struct Marched
{
    float3 light;
    float passed;
    float far;
};

float3 litByAFlash(float3 place)
{
    if (frame.weather.flash <= 0.0)
    {
        return 0.0;
    }

    float away = length(place - frame.weather.toTheFlash);
    float near = away / METRES_A_FLASH_FILLS;

    return COLOUR_OF_A_FLASH * (frame.weather.flash * exp(-away / METRES_A_FLASH_REACHES) / (1.0 + near * near));
}

Marched marchedThrough(float3 from, float3 along, Crossing crossing, float jitter, bool finely)
{
    Marched marched;
    Lighting lighting = Lighting.over(along);
    float clear = metresLeftClear(from);
    float longest = frame.clouds.thickness
        / (finely ? STEPS_OVER_THE_THICKNESS_RETRACED : STEPS_OVER_THE_THICKNESS);
    float perMetre = finely ? STEP_FOR_EACH_METRE_AWAY * 0.3 : STEP_FOR_EACH_METRE_AWAY;
    uint most = finely ? MOST_STEPS_RETRACED : MOST_STEPS;

    perMetre = max(
        perMetre,
        log(max((crossing.far - clear) * perMetre / max((crossing.near - clear) * perMetre, longest), 1.0))
            / (SHARE_OF_THE_STEPS_FAR_OFF * float(most)));

    float reached = crossing.near;
    float gathered = 0.0;

    marched.light = 0.0;
    marched.passed = 1.0;
    marched.far = 0.0;

    for (uint index = 0; index < most && reached < crossing.far && marched.passed > LEAST_LEFT; index++)
    {
        float step = max(
            min(longest, STEP_BESIDE_THE_EYE + (reached - clear) * STEP_FOR_EACH_METRE_WITHIN),
            (reached - clear) * perMetre);

        step = index + 1 == most ? crossing.far - reached : min(step, crossing.far - reached);

        float far = reached + step * jitter;
        float3 place = from + along * far;
        float above = aboveTheSea(place);
        float high = highIn(above);
        float body = bodyAt(place.xz);
        float dense = denseAt(place.xz, high, body, far - clear);

        if (dense > 0.0)
        {
            float held = 1.0 - exp(-dense * frame.clouds.lost * step);

            Shade shade = shadeInACloud(place.xz, above, body, jitter - 0.5);

            marched.light += (lighting.from(shade, high, body) + litByAFlash(place)) * (marched.passed * held);
            marched.far += far * marched.passed * held;
            marched.passed *= 1.0 - held;
        }

        reached += step;
    }

    marched.far = marched.passed < 1.0 ? marched.far / (1.0 - marched.passed) : crossing.near;
    marched.passed = saturate((marched.passed - LEAST_LEFT) / (1.0 - LEAST_LEFT));

    return marched;
}

Clouded hazedOver(Marched marched, Hazed air)
{
    Clouded clouded;

    clouded.passed = marched.passed;
    clouded.light = air.light * (1.0 - marched.passed) + air.passed * marched.light;

    return clouded;
}

Hazed airBefore(float3 from, float3 along, float far, bool isOfTheEye)
{
    return isOfTheEye ? hazedByTheAirBefore(along, far) : hazedByTheAirAlong(from, along, far);
}

Clouded cloudsAlong(float3 from, float3 along, float far, float jitter, bool isOfTheEye)
{
    Crossing crossing = crossingTheClouds(from, along, far);

    if (!crossing.isAny())
    {
        return Clouded.notAtAll();
    }

    Marched marched = marchedThrough(from, along, crossing, jitter, frame.clouds.retraced != 0);

    return marched.passed < 1.0
        ? hazedOver(marched, airBefore(from, along, marched.far, isOfTheEye))
        : Clouded.notAtAll();
}

public Clouded cloudsBefore(float3 along, float far, float jitter)
{
    return cloudsAlong(0.0, along, far, jitter, true);
}

float3 skyPast(float3 from, float3 along, float3 found, bool isOfTheEye)
{
    float end = metresOfNothing(from, along);
    float left = max(lightLeftBeneath(), LEAST_LEFT);
    Crossing crossing = crossingTheClouds(from, along, end);

    if (crossing.beneathFrom <= 0.0)
    {
        if (!crossing.isAny())
        {
            return found * left;
        }

        float3 light = airBefore(from, along, crossing.near, isOfTheEye).light;

        return max(found - light * ((1.0 - left) / left), found * left);
    }

    if (end >= WITHOUT_END || crossing.beneathFrom >= end)
    {
        return found;
    }

    float3 light = airBefore(from, along, crossing.beneathFrom, isOfTheEye).light;

    return light + max(found - light, 0.0) * left;
}

public float3 skyPastTheClouds(float3 along, float3 found)
{
    return skyPast(0.0, along, found, true);
}

public float3 throughCloudsAndFog(float3 found, Clouded clouded, float3 along, Fogged fogged, float3 fog)
{
    Crossing crossing = crossingTheClouds(0.0, along, WITHOUT_END);

    return crossing.isAny() && crossing.near < fogged.far
        ? clouded.over(fogged.over(found, fog))
        : fogged.over(clouded.over(found), fog);
}

public float3 skyThroughTheClouds(float3 from, float3 along, float3 found, bool isNarrow, float jitter)
{
    float above = aboveTheSea(from);

    if (frame.clouds.retraced != 0 || isNarrow || max(above, frame.aboveTheSea) >= frame.clouds.base)
    {
        Clouded clouded = cloudsAlong(from, along, metresOfNothing(from, along), jitter, false);

        return clouded.over(skyPast(from, along, found, false));
    }

    if (along.y <= 0.0)
    {
        return found * lightLeftBeneath();
    }

    float4 held = cloudsAround.SampleLevel(
        repeated,
        aroundFrom(normalize(from + along * metresToTheClouds(from, along))),
        0.0);

    return max(found * held.a + held.rgb, 0.0);
}

public float4 heldAround(float3 along, float jitter)
{
    float end = metresOfNothing(0.0, along);
    float left = max(lightLeftBeneath(), LEAST_LEFT);
    Clouded clouded = cloudsBefore(along, end, jitter);
    Crossing crossing = crossingTheClouds(0.0, along, end);
    float3 unlit = hazedByTheAirBefore(along, min(crossing.near, end)).light * ((1.0 - left) / left);

    return float4(clouded.light - clouded.passed * unlit, clouded.passed);
}

float2 aroundFrom(float3 along)
{
    float up = asin(clamp(along.y, 0.0, 1.0)) / (0.5 * PI);

    uint2 size;

    cloudsAround.GetDimensions(size.x, size.y);

    float edge = 0.5 / float(size.y);

    return float2(atan2(along.z, along.x) / (2.0 * PI) + 0.5, clamp(sqrt(up), edge, 1.0 - edge));
}

public float3 alongFrom(float2 at)
{
    float up = at.y * at.y * 0.5 * PI;
    float around = (at.x - 0.5) * 2.0 * PI;

    return float3(cos(up) * cos(around), sin(up), cos(up) * sin(around));
}

public Clouded heldAroundTheEye(float3 along)
{
    if (along.y <= 0.0 || frame.aboveTheSea >= frame.clouds.base)
    {
        return Clouded.notAtAll();
    }

    float4 held = cloudsAround.SampleLevel(repeated, aroundFrom(along), 0.0);
    Clouded clouded;

    clouded.light = max(held.rgb, 0.0);
    clouded.passed = held.a;

    return clouded;
}

public float jitterOf(uint2 thread)
{
    static const float GOLDEN = 0.618033988;

    float across = frac(52.9829189 * frac(dot(float2(thread), float2(0.06711056, 0.00583715))));

    return frac(across + float(frame.index % 1024) * GOLDEN);
}
