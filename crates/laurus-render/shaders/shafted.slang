import shared.buffered;
import shared.chance;
import shared.fog;
import shared.haze;
import shared.mapped;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.viewed;

static const uint STEPS_THROUGH_THE_AIR = 12;
static const uint STEPS_BETWEEN_WHAT_ARRIVES_AROUND = 4;
static const uint STREAM_OF_THE_AIR = 23;

[[vk::binding(20, 0)]] RWTexture2D<float4> shafts;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = pixelWhoseFogIsMet(thread.xy);

    if (any(thread.xy * 2 >= frame.size))
    {
        return;
    }

    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    float far = metresTo(pixel, through);
    Chance chance = Chance.of(thread.xy, frame.index, STREAM_OF_THE_AIR);
    float offset = jitterOf(thread.xy);
    float3 found = 0.0;
    float share = 0.0;

    for (uint step = 0; step < STEPS_THROUGH_THE_AIR; step++)
    {
        Met met = metInTurn(0.0, along, far, (float(step) + offset) / float(STEPS_THROUGH_THE_AIR), chance);

        if (met.share <= 0.0)
        {
            break;
        }

        float3 arriving = scatteredToward(pixel, met, along, chance);

        if (step % STEPS_BETWEEN_WHAT_ARRIVES_AROUND == STEPS_BETWEEN_WHAT_ARRIVES_AROUND / 2)
        {
            arriving += arrivingAround(along * met.far, along) * float(STEPS_BETWEEN_WHAT_ARRIVES_AROUND);
        }

        share = met.share;
        found += arriving * met.colour() * met.weight;
    }

    shafts[thread.xy] = float4(sound(found / float(STEPS_THROUGH_THE_AIR), MOST_LIGHT), share);
}
