module uneven;

import shared.shape;

uint3 scrambled(uint3 of)
{
    of = of * 1664525u + 1013904223u;
    of.x += of.y * of.z;
    of.y += of.z * of.x;
    of.z += of.x * of.y;
    of ^= of >> 16;
    of.x += of.y * of.z;
    of.y += of.z * of.x;
    of.z += of.x * of.y;

    return of;
}

float3 sharesOf(int3 knot, int3 every, uint number)
{
    int3 held = ((knot % every) + every) % every;

    return float3(scrambled(uint3(held) + number * uint3(7919, 104729, 1299709)) >> 8) / 16777216.0;
}

float3 easedOver(float3 share)
{
    return share * share * share * (share * (share * 6.0 - 15.0) + 10.0);
}

float slopeToward(int3 knot, float3 aside, int3 every, uint number)
{
    float3 shares = sharesOf(knot, every, number);
    float up = shares.x * 2.0 - 1.0;
    float out = sqrt(max(1.0 - up * up, 0.0));
    float around = shares.y * 2.0 * PI;

    return dot(float3(out * cos(around), up, out * sin(around)), aside);
}

public float rollingAt(float3 at, int3 every, uint number)
{
    int3 knot = int3(floor(at));
    float3 part = at - float3(knot);
    float3 share = easedOver(part);
    float along[4];

    for (uint edge = 0; edge < 4; edge++)
    {
        int3 corner = int3(0, int(edge & 1), int(edge >> 1));
        int3 next = corner + int3(1, 0, 0);

        along[edge] = lerp(
            slopeToward(knot + corner, part - float3(corner), every, number),
            slopeToward(knot + next, part - float3(next), every, number),
            share.x);
    }

    return lerp(lerp(along[0], along[1], share.y), lerp(along[2], along[3], share.y), share.z);
}

public float bulgingAt(float3 at, int3 every, uint number)
{
    int3 knot = int3(floor(at));
    float3 part = at - float3(knot);
    float nearest = 1.0;

    for (int one = 0; one < 27; one++)
    {
        int3 aside = int3(one % 3, (one / 3) % 3, one / 9) - 1;
        float3 to = float3(aside) + sharesOf(knot + aside, every, number) - part;

        nearest = min(nearest, dot(to, to));
    }

    return 1.0 - sqrt(nearest);
}
