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

static const float ALIKE = 12.0;
static const float OF_ONE_SURFACE = 0.85;
static const float AS_ROUGH = 0.1;
static const float LEAST_BESIDE = 4.0;

struct Settled
{
    float3 scattered;
    float3 mirrored;
};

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

float mostBeside(float3 brightest)
{
    return brightest.z >= LEAST_BESIDE ? brightest.y : MOST_LIGHT;
}

float3 standingIn(float3 brightest, float found)
{
    return float3(max(brightest.x, found), clamp(found, brightest.y, brightest.x), brightest.z + 1.0);
}

float3 dimmedTo(float most, float3 found)
{
    float bright = luminance(found);

    return bright > most ? found * (most / bright) : found;
}

Settled withoutSpecks(int2 pixel)
{
    float3 plane = unfolded(facing[pixel].zw);
    float roughness = specular[pixel].a;
    float3 scattered = 0.0;
    float3 mirrored = 0.0;
    Settled settled;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 at = clamp(pixel + int2(x, y), int2(0), int2(frame.size) - 1);

            if (any(at != pixel)
                && away[at] > 0.0
                && abs(specular[at].a - roughness) < AS_ROUGH
                && dot(unfolded(facing[at].zw), plane) > OF_ONE_SURFACE)
            {
                scattered = standingIn(scattered, luminance(scatteredLight[at].rgb));
                mirrored = standingIn(mirrored, luminance(mirroredLight[at].rgb));
            }
        }
    }

    settled.scattered = dimmedTo(mostBeside(scattered), scatteredLight[pixel].rgb);
    settled.mirrored = roughness < SMOOTH_AS_A_MIRROR
        ? mirroredLight[pixel].rgb
        : dimmedTo(mostBeside(mirrored), mirroredLight[pixel].rgb);

    return settled;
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
        Settled settled = withoutSpecks(int2(pixel));

        found = surface.glow
            + sunReached[pixel].rgb * sunlightWithNothingInItsWay(surface.place, lobes)
            + settled.scattered * diffuseShareOf(surface, -along)
            + settled.mirrored * specularShareOf(surface, -along);
        found = hazedBefore(along, far * length(through)).over(found);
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
