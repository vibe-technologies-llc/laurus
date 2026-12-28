module grading;

import generated.colour;
import shared.signal;

static const uint MOST_TABLES = 4;
static const uint WORDS_OF_A_NODE = 3;
static const float LEAST_BRIGHT = 1e-30;
static const float MOST_POWERS_OF_TEN = 30.0;

public struct LaidTable
{
    public float3x3 intoIt;
    public float3x3 outOfIt;
    public float3 from;
    public float cut;
    public float3 upTo;
    public float a;
    public float3 least;
    public float b;
    public float3 most;
    public float c;
    public float d;
    public float e;
    public float f;
    public float share;
    public uint isOfAFinishedPicture;
    public uint runsThroughACube;
    public uint across;
    public uint at;
    public float3 curveFrom;
    public uint curveAcross;
    public float3 curveUpTo;
};

public struct Grade
{
    public float3x3 balanced;
    public float3 lift;
    public float contrast;
    public float3 gain;
    public float saturation;
    public float3 inverseGamma;
    public float vignette;
    public float reach;
    public uint isGraded;
    public uint isMade;
    public uint tables;
    public LaidTable laid[MOST_TABLES];
};

float brightestOf(float3 light)
{
    return max(light.r, max(light.g, light.b));
}

float3 contrasted(float3 light, float by)
{
    float brightest = brightestOf(light);

    if (!(brightest > LEAST_BRIGHT))
    {
        return light;
    }

    return light * pow(brightest / DEVELOPED_MIDDLE_GREY, by - 1.0);
}

float3 raised(float3 light, float3 inverseGamma)
{
    float3 far = abs(light);
    float3 along = (far - 1.0) * inverseGamma + 1.0;

    return sign(light) * select(far > 1.0, along, pow(min(far, 1.0), inverseGamma));
}

float leftByTheVignette(float2 at, Grade grade)
{
    float far = length(at * 2.0 - 1.0) * FARTHEST_IN_A_PICTURE;
    float into = saturate((far - (1.0 - grade.reach)) / grade.reach);

    return 1.0 - grade.vignette * into * into * (3.0 - 2.0 * into);
}

float3 made(float3 light, Grade grade)
{
    float3 balanced = mul(grade.balanced, light);
    float3 lifted = balanced + grade.lift * (1.0 - balanced);
    float3 parted = contrasted(raised(lifted * grade.gain, grade.inverseGamma), grade.contrast);
    float grey = dot(parted, WORKING_LUMINANCE);
    float3 saturated = grey + (parted - grey) * grade.saturation;

    return clamp(saturated, -BRIGHTEST_GRADED, BRIGHTEST_GRADED);
}

float3 onTheCurveOf(LaidTable table, float3 light)
{
    if (table.isOfAFinishedPicture != 0)
    {
        return onTheSignalCurve(light);
    }

    float3 far = max(table.a * light + table.b, LEAST_BRIGHT);

    return select(
        light > table.cut,
        table.c * log10(far) + table.d,
        table.e * light + table.f);
}

float3 offTheCurveOf(LaidTable table, float3 code)
{
    float3 light;

    if (table.isOfAFinishedPicture != 0)
    {
        light = offTheSignalCurve(code);
    }
    else
    {
        float3 powers = min((code - table.d) / table.c, MOST_POWERS_OF_TEN);

        light = select(
            code > table.e * table.cut + table.f,
            (pow(float3(10.0, 10.0, 10.0), powers) - table.b) / table.a,
            (code - table.f) / table.e);
    }

    return clamp(light, -BRIGHTEST_GRADED, BRIGHTEST_GRADED);
}

float3 nodeOf(LaidTable table, uint node, StructuredBuffer<uint> heap)
{
    uint at = table.at + node * WORDS_OF_A_NODE;

    return asfloat(uint3(heap[at], heap[at + 1], heap[at + 2]));
}

