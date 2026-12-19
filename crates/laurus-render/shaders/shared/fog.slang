module fog;

import shared.chance;
import shared.shape;
import shared.viewed;

static const float SMALL = 1e-3;
static const float LEAST_SCATTERED = 1e-5;

public static const float WITHOUT_END = 1e6;

struct Crossed
{
    float beneath;
    float above;
    float lowest;
};

public bool thereIsFog()
{
    return frame.fogThickness > 0.0;
}

Crossed crossed(float3 from, float3 along, float far)
{
    float start = from.y + frame.eyeAboveTheFog;
    float end = start + along.y * far;
    float lowest = min(start, end);
    Crossed crossed;

    if (frame.fogThinning <= 0.0 || max(start, end) <= 0.0)
    {
        crossed.beneath = far;
    }
    else if (lowest >= 0.0)
    {
        crossed.beneath = 0.0;
    }
    else
    {
        float level = -start / along.y;

        crossed.beneath = along.y > 0.0 ? level : far - level;
    }

    crossed.above = far - crossed.beneath;
    crossed.lowest = max(lowest, 0.0);

    return crossed;
}

float thickAbove(Crossed crossed, float climb)
{
    float risen = climb * crossed.above;
    float share = risen < SMALL ? 1.0 - 0.5 * risen : (1.0 - exp(-risen)) / risen;

    return exp(-crossed.lowest * frame.fogThinning) * crossed.above * share;
}

float metresThrough(float lowest, float climb, float thick)
{
    float level = thick * exp(lowest * frame.fogThinning);
    float risen = climb * level;

    return risen < SMALL
        ? level * (1.0 + 0.5 * risen)
        : -log(max(1.0 - risen, 1e-30)) / climb;
}

public float thickOver(float3 from, float3 along, float far)
{
    Crossed crossed = crossed(from, along, far);

    return frame.fogThickness
        * (crossed.beneath + thickAbove(crossed, abs(along.y) * frame.fogThinning));
}

public float clearOver(float3 from, float3 along, float far)
{
    return thereIsFog() ? exp(-thickOver(from, along, far)) : 1.0;
}

public float metreAt(float3 from, float3 along, float far, float thick)
{
    Crossed crossed = crossed(from, along, far);
    float climb = abs(along.y) * frame.fogThinning;
    float level = thick / frame.fogThickness;

    if (along.y >= 0.0)
    {
        return level < crossed.beneath || crossed.above <= 0.0
            ? level
            : crossed.beneath + metresThrough(crossed.lowest, climb, level - crossed.beneath);
    }

    float above = thickAbove(crossed, climb);

    return level < above
        ? crossed.above - metresThrough(crossed.lowest, climb, above - level)
        : crossed.above + (level - above);
}

public struct Met
{
    public float share;
    public float far;
};

public Met metWithin(float3 from, float3 along, float far, float chance)
{
    Met met;

    met.share = 1.0 - clearOver(from, along, far);
    met.far = 0.0;

    if (met.share < LEAST_SCATTERED)
    {
        met.share = 0.0;

        return met;
    }

    met.far = clamp(metreAt(from, along, far, -log(max(1.0 - chance * met.share, 1e-30))), 0.0, far);

    return met;
}

public float phase(float cosine)
{
    float bent = frame.fogForward;
    float part = max(1.0 + bent * bent - 2.0 * bent * cosine, 1e-6);

    return (1.0 - bent * bent) / (4.0 * PI * part * sqrt(part));
}

public float3 turnedByFog(float3 along, inout Chance chance)
{
    float2 two = chance.two();
    float bent = frame.fogForward;
    float cosine = 1.0 - 2.0 * two.x;

    if (abs(bent) > SMALL)
    {
        float part = (1.0 - bent * bent) / (1.0 - bent + 2.0 * bent * two.x);

        cosine = clamp((1.0 + bent * bent - part * part) / (2.0 * bent), -1.0, 1.0);
    }

    float sine = sqrt(max(1.0 - cosine * cosine, 0.0));
    float around = 2.0 * PI * two.y;

    return turnedTo(along, float3(sine * cos(around), sine * sin(around), cosine));
}
