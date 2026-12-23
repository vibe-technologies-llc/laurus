import shared.gleam;
import shared.lighting;
import shared.stain;
import shared.viewed;

[[vk::binding(22, 0)]] StructuredBuffer<Cascade> cascades;
[[vk::binding(23, 0)]] Texture2D<float> nearestCascade;
[[vk::binding(24, 0)]] Texture2D<float> nearCascade;
[[vk::binding(25, 0)]] Texture2D<float> farCascade;
[[vk::binding(26, 0)]] Texture2D<float> farthestCascade;

float farthestIn(uint cascade, float2 within)
{
    float2 size;

    nearestCascade.GetDimensions(size.x, size.y);

    float2 corner = within * size;

    switch (cascade)
    {
        case 0:
            return farthestOf(nearestCascade, corner);
        case 1:
            return farthestOf(nearCascade, corner);
        case 2:
            return farthestOf(farCascade, corner);
        default:
            return farthestOf(farthestCascade, corner);
    }
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 of = thread.xy / STAINS_ACROSS_A_CASCADE;
    uint index = of.y * CASCADES_ACROSS_THE_STAINS + of.x;
    float2 within = (float2(thread.xy % STAINS_ACROSS_A_CASCADE) + 0.5) / float(STAINS_ACROSS_A_CASCADE);
    Cascade cascade = cascades[index];
    float held = farthestIn(index, within);
    float3 from = cascade.placeAt(float3(within * 2.0 - 1.0, held));
    float metres = (1.0 - held) * cascade.metresDeep();
    Stained found = stainedAlong(from, frame.towardTheSun, 0.0, metres);

    stained[thread.xy] = float4(found.passed, found.last > 0.0 ? found.last : UNDER_NO_PANE);
}
