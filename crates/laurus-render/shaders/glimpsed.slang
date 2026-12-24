import shared.buffered;
import shared.chance;
import shared.glanced;
import shared.mapped;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

[[vk::binding(20, 0)]] RWTexture2D<float4> glimpsed;
[[vk::binding(73, 0)]] Texture2D<float4> lit;

float4 glimpsedAt(uint2 pixel)
{
    float far = away[pixel];

    if (far <= 0.0)
    {
        return 0.0;
    }

    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    Surface surface = surfaceAt(pixel, through * far);
    Mirror mirror = Mirror.of(surface, lobesOf(surface, -normalize(through)));

    float looked = mirror.shareLookedFor();

    if (mirror.shows * looked <= 0.0)
    {
        return 0.0;
    }

    Chance chance = Chance.of(pixel, frame.index, STREAM_OF_THE_GLANCES);
    Mirrored mirrored = mirror.toward(frame.turns == 1, chance);

    if (mirrored.heeded <= 0.0)
    {
        return float4(0.0, 0.0, 0.0, looked * mirror.shows);
    }

    Glanced glanced = glancedFrom(mirror, mirrored.toward, lit, chance);

    if (glanced.share <= 0.0)
    {
        return 0.0;
    }

    float3 light = Before.along<false>(surface.place, mirrored.toward, glanced.far, glanced.isOfTheSky)
        .over(glanced.light)
        + fogOfTheLampsOnTheScreen(surface.place, mirrored.toward, glanced.far, chance);

    return float4(sound(light * mirrored.heeded, MOST_LIGHT), glanced.share * looked * mirror.shows);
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

    glimpsed[pixel] = glimpsedAt(pixel);
}
