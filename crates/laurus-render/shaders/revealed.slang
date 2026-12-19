import generated.aspect;
import generated.colour;
import shared.buffered;
import shared.shape;
import shared.viewed;

static const float SIGNAL = 2.2;
static const float LEFT_AS_IT_IS = 0.0;
static const float ALREADY_A_COLOUR = 1.0;
static const float STILL_LIGHT = 2.0;
static const float NEAREST_TOLD_APART = 0.25;
static const float DOUBLINGS_TOLD_APART = 12.0;
static const float PIXELS_TO_THE_FULL_COLOUR = 32.0;
static const float MOST_FRAMES = 32.0;
static const float LINE_BETWEEN = 0.5;

struct Revealing
{
    uint aspect;
    uint from;
};

[[vk::binding(20, 0)]] Texture2D<uint2> seen;
[[vk::binding(21, 0)]] Texture2D<float4> motion;
[[vk::binding(22, 0)]] Texture2D<float4> told;
[[vk::binding(23, 0)]] RWTexture2D<float4> bare;
[[vk::push_constant]] Revealing revealing;

float3 asSignal(float3 signal)
{
    return mul(WORKING_FROM_BT709, pow(saturate(signal), SIGNAL));
}

float3 ramped(float share)
{
    static const float3 PARTS[7] = {
        float3(0.277727, 0.005407, 0.334100),
        float3(0.105093, 1.404614, 1.384590),
        float3(-0.330862, 0.214848, 0.095095),
        float3(-4.634230, -5.799101, -19.332441),
        float3(6.228270, 14.179933, 56.690553),
        float3(4.776385, -13.745145, -65.353033),
        float3(-5.435456, 4.645853, 26.312435) };

    float held = saturate(share);
    float3 sum = PARTS[6];

    for (int part = 5; part >= 0; part--)
    {
        sum = sum * held + PARTS[part];
    }

    return asSignal(sum);
}

uint mixed(uint value)
{
    value = (value ^ (value >> 16)) * 0x45d9f3bu;
    value = (value ^ (value >> 16)) * 0x45d9f3bu;

    return value ^ (value >> 16);
}

float3 ofANumber(uint number)
{
    uint drawn = mixed(number + 1);

    return asSignal(0.2 + 0.75 * float3(uint3(drawn, drawn >> 8, drawn >> 16) & 255) / 255.0);
}

float3 ofADirection(float3 direction)
{
    return asSignal(direction * 0.5 + 0.5);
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

    float2 at = (float2(shownAt) + 0.5) / float2(frame.shown);
    uint2 pixel = min(uint2(at * float2(frame.size)), frame.size - 1);

    bare[shownAt] = revealedOf(pixel, shownAt);
}
