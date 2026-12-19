module stars;

import shared.chance;
import shared.shape;

static const uint FACES = 6;
static const uint CELLS_ACROSS_A_FACE = 24;
static const uint MOST_IN_A_CELL = 5;
static const float LIKELY = 0.52;
static const uint STREAM_OF_THE_STARS = 1009;
static const float KEPT_FROM_THE_EDGE = 0.07;
static const float SELDOMNESS_OF_THE_BRIGHT = 0.8;
static const float RAREST = 1e-4;
static const float MEAN_OVER_THE_FAINTEST = 4.37;
static const float WIDE_IN_PIXELS = 0.6;
static const float LEAST_WIDE = 2.2e-4;
static const float SPREADS_SEEN = 4.0;
static const float STRENGTH_OF_THE_BAND = 2.2;
static const float NARROWNESS_OF_THE_BAND = 5.5;

public static const float MEAN_OF_THE_STARS = float(FACES * CELLS_ACROSS_A_FACE * CELLS_ACROSS_A_FACE * MOST_IN_A_CELL)
    * LIKELY * MEAN_OVER_THE_FAINTEST / (4.0 * PI);

uint faceOf(float3 toward, out float2 on)
{
    float3 size = abs(toward);
    uint axis = size.x >= size.y && size.x >= size.z ? 0 : (size.y >= size.z ? 1 : 2);
    float along = toward[axis];

    on = atan(float2(toward[(axis + 1) % 3], toward[(axis + 2) % 3]) / along) * (4.0 / PI);

    return axis * 2 + (along < 0.0 ? 1 : 0);
}

float3 towardOn(uint face, float2 on)
{
    uint axis = face / 2;
    float along = (face & 1) != 0 ? -1.0 : 1.0;
    float2 aside = tan(on * (PI / 4.0)) * along;
    float3 toward;

    toward[axis] = along;
    toward[(axis + 1) % 3] = aside.x;
    toward[(axis + 2) % 3] = aside.y;

    return normalize(toward);
}

public float3 starsToward(float3 turned, float3 ahead, float angleOfAPixel, float3 warm, float3 cool)
{
    float2 on;
    uint face = faceOf(turned, on);
    float2 cells = (on * 0.5 + 0.5) * float(CELLS_ACROSS_A_FACE);
    uint2 cell = min(uint2(max(cells, 0.0)), CELLS_ACROSS_A_FACE - 1);
    float wide = max(angleOfAPixel * WIDE_IN_PIXELS, LEAST_WIDE);
    float straight = dot(turned, ahead);
    float3 onThePicture = turned / straight;
    float3 light = 0.0;

    for (uint one = 0; one < MOST_IN_A_CELL; one++)
    {
        Chance chance = Chance.of(cell, face, STREAM_OF_THE_STARS + one);

        if (chance.one() >= LIKELY)
        {
            continue;
        }

        float2 within = lerp(KEPT_FROM_THE_EDGE, 1.0 - KEPT_FROM_THE_EDGE, chance.two());
        float2 place = (float2(cell) + within) / float(CELLS_ACROSS_A_FACE) * 2.0 - 1.0;
        float3 star = towardOn(face, place);
        float3 off = star / dot(star, ahead) - onThePicture;
        float spreads = dot(off, off) / (2.0 * wide * wide);

        if (spreads > SPREADS_SEEN * SPREADS_SEEN * 0.5)
        {
            continue;
        }

        float strength = pow(max(chance.one(), RAREST), -SELDOMNESS_OF_THE_BRIGHT);

        light += lerp(warm, cool, chance.one()) * (strength * exp(-spreads));
    }

    return light / (2.0 * PI * wide * wide * straight * straight * straight);
}

float valued(int3 corner)
{
    Chance chance = Chance.of(uint2(corner.xy), uint(corner.z), STREAM_OF_THE_STARS);

    return chance.one();
}

float clouded(float3 at)
{
    int3 corner = int3(floor(at));
    float3 part = smoothstep(0.0, 1.0, frac(at));
    float sum = 0.0;

    for (int tap = 0; tap < 8; tap++)
    {
        int3 aside = int3(tap & 1, (tap >> 1) & 1, tap >> 2);
        float3 near = lerp(1.0 - part, part, float3(aside));

        sum += valued(corner + aside) * (near.x * near.y * near.z);
    }

    return sum;
}

public float bandOfStars(float3 toward, float3 pole, float3 middle)
{
    float away = dot(toward, pole);
    float ragged = clouded(toward * 5.0) * 0.5 + clouded(toward * 11.0) * 0.3 + clouded(toward * 23.0) * 0.2;
    float across = (away + (ragged - 0.5) * 0.12) * NARROWNESS_OF_THE_BAND;
    float richer = 0.55 + 0.45 * dot(toward, middle);
    float rift = 1.0 - 0.75 * exp(-pow(across * 3.5, 2.0)) * smoothstep(0.35, 0.65, ragged);

    return STRENGTH_OF_THE_BAND * richer * exp(-across * across) * rift * (0.6 + 0.8 * ragged);
}
