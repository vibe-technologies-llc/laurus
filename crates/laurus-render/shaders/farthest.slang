import shared.farness;
import shared.reducing;
import shared.viewed;

[[vk::binding(2, 0)]] Texture2D<float> depth;

[shader("compute")]
[numthreads(A_SIDE, A_SIDE, 1)]
void computeMain(uint3 group : SV_GroupID, uint3 thread : SV_GroupThreadID)
{
    uint2 tile = group.xy * A_SIDE + thread.xy;
    float far = PAST_THE_PICTURE;

    for (uint down = 0; down < PIXELS_OF_A_TILE; down++)
    {
        for (uint along = 0; along < PIXELS_OF_A_TILE; along++)
        {
            uint2 pixel = tile * PIXELS_OF_A_TILE + uint2(along, down);

            if (all(pixel < frame.size))
            {
                far = min(far, depth[pixel]);
            }
        }
    }

    keep(0, tile, far);
    reduced(0, group.xy, thread.xy, far);
}
