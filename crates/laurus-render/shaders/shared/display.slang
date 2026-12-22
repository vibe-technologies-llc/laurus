module display;

import generated.colour;
import shared.chance;

public struct Display
{
    public float3x3 encodedFromWorking;
    public float signalOfReferenceWhite;
    public float signalOfPeak;
    public float headroom;
    public uint transfer;
    public float stepOfTheCode;
    public uint frame;
    public float grain;
};

static const float GAIN = 1.7;
static const float CONTRAST = 1.12;
static const float MIDDLE_GREY = 0.18;
static const float COMPRESSED_ABOVE = 0.5;
static const float PALING = 5.0;
static const float GAMUT_COMPRESSED_BEYOND = 0.85;
static const uint DITHER_STREAM = 11;
static const float TOP_CODE = 1.0;
static const float WHAT_FLOAT_ERROR_LEAVES_OF_THE_TOP = 1e-5;
static const uint GRAIN_STREAM = 23;
static const float GRAIN_OF_A_WHITE = 0.105;
static const float SHARE_OF_THE_GRAIN_IN_COMMON = 0.87;
static const float FURTHEST_A_GRAIN_STRAYS = 3.0;
static const float DEEPEST_SHARE_A_GRAIN_TAKES = 0.6;
static const float LOGISTIC_SPREADS_TO_ONE = 0.5513289;
static const float LEAST_CHANCE = 1e-6;

float curved(float light, uint transfer)
{
    switch (transfer)
    {
    case TRANSFER_SRGB:
        return light <= SRGB_LINEAR_BELOW
            ? light * SRGB_SLOPE
            : (1.0 + SRGB_OFFSET) * pow(light, 1.0 / SRGB_EXPONENT) - SRGB_OFFSET;

    case TRANSFER_GAMMA_22:
        return pow(light, 1.0 / GAMMA_22);

    case TRANSFER_PQ:
        float powered = pow(light, PQ_M1);

        return pow((PQ_C1 + PQ_C2 * powered) / (1.0 + PQ_C3 * powered), PQ_M2);

    default:
        return light;
    }
}

float eased(float value, float from, float most)
{
    float room = most - from;

    return value <= from ? value : from + room * (1.0 - exp((from - value) / room));
}

float3 withinTheGamut(float3 target, float brightest)
{
    float least = min(target.r, min(target.g, target.b));
    float away = 1.0 - least / brightest;

    if (away <= GAMUT_COMPRESSED_BEYOND)
    {
        return target;
    }

    float held = eased(away, GAMUT_COMPRESSED_BEYOND, 1.0);

    return brightest - (brightest - target) * (held / away);
}

public float3 developed(float3 exposed, Display display)
{
    float3 target = mul(display.encodedFromWorking, max(exposed, 0.0) * GAIN);
    float brightest = max(target.r, max(target.g, target.b));

    if (!(brightest > 0.0))
    {
        return float3(0.0, 0.0, 0.0);
    }

    float3 within = withinTheGamut(target, brightest) / brightest;
    float contrasted = MIDDLE_GREY * pow(brightest / MIDDLE_GREY, CONTRAST);
    float shown = eased(contrasted, COMPRESSED_ABOVE, max(display.headroom, 1.0));
    float compressed = saturate(1.0 - shown / contrasted);
    float pale = pow(compressed, PALING);

    return lerp(within, float3(1.0, 1.0, 1.0), pale) * shown;
}

float3 logistic(inout Chance chance)
{
    float3 drawn = float3(chance.one(), chance.one(), chance.one());
    float3 held = clamp(drawn, LEAST_CHANCE, 1.0 - LEAST_CHANCE);

    return log(held / (1.0 - held)) * LOGISTIC_SPREADS_TO_ONE;
}

public float3 grained(float3 light, Display display, uint2 pixel)
{
    if (!(display.grain > 0.0))
    {
        return light;
    }

    Chance chance = Chance.of(pixel, display.frame, GRAIN_STREAM);
    float3 own = logistic(chance);
    float common = logistic(chance).x;
    float3 mixed = common * sqrt(SHARE_OF_THE_GRAIN_IN_COMMON)
        + own * sqrt(1.0 - SHARE_OF_THE_GRAIN_IN_COMMON);
    float3 strayed = clamp(mixed, -FURTHEST_A_GRAIN_STRAYS, FURTHEST_A_GRAIN_STRAYS);

    float3 counted = max(light, 0.0);
    float3 squared = counted * counted;
    float3 emitted = saturate(squared * squared * squared);
    float3 spread = sqrt(counted * sqrt(counted))
        * (1.0 - emitted)
        * (display.grain * GRAIN_OF_A_WHITE);
    float3 room = max(
        min(counted * DEEPEST_SHARE_A_GRAIN_TAKES, max(display.headroom, 1.0) - counted),
        0.0);

    return light + clamp(strayed * spread, -room, room);
}

float3 dithered(float3 signal, Display display, uint2 pixel)
{
    if (!(display.stepOfTheCode > 0.0))
    {
        return signal;
    }

    Chance chance = Chance.of(pixel, display.frame, DITHER_STREAM);
    float3 first = float3(chance.one(), chance.one(), chance.one());
    float3 second = float3(chance.one(), chance.one(), chance.one());
    float3 shaken = clamp(signal + (first + second - 1.0) * display.stepOfTheCode, 0.0, TOP_CODE);
    bool3 isInsideTheCodes = and(signal > 0.0, signal < TOP_CODE - WHAT_FLOAT_ERROR_LEAVES_OF_THE_TOP);

    return select(isInsideTheCodes, shaken, signal);
}

public float3 signalled(float3 target, Display display, uint2 pixel)
{
    float3 signal = target * display.signalOfReferenceWhite;
    float3 counted = select(isnan(signal), float3(0.0, 0.0, 0.0), signal);
    float3 shown = clamp(counted, 0.0, display.signalOfPeak);

    return dithered(
        float3(
            curved(shown.r, display.transfer),
            curved(shown.g, display.transfer),
            curved(shown.b, display.transfer)),
        display,
        pixel);
}

public float3 encoded(float3 working, Display display, uint2 pixel)
{
    return signalled(mul(display.encodedFromWorking, working), display, pixel);
}
