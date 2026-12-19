module veiled;

import shared.buffered;
import shared.overcast;
import shared.viewed;
import shared.world;

public static const float HIDDEN = -1.0;

[[vk::binding(43, 0)]] Texture2D<float4> cloudsSeen;

static const float REACHES = 1.5;
static const float ALIKE = 4.0;
static const float LEAST_HEEDED = 1e-4;

float alikeAway(float one, float other)
{
    return min(one, other) <= 0.0
        ? (max(one, other) <= 0.0 ? 1.0 : 0.0)
        : exp(-ALIKE * abs(one - other) / max(one, other));
}

public Clouded cloudsSeenBy(float2 pixel, float far, float3 along)
{
    int2 size;

    cloudsSeen.GetDimensions(size.x, size.y);

    float2 at = (pixel - float2(pixelWhoseFogIsMet(uint2(0)))) * 0.5;
    int2 middle = int2(round(at));
    float4 sum = 0.0;
    float together = 0.0;

    for (int tap = 0; tap < 9; tap++)
    {
        int2 aside = middle + int2(tap % 3, tap / 3) - 1;
        int2 one = clamp(aside, int2(0), size - 1);
        float4 held = cloudsSeen[one];
        float2 near = max(REACHES - abs(float2(aside) - at), 0.0);
        float weight = held.a < 0.0
            ? 0.0
            : near.x * near.y * alikeAway(away[pixelWhoseFogIsMet(uint2(one))], far);

        sum += held * weight;
        together += weight;
    }

    if (together <= LEAST_HEEDED)
    {
        return far > 0.0 ? Clouded.notAtAll() : heldAroundTheEye(along);
    }

    Clouded clouded;

    clouded.light = sum.rgb / together;
    clouded.passed = sum.a / together;

    return clouded;
}
