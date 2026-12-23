import shared.rings;
import shared.stirred;
import shared.transform;

[[vk::binding(0, 0)]] StructuredBuffer<float4> before;
[[vk::binding(1, 0)]] RWStructuredBuffer<float2> turning;
[[vk::binding(2, 0)]] StructuredBuffer<Stir> stirs;
[[vk::push_constant]] Round round;

static const float LOST_AT_THE_EDGE = 8.0;

[shader("compute")]
[numthreads(THREADS_OF_A_LINE, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    for (uint own = 0; own < PLACES_OF_A_THREAD; own++)
    {
        int2 stored = int2(thread * PLACES_OF_A_THREAD + own, group.y);
        float2 place = metresFromTheEye(round, stored);
        float2 kept = float2(pressedAt(stirs, round.stirs, place + round.drift).before, 0.0);

        if (wasThere(round, stored))
        {
            kept += before[wrapped(stored)].xy;
        }

        held[stored.x] = kept
            * exp(-round.seconds * LOST_AT_THE_EDGE * (1.0 - stirredAt(place)));
    }

    GroupMemoryBarrierWithGroupSync();
    parts(thread, 0);

    for (uint own = 0; own < PLACES_OF_A_THREAD; own++)
    {
        uint at = thread * PLACES_OF_A_THREAD + own;

        turning[group.y * RINGS_ACROSS + at] = held[at];
    }
}
