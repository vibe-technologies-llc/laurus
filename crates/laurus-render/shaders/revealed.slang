import generated.aspect;
import shared.buffered;
import shared.clusters;
import shared.shape;
import shared.telling;
import shared.viewed;
import shared.world;

static const float LEFT_AS_IT_IS = 0.0;
static const float ALREADY_A_COLOUR = 1.0;
static const float STILL_LIGHT = 2.0;
static const float NEAREST_TOLD_APART = 0.25;
static const float DOUBLINGS_TOLD_APART = 12.0;
static const float PIXELS_TO_THE_FULL_COLOUR = 32.0;
static const float MOST_FRAMES = 32.0;
static const float LINE_BETWEEN = 0.5;
static const float MOST_RAYS = 32.0;
static const float FINEST_ON_THE_RAMP = 0.18;
static const float A_LEVEL_ON_THE_RAMP = 0.12;
static const float COARSEST_ON_THE_RAMP = 1.0;
static const float WITHOUT_LEVELS = 0.08;
static const float LEAST_OF_A_CLUSTER = 0.65;
static const uint HELD_AS_WANTED = 128;
static const float MOST_LEVELS_SHORT = 5.0;
static const float3 AS_MUCH_AS_WANTED = float3(0.15, 0.7, 0.25);
static const float3 MORE_THAN_WANTED = float3(0.2, 0.45, 0.95);
static const float3 A_LITTLE_SHORT = float3(0.95, 0.85, 0.15);
static const float3 FAR_SHORT = float3(0.9, 0.08, 0.05);
static const uint SCALE_LENGTH = 256;
static const uint SCALE_THICKNESS = 8;
static const uint SCALE_MARGIN = 16;

struct Revealing
{
    uint aspect;
    uint from;
};

[[vk::binding(20, 0)]] Texture2D<uint2> seen;
[[vk::binding(21, 0)]] Texture2D<float4> motion;
[[vk::binding(22, 0)]] Texture2D<float4> told;
[[vk::binding(23, 0)]] RWTexture2D<float4> bare;
[[vk::binding(24, 0)]] StructuredBuffer<uint> heldFor;
[[vk::push_constant]] Revealing revealing;

float3 ofADirection(float3 direction)
{
    return asSignal(direction * 0.5 + 0.5);
}

float3 ofALevel(uint slot, uint triangle)
{
    Instance instance = instances[slot];

    if (instance.clusters == NO_CLUSTERS)
    {
        return WITHOUT_LEVELS;
    }

    uint level = 0;
    uint number = slot;

    if (hasClusters(instance.clusters))
    {
        Clusters clusters = Clusters.read(heap, instance.clusters);

        number = clusters.clusterOf(heap, triangle);
        level = clusters.cluster(heap, number).level;
    }

    float along = FINEST_ON_THE_RAMP + float(level) * A_LEVEL_ON_THE_RAMP;
    float told = float(mixed(number + 1) & 255) / 255.0;

    return ramped(min(along, COARSEST_ON_THE_RAMP)) * lerp(LEAST_OF_A_CLUSTER, 1.0, told);
}

float shadeOfACluster(uint slot, uint triangle)
{
    Instance instance = instances[slot];
    uint number = slot;

    if (hasClusters(instance.clusters))
    {
        number = Clusters.read(heap, instance.clusters).clusterOf(heap, triangle);
    }

    return lerp(LEAST_OF_A_CLUSTER, 1.0, float(mixed(number + 1) & 255) / 255.0);
}

float3 ofWhatIsHeld(uint told)
{
    if (told == 0)
    {
        return WITHOUT_LEVELS;
    }

    float levels = float(int(told) - int(HELD_AS_WANTED));

    if (levels < 0.0)
    {
        return asSignal(MORE_THAN_WANTED);
    }

    if (levels == 0.0)
    {
        return asSignal(AS_MUCH_AS_WANTED);
    }

    float along = saturate((levels - 1.0) / (MOST_LEVELS_SHORT - 1.0));

    return asSignal(lerp(A_LITTLE_SHORT, FAR_SHORT, along));
}

