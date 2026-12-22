struct Heeding
{
    uint first;
    uint tells;
};

static const uint WORDS_OF_A_SLOT = 2;
static const uint WORDS_BEFORE_THE_SLOTS = 1;
static const uint BITS_OF_RAYS_FROM = 8;

[[vk::binding(0, 0)]] RWStructuredBuffer<uint> wanted;
[[vk::binding(1, 0)]] RWStructuredBuffer<uint> told;
[[vk::push_constant]] Heeding heeding;

[shader("compute")]
[numthreads(64, 1, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint index = thread.x;
    uint at = (heeding.first + index) * WORDS_OF_A_SLOT;

    if (heeding.tells != 0)
    {
        if (index == 0)
        {
            told[0] = heeding.first;
        }

        told[WORDS_BEFORE_THE_SLOTS + index] = wanted[at] | (wanted[at + 1] << BITS_OF_RAYS_FROM);
    }

    wanted[at] = 0;
    wanted[at + 1] = 0;
}
