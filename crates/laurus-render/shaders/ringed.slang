import shared.rings;
import shared.stirred;
import shared.transform;

[[vk::binding(0, 0)]] StructuredBuffer<float4> before;
[[vk::binding(1, 0)]] StructuredBuffer<float2> turned;
[[vk::binding(2, 0)]] RWStructuredBuffer<float4> after;
[[vk::binding(3, 0)]] StructuredBuffer<Stir> stirs;
[[vk::push_constant]] Round round;

static const float SECONDS_FOAM_LASTS = 3.5;
static const float FOAM_A_SECOND = 5.0;
static const float HIGHEST = 2.0;

float foamLeftAt(int2 stored)
{
    return wasThere(round, stored) ? before[wrapped(stored)].z : 0.0;
}

float foamThatDriftedTo(int2 stored)
{
    if (all(round.drift == 0.0))
    {
        return foamLeftAt(stored);
    }

    float2 from = -round.drift / METRES_OF_A_RING;
    float2 share = frac(from);
    int2 first = stored + int2(floor(from));

    return lerp(
        lerp(foamLeftAt(first), foamLeftAt(first + int2(1, 0)), share.x),
        lerp(foamLeftAt(first + int2(0, 1)), foamLeftAt(first + int2(1, 1)), share.x),
        share.y);
}

[shader("compute")]
[numthreads(THREADS_OF_A_LINE, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    static const float OF_THE_WHOLE = 1.0 / float(RINGS_ACROSS * RINGS_ACROSS);

    for (uint own = 0; own < PLACES_OF_A_THREAD; own++)
    {
        uint at = thread * PLACES_OF_A_THREAD + own;

        held[at] = turned[group.y * RINGS_ACROSS + at];
    }

    GroupMemoryBarrierWithGroupSync();
    joins(thread, 0);

    for (uint own = 0; own < PLACES_OF_A_THREAD; own++)
    {
        int2 stored = int2(thread * PLACES_OF_A_THREAD + own, group.y);
        Pressed pressed = pressedAt(stirs, round.stirs, metresFromTheEye(round, stored));
        float2 went = held[stored.x] * OF_THE_WHOLE - float2(pressed.now, 0.0);
        float foam = foamThatDriftedTo(stored) * exp(-round.seconds / SECONDS_FOAM_LASTS);

        foam += pressed.churn * FOAM_A_SECOND * round.seconds;

        went = all(isfinite(went)) ? clamp(went, -HIGHEST, HIGHEST) : float2(0.0);
        after[wrapped(stored)] = float4(went, saturate(foam), 0.0);
    }
}