bool isOnTheScale(uint2 shownAt)
{
    uint2 corner = uint2(SCALE_MARGIN, frame.shown.y - SCALE_MARGIN - SCALE_THICKNESS);
    uint2 within = shownAt - corner;

    return all(shownAt >= corner) && within.x < SCALE_LENGTH && within.y < SCALE_THICKNESS;
}

float4 revealedOf(uint2 pixel, uint2 shownAt)
{
    switch (revealing.aspect)
    {
    case LIGHT:
    case REFLECTIONS:
    case FRESH:
        return float4(told[pixel].rgb, STILL_LIGHT);

    case REFERENCE:
        return float4(told[shownAt].rgb, STILL_LIGHT);

    case RAYS:
        return float4(ramped(log2(1.0 + told[pixel].x) / log2(1.0 + MOST_RAYS)), ALREADY_A_COLOUR);
    }

    if (away[pixel] <= 0.0)
    {
        return float4(0.0, 0.0, 0.0, ALREADY_A_COLOUR);
    }

    switch (revealing.aspect)
    {
    case COLOUR:
        return float4(diffuse[pixel].rgb, ALREADY_A_COLOUR);

    case MIRRORED_COLOUR:
        return float4(specular[pixel].rgb, ALREADY_A_COLOUR);

    case ROUGHNESS:
        return float4(asSignal(specular[pixel].aaa), ALREADY_A_COLOUR);

    case NORMALS:
        return float4(ofADirection(unfolded(facing[pixel].xy)), ALREADY_A_COLOUR);

    case FACING:
        return float4(ofADirection(unfolded(facing[pixel].zw)), ALREADY_A_COLOUR);

    case GLOW:
        return float4(glow[pixel].rgb, STILL_LIGHT);

    case DISTANCE:
        return float4(
            ramped(log2(away[pixel] / NEAREST_TOLD_APART) / DOUBLINGS_TOLD_APART),
            ALREADY_A_COLOUR);

    case MOTION:
        return float4(
            asSignal(float3(motion[pixel].xy / PIXELS_TO_THE_FULL_COLOUR, 0.0) + 0.5),
            ALREADY_A_COLOUR);

    case TRIANGLES:
        return float4(ofANumber(mixed(seen[pixel].x) + seen[pixel].y), ALREADY_A_COLOUR);

    case LEVELS:
        return float4(ofALevel(seen[pixel].x - 1, seen[pixel].y), ALREADY_A_COLOUR);

    case CLUSTERS_HELD:
        return float4(
            ofWhatIsHeld(heldFor[seen[pixel].x - 1]) * shadeOfACluster(seen[pixel].x - 1, seen[pixel].y),
            ALREADY_A_COLOUR);

    case TEXTURES_HELD:
        return float4(
            ofWhatIsHeld(heldFor[instances[seen[pixel].x - 1].material]),
            ALREADY_A_COLOUR);

    case OBJECTS:
        return float4(ofANumber(seen[pixel].x), ALREADY_A_COLOUR);

    case SUN:
        return float4(asSignal(told[pixel].rgb), ALREADY_A_COLOUR);

    case MEMORY:
        return float4(ramped(told[pixel].z / MOST_FRAMES), ALREADY_A_COLOUR);

    default:
        return LEFT_AS_IT_IS;
    }
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 shownAt = thread.xy;

    if (any(shownAt >= frame.shown))
    {
        return;
    }

    if (shownAt.x < revealing.from)
    {
        bare[shownAt] = LEFT_AS_IT_IS;

        return;
    }

    if (shownAt.x == revealing.from && revealing.from > 0)
    {
        bare[shownAt] = float4(LINE_BETWEEN, LINE_BETWEEN, LINE_BETWEEN, ALREADY_A_COLOUR);

        return;
    }

    if (revealing.aspect == RAYS && isOnTheScale(shownAt))
    {
        float along = float(shownAt.x - SCALE_MARGIN) / float(SCALE_LENGTH - 1);

        bare[shownAt] = float4(ramped(along), ALREADY_A_COLOUR);

        return;
    }

    float2 at = (float2(shownAt) + 0.5) / float2(frame.shown);
    uint2 pixel = min(uint2(at * float2(frame.size)), frame.size - 1);

    bare[shownAt] = revealedOf(pixel, shownAt);
}
