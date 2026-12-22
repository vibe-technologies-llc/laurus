import shared.buffered;
import shared.fog;
import shared.haze;
import shared.lighting;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.veiled;
import shared.viewed;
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

static const float ALIKE = 12.0;

float3 fogSeenBy(uint2 pixel, float share)
{
    int2 size;

    fogStraight.GetDimensions(size.x, size.y);

    float2 at = (float2(pixel) + 0.5) * 0.5 - 0.5;
    int2 corner = int2(floor(at));
    float2 part = frac(at);
    float3 sum = 0.0;
    float together = 0.0;

    for (uint tap = 0; tap < 4; tap++)
    {
        int2 aside = int2(tap & 1, tap >> 1);
        int2 one = clamp(corner + aside, int2(0), size - 1);
        float2 near = lerp(1.0 - part, part, float2(aside));
        float theirs = fogShare[one];
        float weight = (near.x * near.y + 1e-3)
            * (theirs > 0.0 ? exp(-ALIKE * abs(theirs - share)) : 1e-6);

        sum += (fogStraight[one].rgb + fogAround[one].rgb) * weight;
        together += weight;
    }

    return sum / together;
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

        found = surface.glow
            + sunReached[pixel].rgb * sunlightWithNothingInItsWay(surface.place, lobes)
            + scatteredLight[pixel].rgb * diffuseShareOf(surface, -along)
            + mirroredLight[pixel].rgb * specularShareOf(surface, -along);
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
