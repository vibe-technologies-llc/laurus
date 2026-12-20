module murk;

import shared.viewed;

static const uint PANELS_OF_AN_EDGE = 4;
static const float LEAST_LEANING = 1e-12;

struct Spanned
{
    float enters;
    float leaves;

    bool isEmpty()
    {
        return leaves <= enters;
    }
};

struct Crossing
{
    Spanned whole;
    Spanned core;
    float3 from;
    float3 along;
};

Spanned spanned(Murk murk, float3 from, float3 along, float3 half, float far)
{
    Spanned found;

    if (murk.isRound != 0)
    {
        float a = dot(along, along);
        float b = dot(from, along) / a;
        float3 nearest = from - along * b;
        float left = half.x * half.x - dot(nearest, nearest);
        float aside = sqrt(max(left, 0.0) / a);

        found.enters = -b - aside;
        found.leaves = left > 0.0 ? -b + aside : found.enters;
    }
    else
    {
        float3 leaning = lerp(along, float3(LEAST_LEANING), float3(abs(along) < LEAST_LEANING));
        float3 one = (-half - from) / leaning;
        float3 other = (half - from) / leaning;
        float3 near = min(one, other);
        float3 away = max(one, other);

        found.enters = max(near.x, max(near.y, near.z));
        found.leaves = min(away.x, min(away.y, away.z));
    }

    found.enters = max(found.enters, 0.0);
    found.leaves = any(half <= 0.0) ? found.enters : min(found.leaves, far);

    return found;
}

Crossing crossingOf(Murk murk, float3 from, float3 along, float far)
{
    Crossing crossing;

    crossing.from = mul(murk.withinFromWorld, float4(from, 1.0));
    crossing.along = mul(murk.withinFromWorld, float4(along, 0.0));
    crossing.whole = spanned(murk, crossing.from, crossing.along, 1.0, far);
    crossing.core = spanned(murk, crossing.from, crossing.along, 1.0 - murk.edges, far);

    if (crossing.core.isEmpty())
    {
        float middle = (crossing.whole.enters + crossing.whole.leaves) * 0.5;

        crossing.core.enters = middle;
        crossing.core.leaves = middle;
    }

    return crossing;
}

float filledAt(Murk murk, Crossing crossing, float far)
{
    float3 place = crossing.from + crossing.along * far;

    if (murk.isRound != 0)
    {
        return smoothstep(0.0, 1.0, (1.0 - length(place)) / murk.edges.x);
    }

    float3 filled = smoothstep(0.0, 1.0, (1.0 - abs(place)) / murk.edges);

    return filled.x * filled.y * filled.z;
}

float metresOfAnEdge(Murk murk, Crossing crossing, float from, float to)
{
    float panel = (to - from) / float(PANELS_OF_AN_EDGE);
    float sum = 0.0;

    if (panel <= 0.0)
    {
        return 0.0;
    }

    [loop]
    for (uint index = 0; index < PANELS_OF_AN_EDGE; index++)
    {
        sum += filledAt(murk, crossing, from + panel * (float(index) + 0.5));
    }

    return sum * panel;
}

bool isWithinAnEdge(
    Murk murk,
    Crossing crossing,
    float from,
    float to,
    inout float left,
    out float metre)
{
    float panel = (to - from) / float(PANELS_OF_AN_EDGE);

    metre = to;

    if (panel <= 0.0)
    {
        return false;
    }

    [loop]
    for (uint index = 0; index < PANELS_OF_AN_EDGE; index++)
    {
        float filled = filledAt(murk, crossing, from + panel * (float(index) + 0.5));

        if (left < filled * panel)
        {
            metre = from + panel * float(index) + left / filled;

            return true;
        }

        left -= filled * panel;
    }

    return false;
}

public float thickIn(uint index, float3 from, float3 along, float far)
{
    Murk murk = frame.murk[index];
    Crossing crossing = crossingOf(murk, from, along, far);

    if (crossing.whole.isEmpty())
    {
        return 0.0;
    }

    return murk.thickness
        * (metresOfAnEdge(murk, crossing, crossing.whole.enters, crossing.core.enters)
            + (crossing.core.leaves - crossing.core.enters)
            + metresOfAnEdge(murk, crossing, crossing.core.leaves, crossing.whole.leaves));
}

public float metreIn(uint index, float3 from, float3 along, float far, float thick)
{
    Murk murk = frame.murk[index];
    Crossing crossing = crossingOf(murk, from, along, far);
    float left = thick / murk.thickness;
    float metre;

    if (isWithinAnEdge(murk, crossing, crossing.whole.enters, crossing.core.enters, left, metre))
    {
        return metre;
    }

    float core = crossing.core.leaves - crossing.core.enters;

    if (left < core)
    {
        return crossing.core.enters + left;
    }

    left -= core;
    isWithinAnEdge(murk, crossing, crossing.core.leaves, crossing.whole.leaves, left, metre);

    return metre;
}
