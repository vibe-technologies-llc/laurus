module fog;

import shared.chance;
import shared.murk;
import shared.shape;
import shared.viewed;

static const float SMALL = 1e-3;
static const float LEAST_SCATTERED = 1e-5;
static const float LEAST_ASIDE = 0.01;

static const uint OF_THE_WHOLE = 0;

public static const float WITHOUT_END = 1e6;

struct Crossed
{
    float beneath;
    float above;
    float lowest;
};

public bool thereIsFog()
{
    return frame.fogThickness > 0.0 || frame.murks > 0;
}

public float metresLeftClear(float3 from)
{
    return all(from == 0.0) ? frame.metresUnhazed : 0.0;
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

float thickOverTheWhole(float3 from, float3 along, float far)
{
    if (frame.fogThickness <= 0.0)
    {
        return 0.0;
    }

    float clear = metresLeftClear(from);
    Crossed crossed = crossed(from + along * clear, along, max(far - clear, 0.0));

    return frame.fogThickness
        * (crossed.beneath + thickAbove(crossed, abs(along.y) * frame.fogThinning));
}

float thickOver(uint of, float3 from, float3 along, float far)
{
    return of == OF_THE_WHOLE ? thickOverTheWhole(from, along, far) : thickIn(of - 1, from, along, far);
}

public float clearOver(float3 from, float3 along, float far)
{
    if (!thereIsFog())
    {
        return 1.0;
    }

    float thick = thickOverTheWhole(from, along, far);

    for (uint index = 0; index < frame.murks; index++)
    {
        thick += thickIn(index, from, along, far);
    }

    return exp(-thick);
}

float metreOfTheWhole(float3 from, float3 along, float far, float thick)
{
    float clear = metresLeftClear(from);
    Crossed crossed = crossed(from + along * clear, along, max(far - clear, 0.0));
    float climb = abs(along.y) * frame.fogThinning;
    float level = thick / frame.fogThickness;

    if (along.y >= 0.0)
    {
        return clear + (level < crossed.beneath || crossed.above <= 0.0
            ? level
            : crossed.beneath + metresThrough(crossed.lowest, climb, level - crossed.beneath));
    }

    float above = thickAbove(crossed, climb);

    return clear + (level < above
        ? crossed.above - metresThrough(crossed.lowest, climb, above - level)
        : crossed.above + (level - above));
}

float metreAt(uint of, float3 from, float3 along, float far, float thick)
{
    return clamp(
        of == OF_THE_WHOLE
            ? metreOfTheWhole(from, along, far, thick)
            : metreIn(of - 1, from, along, far, thick),
        0.0,
        far);
}

float metreWithin(uint of, float3 from, float3 along, float far, float share, float chance)
{
    return metreAt(of, from, along, far, -log(max(1.0 - chance * share, 1e-30)));
}

public float4 phasesOf(float4 forwards, float4 cosines)
{
    float4 parts = max(1.0 + forwards * forwards - 2.0 * forwards * cosines, 1e-6);

    return (1.0 - forwards * forwards) / (4.0 * PI * parts * sqrt(parts));
}

public struct Met
{
    public float share;
    public float far;
    public uint of;
    public float weight;

    static Met nothing()
    {
        Met met;

        met.share = 0.0;
        met.far = 0.0;
        met.of = OF_THE_WHOLE;
        met.weight = 1.0;

        return met;
    }

    public bool isOfTheWhole()
    {
        return of == OF_THE_WHOLE;
    }

    public float3 colour()
    {
        return of == OF_THE_WHOLE ? frame.fogColour : frame.murk[of - 1].colour;
    }

    public float forward()
    {
        return of == OF_THE_WHOLE ? frame.fogForward : frame.murk[of - 1].forward;
    }

    public float phase(float cosine)
    {
        return phasesOf(float4(forward()), float4(cosine)).x;
    }

    public float3 turned(float3 along, inout Chance chance)
    {
        float2 two = chance.two();
        float bent = forward();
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
};

Met metInTheWhole(float3 from, float3 along, float far, float chance)
{
    Met met = Met.nothing();
    float share = 1.0 - exp(-thickOverTheWhole(from, along, far));

    if (share < LEAST_SCATTERED)
    {
        return met;
    }

    met.share = share;
    met.far = metreWithin(OF_THE_WHOLE, from, along, far, share, chance);

    return met;
}

struct Picked
{
    uint of;
    float chosen;
    float together;
    float clear;
};

Picked pickedAmong(float3 from, float3 along, float far, inout Chance chance)
{
    Picked picked;

    picked.of = OF_THE_WHOLE;
    picked.chosen = 0.0;
    picked.together = 0.0;
    picked.clear = 1.0;

    for (uint of = 0; of <= frame.murks; of++)
    {
        float share = 1.0 - exp(-thickOver(of, from, along, far));

        if (share < LEAST_SCATTERED)
        {
            continue;
        }

        picked.together += share;
        picked.clear *= 1.0 - share;

        if (chance.one() * picked.together < share)
        {
            picked.of = of;
            picked.chosen = share;
        }
    }

    return picked;
}

Met metIn(Picked picked, float3 from, float3 along, float far, float within)
{
    Met met = Met.nothing();

    met.of = picked.of;
    met.share = 1.0 - picked.clear;
    met.far = metreWithin(met.of, from, along, far, picked.chosen, within);

    float before = 0.0;

    for (uint of = 0; of <= frame.murks; of++)
    {
        before += of == met.of ? 0.0 : thickOver(of, from, along, met.far);
    }

    met.weight = picked.together * exp(-before) / met.share;

    return met;
}

public Met metSomewhere(float3 from, float3 along, float far, inout Chance chance)
{
    if (frame.murks == 0)
    {
        return metInTheWhole(from, along, far, chance.one());
    }

    Picked picked = pickedAmong(from, along, far, chance);

    return picked.chosen > 0.0 ? metIn(picked, from, along, far, chance.one()) : Met.nothing();
}

float thicknessOfTheWholeAt(float3 place)
{
    return frame.fogThickness * exp(-max(place.y + frame.eyeAboveTheFog, 0.0) * frame.fogThinning);
}

public Met metAbout(float3 about, float3 from, float3 along, float far, float chance)
{
    float nearest = dot(about - from, along);
    float aside = max(length(about - from - along * nearest), LEAST_ASIDE);
    float first = atan(-nearest / aside);
    float last = atan((far - nearest) / aside);
    float beyond = aside * tan(lerp(first, last, chance));
    Met met = Met.nothing();

    met.share = 1.0;
    met.far = clamp(nearest + beyond, 0.0, far);
    met.weight = thicknessOfTheWholeAt(from + along * met.far)
        * clearOver(from, along, met.far)
        * (last - first)
        * (aside * aside + beyond * beyond)
        / aside;

    return met;
}

public Met metInTurn(float3 from, float3 along, float far, float share, inout Chance chance)
{
    if (frame.murks == 0)
    {
        return metInTheWhole(from, along, far, share);
    }

    Picked picked = pickedAmong(from, along, far, chance);

    return picked.chosen > 0.0 ? metIn(picked, from, along, far, share) : Met.nothing();
}

public Met metInTheMiddle(float3 from, float3 along, float far)
{
    if (frame.murks == 0)
    {
        return metInTheWhole(from, along, far, 0.5);
    }

    Met met = Met.nothing();
    float together = 0.0;
    float clear = 1.0;

    for (uint of = 0; of <= frame.murks; of++)
    {
        float share = 1.0 - exp(-thickOver(of, from, along, far));

        if (share >= LEAST_SCATTERED)
        {
            together += share;
            clear *= 1.0 - share;
            met.far += share * metreWithin(of, from, along, far, share, 0.5);
        }
    }

    met.share = 1.0 - clear;
    met.far /= max(together, LEAST_SCATTERED);

    return met;
}

public bool isMetFirst(float3 from, float3 along, float reach, inout Chance chance, out Met met)
{
    met = Met.nothing();
    met.far = reach;

    bool isMet = false;

    for (uint of = 0; of <= frame.murks; of++)
    {
        float thick = -log(1.0 - chance.one());

        if (thick >= thickOver(of, from, along, met.far))
        {
            continue;
        }

        met.far = metreAt(of, from, along, met.far, thick);
        met.of = of;
        isMet = true;
    }

    return isMet;
}
