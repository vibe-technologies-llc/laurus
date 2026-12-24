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
static const uint STEP_THAT_HEARS_WHAT_ARRIVES_AROUND = 2;
static const uint STREAM_OF_THE_AIR = 23;

[[vk::binding(20, 0)]] RWTexture2D<float4> shafts;

void fills<let STAINED : bool>(uint2 half)
{
    uint2 pixel = pixelWhoseFogIsMet(half);

    if (any(half * 2 >= frame.size))
    {
        return;
    }

    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    float far = metresTo(pixel, through);
    Chance chance = Chance.of(half, frame.index, STREAM_OF_THE_AIR);
    float offset = jitterOf(half);
    float3 found = 0.0;
    float share = 0.0;

    for (uint first = 0; first < STEPS_THROUGH_THE_AIR; first += STEPS_AT_ONCE)
    {
        Met mets[STEPS_AT_ONCE];

        [unroll]
        for (uint one = 0; one < STEPS_AT_ONCE; one++)
        {
            mets[one] = metInTurn(
                0.0,
                along,
                far,
                (float(first + one) + offset) / float(STEPS_THROUGH_THE_AIR),
                chance);
        }

        share = mets[0].share;

        if (share <= 0.0)
        {
            break;
        }

        [loop]
        for (uint one = 0; one < STEPS_AT_ONCE; one++)
        {
            float3 place = along * mets[one].far;
            float3 arriving = scatteredOfTheSun<STAINED>(mets[one], place, along);

            if (one == STEP_THAT_HEARS_WHAT_ARRIVES_AROUND)
            {
                arriving += arrivingAround(mets[one], place, along) * float(STEPS_AT_ONCE);
            }

            found += arriving * mets[one].colour() * mets[one].weight;
        }

        if (thereAreLamps())
        {
            uint turn = (half.x & 1) + 2 * (half.y & 1) + first / STEPS_AT_ONCE + frame.index;

            found += scatteredOfTheLamps<STAINED>(pixel, turn, mets, along, chance);
        }
    }

    shafts[half] = float4(sound(found / float(STEPS_THROUGH_THE_AIR), MOST_LIGHT), share);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    fills<false>(thread.xy);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void stainedMain(uint3 thread : SV_DispatchThreadID)
{
    fills<true>(thread.xy);
}
