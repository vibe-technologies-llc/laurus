module transform;

import shared.rings;
import shared.shape;

public static const uint THREADS_OF_A_LINE = 64;
public static const uint PLACES_OF_A_THREAD = RINGS_ACROSS / THREADS_OF_A_LINE;
static const uint HALF_A_LINE = RINGS_ACROSS / 2;
static const uint PAIRS_OF_A_THREAD = HALF_A_LINE / THREADS_OF_A_LINE;

public groupshared float2 held[2 * RINGS_ACROSS];

public float2 times(float2 one, float2 other)
{
    return float2(one.x * other.x - one.y * other.y, one.x * other.y + one.y * other.x);
}

public uint mirrored(uint number)
{
    return reversebits(number) >> (32 - DOUBLINGS_ACROSS);
}

public void parts(uint thread, uint first)
{
    for (uint wide = HALF_A_LINE; wide > 0; wide >>= 1)
    {
        for (uint own = 0; own < PAIRS_OF_A_THREAD; own++)
        {
            uint number = thread * PAIRS_OF_A_THREAD + own;
            uint within = number & (wide - 1);
            uint low = first + (number - within) * 2 + within;
            float angle = -PI * float(within) / float(wide);
            float2 one = held[low];
            float2 other = held[low + wide];

            held[low] = one + other;
            held[low + wide] = times(one - other, float2(cos(angle), sin(angle)));
        }

        GroupMemoryBarrierWithGroupSync();
    }
}

public void joins(uint thread, uint first)
{
    for (uint wide = 1; wide <= HALF_A_LINE; wide <<= 1)
    {
        for (uint own = 0; own < PAIRS_OF_A_THREAD; own++)
        {
            uint number = thread * PAIRS_OF_A_THREAD + own;
            uint within = number & (wide - 1);
            uint low = first + (number - within) * 2 + within;
            float angle = PI * float(within) / float(wide);
            float2 one = held[low];
            float2 other = times(held[low + wide], float2(cos(angle), sin(angle)));

            held[low] = one + other;
            held[low + wide] = one - other;
        }

        GroupMemoryBarrierWithGroupSync();
    }
}
