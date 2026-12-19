import shared.cloud;
import shared.viewed;

static const uint FEWEST_STEPS_A_SHADE = 2;
static const uint MOST_STEPS_A_SHADE = 12;
static const float METRES_A_STEP = 50.0;
static const float FAR_ENOUGH_TO_LOSE_WISPS = 1e6;

struct Shadowing
{
    float2 over;
    float perMetre;
    uint wispy;
};

[[vk::binding(44, 0)]] RWTexture2D<float4> shade;
[[vk::push_constant]] Shadowing shadowing;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 size;

    shade.GetDimensions(size.x, size.y);
    size.y /= TILES_OF_SHADE;

    if (any(thread.xy >= size))
    {
        return;
    }

    float2 under = ((float2(thread.xy) + 0.5) / float2(size) - shadowing.over) / shadowing.perMetre;
    uint steps = clamp(
        uint(ceil(frame.clouds.thickness / (frame.clouds.steepness * float(SHADES_DOWN) * METRES_A_STEP))),
        FEWEST_STEPS_A_SHADE,
        MOST_STEPS_A_SHADE);
    float share = 1.0 / float(SHADES_DOWN * steps);
    float thick = frame.clouds.lost * frame.clouds.thickness * share / frame.clouds.steepness;
    float depth = 0.0;
    float held[SHADES_DOWN + 1];

    held[SHADES_DOWN] = 0.0;

    for (int slot = int(SHADES_DOWN) - 1; slot >= 0; slot--)
    {
        for (int step = int(steps) - 1; step >= 0; step--)
        {
            float high = (float(slot * int(steps) + step) + 0.5) * share;
            float2 at = under + frame.clouds.leans * (high * frame.clouds.thickness);

            depth += denseAt(
                at,
                high,
                bodyAt(at),
                shadowing.wispy != 0 ? 0.0 : FAR_ENOUGH_TO_LOSE_WISPS) * thick;
        }

        held[slot] = depth;
    }

    for (uint tile = 0; tile < TILES_OF_SHADE; tile++)
    {
        uint first = tile * SHADES_OF_A_TILE;

        shade[thread.xy + uint2(0, tile * size.y)] =
            float4(held[first], held[first + 1], held[first + 2], held[first + 3]);
    }
}
