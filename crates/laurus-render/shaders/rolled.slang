import shared.rings;
import shared.shape;
import shared.stirred;
import shared.transform;

[[vk::binding(0, 0)]] StructuredBuffer<float2> turned;
[[vk::binding(1, 0)]] RWStructuredBuffer<float2> turning;
[[vk::push_constant]] Round round;

static const float PULLS_DOWN = 9.81;
static const float LOST_A_SECOND = 0.06;
static const float LOST_BY_SHORTNESS = 0.004;

float4 later(float2 high, float2 pushed, float2 aMetre)
{
    float squared = dot(aMetre, aMetre);

    if (squared <= 0.0)
    {
        return 0.0;
    }

    float around = sqrt(squared);
    float turns = sqrt(PULLS_DOWN * around);
    float sine = sin(turns * round.seconds);
    float cosine = cos(turns * round.seconds);
    float left = exp(-round.seconds * (LOST_A_SECOND + LOST_BY_SHORTNESS * squared));

    return left * float4(
        high * cosine + pushed * (sine * around / turns),
        pushed * cosine - high * (sine * PULLS_DOWN / turns));
}

float2 driftedBy(float2 aMetre)
{
    float turned = dot(aMetre, round.drift);

    return float2(cos(turned), -sin(turned));
}

[shader("compute")]
[numthreads(THREADS_OF_A_LINE, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = group.y;
    uint other = (RINGS_ACROSS - number) & (RINGS_ACROSS - 1);
    uint2 columns = uint2(mirrored(number), mirrored(other));

    for (uint own = 0; own < PLACES_OF_A_THREAD; own++)
    {
        uint at = thread * PLACES_OF_A_THREAD + own;

        held[at] = turned[at * RINGS_ACROSS + columns.x];
        held[RINGS_ACROSS + at] = turned[at * RINGS_ACROSS + columns.y];
    }

    GroupMemoryBarrierWithGroupSync();
    parts(thread, 0);
    parts(thread, RINGS_ACROSS);

    for (uint own = 0; own < PLACES_OF_A_THREAD; own++)
    {
        uint down = thread * PLACES_OF_A_THREAD + own;
        uint one = mirrored(down);
        uint two = RINGS_ACROSS + mirrored((RINGS_ACROSS - down) & (RINGS_ACROSS - 1));
        float2 here = held[one];
        float2 there = float2(held[two].x, -held[two].y);
        float2 high = 0.5 * (here + there);
        float2 apart = 0.5 * (here - there);
        float2 pushed = float2(apart.y, -apart.x);
        int2 turns = int2(number, down);

        turns -= int2(turns.x > RINGS_ACROSS / 2 ? RINGS_ACROSS : 0, turns.y > RINGS_ACROSS / 2 ? RINGS_ACROSS : 0);

        float2 aMetre = float2(turns) * (2.0 * PI / (float(RINGS_ACROSS) * METRES_OF_A_RING));
        float2 drifted = driftedBy(aMetre);
        float4 went = later(times(high, drifted), times(pushed, drifted), aMetre);

        held[one] = float2(went.x - went.w, went.y + went.z);
        held[two] = float2(went.x + went.w, went.z - went.y);
    }

    GroupMemoryBarrierWithGroupSync();
    joins(thread, 0);
    joins(thread, RINGS_ACROSS);

    for (uint own = 0; own < PLACES_OF_A_THREAD; own++)
    {
        uint at = thread * PLACES_OF_A_THREAD + own;

        turning[at * RINGS_ACROSS + columns.x] = held[at];

        if (columns.y != columns.x)
        {
            turning[at * RINGS_ACROSS + columns.y] = held[RINGS_ACROSS + at];
        }
    }
}