float3 alongEachChannel(
    LaidTable table,
    uint first,
    uint3 low,
    float3 part,
    StructuredBuffer<uint> heap)
{
    float3 here = float3(
        nodeOf(table, first + low.r, heap).r,
        nodeOf(table, first + low.g, heap).g,
        nodeOf(table, first + low.b, heap).b);
    float3 next = float3(
        nodeOf(table, first + low.r + 1, heap).r,
        nodeOf(table, first + low.g + 1, heap).g,
        nodeOf(table, first + low.b + 1, heap).b);

    return lerp(here, next, part);
}

float3 alongOf(float3 code, float3 from, float3 upTo, uint across)
{
    return saturate((code - from) / (upTo - from)) * float(across - 1);
}

float3 curvedBy(LaidTable table, float3 code, StructuredBuffer<uint> heap)
{
    if (table.curveAcross == 0)
    {
        return code;
    }

    float3 along = alongOf(code, table.curveFrom, table.curveUpTo, table.curveAcross);
    uint3 low = min(uint3(along), table.curveAcross - 2);
    uint afterTheCube = table.across * table.across * table.across;

    return alongEachChannel(table, afterTheCube, low, along - float3(low), heap);
}

float3 givenBy(LaidTable table, float3 code, StructuredBuffer<uint> heap)
{
    float3 along = alongOf(curvedBy(table, code, heap), table.from, table.upTo, table.across);
    uint3 low = min(uint3(along), table.across - 2);
    float3 part = along - float3(low);

    if (table.runsThroughACube == 0)
    {
        return alongEachChannel(table, 0, low, part, heap);
    }

    uint3 steps = uint3(1, table.across, table.across * table.across);
    uint begins = low.r * steps.r + low.g * steps.g + low.b * steps.b;
    uint farthest = part.r >= part.g
        ? (part.r >= part.b ? 0 : 2)
        : (part.g >= part.b ? 1 : 2);
    uint nearest = part.b <= part.g
        ? (part.b <= part.r ? 2 : 0)
        : (part.g <= part.r ? 1 : 0);
    uint between = 3 - farthest - nearest;

    float first = part[farthest];
    float second = part[between];
    float third = part[nearest];

    uint one = begins + steps[farthest];
    uint two = one + steps[between];

    return nodeOf(table, begins, heap) * (1.0 - first)
        + nodeOf(table, one, heap) * (first - second)
        + nodeOf(table, two, heap) * (second - third)
        + nodeOf(table, two + steps[nearest], heap) * third;
}

float3 ledBy(LaidTable table, float3 light, StructuredBuffer<uint> heap)
{
    float3 there = mul(table.intoIt, light);

    if (table.isOfAFinishedPicture != 0)
    {
        there = contrasted(there, DEVELOPED_CONTRAST);
    }

    float over = max(brightestOf(there / table.most), 1.0);
    float3 shrunk = there / over;
    float3 held = clamp(shrunk, table.least, table.most);
    float3 given = givenBy(table, onTheCurveOf(table, held), heap);
    float3 led = (offTheCurveOf(table, given) + shrunk - held) * over;

    if (table.isOfAFinishedPicture != 0)
    {
        led = contrasted(led, 1.0 / DEVELOPED_CONTRAST);
    }

    return mul(table.outOfIt, led);
}

public float3 graded(float3 exposed, float2 at, Grade grade, StructuredBuffer<uint> heap)
{
    if (grade.isGraded == 0)
    {
        return exposed;
    }

    float3 seen = max(exposed * leftByTheVignette(at, grade), 0.0);
    float3 light = min(seen * DEVELOPED_GAIN, BRIGHTEST_GRADED);

    if (grade.isMade != 0)
    {
        light = made(light, grade);
    }

    if (grade.tables == 0)
    {
        return light / DEVELOPED_GAIN;
    }

    float left = 1.0;
    float3 mixed = 0.0;

    for (uint number = 0; number < min(grade.tables, MOST_TABLES); number++)
    {
        LaidTable table = grade.laid[number];

        mixed += ledBy(table, light, heap) * table.share;
        left -= table.share;
    }

    float3 whole = light * max(left, 0.0) + mixed;

    return clamp(whole, -BRIGHTEST_GRADED, BRIGHTEST_GRADED) / DEVELOPED_GAIN;
}
