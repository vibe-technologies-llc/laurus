import shared.buffered;
import shared.fog;
import shared.haze;
import shared.lighting;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.veiled;
import shared.viewed;
import shared.withholding;
import shared.world;

[[vk::binding(20, 0)]] Texture2D<float4> scatteredLight;
[[vk::binding(21, 0)]] Texture2D<float4> mirroredLight;
[[vk::binding(22, 0)]] RWTexture2D<float4> light;
[[vk::binding(23, 0)]] Texture2D<float4> sunReached;
[[vk::binding(24, 0)]] Texture2D<float4> fogStraight;
[[vk::binding(25, 0)]] Texture2D<float4> fogAround;
[[vk::binding(26, 0)]] Texture2D<float> fogShare;
[[vk::binding(27, 0)]] Texture2D<float4> paneShares;
[[vk::binding(28, 0)]] Texture2D<float4> panePassed;
[[vk::binding(29, 0)]] Texture2D<float4> paneScattered;
[[vk::binding(30, 0)]] Texture2D<float4> paneMirrored;

[[vk::binding(18, 0)]] Texture2D<float4> restored;

static const float ALIKE = 12.0;

float3 timesOnTheLadder(uint2 pixel, float light, uint firstOfTheLadder)
{
    Corners corners = Corners.about(float2(pixel) + 0.5);
    Rungs lit = Rungs.litBy(light);
    uint2 cells = cellsOver(frame.size);
    float4 sum = 0.0;

    for (uint tap = 0; tap < 4; tap++)
    {
        int2 aside = int2(tap & 1, tap >> 1);
        int2 cell = corners.cell + aside;
        float4 lower = restored[placeOf(cell, firstOfTheLadder + lit.lower, cells)];
        float4 upper = restored[placeOf(cell, firstOfTheLadder + lit.upper, cells)];

        sum += float4(lower.rgb, 1.0) * (lower.a * (1.0 - lit.part) * corners.shareOf(aside));
        sum += float4(upper.rgb, 1.0) * (upper.a * lit.part * corners.shareOf(aside));
    }

    return sum.a > 0.0 ? sum.rgb / sum.a : float3(1.0);
}

float3 fogSeenBy(uint2 pixel, float share)
{
    int2 size;

    fogStraight.GetDimensions(size.x, size.y);

    float2 at = (float2(pixel) + 0.5) * 0.5 - 0.5;
    int2 corner = int2(floor(at));
    float2 part = frac(at);
    float3 straight = 0.0;
    float3 around = 0.0;
    float together = 0.0;

    for (uint tap = 0; tap < 4; tap++)
    {
        int2 aside = int2(tap & 1, tap >> 1);
        int2 one = clamp(corner + aside, int2(0), size - 1);
        float2 near = lerp(1.0 - part, part, float2(aside));
        float theirs = fogShare[one];
        float weight = (near.x * near.y + 1e-3)
            * (theirs > 0.0 ? exp(-ALIKE * abs(theirs - share)) : 1e-6);

        straight += fogStraight[one].rgb * weight;
        around += fogAround[one].rgb * weight;
        together += weight;
    }

    straight /= together;
    around /= together;

    return straight + around * timesOnTheLadder(pixel, luminance(around), RUNGS);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    float far = away[pixel];
    float3 found;

    if (far <= 0.0)
    {
        found = skyToward(along).rgb + sunToward(0.0, along);
        found = frame.clouds.there != 0 ? skyPastTheClouds(along, found) : found;
    }
    else
    {
        Surface surface = surfaceAt(pixel, through * far);

        Lobes lobes = lobesOf(surface, -along);

        float3 scattered = scatteredLight[pixel].rgb;
        float3 mirrored = mirroredLight[pixel].rgb;
        float3 times = timesOnTheLadder(pixel, arrivingAt(pixel, scattered, mirrored), 0);
        float3 timesMirrored = surface.roughness < SMOOTH_AS_A_MIRROR ? float3(1.0) : times;

        found = surface.glow
            + sunReached[pixel].rgb * sunlightWithNothingInItsWay(surface.place, lobes)
            + scattered * times * diffuseShareOf(surface, -along)
            + mirrored * timesMirrored * specularShareOf(surface, -along);
        found = hazedBefore(along, far * length(through)).over(found);
    }

    if (frame.panes != 0)
    {
        float4 shares = paneShares[pixel];

        found = found * panePassed[pixel].rgb
            + shares.rgb * paneScattered[pixel].rgb
            + shares.a * paneMirrored[pixel].rgb;
    }

    Fogged fogged = Fogged.notAtAll();
    float3 fog = 0.0;

    if (thereIsFog())
    {
        fogged = foggedBefore(along, metresTo(pixel, through));
        fog = fogged.share > 0.0 ? fogSeenBy(pixel, fogged.share) : float3(0.0);
    }

    found = frame.clouds.there != 0
        ? throughCloudsAndFog(found, cloudsSeenBy(float2(pixel), far, along), along, fogged, fog)
        : fogged.over(found, fog);

    light[pixel] = toTheNearestHalf(float4(sound(found, MOST_LIGHT), 1.0));
}
